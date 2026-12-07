use std::cell::UnsafeCell;
use std::ffi::c_void;
use std::mem::offset_of;
use std::ptr::{copy_nonoverlapping, null_mut};
use std::sync::atomic::{fence, AtomicBool, AtomicU32, Ordering};

use songspread_ipc::{soft_clip, IpcRingBuffer, APO_CLSID_GUID, RING_CAPACITY_FRAMES};
use windows::core::{IUnknown, IUnknown_Vtbl, Interface, GUID, HRESULT};
use windows::Win32::Foundation::{
    E_INVALIDARG, E_NOINTERFACE, E_OUTOFMEMORY, E_POINTER, HANDLE, S_FALSE, S_OK,
};
use windows::Win32::Media::Audio::Apo::{
    APOERR_FORMAT_NOT_SUPPORTED, IAudioMediaType, IAudioProcessingObject,
    IAudioProcessingObjectConfiguration, IAudioProcessingObjectConfiguration_Vtbl,
    IAudioProcessingObjectRT, IAudioProcessingObjectRT_Vtbl, IAudioProcessingObject_Vtbl,
    IAudioSystemEffects, IAudioSystemEffects2, IAudioSystemEffects2_Vtbl,
    IAudioSystemEffects_Vtbl, APO_CONNECTION_DESCRIPTOR, APO_CONNECTION_PROPERTY, APO_FLAG,
    APO_FLAG_BITSPERSAMPLE_MUST_MATCH, APO_FLAG_FRAMESPERSECOND_MUST_MATCH,
    APO_FLAG_SAMPLESPERFRAME_MUST_MATCH, APO_REG_PROPERTIES, AUDIO_MAX_FRAMERATE,
    AUDIO_MIN_FRAMERATE, BUFFER_SILENT, BUFFER_VALID,
};
use windows::Win32::Media::Audio::{WAVEFORMATEX, WAVEFORMATEXTENSIBLE};
use windows::Win32::System::Com::CoTaskMemAlloc;

const WAVE_FORMAT_PCM_TAG: u16 = 0x0001;
const WAVE_FORMAT_IEEE_FLOAT_TAG: u16 = 0x0003;
const WAVE_FORMAT_EXTENSIBLE_TAG: u16 = 0xFFFE;
/// Standard Win32 `KSDATAFORMAT_SUBTYPE_PCM` GUID `{00000001-0000-0010-8000-00aa00389b71}`.
const KSDATAFORMAT_SUBTYPE_PCM_GUID: GUID =
    GUID::from_u128(0x00000001_0000_0010_8000_00aa00389b71);
/// Standard Win32 `KSDATAFORMAT_SUBTYPE_IEEE_FLOAT` GUID `{00000003-0000-0010-8000-00aa00389b71}`.
const KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_GUID: GUID =
    GUID::from_u128(0x00000003_0000_0010_8000_00aa00389b71);
/// `IAgileObject` IID `{94EA2B94-E9CC-49E0-C0FF-EE64CA8F5B90}` (marks our COM object as free-threaded).
const IID_IAGILE_OBJECT: GUID = GUID::from_u128(0x94EA2B94_E9CC_49E0_C0FF_EE64CA8F5B90);

#[derive(Clone, Copy, PartialEq, Eq)]
enum SampleEncoding {
    Unsupported,
    Float32,
    Int16,
    Int24,
    Int32,
}

#[derive(Clone, Copy)]
struct NegotiatedFormat {
    sample_rate: u32,
    channels: u32,
    block_align: u32,
    encoding: SampleEncoding,
}

impl Default for NegotiatedFormat {
    fn default() -> Self {
        Self {
            sample_rate: 48000,
            channels: 1,
            block_align: 4,
            encoding: SampleEncoding::Unsupported,
        }
    }
}

struct RtState {
    fmt: NegotiatedFormat,
    read_pos: u64,
    /// Fractional sub-sample offset (`0.0..1.0`) for ultra-gentle ±0.05% Hermite ASRC clock-drift locking.
    read_frac: f64,
    /// Exponentially smoothed ring-buffer fill level (frames) to filter out normal 10-20ms WASAPI ping-pong.
    avg_avail: f64,
    last_session_id: u64,
    ipc: Option<IpcRingBuffer>,
    /// Smooth 5ms click-free fade-in / fade-out envelope (0.0..=1.0).
    inj_env: f32,
    /// Last injected stereo pair for smooth exponential decay on fade-out.
    last_inj_l: f32,
    last_inj_r: f32,
    /// `true` while cleanly waiting for buffer cushion to refill after an OS freeze/underrun
    /// (prevents continuous 100 Hz buzz from ever happening!).
    rebuffering: bool,
    /// Fast xorshift32 state for TPDF dithering when writing 16-bit PCM mics.
    dither_rng: u32,
}

pub struct SongSpreadApo {
    locked: AtomicBool,
    channels_hint: AtomicU32,
    rt: UnsafeCell<RtState>,
}

unsafe impl Send for SongSpreadApo {}
unsafe impl Sync for SongSpreadApo {}

impl SongSpreadApo {
    pub fn new() -> Self {
        crate::increment_module_ref();
        let ipc = IpcRingBuffer::open_or_create_with_local_fallback(true);
        Self {
            locked: AtomicBool::new(false),
            channels_hint: AtomicU32::new(1),
            rt: UnsafeCell::new(RtState {
                fmt: NegotiatedFormat::default(),
                read_pos: 0,
                read_frac: 0.0,
                avg_avail: 0.0,
                last_session_id: 0,
                ipc,
                inj_env: 0.0,
                last_inj_l: 0.0,
                last_inj_r: 0.0,
                rebuffering: false,
                dither_rng: 0x9E37_79B9,
            }),
        }
    }

