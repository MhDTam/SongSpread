//! Lock-free Shared Memory SPMC (Single-Producer, Multi-Consumer) Broadcast Ring Buffer
//! for zero-latency IPC between the SongSpread desktop app (User Session) and the
//! SongSpread Windows Audio Processing Object DLL (`songspread_apo.dll` inside `audiodg.exe` Session 0).

use std::ptr::null_mut;
use std::sync::atomic::{AtomicU32, AtomicU64, Ordering};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{CloseHandle, GetLastError, ERROR_ALREADY_EXISTS, HANDLE, HLOCAL, LocalFree};
use windows::Win32::Security::Authorization::{
    ConvertStringSecurityDescriptorToSecurityDescriptorW, SDDL_REVISION_1,
};
use windows::Win32::Security::{PSECURITY_DESCRIPTOR, SECURITY_ATTRIBUTES};
use windows::Win32::System::Memory::{
    CreateFileMappingW, MapViewOfFile, OpenFileMappingW, UnmapViewOfFile, FILE_MAP_READ,
    FILE_MAP_WRITE, MEMORY_MAPPED_VIEW_ADDRESS, PAGE_READWRITE,
};

/// Unique versioned COM CLSID for SongSpread Rust APO (`v2.0.9` -> suffix `020009`).
/// Changing the CLSID on APO DSP upgrades bypasses Windows `combase.dll`'s in-process
/// `CClassCache` inside `audiodg.exe`, guaranteeing `audiodg.exe` immediately loads the
/// brand-new `songspread_apo_<hash>.dll` via single-endpoint `IPolicyConfig` reload
/// WITHOUT EVER restarting `Audiosrv` or resetting virtual mixers (e.g. SteelSeries GG)!
pub const APO_CLSID_STR: &str = "{7C4E91B2-5D3A-4E8F-9A1C-3F8B6D020009}";
pub const APO_CLSID_GUID: windows::core::GUID = windows::core::GUID::from_u128(
    0x7C4E91B2_5D3A_4E8F_9A1C_3F8B6D020009,
);

/// Legacy v1.0.0 C++ APO CLSID (cleaned up automatically during install/upgrade).
pub const LEGACY_V1_APO_CLSID_STR: &str = "{E4A35ED8-A8A2-4A73-BAC4-B7C95B5B5EE2}";
/// Shared prefix of all SongSpread v2.x COM CLSIDs (including legacy `{...3F8B6D2E4A91}`).
pub const SONGSPREAD_V2_CLSID_PREFIX: &str = "{7C4E91B2-5D3A-4E8F-9A1C-3F8B";

/// Returns `true` if `clsid` belongs to ANY SongSpread APO version (v1.0.0 or v2.x).
#[inline]
pub fn is_any_songspread_clsid(clsid: &str) -> bool {
    let t = clsid.trim();
    t.eq_ignore_ascii_case(APO_CLSID_STR)
        || t.eq_ignore_ascii_case(LEGACY_V1_APO_CLSID_STR)
        || (t.len() == 38
            && t.ends_with('}')
            && t.get(..SONGSPREAD_V2_CLSID_PREFIX.len())
                .map(|p| p.eq_ignore_ascii_case(SONGSPREAD_V2_CLSID_PREFIX))
                .unwrap_or(false))
}

/// Global shared memory name (accessible across Session 0 `audiodg.exe` and interactive User Session).
pub const SHARED_MEM_NAME: PCWSTR = w!("Global\\SongSpreadAudioIPC_v2");
/// Local fallback name (used ONLY if a non-privileged process loads the APO DLL directly, e.g. in unit tests).
pub const LOCAL_SHARED_MEM_NAME: PCWSTR = w!("Local\\SongSpreadAudioIPC_v2");

/// Magic tag to validate shared memory initialization (`"SS2A"`).
pub const IPC_MAGIC: u32 = 0x5353_3241;
pub const IPC_VERSION: u32 = 2;

/// Power-of-two frame capacity (~1.36 seconds at 48 kHz, stereo f32 = 512 KiB).
pub const RING_CAPACITY_FRAMES: usize = 65536;
pub const RING_MASK: usize = RING_CAPACITY_FRAMES - 1;
pub const RING_CHANNELS: usize = 2;