    fn detect_encoding(wfx: &WAVEFORMATEX) -> SampleEncoding {
        if wfx.wFormatTag == WAVE_FORMAT_IEEE_FLOAT_TAG && wfx.wBitsPerSample == 32 {
            return SampleEncoding::Float32;
        }
        if wfx.wFormatTag == WAVE_FORMAT_PCM_TAG {
            return match wfx.wBitsPerSample {
                16 => SampleEncoding::Int16,
                24 => SampleEncoding::Int24,
                32 => SampleEncoding::Int32,
                _ => SampleEncoding::Unsupported,
            };
        }
        if wfx.wFormatTag == WAVE_FORMAT_EXTENSIBLE_TAG && wfx.cbSize >= 22 {
            unsafe {
                let ext_ptr = wfx as *const WAVEFORMATEX as *const WAVEFORMATEXTENSIBLE;
                let sub = std::ptr::addr_of!((*ext_ptr).SubFormat).read_unaligned();
                if sub == KSDATAFORMAT_SUBTYPE_IEEE_FLOAT_GUID && wfx.wBitsPerSample == 32 {
                    return SampleEncoding::Float32;
                }
                if sub == KSDATAFORMAT_SUBTYPE_PCM_GUID {
                    return match wfx.wBitsPerSample {
                        16 => SampleEncoding::Int16,
                        24 => SampleEncoding::Int24,
                        32 => SampleEncoding::Int32,
                        _ => SampleEncoding::Unsupported,
                    };
                }
            }
        }
        SampleEncoding::Unsupported
    }

    fn is_valid_single_format(wfx: &WAVEFORMATEX) -> bool {
        let sr = wfx.nSamplesPerSec as f64;
        sr >= AUDIO_MIN_FRAMERATE
            && sr <= AUDIO_MAX_FRAMERATE
            && wfx.nChannels >= 1
            && wfx.nChannels <= 8
            && Self::detect_encoding(wfx) != SampleEncoding::Unsupported
    }

    fn record_diag_fmt(&self, wfx: &WAVEFORMATEX) {
        unsafe {
            let rt = &*self.rt.get();
            if let Some(ipc) = &rt.ipc {
                let h = &ipc.block().header;
                let tag_bits = ((wfx.wFormatTag as u32) << 16) | (wfx.wBitsPerSample as u32);
                let ch_sr = ((wfx.nChannels as u32) << 24) | (wfx.nSamplesPerSec & 0x00FF_FFFF);
                h.diag_last_fmt_tag_bits.store(tag_bits, Ordering::Relaxed);
                h.diag_last_fmt_ch_sr.store(ch_sr, Ordering::Relaxed);
            }
        }
    }

    unsafe fn reset(&self) -> HRESULT {
        let rt = &mut *self.rt.get();
        rt.inj_env = 0.0;
        rt.last_inj_l = 0.0;
        rt.last_inj_r = 0.0;
        rt.read_frac = 0.0;
        rt.avg_avail = 0.0;
        rt.rebuffering = false;
        if let Some(ipc) = &rt.ipc {
            rt.read_pos = ipc.block().header.write_pos.load(Ordering::Acquire);
            rt.last_session_id = ipc.block().header.session_id.load(Ordering::Acquire);
        }
        S_OK
    }

    unsafe fn get_latency(&self, p_time: *mut i64) -> HRESULT {
        if p_time.is_null() {
            return E_POINTER;
        }
        *p_time = 0;
        S_OK
    }

    unsafe fn get_registration_properties(&self, pp_reg_props: *mut *mut APO_REG_PROPERTIES) -> HRESULT {
        if pp_reg_props.is_null() {
            return E_POINTER;
        }
        *pp_reg_props = null_mut();

        let alloc_bytes = std::mem::size_of::<APO_REG_PROPERTIES>();
        let raw = CoTaskMemAlloc(alloc_bytes) as *mut APO_REG_PROPERTIES;
        if raw.is_null() {
            return E_OUTOFMEMORY;
        }
        std::ptr::write_bytes(raw as *mut u8, 0, alloc_bytes);

        let props = &mut *raw;
        props.clsid = APO_CLSID_GUID;
        props.Flags = APO_FLAG(
            APO_FLAG_BITSPERSAMPLE_MUST_MATCH.0
                | APO_FLAG_SAMPLESPERFRAME_MUST_MATCH.0
                | APO_FLAG_FRAMESPERSECOND_MUST_MATCH.0,
        );

        write_wide_str(&mut props.szFriendlyName, "SongSpread Zero-Latency Rust APO");
        write_wide_str(&mut props.szCopyrightInfo, "Copyright (c) 2026 SongSpread");

        props.u32MajorVersion = 2;
        props.u32MinorVersion = 0;
        props.u32MinInputConnections = 1;
        props.u32MaxInputConnections = 1;
        props.u32MinOutputConnections = 1;
        props.u32MaxOutputConnections = 1;
        props.u32MaxInstances = u32::MAX;
        props.u32NumAPOInterfaces = 1;
        props.iidAPOInterfaceList[0] = IAudioProcessingObject::IID;

        *pp_reg_props = raw;
        S_OK
    }

    unsafe fn initialize(&self, _cb_data_size: u32, _pby_data: *const u8) -> HRESULT {
        let rt = &*self.rt.get();
        if let Some(ipc) = &rt.ipc {
            ipc.block()
                .header
                .diag_init_calls
                .fetch_add(1, Ordering::Relaxed);
        }
        S_OK
    }

    unsafe fn negotiate_format(
        &self,
        is_input: bool,
        p_opposite: *mut c_void,
        p_requested: *mut c_void,
        pp_supported: *mut *mut c_void,
    ) -> HRESULT {
        let rt = &*self.rt.get();
        if let Some(ipc) = &rt.ipc {
            if is_input {
                ipc.block()
                    .header
                    .diag_is_in_calls
                    .fetch_add(1, Ordering::Relaxed);
            } else {
                ipc.block()
                    .header
                    .diag_is_out_calls
                    .fetch_add(1, Ordering::Relaxed);
            }
        }

        if pp_supported.is_null() || p_requested.is_null() {
            return E_POINTER;
        }
        *pp_supported = null_mut();

        let req_mt: &IAudioMediaType = std::mem::transmute(&p_requested);
        let req_ptr = req_mt.GetAudioFormat();
        if req_ptr.is_null() {
            return E_INVALIDARG;
        }
        let req = &*req_ptr;
        self.record_diag_fmt(req);

        let req_valid = Self::is_valid_single_format(req);

        if !p_opposite.is_null() {
            let opp_mt: &IAudioMediaType = std::mem::transmute(&p_opposite);
            let opp_ptr = opp_mt.GetAudioFormat();
            if !opp_ptr.is_null() {
                let opp = &*opp_ptr;
                let matches_opp = opp.nChannels == req.nChannels
                    && opp.nSamplesPerSec == req.nSamplesPerSec
                    && opp.wBitsPerSample == req.wBitsPerSample;

                if req_valid && matches_opp {
                    com_add_ref(p_requested);
                    *pp_supported = p_requested;
                    return S_OK;
                }

                // Per Microsoft APO spec: if requested differs from opposite (must-match flags),
                // suggest `p_opposite` and return S_FALSE so Audio Engine converges immediately!
                if Self::is_valid_single_format(opp) {
                    com_add_ref(p_opposite);
                    *pp_supported = p_opposite;
                    return S_FALSE;
                }

                return APOERR_FORMAT_NOT_SUPPORTED;
            }
        }

        if req_valid {
            com_add_ref(p_requested);
            *pp_supported = p_requested;
            S_OK
        } else {
            APOERR_FORMAT_NOT_SUPPORTED
        }
    }

    unsafe fn get_input_channel_count(&self, pu32_count: *mut u32) -> HRESULT {
        if pu32_count.is_null() {
            return E_POINTER;
        }
        *pu32_count = self.channels_hint.load(Ordering::Relaxed).max(1);
        S_OK
    }

    unsafe fn lock_for_process(
        &self,
        num_in: u32,
        pp_in: *const *const APO_CONNECTION_DESCRIPTOR,
        num_out: u32,
        pp_out: *const *const APO_CONNECTION_DESCRIPTOR,
    ) -> HRESULT {
        if num_in != 1 || num_out != 1 || pp_in.is_null() || pp_out.is_null() {
            return E_INVALIDARG;
        }
        let in_desc_ptr = *pp_in;
        let out_desc_ptr = *pp_out;
        if in_desc_ptr.is_null() || out_desc_ptr.is_null() {
            return E_INVALIDARG;
        }

        let in_desc = &*in_desc_ptr;
        let p_format = match in_desc.pFormat.as_ref() {
            Some(fmt) => fmt,
            None => return E_INVALIDARG,
        };

        let wfx_ptr = p_format.GetAudioFormat();
        if wfx_ptr.is_null() {
            return E_INVALIDARG;
        }
        let wfx = &*wfx_ptr;
        self.record_diag_fmt(wfx);

        let negotiated = NegotiatedFormat {
            sample_rate: wfx.nSamplesPerSec,
            channels: wfx.nChannels as u32,
            block_align: wfx.nBlockAlign as u32,
            encoding: Self::detect_encoding(wfx),
        };

        self.channels_hint
            .store(negotiated.channels.max(1), Ordering::Relaxed);

        let rt = &mut *self.rt.get();
        rt.fmt = negotiated;

        if rt.ipc.is_none() {
            rt.ipc = IpcRingBuffer::open_or_create_with_local_fallback(true);
        }

        if let Some(ipc) = &rt.ipc {
            let h = &ipc.block().header;
            h.diag_lock_calls.fetch_add(1, Ordering::Relaxed);
            h.apo_sample_rate
                .store(negotiated.sample_rate, Ordering::Release);
            h.apo_channels
                .store(negotiated.channels, Ordering::Release);
            rt.read_pos = h.write_pos.load(Ordering::Acquire);
            rt.last_session_id = h.session_id.load(Ordering::Acquire);

            if !self.locked.swap(true, Ordering::AcqRel) {
                h.apo_active_instances.fetch_add(1, Ordering::AcqRel);
            }
        } else {
            self.locked.store(true, Ordering::Release);
        }

        S_OK
    }

    unsafe fn unlock_for_process(&self) -> HRESULT {
        if self.locked.swap(false, Ordering::AcqRel) {
            let rt = &*self.rt.get();
            if let Some(ipc) = &rt.ipc {
                ipc.block()
                    .header
                    .apo_active_instances
                    .fetch_sub(1, Ordering::AcqRel);
            }
        }
        S_OK
    }