/// Cache-line-friendly lock-free header shared between App (Producer) and APO (Consumers).
#[repr(C, align(64))]
pub struct SharedAudioHeader {
    pub magic: AtomicU32,
    pub version: AtomicU32,

    /// Monotonic frame counter written by the App. Never wraps in practice (years of audio).
    pub write_pos: AtomicU64,

    /// Incremented whenever the App starts a fresh playback burst so APO consumers can snap cleanly.
    pub session_id: AtomicU64,

    /// 1 when the App is actively writing clip audio, 0 when silent.
    pub is_injecting: AtomicU32,

    /// Stream injection gain (f32 bits), e.g., 1.0f32.to_bits().
    pub stream_gain_bits: AtomicU32,

    /// Microphone passthrough gain (f32 bits), e.g., 1.0f32.to_bits() (0.0 mutes mic during playback if desired).
    pub mic_gain_bits: AtomicU32,

    /// Sample rate written by the App (matches `apo_sample_rate` when APO is live).
    pub producer_sample_rate: AtomicU32,

    // --- Written by APO (inside audiodg.exe) ---
    /// Number of currently locked APO instances processing audio.
    pub apo_active_instances: AtomicU32,

    /// Sample rate negotiated by Windows Audio Engine for the microphone endpoint.
    pub apo_sample_rate: AtomicU32,

    /// Channel count negotiated by Windows Audio Engine for the microphone endpoint (1=Mono, 2=Stereo, etc.).
    pub apo_channels: AtomicU32,

    /// Real-time peak amplitude of the raw microphone input (f32 bits).
    pub mic_peak_bits: AtomicU32,

    /// Monotonically increasing counter bumped on every `APOProcess` callback (proves APO is live).
    pub apo_heartbeat: AtomicU64,

    // --- Diagnostics written by APO (zero file I/O!) ---
    pub diag_init_calls: AtomicU32,
    pub diag_is_in_calls: AtomicU32,
    pub diag_is_out_calls: AtomicU32,
    pub diag_lock_calls: AtomicU32,
    /// `(wFormatTag << 16) | wBitsPerSample` of last format negotiated in IsInput/IsOutputFormatSupported
    pub diag_last_fmt_tag_bits: AtomicU32,
    /// `(nChannels << 24) | (nSamplesPerSec & 0x00FF_FFFF)` of last negotiated format
    pub diag_last_fmt_ch_sr: AtomicU32,
}

#[repr(C, align(64))]
pub struct SharedMemoryBlock {
    pub header: SharedAudioHeader,
    /// Interleaved stereo 32-bit float frames stored as atomic u32 bits `[L0, R0, L1, R1, ...]`.
    pub frames: [AtomicU32; RING_CAPACITY_FRAMES * RING_CHANNELS],
}

/// Safe RAII handle to the cross-session shared memory block.
pub struct IpcRingBuffer {
    handle: HANDLE,
    view: MEMORY_MAPPED_VIEW_ADDRESS,
    is_creator: bool,
}

// SAFETY: The shared memory block only contains atomics and a fixed float ring buffer
// accessed via acquire/release ordering on `write_pos`.
unsafe impl Send for IpcRingBuffer {}
unsafe impl Sync for IpcRingBuffer {}

impl IpcRingBuffer {
    /// Open existing Global shared memory, or create it if `allow_create` is true.
    ///
    /// Note: `audiodg.exe` runs as `LOCAL SERVICE` in Session 0 with `SeCreateGlobalPrivilege`,
    /// so it can always create `Global\...`. A standard non-admin user process can always OPEN
    /// an existing `Global\...` mapping created with permissive SDDL, or create one if elevated.
    /// As a fallback when APO isn't loaded yet, the app can also fall back to `Local\...`? No —
    /// both sides MUST share `Global\SongSpreadAudioIPC_v2`. If the app starts before APO and
    /// isn't admin, `OpenOrCreate` will fail until APO loads, so the app retries periodically!
    /// Open or create the Global cross-session shared memory block.
    pub fn open_or_create(allow_create: bool) -> Option<Self> {
        Self::open_or_create_named(SHARED_MEM_NAME, allow_create)
    }