    unsafe fn apo_process(
        &self,
        num_in: u32,
        pp_in: *const *const APO_CONNECTION_PROPERTY,
        num_out: u32,
        pp_out: *mut *mut APO_CONNECTION_PROPERTY,
    ) {
        if num_in == 0 || num_out == 0 || pp_in.is_null() || pp_out.is_null() {
            return;
        }
        let in_ptr = *pp_in;
        let out_ptr = *pp_out;
        if in_ptr.is_null() || out_ptr.is_null() {
            return;
        }

        let in_conn = &*in_ptr;
        let out_conn = &mut *out_ptr;
        let valid_frames = in_conn.u32ValidFrameCount as usize;

        let rt = &mut *self.rt.get();
        let fmt = rt.fmt;

        if fmt.encoding == SampleEncoding::Unsupported || fmt.channels == 0 || valid_frames == 0 {
            if in_conn.pBuffer != out_conn.pBuffer && valid_frames > 0 && fmt.block_align > 0 {
                copy_nonoverlapping(
                    in_conn.pBuffer as *const u8,
                    out_conn.pBuffer as *mut u8,
                    valid_frames * fmt.block_align as usize,
                );
            }
            out_conn.u32ValidFrameCount = in_conn.u32ValidFrameCount;
            out_conn.u32BufferFlags = in_conn.u32BufferFlags;
            return;
        }

        let ch = fmt.channels as usize;
        let total_samples = valid_frames * ch;
        let input_is_silent = in_conn.u32BufferFlags == BUFFER_SILENT;

        let read_in_sample = |idx: usize| -> f32 {
            if input_is_silent {
                0.0
            } else {
                match fmt.encoding {
                    SampleEncoding::Float32 => *(in_conn.pBuffer as *const f32).add(idx),
                    SampleEncoding::Int16 => {
                        *(in_conn.pBuffer as *const i16).add(idx) as f32 / 32768.0
                    }
                    SampleEncoding::Int24 => {
                        let p = (in_conn.pBuffer as *const u8).add(idx * 3);
                        let b0 = *p as i32;
                        let b1 = (*p.add(1) as i32) << 8;
                        let b2 = (*p.add(2) as i8 as i32) << 16;
                        (b0 | b1 | b2) as f32 / 8_388_608.0
                    }
                    SampleEncoding::Int32 => {
                        (*(in_conn.pBuffer as *const i32).add(idx) as f64 / 2_147_483_648.0) as f32
                    }
                    SampleEncoding::Unsupported => 0.0,
                }
            }
        };

        let mut dither_state = rt.dither_rng;
        let mut next_tpdf_lsb = || -> f32 {
            // Two independent uniform [-0.5, 0.5] draws -> Triangular PDF dither (±1 LSB)
            dither_state ^= dither_state << 13;
            dither_state ^= dither_state >> 17;
            dither_state ^= dither_state << 5;
            let u1 = (dither_state as f32) * (1.0 / 4_294_967_296.0);
            dither_state ^= dither_state << 13;
            dither_state ^= dither_state >> 17;
            dither_state ^= dither_state << 5;
            let u2 = (dither_state as f32) * (1.0 / 4_294_967_296.0);
            u1 - u2
        };

        let mut write_out_sample = |idx: usize, val: f32| match fmt.encoding {
            SampleEncoding::Float32 => *(out_conn.pBuffer as *mut f32).add(idx) = val,
            SampleEncoding::Int16 => {
                // TPDF dithering eliminates 16-bit quantization grain on voice & quiet fade tails
                let scaled = (val.clamp(-1.0, 1.0) * 32767.0 + next_tpdf_lsb()).clamp(-32768.0, 32767.0);
                *(out_conn.pBuffer as *mut i16).add(idx) = scaled.round() as i16;
            }
            SampleEncoding::Int24 => {
                let s = (val.clamp(-1.0, 1.0) * 8_388_607.0).round() as i32;
                let p = (out_conn.pBuffer as *mut u8).add(idx * 3);
                *p = (s & 0xFF) as u8;
                *p.add(1) = ((s >> 8) & 0xFF) as u8;
                *p.add(2) = ((s >> 16) & 0xFF) as u8;
            }
            SampleEncoding::Int32 => {
                *(out_conn.pBuffer as *mut i32).add(idx) =
                    (val.clamp(-1.0, 1.0) as f64 * 2_147_483_647.0).round() as i32;
            }
            SampleEncoding::Unsupported => {}
        };

        let Some(ipc) = rt.ipc.as_ref() else {
            if in_conn.pBuffer != out_conn.pBuffer {
                copy_nonoverlapping(
                    in_conn.pBuffer as *const u8,
                    out_conn.pBuffer as *mut u8,
                    valid_frames * fmt.block_align as usize,
                );
            }
            out_conn.u32ValidFrameCount = in_conn.u32ValidFrameCount;
            out_conn.u32BufferFlags = in_conn.u32BufferFlags;
            return;
        };

        let header = &ipc.block().header;
        header.apo_heartbeat.fetch_add(1, Ordering::Relaxed);

        let mut mic_peak: f32 = 0.0;
        if !input_is_silent {
            for i in 0..total_samples {
                let a = read_in_sample(i).abs();
                if a > mic_peak {
                    mic_peak = a;
                }
            }
            let prev_peak = f32::from_bits(header.mic_peak_bits.load(Ordering::Relaxed));
            if mic_peak > prev_peak {
                header
                    .mic_peak_bits
                    .store(mic_peak.to_bits(), Ordering::Relaxed);
            }
        }

        let is_injecting = header.is_injecting.load(Ordering::Acquire) != 0;
        if !is_injecting && rt.inj_env <= 1e-4 {
            rt.inj_env = 0.0;
            rt.last_inj_l = 0.0;
            rt.last_inj_r = 0.0;
            rt.read_frac = 0.0;
            rt.rebuffering = false;
            rt.read_pos = header.write_pos.load(Ordering::Acquire);
            rt.last_session_id = header.session_id.load(Ordering::Acquire);

            if in_conn.pBuffer != out_conn.pBuffer {
                if input_is_silent {
                    std::ptr::write_bytes(
                        out_conn.pBuffer as *mut u8,
                        0,
                        valid_frames * fmt.block_align as usize,
                    );
                } else {
                    copy_nonoverlapping(
                        in_conn.pBuffer as *const u8,
                        out_conn.pBuffer as *mut u8,
                        valid_frames * fmt.block_align as usize,
                    );
                }
            }
            out_conn.u32ValidFrameCount = in_conn.u32ValidFrameCount;
            out_conn.u32BufferFlags = in_conn.u32BufferFlags;
            return;
        }

        let session_id = header.session_id.load(Ordering::Acquire);
        let write_pos = header.write_pos.load(Ordering::Acquire);

        // Tight 18ms target cushion (well below the 30ms human Haas echo threshold!) +
        // EWMA-filtered deadband so matched clocks run 100% BIT-EXACT integer passthrough
        // (ZERO pitch wobble, ZERO linear-interpolation treble blur!). Only when genuine crystal
        // clock drift pushes the smoothed buffer fill outside ±7ms does an ultra-gentle ±0.05%
        // (±500 ppm, 10x below pitch JND) 4-point Cubic Hermite ASRC engage smoothly.
        let target_cushion = ((fmt.sample_rate as u64) * 18 / 1000).max(512);
        let refill_thresh = ((fmt.sample_rate as u64) * 16 / 1000).max(480);
        let deadband = ((fmt.sample_rate as f64) * 7.0 / 1000.0).max(192.0);
        let max_lag = ((fmt.sample_rate as u64) * 95 / 1000)
            .max(target_cushion + 2048)
            .min(RING_CAPACITY_FRAMES as u64 - 512);

        if is_injecting {
            if session_id != rt.last_session_id {
                rt.last_session_id = session_id;
                rt.read_frac = 0.0;
                rt.avg_avail = target_cushion as f64;
                rt.rebuffering = false;
                rt.read_pos = write_pos.saturating_sub(target_cushion.min(write_pos));
            } else if write_pos.saturating_sub(rt.read_pos) >= max_lag {
                rt.read_frac = 0.0;
                rt.avg_avail = target_cushion as f64;
                rt.read_pos = write_pos.saturating_sub(target_cushion);
                // Smooth 5ms fade-in prevents any hard discontinuity pop after an OS sleep/freeze!
                rt.inj_env = 0.0;
            } else if rt.read_pos > write_pos {
                rt.read_frac = 0.0;
                rt.avg_avail = 0.0;
                rt.read_pos = write_pos;
                rt.rebuffering = true;
            }
        }

        // If we hit an underrun during an OS freeze, wait cleanly until 16ms cushion refills
        // instead of playing dry 100Hz buzzing fragments!
        if rt.rebuffering && is_injecting {
            if write_pos.saturating_sub(rt.read_pos) >= refill_thresh {
                rt.rebuffering = false;
                rt.read_frac = 0.0;
                rt.avg_avail = write_pos.saturating_sub(rt.read_pos) as f64;
            }
        }

        let stream_gain = f32::from_bits(header.stream_gain_bits.load(Ordering::Relaxed));
        let mic_gain = f32::from_bits(header.mic_gain_bits.load(Ordering::Relaxed));

        // Low-pass filter buffer fill level (~1.25s time constant at 100 Hz callback rate) so normal
        // 10-20ms WASAPI callback ping-pong NEVER causes pitch modulation or unnecessary resampling!
        let avail_now = write_pos.saturating_sub(rt.read_pos) as f64;
        if rt.avg_avail <= 0.0 {
            rt.avg_avail = avail_now;
        } else {
            rt.avg_avail += (avail_now - rt.avg_avail) * 0.008;
        }
        let err_frames = rt.avg_avail - (target_cushion as f64);
        let rate_trim = if err_frames.abs() <= deadband {
            0.0
        } else {
            let excess = err_frames - err_frames.signum() * deadband;
            (excess / ((fmt.sample_rate as f64) * 3.0)).clamp(-0.0005, 0.0005)
        };
        let asrc_step = 1.0 + rate_trim;
        let bit_exact_mode = rate_trim == 0.0 && rt.read_frac.abs() < 1e-6;

        // 5ms click-free fade ramp step per sample
        let ramp_step = 1.0 / ((fmt.sample_rate as f32) * 0.005).max(64.0);
        let mut env = rt.inj_env;
        let mut last_l = rt.last_inj_l;
        let mut last_r = rt.last_inj_r;
        let mut rpos = rt.read_pos;
        let mut rfrac = if bit_exact_mode { 0.0 } else { rt.read_frac };
        let mut rebuf = rt.rebuffering;
        let mut injected_any = false;

        for f in 0..valid_frames {
            let can_read = is_injecting && !rebuf && rpos < write_pos;
            let (raw_l, raw_r) = if can_read {
                let (l, r) = if bit_exact_mode {
                    let pair = ipc.read_frame_pair(rpos);
                    rpos = rpos.wrapping_add(1);
                    pair
                } else {
                    // 4-point Catmull-Rom / Cubic Hermite interpolation preserves crisp studio treble
                    let (l1, r1) = ipc.read_frame_pair(rpos);
                    let (l0, r0) = if rpos > 0 {
                        ipc.read_frame_pair(rpos - 1)
                    } else {
                        (l1, r1)
                    };
                    let (l2, r2) = if rpos + 1 < write_pos {
                        ipc.read_frame_pair(rpos + 1)
                    } else {
                        (l1, r1)
                    };
                    let (l3, r3) = if rpos + 2 < write_pos {
                        ipc.read_frame_pair(rpos + 2)
                    } else {
                        (l2, r2)
                    };
                    let t = rfrac as f32;
                    let l = hermite4(l0, l1, l2, l3, t);
                    let r = hermite4(r0, r1, r2, r3, t);

                    rfrac += asrc_step;
                    let adv = rfrac.floor() as u64;
                    rpos = rpos.wrapping_add(adv);
                    rfrac -= adv as f64;
                    (l, r)
                };

                last_l = l;
                last_r = r;
                injected_any = true;
                (l, r)
            } else {
                if is_injecting && !rebuf {
                    // True underrun: enter clean rebuffering so we NEVER produce a 100Hz buzz!
                    rebuf = true;
                }
                last_l *= 0.96;
                last_r *= 0.96;
                (last_l, last_r)
            };

            if is_injecting && !rebuf {
                env = (env + ramp_step).min(1.0);
            } else {
                env = (env - ramp_step).max(0.0);
            }
            if env > 1e-4 {
                injected_any = true;
            }

            let eff_gain = stream_gain * env;
            let inj_l = raw_l * eff_gain;
            let inj_r = raw_r * eff_gain;

            let base = f * ch;
            if ch == 1 {
                let mic = read_in_sample(base) * mic_gain;
                let mono_inj = (inj_l + inj_r) * 0.5;
                write_out_sample(base, soft_clip(mic + mono_inj));
            } else {
                let mic_l = read_in_sample(base) * mic_gain;
                let mic_r = read_in_sample(base + 1) * mic_gain;
                write_out_sample(base, soft_clip(mic_l + inj_l));
                write_out_sample(base + 1, soft_clip(mic_r + inj_r));

                for c in 2..ch {
                    let s = read_in_sample(base + c) * mic_gain;
                    write_out_sample(base + c, s);
                }
            }
        }

        rt.read_pos = rpos;
        rt.read_frac = rfrac;
        rt.rebuffering = rebuf;
        rt.inj_env = env;
        rt.last_inj_l = last_l;
        rt.last_inj_r = last_r;
        rt.dither_rng = dither_state;
        out_conn.u32ValidFrameCount = in_conn.u32ValidFrameCount;
        out_conn.u32BufferFlags = if injected_any {
            BUFFER_VALID
        } else {
            in_conn.u32BufferFlags
        };
    }

    unsafe fn get_effects_list(
        &self,
        pp_effects: *mut *mut GUID,
        pc_effects: *mut u32,
    ) -> HRESULT {
        if pp_effects.is_null() || pc_effects.is_null() {
            return E_POINTER;
        }
        *pp_effects = null_mut();
        *pc_effects = 0;
        S_OK
    }
}

impl Drop for SongSpreadApo {
    fn drop(&mut self) {
        if self.locked.swap(false, Ordering::AcqRel) {
            let rt = self.rt.get_mut();
            if let Some(ipc) = &rt.ipc {
                ipc.block()
                    .header
                    .apo_active_instances
                    .fetch_sub(1, Ordering::AcqRel);
            }
        }
        crate::decrement_module_ref();
    }
}

// ============================================================================
// Spec-compliant COM Aggregation wrapper (`pUnkOuter != NULL` support!)
// Required by Windows Audio Engine (`audiodg.exe`) which aggregates System
// Effects APOs inside its outer `CAudioApoProxy` COM object.
// ============================================================================

#[repr(C)]
pub struct AggregatedApo {
    non_del_vtbl: *const IUnknown_Vtbl,
    apo_vtbl: *const IAudioProcessingObject_Vtbl,
    rt_vtbl: *const IAudioProcessingObjectRT_Vtbl,
    cfg_vtbl: *const IAudioProcessingObjectConfiguration_Vtbl,
    sfx_vtbl: *const IAudioSystemEffects_Vtbl,
    sfx2_vtbl: *const IAudioSystemEffects2_Vtbl,