    /// Open or create the Global shared memory block, falling back to Local ONLY if Global
    /// creation is denied (e.g., non-elevated unit test loading the APO DLL in-process).
    /// Inside `audiodg.exe` (Session 0, `LOCAL SERVICE`), `Global\` ALWAYS succeeds.
    pub fn open_or_create_with_local_fallback(allow_create: bool) -> Option<Self> {
        Self::open_or_create_named(SHARED_MEM_NAME, allow_create)
            .or_else(|| Self::open_or_create_named(LOCAL_SHARED_MEM_NAME, allow_create))
    }

    fn open_or_create_named(name: PCWSTR, allow_create: bool) -> Option<Self> {
        unsafe {
            let mut is_creator = false;
            let access = FILE_MAP_READ | FILE_MAP_WRITE;
            let handle = match OpenFileMappingW(access.0, false, name) {
                Ok(h) if !h.is_invalid() => h,
                _ => {
                    if !allow_create {
                        return None;
                    }
                    // Permissive SDDL + Low Mandatory Label so BOTH Session 0 `audiodg.exe`
                    // (LOCAL SERVICE) and standard non-admin user `songspread.exe` can read/write.
                    let sddl = w!("D:(A;;GA;;;WD)(A;;GA;;;AU)(A;;GA;;;LS)(A;;GA;;;SY)(A;;GA;;;BA)(A;;GA;;;AC)S:(ML;;NW;;;LW)");
                    let mut sd = PSECURITY_DESCRIPTOR::default();
                    let ok = ConvertStringSecurityDescriptorToSecurityDescriptorW(
                        sddl,
                        SDDL_REVISION_1,
                        &mut sd,
                        None,
                    );

                    let sa = SECURITY_ATTRIBUTES {
                        nLength: std::mem::size_of::<SECURITY_ATTRIBUTES>() as u32,
                        lpSecurityDescriptor: if ok.is_ok() { sd.0 } else { null_mut() },
                        bInheritHandle: false.into(),
                    };

                    let total_size = std::mem::size_of::<SharedMemoryBlock>();
                    let h = CreateFileMappingW(
                        HANDLE(-1isize as *mut _),
                        Some(&sa),
                        PAGE_READWRITE,
                        (total_size >> 32) as u32,
                        (total_size & 0xFFFF_FFFF) as u32,
                        name,
                    );

                    if ok.is_ok() && !sd.0.is_null() {
                        let _ = LocalFree(HLOCAL(sd.0));
                    }

                    match h {
                        Ok(h) if !h.is_invalid() => {
                            is_creator = GetLastError() != ERROR_ALREADY_EXISTS;
                            h
                        }
                        _ => return None,
                    }
                }
            };

            let total_size = std::mem::size_of::<SharedMemoryBlock>();
            let view = MapViewOfFile(handle, access, 0, 0, total_size);
            if view.Value.is_null() {
                let _ = CloseHandle(handle);
                return None;
            }

            let ipc = Self {
                handle,
                view,
                is_creator,
            };

            let block = ipc.block();
            if is_creator || block.header.magic.load(Ordering::Acquire) != IPC_MAGIC {
                block.header.write_pos.store(0, Ordering::Relaxed);
                block.header.session_id.store(1, Ordering::Relaxed);
                block.header.is_injecting.store(0, Ordering::Relaxed);
                block
                    .header
                    .stream_gain_bits
                    .store(1.0f32.to_bits(), Ordering::Relaxed);
                block
                    .header
                    .mic_gain_bits
                    .store(1.0f32.to_bits(), Ordering::Relaxed);
                block.header.producer_sample_rate.store(48000, Ordering::Relaxed);
                block.header.apo_active_instances.store(0, Ordering::Relaxed);
                block.header.apo_sample_rate.store(48000, Ordering::Relaxed);
                block.header.apo_channels.store(1, Ordering::Relaxed);
                block
                    .header
                    .mic_peak_bits
                    .store(0.0f32.to_bits(), Ordering::Relaxed);
                block.header.apo_heartbeat.store(0, Ordering::Relaxed);
                block.header.diag_init_calls.store(0, Ordering::Relaxed);
                block.header.diag_is_in_calls.store(0, Ordering::Relaxed);
                block.header.diag_is_out_calls.store(0, Ordering::Relaxed);
                block.header.diag_lock_calls.store(0, Ordering::Relaxed);
                block.header.diag_last_fmt_tag_bits.store(0, Ordering::Relaxed);
                block.header.diag_last_fmt_ch_sr.store(0, Ordering::Relaxed);
                block.header.version.store(IPC_VERSION, Ordering::Relaxed);
                block.header.magic.store(IPC_MAGIC, Ordering::Release);
            }

            Some(ipc)
        }
    }