    ref_count: AtomicU32,
    /// Non-AddRef'd outer IUnknown pointer (standard COM aggregation rule: never AddRef outer).
    outer: *mut c_void,
    inner: SongSpreadApo,
}

impl AggregatedApo {
    /// Allocate a new COM object (ref_count = 1). If `outer` is non-null, returns the
    /// non-delegating `IUnknown*` pointer directly as required by COM aggregation rules.
    pub unsafe fn create(
        outer: *mut c_void,
        riid: *const GUID,
        ppv: *mut *mut c_void,
    ) -> HRESULT {
        let obj = Box::into_raw(Box::new(Self {
            non_del_vtbl: &NON_DEL_VTBL,
            apo_vtbl: &APO_VTBL,
            rt_vtbl: &RT_VTBL,
            cfg_vtbl: &CFG_VTBL,
            sfx_vtbl: &SFX_VTBL,
            sfx2_vtbl: &SFX2_VTBL,
            ref_count: AtomicU32::new(1),
            outer,
            inner: SongSpreadApo::new(),
        }));

        if !outer.is_null() {
            // Caller already validated `*riid == IUnknown::IID`.
            *ppv = obj as *mut c_void;
            S_OK
        } else {
            let hr = non_del_qi(obj as *mut c_void, riid, ppv);
            non_del_release(obj as *mut c_void);
            hr
        }
    }

    #[inline(always)]
    unsafe fn from_slot(this: *mut c_void, slot_offset: usize) -> *mut Self {
        (this as *mut u8).sub(slot_offset) as *mut Self
    }
}

#[inline(always)]
unsafe fn com_add_ref(unk: *mut c_void) -> u32 {
    let vtbl = *(unk as *const *const IUnknown_Vtbl);
    ((*vtbl).AddRef)(unk)
}

#[inline(always)]
unsafe fn com_release(unk: *mut c_void) -> u32 {
    let vtbl = *(unk as *const *const IUnknown_Vtbl);
    ((*vtbl).Release)(unk)
}

#[inline(always)]
unsafe fn com_qi(unk: *mut c_void, riid: *const GUID, ppv: *mut *mut c_void) -> HRESULT {
    let vtbl = *(unk as *const *const IUnknown_Vtbl);
    ((*vtbl).QueryInterface)(unk, riid, ppv)
}

// --- Non-delegating IUnknown (slot 0, offset 0) ---

unsafe extern "system" fn non_del_qi(
    this: *mut c_void,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if ppv.is_null() || riid.is_null() {
        return E_POINTER;
    }
    *ppv = null_mut();
    let obj = this as *mut AggregatedApo;
    let id = *riid;

    if id == IUnknown::IID || id == IID_IAGILE_OBJECT {
        (*obj).ref_count.fetch_add(1, Ordering::Relaxed);
        *ppv = std::ptr::addr_of_mut!((*obj).non_del_vtbl) as *mut c_void;
        return S_OK;
    }

    let ptr: *mut c_void = if id == IAudioProcessingObject::IID {
        std::ptr::addr_of_mut!((*obj).apo_vtbl) as *mut c_void
    } else if id == IAudioProcessingObjectRT::IID {
        std::ptr::addr_of_mut!((*obj).rt_vtbl) as *mut c_void
    } else if id == IAudioProcessingObjectConfiguration::IID {
        std::ptr::addr_of_mut!((*obj).cfg_vtbl) as *mut c_void
    } else if id == IAudioSystemEffects::IID {
        std::ptr::addr_of_mut!((*obj).sfx_vtbl) as *mut c_void
    } else if id == IAudioSystemEffects2::IID {
        std::ptr::addr_of_mut!((*obj).sfx2_vtbl) as *mut c_void
    } else {
        return E_NOINTERFACE;
    };

    // Standard COM Aggregation rule (identical to ATL CComAggObject):
    // Delegating interfaces release through `outer`, so QI MUST AddRef through `outer`!
    delegating_add_ref(obj);
    *ppv = ptr;
    S_OK
}

unsafe extern "system" fn non_del_add_ref(this: *mut c_void) -> u32 {
    let obj = this as *mut AggregatedApo;
    (*obj).ref_count.fetch_add(1, Ordering::Relaxed) + 1
}

unsafe extern "system" fn non_del_release(this: *mut c_void) -> u32 {
    let obj = this as *mut AggregatedApo;
    let prev = (*obj).ref_count.fetch_sub(1, Ordering::Release);
    if prev == 1 {
        fence(Ordering::Acquire);
        drop(Box::from_raw(obj));
        0
    } else {
        prev - 1
    }
}

// --- Delegating IUnknown helpers (forward to `outer` when aggregated, else non-delegating) ---

unsafe fn delegating_qi(
    obj: *mut AggregatedApo,
    riid: *const GUID,
    ppv: *mut *mut c_void,
) -> HRESULT {
    if !(*obj).outer.is_null() {
        com_qi((*obj).outer, riid, ppv)
    } else {
        non_del_qi(obj as *mut c_void, riid, ppv)
    }
}

unsafe fn delegating_add_ref(obj: *mut AggregatedApo) -> u32 {
    if !(*obj).outer.is_null() {
        com_add_ref((*obj).outer)
    } else {
        non_del_add_ref(obj as *mut c_void)
    }
}

unsafe fn delegating_release(obj: *mut AggregatedApo) -> u32 {
    if !(*obj).outer.is_null() {
        com_release((*obj).outer)
    } else {
        non_del_release(obj as *mut c_void)
    }
}

// Macro to generate delegating IUnknown thunks for each interface sub-object slot.
macro_rules! impl_slot_iunknown {
    ($qi:ident, $addref:ident, $release:ident, $field:ident) => {
        unsafe extern "system" fn $qi(
            this: *mut c_void,
            riid: *const GUID,
            ppv: *mut *mut c_void,
        ) -> HRESULT {
            let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, $field));
            delegating_qi(obj, riid, ppv)
        }
        unsafe extern "system" fn $addref(this: *mut c_void) -> u32 {
            let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, $field));
            delegating_add_ref(obj)
        }
        unsafe extern "system" fn $release(this: *mut c_void) -> u32 {
            let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, $field));
            delegating_release(obj)
        }
    };
}

impl_slot_iunknown!(apo_qi, apo_add_ref, apo_release, apo_vtbl);
impl_slot_iunknown!(rt_qi, rt_add_ref, rt_release, rt_vtbl);
impl_slot_iunknown!(cfg_qi, cfg_add_ref, cfg_release, cfg_vtbl);
impl_slot_iunknown!(sfx_qi, sfx_add_ref, sfx_release, sfx_vtbl);
impl_slot_iunknown!(sfx2_qi, sfx2_add_ref, sfx2_release, sfx2_vtbl);

// --- IAudioProcessingObject method thunks ---

unsafe extern "system" fn apo_reset(this: *mut c_void) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.reset()
}

unsafe extern "system" fn apo_get_latency(this: *mut c_void, p_time: *mut i64) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.get_latency(p_time)
}

unsafe extern "system" fn apo_get_reg_props(
    this: *mut c_void,
    pp_props: *mut *mut APO_REG_PROPERTIES,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.get_registration_properties(pp_props)
}

unsafe extern "system" fn apo_initialize(
    this: *mut c_void,
    cb_size: u32,
    pby_data: *const u8,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.initialize(cb_size, pby_data)
}