    #[inline]
    pub fn block(&self) -> &SharedMemoryBlock {
        unsafe { &*(self.view.Value as *const SharedMemoryBlock) }
    }

    #[inline(always)]
    pub fn read_frame_pair(&self, pos: u64) -> (f32, f32) {
        let block = self.block();
        let slot = ((pos as usize) & RING_MASK) * 2;
        let l = f32::from_bits(block.frames[slot].load(Ordering::Relaxed));
        let r = f32::from_bits(block.frames[slot + 1].load(Ordering::Relaxed));
        (l, r)
    }

    #[inline]
    pub fn is_creator(&self) -> bool {
        self.is_creator
    }

    /// Producer (App): write interleaved stereo f32 frames into the broadcast ring buffer.
    pub fn write_stereo_frames(&self, interleaved: &[f32]) {
        let frame_count = interleaved.len() / 2;
        if frame_count == 0 {
            return;
        }
        let block = self.block();
        let mut wpos = block.header.write_pos.load(Ordering::Relaxed);
        for f in 0..frame_count {
            let slot = ((wpos as usize) & RING_MASK) * 2;
            block.frames[slot].store(interleaved[f * 2].to_bits(), Ordering::Relaxed);
            block.frames[slot + 1].store(interleaved[f * 2 + 1].to_bits(), Ordering::Relaxed);
            wpos = wpos.wrapping_add(1);
        }
        block.header.write_pos.store(wpos, Ordering::Release);
    }

    /// Producer (App): mark injection active/inactive and optionally bump session_id.
    pub fn set_injecting(&self, active: bool, reset_session: bool) {
        let h = &self.block().header;
        if reset_session {
            h.session_id.fetch_add(1, Ordering::AcqRel);
        }
        h.is_injecting
            .store(if active { 1 } else { 0 }, Ordering::Release);
    }

    pub fn set_stream_gain(&self, gain: f32) {
        self.block()
            .header
            .stream_gain_bits
            .store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_mic_gain(&self, gain: f32) {
        self.block()
            .header
            .mic_gain_bits
            .store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn get_apo_sample_rate(&self) -> u32 {
        let sr = self.block().header.apo_sample_rate.load(Ordering::Acquire);
        if sr >= 8000 && sr <= 384000 {
            sr
        } else {
            48000
        }
    }

    pub fn get_apo_channels(&self) -> u32 {
        self.block().header.apo_channels.load(Ordering::Acquire)
    }

    pub fn get_apo_heartbeat(&self) -> u64 {
        self.block().header.apo_heartbeat.load(Ordering::Acquire)
    }

    pub fn get_apo_active_instances(&self) -> u32 {
        self.block()
            .header
            .apo_active_instances
            .load(Ordering::Acquire)
    }

    /// Read and decay/clear the APO-measured raw microphone peak.
    pub fn take_mic_peak(&self) -> f32 {
        let bits = self
            .block()
            .header
            .mic_peak_bits
            .swap(0.0f32.to_bits(), Ordering::Relaxed);
        f32::from_bits(bits)
    }
}

impl Drop for IpcRingBuffer {
    fn drop(&mut self) {
        unsafe {
            if !self.view.Value.is_null() {
                let _ = UnmapViewOfFile(self.view);
            }
            if !self.handle.is_invalid() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Transparent studio soft-limiter: 100% bit-exact linear up to ±0.90, then smooth
/// asymptotic saturation toward ±0.985 ceiling (prevents harsh digital overs & voice-app AGC pumping).
#[inline(always)]
pub fn soft_clip(x: f32) -> f32 {
    const KNEE: f32 = 0.90;
    const HEADROOM: f32 = 0.085; // asymptote at ±0.985 (-0.13 dBFS true-peak safe)
    if x > KNEE {
        let t = (x - KNEE) / HEADROOM;
        KNEE + HEADROOM * (t / (1.0 + t * t).sqrt())
    } else if x < -KNEE {
        let t = (-x - KNEE) / HEADROOM;
        -(KNEE + HEADROOM * (t / (1.0 + t * t).sqrt()))
    } else {
        x
    }
}