unsafe extern "system" fn apo_is_input_supported(
    this: *mut c_void,
    p_opp: *mut c_void,
    p_req: *mut c_void,
    pp_sup: *mut *mut c_void,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.negotiate_format(true, p_opp, p_req, pp_sup)
}

unsafe extern "system" fn apo_is_output_supported(
    this: *mut c_void,
    p_opp: *mut c_void,
    p_req: *mut c_void,
    pp_sup: *mut *mut c_void,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.negotiate_format(false, p_opp, p_req, pp_sup)
}

unsafe extern "system" fn apo_get_input_channels(this: *mut c_void, p_ch: *mut u32) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, apo_vtbl));
    (*obj).inner.get_input_channel_count(p_ch)
}

// --- IAudioProcessingObjectRT method thunks ---

unsafe extern "system" fn rt_apo_process(
    this: *mut c_void,
    num_in: u32,
    pp_in: *const *const APO_CONNECTION_PROPERTY,
    num_out: u32,
    pp_out: *mut *mut APO_CONNECTION_PROPERTY,
) {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, rt_vtbl));
    (*obj).inner.apo_process(num_in, pp_in, num_out, pp_out);
}

unsafe extern "system" fn rt_calc_in_frames(_this: *mut c_void, out_frames: u32) -> u32 {
    out_frames
}

unsafe extern "system" fn rt_calc_out_frames(_this: *mut c_void, in_frames: u32) -> u32 {
    in_frames
}

// --- IAudioProcessingObjectConfiguration method thunks ---

unsafe extern "system" fn cfg_lock_for_process(
    this: *mut c_void,
    num_in: u32,
    pp_in: *const *const APO_CONNECTION_DESCRIPTOR,
    num_out: u32,
    pp_out: *const *const APO_CONNECTION_DESCRIPTOR,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, cfg_vtbl));
    (*obj)
        .inner
        .lock_for_process(num_in, pp_in, num_out, pp_out)
}

unsafe extern "system" fn cfg_unlock_for_process(this: *mut c_void) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, cfg_vtbl));
    (*obj).inner.unlock_for_process()
}

// --- IAudioSystemEffects2 method thunk ---

unsafe extern "system" fn sfx2_get_effects_list(
    this: *mut c_void,
    pp_effects: *mut *mut GUID,
    pc_effects: *mut u32,
    _event: HANDLE,
) -> HRESULT {
    let obj = AggregatedApo::from_slot(this, offset_of!(AggregatedApo, sfx2_vtbl));
    (*obj).inner.get_effects_list(pp_effects, pc_effects)
}

// --- Static COM Vtables ---

static NON_DEL_VTBL: IUnknown_Vtbl = IUnknown_Vtbl {
    QueryInterface: non_del_qi,
    AddRef: non_del_add_ref,
    Release: non_del_release,
};

static APO_VTBL: IAudioProcessingObject_Vtbl = IAudioProcessingObject_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: apo_qi,
        AddRef: apo_add_ref,
        Release: apo_release,
    },
    Reset: apo_reset,
    GetLatency: apo_get_latency,
    GetRegistrationProperties: apo_get_reg_props,
    Initialize: apo_initialize,
    IsInputFormatSupported: apo_is_input_supported,
    IsOutputFormatSupported: apo_is_output_supported,
    GetInputChannelCount: apo_get_input_channels,
};

static RT_VTBL: IAudioProcessingObjectRT_Vtbl = IAudioProcessingObjectRT_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: rt_qi,
        AddRef: rt_add_ref,
        Release: rt_release,
    },
    APOProcess: rt_apo_process,
    CalcInputFrames: rt_calc_in_frames,
    CalcOutputFrames: rt_calc_out_frames,
};

static CFG_VTBL: IAudioProcessingObjectConfiguration_Vtbl =
    IAudioProcessingObjectConfiguration_Vtbl {
        base__: IUnknown_Vtbl {
            QueryInterface: cfg_qi,
            AddRef: cfg_add_ref,
            Release: cfg_release,
        },
        LockForProcess: cfg_lock_for_process,
        UnlockForProcess: cfg_unlock_for_process,
    };

static SFX_VTBL: IAudioSystemEffects_Vtbl = IAudioSystemEffects_Vtbl {
    base__: IUnknown_Vtbl {
        QueryInterface: sfx_qi,
        AddRef: sfx_add_ref,
        Release: sfx_release,
    },
};

static SFX2_VTBL: IAudioSystemEffects2_Vtbl = IAudioSystemEffects2_Vtbl {
    base__: IAudioSystemEffects_Vtbl {
        base__: IUnknown_Vtbl {
            QueryInterface: sfx2_qi,
            AddRef: sfx2_add_ref,
            Release: sfx2_release,
        },
    },
    GetEffectsList: sfx2_get_effects_list,
};

fn write_wide_str(dst: &mut [u16], s: &str) {
    let mut i = 0;
    for unit in s.encode_utf16() {
        if i + 1 >= dst.len() {
            break;
        }
        dst[i] = unit;
        i += 1;
    }
    if i < dst.len() {
        dst[i] = 0;
    }
}

/// 4-point Catmull-Rom / Cubic Hermite interpolation between `y1` (t=0) and `y2` (t=1).
#[inline(always)]
fn hermite4(y0: f32, y1: f32, y2: f32, y3: f32, t: f32) -> f32 {
    let c0 = y1;
    let c1 = 0.5 * (y2 - y0);
    let c2 = y0 - 2.5 * y1 + 2.0 * y2 - 0.5 * y3;
    let c3 = 0.5 * (y3 - y0) + 1.5 * (y1 - y2);
    ((c3 * t + c2) * t + c1) * t + c0
}
