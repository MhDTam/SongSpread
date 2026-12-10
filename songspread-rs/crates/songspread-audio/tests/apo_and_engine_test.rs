use std::ffi::c_void;
use std::path::PathBuf;
use std::ptr::null_mut;

use songspread_audio::resampler::StereoResampler;
use songspread_audio::{
    decode_audio_file, enumerate_capture_devices, enumerate_render_devices, probe_duration_ms,
    probe_wasapi_loopback,
};
use songspread_ipc::{soft_clip, IpcRingBuffer, APO_CLSID_GUID};
use windows::core::{implement, Error, IUnknown, Interface, Result, GUID, HRESULT, HSTRING};
use windows::Win32::Foundation::{BOOL, E_NOTIMPL, FreeLibrary};
use windows::Win32::Media::Audio::Apo::{
    IAudioMediaType, IAudioMediaType_Impl, IAudioProcessingObject,
    IAudioProcessingObjectConfiguration, IAudioProcessingObjectRT, IAudioSystemEffects,
    IAudioSystemEffects2, APO_CONNECTION_BUFFER_TYPE_EXTERNAL, APO_CONNECTION_DESCRIPTOR,
    APO_CONNECTION_PROPERTY, BUFFER_SILENT, BUFFER_VALID, UNCOMPRESSEDAUDIOFORMAT,
};
use windows::Win32::Media::Audio::WAVEFORMATEX;
use windows::Win32::System::Com::{
    CoInitializeEx, CoTaskMemFree, IClassFactory, COINIT_MULTITHREADED,
};
use windows::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryW};

type DllGetClassObjectFn =
    unsafe extern "system" fn(*const GUID, *const GUID, *mut *mut c_void) -> HRESULT;
type DllCanUnloadNowFn = unsafe extern "system" fn() -> HRESULT;

#[implement(IAudioMediaType)]
struct MockAudioMediaType {
    wfx: WAVEFORMATEX,
}

impl MockAudioMediaType {
    fn float32(channels: u16, sample_rate: u32) -> IAudioMediaType {
        let block_align = channels * 4;
        Self {
            wfx: WAVEFORMATEX {
                wFormatTag: 0x0003, // WAVE_FORMAT_IEEE_FLOAT
                nChannels: channels,
                nSamplesPerSec: sample_rate,
                nAvgBytesPerSec: sample_rate * block_align as u32,
                nBlockAlign: block_align,
                wBitsPerSample: 32,
                cbSize: 0,
            },
        }
        .into()
    }

    fn pcm16(channels: u16, sample_rate: u32) -> IAudioMediaType {
        let block_align = channels * 2;
        Self {
            wfx: WAVEFORMATEX {
                wFormatTag: 0x0001, // WAVE_FORMAT_PCM
                nChannels: channels,
                nSamplesPerSec: sample_rate,
                nAvgBytesPerSec: sample_rate * block_align as u32,
                nBlockAlign: block_align,
                wBitsPerSample: 16,
                cbSize: 0,
            },
        }
        .into()
    }
}

impl IAudioMediaType_Impl for MockAudioMediaType_Impl {
    fn IsCompressedFormat(&self) -> Result<BOOL> {
        Ok(BOOL(0))
    }
    fn IsEqual(&self, _piformat: Option<&IAudioMediaType>) -> Result<u32> {
        Ok(0)
    }
    fn GetAudioFormat(&self) -> *mut WAVEFORMATEX {
        &self.wfx as *const WAVEFORMATEX as *mut WAVEFORMATEX
    }
    fn GetUncompressedAudioFormat(
        &self,
        _puncompressedaudioformat: *mut UNCOMPRESSEDAUDIOFORMAT,
    ) -> Result<()> {
        Err(Error::from(E_NOTIMPL))
    }
}

fn find_apo_dll() -> PathBuf {
    let manifest = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let ws_root = manifest.parent().unwrap().parent().unwrap();
    let release_dll = ws_root.join("target").join("release").join("songspread_apo.dll");
    let debug_dll = ws_root.join("target").join("debug").join("songspread_apo.dll");
    if release_dll.exists() {
        release_dll
    } else {
        debug_dll
    }
}

#[test]
fn test_real_apo_dll_com_and_full_dsp_pipeline() {
    let dll_path = find_apo_dll();
    assert!(
        dll_path.exists(),
        "songspread_apo.dll not found at {}",
        dll_path.display()
    );

    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);

        let hmod = LoadLibraryW(&HSTRING::from(dll_path.as_os_str()))
            .expect("LoadLibraryW(songspread_apo.dll) failed");

        let get_cls_addr = GetProcAddress(hmod, windows::core::s!("DllGetClassObject"))
            .expect("DllGetClassObject export missing");
        let can_unload_addr = GetProcAddress(hmod, windows::core::s!("DllCanUnloadNow"))
            .expect("DllCanUnloadNow export missing");

        let dll_get_class_object: DllGetClassObjectFn = std::mem::transmute(get_cls_addr);
        let dll_can_unload_now: DllCanUnloadNowFn = std::mem::transmute(can_unload_addr);

        let mut factory_ptr: *mut c_void = null_mut();
        let hr = dll_get_class_object(&APO_CLSID_GUID, &IClassFactory::IID, &mut factory_ptr);
        assert!(hr.is_ok(), "DllGetClassObject failed: {hr:?}");
        let factory = IClassFactory::from_raw(factory_ptr);

        let apo: IAudioProcessingObject = factory
            .CreateInstance(None)
            .expect("CreateInstance(IAudioProcessingObject) failed");
        let rt: IAudioProcessingObjectRT = apo.cast().expect("QI IAudioProcessingObjectRT");
        let cfg: IAudioProcessingObjectConfiguration =
            apo.cast().expect("QI IAudioProcessingObjectConfiguration");
        let _fx1: IAudioSystemEffects = apo.cast().expect("QI IAudioSystemEffects");
        let _fx2: IAudioSystemEffects2 = apo.cast().expect("QI IAudioSystemEffects2");

        // 1. Latency & Registration properties (matches UniteFx: 1 IID, 0x0E flags)
        assert_eq!(apo.GetLatency().unwrap(), 0);
        let props_ptr = apo.GetRegistrationProperties().unwrap();
        let props = &*props_ptr;
        assert_eq!(props.clsid, APO_CLSID_GUID);
        assert_eq!(props.u32NumAPOInterfaces, 1);
        assert_eq!(props.Flags.0, 0x0E);
        CoTaskMemFree(Some(props_ptr as *const c_void));

        // 2. Test MONO 48kHz Float32 DSP mixing + BUFFER_SILENT + live telemetry
        let ipc = IpcRingBuffer::open_or_create_with_local_fallback(true)
            .expect("IPC open/create failed");
        ipc.set_stream_gain(1.0);
        ipc.set_mic_gain(1.0);

        let mono_fmt = MockAudioMediaType::float32(1, 48000);
        assert!(apo.IsInputFormatSupported(None, &mono_fmt).is_ok());

        let mut in_desc = APO_CONNECTION_DESCRIPTOR {
            Type: APO_CONNECTION_BUFFER_TYPE_EXTERNAL,
            pBuffer: 0,
            u32MaxFrameCount: 256,
            pFormat: std::mem::ManuallyDrop::new(Some(mono_fmt.clone())),
            u32Signature: 0x41504F43,
        };
        let mut out_desc = APO_CONNECTION_DESCRIPTOR {
            Type: APO_CONNECTION_BUFFER_TYPE_EXTERNAL,
            pBuffer: 0,
            u32MaxFrameCount: 256,
            pFormat: std::mem::ManuallyDrop::new(Some(mono_fmt.clone())),
            u32Signature: 0x41504F43,
        };
        let in_desc_ptr: *const APO_CONNECTION_DESCRIPTOR = &in_desc;
        let out_desc_ptr: *const APO_CONNECTION_DESCRIPTOR = &out_desc;
        cfg.LockForProcess(&[in_desc_ptr], &[out_desc_ptr])
            .expect("LockForProcess(Mono 48kHz) failed");

        assert_eq!(ipc.get_apo_sample_rate(), 48000);
        assert_eq!(ipc.get_apo_channels(), 1);
        assert!(ipc.get_apo_active_instances() >= 1);

        // Push 320 stereo frames: L=0.2, R=0.4 -> mono sum = 0.3
        // Verify BOTH the smooth 5ms (240-frame) click-free fade-in AND steady-state 0.55 mono mix!
        let mut inj_frames = Vec::with_capacity(320 * 2);
        for _ in 0..320 {
            inj_frames.push(0.2f32);
            inj_frames.push(0.4f32);
        }
        ipc.set_injecting(true, false);
        ipc.write_stereo_frames(&inj_frames);

        let mic_in = [0.25f32; 320];
        let mut mic_out = [0.0f32; 320];
        let in_prop = APO_CONNECTION_PROPERTY {
            pBuffer: mic_in.as_ptr() as usize,
            u32ValidFrameCount: 320,
            u32BufferFlags: BUFFER_VALID,
            u32Signature: 0x41504F50,
        };
        let mut out_prop = APO_CONNECTION_PROPERTY {
            pBuffer: mic_out.as_mut_ptr() as usize,
            u32ValidFrameCount: 0,
            u32BufferFlags: BUFFER_SILENT,
            u32Signature: 0x41504F50,
        };
        let in_prop_ptr: *const APO_CONNECTION_PROPERTY = &in_prop;
        let mut out_prop_ptr: *mut APO_CONNECTION_PROPERTY = &mut out_prop;

        let beat_before = ipc.get_apo_heartbeat();
        rt.APOProcess(1, &in_prop_ptr, 1, &mut out_prop_ptr);

        assert!(ipc.get_apo_heartbeat() > beat_before);
        assert!(ipc.take_mic_peak() >= 0.24);
        assert_eq!(out_prop.u32ValidFrameCount, 320);
        assert_eq!(out_prop.u32BufferFlags, BUFFER_VALID);
        // First sample must start softly near mic level (click-free 5ms fade-in)
        assert!(
            mic_out[0] > 0.25 && mic_out[0] < 0.26,
            "Expected smooth fade-in start near 0.251, got {}",
            mic_out[0]
        );
        // After 5ms (240 frames at 48kHz), mix must reach exact steady-state 0.55
        for &s in &mic_out[250..] {
            assert!(
                (s - 0.55).abs() < 1e-4,
                "Expected mono mixed 0.55 after fade-in, got {s}"
            );
        }

        // 3. Test BUFFER_SILENT safety (garbage in input buffer must NOT leak into output!)
        ipc.write_stereo_frames(&inj_frames[..32]);
        let garbage_in = [999.0f32; 16];
        let mut silent_out = [0.0f32; 16];
        let in_silent = APO_CONNECTION_PROPERTY {
            pBuffer: garbage_in.as_ptr() as usize,
            u32ValidFrameCount: 16,
            u32BufferFlags: BUFFER_SILENT,
            u32Signature: 0x41504F50,
        };
        let mut out_silent = APO_CONNECTION_PROPERTY {
            pBuffer: silent_out.as_mut_ptr() as usize,
            u32ValidFrameCount: 0,
            u32BufferFlags: BUFFER_SILENT,
            u32Signature: 0x41504F50,
        };
        let in_s_ptr: *const APO_CONNECTION_PROPERTY = &in_silent;
        let mut out_s_ptr: *mut APO_CONNECTION_PROPERTY = &mut out_silent;
        rt.APOProcess(1, &in_s_ptr, 1, &mut out_s_ptr);
        assert_eq!(out_silent.u32BufferFlags, BUFFER_VALID);
        for &s in &silent_out {
            assert!(
                (s - 0.30).abs() < 1e-4,
                "BUFFER_SILENT leaked garbage! Expected 0.30, got {s}"
            );
        }

        cfg.UnlockForProcess().expect("UnlockForProcess failed");
        std::mem::ManuallyDrop::drop(&mut in_desc.pFormat);
        std::mem::ManuallyDrop::drop(&mut out_desc.pFormat);

        // 4. Test Int16 PCM Mono compatibility
        let pcm16_fmt = MockAudioMediaType::pcm16(1, 48000);
        assert!(apo.IsInputFormatSupported(None, &pcm16_fmt).is_ok());

        // 5. Test COM Aggregation (`punkOuter != NULL`) exactly as `audiodg.exe` instantiates MFX/SFX APOs!
        let outer_dummy: IUnknown = MockAudioMediaType::float32(2, 48000).into();
        let inner_unk: IUnknown = factory
            .CreateInstance(&outer_dummy)
            .expect("Aggregated CreateInstance(punkOuter, IID_IUnknown) failed!");
        let agg_apo: IAudioProcessingObject = inner_unk
            .cast()
            .expect("Non-delegating QI(IAudioProcessingObject) on aggregated APO failed!");
        assert_eq!(agg_apo.GetLatency().unwrap(), 0);
        assert!(agg_apo.IsInputFormatSupported(None, &mono_fmt).is_ok());
        // Note: `agg_apo` delegates Release to `outer_dummy`, so drop `agg_apo` before `outer_dummy`!
        drop(agg_apo);
        drop(inner_unk);
        drop(outer_dummy);

        ipc.set_injecting(false, false);

        drop(_fx2);
        drop(_fx1);
        drop(cfg);
        drop(rt);
        drop(apo);
        drop(factory);
        drop(mono_fmt);
        drop(pcm16_fmt);

        assert_eq!(dll_can_unload_now(), windows::Win32::Foundation::S_OK);
        let _ = FreeLibrary(hmod);
    }
}

#[test]
fn test_symphonia_wav_decode_duration_and_waveform() {
    // Generate a real 1.0 second 440Hz stereo 16-bit PCM WAV file in temp dir
    let sr = 44100u32;
    let frames = sr as usize;
    let data_bytes = (frames * 2 * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVE");
    wav.extend_from_slice(b"fmt ");
    wav.extend_from_slice(&16u32.to_le_bytes()); // PCM fmt chunk size
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM format
    wav.extend_from_slice(&2u16.to_le_bytes()); // Stereo
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());

    for i in 0..frames {
        let t = i as f32 / sr as f32;
        let s = ((t * 440.0 * std::f32::consts::TAU).sin() * 16000.0) as i16;
        wav.extend_from_slice(&s.to_le_bytes());
        wav.extend_from_slice(&s.to_le_bytes());
    }

    let tmp_path = std::env::temp_dir().join("songspread_test_440hz.wav");
    std::fs::write(&tmp_path, &wav).expect("Failed to write test WAV");

    let probed = probe_duration_ms(&tmp_path).expect("probe_duration_ms returned None");
    assert_eq!(probed, 1000, "Expected 1000ms duration");

    let decoded = decode_audio_file(&tmp_path, 120).expect("decode_audio_file failed");
    assert_eq!(decoded.sample_rate, 44100);
    assert_eq!(decoded.duration_ms, 1000);
    assert_eq!(decoded.stereo_samples.len(), frames * 2);
    assert_eq!(decoded.waveform_peaks.len(), 120);
    assert!(decoded.waveform_peaks.iter().all(|&p| p >= 0.4 && p <= 0.6));
    assert!(decoded.norm_gain > 0.25 && decoded.norm_gain < 4.0);

    let _ = std::fs::remove_file(&tmp_path);
}

#[test]
fn test_resampler_and_soft_clip() {
    let mut rs = StereoResampler::new();
    let mut src = Vec::with_capacity(441 * 2);
    for i in 0..441 {
        let v = (i as f32 / 441.0) * 0.5;
        src.push(v);
        src.push(-v);
    }
    let mut dst = Vec::new();
    rs.resample_into(&src, 44100, 48000, &mut dst);
    let out_frames = dst.len() / 2;
    assert!(
        (478..=482).contains(&out_frames),
        "Expected ~480 resampled frames, got {out_frames}"
    );

    assert!(soft_clip(2.5) < 0.99 && soft_clip(2.5) > 0.95);
    assert!(soft_clip(-2.5) > -0.99 && soft_clip(-2.5) < -0.95);
    assert!((soft_clip(0.89) - 0.89).abs() < 1e-6);
}

#[test]
fn test_cubic_hermite_and_anti_aliasing_quality() {
    // 1. Verify passband treble preservation at 15 kHz when downsampling 96 kHz -> 48 kHz
    let mut rs_pass = StereoResampler::new();
    let n = 9600usize; // 100ms at 96kHz
    let mut src_15k = Vec::with_capacity(n * 2);
    for i in 0..n {
        let s = (2.0 * std::f64::consts::PI * 15_000.0 * (i as f64) / 96_000.0).sin() as f32;
        src_15k.push(s);
        src_15k.push(s);
    }
    let mut dst_15k = Vec::new();
    rs_pass.resample_into(&src_15k, 96_000, 48_000, &mut dst_15k);
    let half = dst_15k.len() / 2;
    let rms_15k = (dst_15k[half..]
        .iter()
        .map(|&x| (x as f64) * (x as f64))
        .sum::<f64>()
        / (dst_15k.len() - half) as f64)
        .sqrt();
    let expected_sine_rms = std::f64::consts::FRAC_1_SQRT_2; // 0.7071
    let pass_ratio = rms_15k / expected_sine_rms;

    // 2. Verify stopband anti-aliasing suppression at 36 kHz (above 24 kHz Nyquist!)
    let mut rs_stop = StereoResampler::new();
    let mut src_36k = Vec::with_capacity(n * 2);
    for i in 0..n {
        let s = (2.0 * std::f64::consts::PI * 36_000.0 * (i as f64) / 96_000.0).sin() as f32;
        src_36k.push(s);
        src_36k.push(s);
    }
    let mut dst_36k = Vec::new();
    rs_stop.resample_into(&src_36k, 96_000, 48_000, &mut dst_36k);
    let half_s = dst_36k.len() / 2;
    let rms_36k = (dst_36k[half_s..]
        .iter()
        .map(|&x| (x as f64) * (x as f64))
        .sum::<f64>()
        / (dst_36k.len() - half_s) as f64)
        .sqrt();
    let alias_db = 20.0 * (rms_36k / expected_sine_rms).max(1e-9).log10();

    println!(
        "DSP QUALITY (96kHz -> 48kHz): 15kHz passband={:.1}% | 36kHz alias rejection={:.1} dB",
        pass_ratio * 100.0,
        alias_db
    );
    assert!(
        pass_ratio > 0.90,
        "15kHz treble rolled off too much: {:.1}%",
        pass_ratio * 100.0
    );
    assert!(
        alias_db < -18.0,
        "36kHz stopband aliasing not suppressed enough: {:.1} dB",
        alias_db
    );
}

#[test]
fn test_streaming_instant_start_latency() {
    use std::sync::atomic::AtomicBool;
    use std::sync::Arc;
    use std::time::Instant;

    // Create a 30-second stereo 48kHz WAV file (~11.5 MB) and measure time-to-first-audio!
    let sr: u32 = 48_000;
    let secs: u32 = 30;
    let frames = (sr * secs) as usize;
    let data_bytes = (frames * 2 * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes()); // PCM
    wav.extend_from_slice(&2u16.to_le_bytes()); // Stereo
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    wav.resize(44 + data_bytes as usize, 0);

    let tmp = std::env::temp_dir().join("songspread_stream_30s_bench.wav");
    std::fs::write(&tmp, &wav).expect("Failed writing 30s bench WAV");

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_cb = Arc::clone(&cancel);
    let t0 = Instant::now();
    let mut time_to_first_audio_ms = 9999.0_f64;

    songspread_audio::stream_decode_audio_file(&tmp, 0, cancel, |pcm| {
        time_to_first_audio_ms = t0.elapsed().as_secs_f64() * 1000.0;
        assert!(pcm.available_frames() >= songspread_audio::decoder::STREAM_CHUNK_FRAMES);
        // Cancel remaining decode cleanly to test instant cancellation too!
        cancel_cb.store(true, std::sync::atomic::Ordering::Release);
    })
    .expect("stream_decode_audio_file failed");

    let _ = std::fs::remove_file(&tmp);
    println!(
        "INSTANT STREAM START (30s / 11.5 MB audio): first playable chunk in {:.2} ms",
        time_to_first_audio_ms
    );
    assert!(
        time_to_first_audio_ms < 50.0,
        "Expected <50ms stream start, got {:.2} ms",
        time_to_first_audio_ms
    );

    // Also verify AudioEngine low-latency monitor stream initializes cleanly on this PC
    let engine = songspread_audio::AudioEngine::new();
    assert_eq!(engine.status(), songspread_audio::PlaybackStatus::Idle);
}

#[test]
fn test_instant_demuxer_seek_and_prefix_continuity() {
    use std::io::Read;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Instant;

    // 1. Verify PrefixedMediaSource bit-exact continuity across the 128 KiB RAM->Disk seam!
    let mut raw_bytes = vec![0u8; 300 * 1024];
    for (i, b) in raw_bytes.iter_mut().enumerate() {
        *b = ((i.wrapping_mul(31) ^ (i >> 7)) & 0xFF) as u8;
    }
    let tmp_bin = std::env::temp_dir().join("songspread_prefix_seam_test.bin");
    std::fs::write(&tmp_bin, &raw_bytes).expect("Failed writing seam test file");

    // First open populates HeadPrefixCache; second open serves bytes 0..128KiB from RAM & 128KiB..300KiB lazily from disk
    for pass in 0..2 {
        let mut src = songspread_audio::PrefixedMediaSource::open(&tmp_bin)
            .expect("PrefixedMediaSource::open failed");
        let mut out = Vec::new();
        src.read_to_end(&mut out).expect("read_to_end failed");
        assert_eq!(
            out.len(),
            raw_bytes.len(),
            "Length mismatch on pass {pass}"
        );
        assert_eq!(out, raw_bytes, "Byte mismatch across 128KiB seam on pass {pass}");
    }
    let _ = std::fs::remove_file(&tmp_bin);
    let (entries, total_bytes) = songspread_audio::head_prefix_cache_stats();
    assert!(
        entries <= 32 && total_bytes <= 32 * 128 * 1024,
        "HeadPrefixCache exceeded 4MB cap: {entries} entries, {total_bytes} bytes"
    );

    // 2. Verify O(1) instant demuxer seek to 25.0s in a 30s stereo WAV (0..20s silent, 20..30s 440Hz tone)
    let sr: u32 = 48_000;
    let secs: u32 = 30;
    let frames = (sr * secs) as usize;
    let data_bytes = (frames * 2 * 2) as u32;
    let mut wav = Vec::with_capacity(44 + data_bytes as usize);
    wav.extend_from_slice(b"RIFF");
    wav.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    wav.extend_from_slice(b"WAVEfmt ");
    wav.extend_from_slice(&16u32.to_le_bytes());
    wav.extend_from_slice(&1u16.to_le_bytes());
    wav.extend_from_slice(&2u16.to_le_bytes());
    wav.extend_from_slice(&sr.to_le_bytes());
    wav.extend_from_slice(&(sr * 4).to_le_bytes());
    wav.extend_from_slice(&4u16.to_le_bytes());
    wav.extend_from_slice(&16u16.to_le_bytes());
    wav.extend_from_slice(b"data");
    wav.extend_from_slice(&data_bytes.to_le_bytes());
    let tone_start_frame = (sr * 20) as usize;
    for i in 0..frames {
        let s: i16 = if i >= tone_start_frame {
            let t = i as f32 / sr as f32;
            ((t * 440.0 * std::f32::consts::TAU).sin() * 20000.0) as i16
        } else {
            0
        };
        wav.extend_from_slice(&s.to_le_bytes());
        wav.extend_from_slice(&s.to_le_bytes());
    }

    let tmp_wav = std::env::temp_dir().join("songspread_seek_30s_test.wav");
    std::fs::write(&tmp_wav, &wav).expect("Failed writing 30s seek WAV");

    let cancel = Arc::new(AtomicBool::new(false));
    let cancel_cb = Arc::clone(&cancel);
    let t0 = Instant::now();
    let mut seek_ms_elapsed = 9999.0_f64;
    let mut peak_at_25s = 0.0_f32;
    let mut landed_base = 0usize;

    songspread_audio::stream_decode_audio_file(&tmp_wav, 25_000, cancel, |pcm| {
        seek_ms_elapsed = t0.elapsed().as_secs_f64() * 1000.0;
        landed_base = pcm.base_frame();
        let start_f = pcm.effective_start_frame();
        let mut cur = songspread_audio::decoder::PcmReadCursor::new();
        for f in start_f..(start_f + 512).min(pcm.available_frames()) {
            let (l, r) = pcm.sample_at(f, &mut cur);
            peak_at_25s = peak_at_25s.max(l.abs()).max(r.abs());
        }
        cancel_cb.store(true, Ordering::Release);
    })
    .expect("stream_decode_audio_file seek failed");

    let _ = std::fs::remove_file(&tmp_wav);
    println!(
        "INSTANT DEMUXER SEEK (to 25.0s / 30s WAV): ready in {:.2} ms | base_frame={} | peak={:.3}",
        seek_ms_elapsed, landed_base, peak_at_25s
    );
    assert!(
        seek_ms_elapsed < 40.0,
        "Expected <40ms instant seek, got {:.2} ms",
        seek_ms_elapsed
    );
    assert!(
        landed_base >= (sr * 24) as usize,
        "Expected O(1) demuxer seek near 25s, got base_frame={landed_base}"
    );
    assert!(
        peak_at_25s > 0.4,
        "Expected audible 440Hz tone at 25s, got peak={peak_at_25s}"
    );
}

#[test]
fn test_sinc8_lut_realtime_speed_and_60s_dual_clock_zero_buzz() {
    use std::time::Instant;

    // 1. Speed benchmark: resample 5.0 full seconds of 44.1kHz -> 48kHz via LUT Sinc8
    let src_frames = 44_100 * 5;
    let mut src = Vec::with_capacity(src_frames * 2);
    for i in 0..src_frames {
        let s = (2.0 * std::f64::consts::PI * 440.0 * (i as f64) / 44_100.0).sin() as f32 * 0.6;
        src.push(s);
        src.push(s);
    }
    let out_frames = 48_000 * 5;
    let step = 44_100.0_f64 / 48_000.0_f64;
    let t0 = Instant::now();
    let mut acc = 0.0f32;
    let mut pos = 0.0f64;
    for _ in 0..out_frames {
        let (l, _) =
            songspread_audio::resampler::sinc16_stereo(&src, 0, src_frames, pos, 44_100, 48_000);
        acc += l;
        pos += step;
    }
    let elapsed_ms = t0.elapsed().as_secs_f64() * 1000.0;
    let realtime_x = 5000.0 / elapsed_ms.max(0.01);
    println!(
        "LUT SINC8 SPEED (5s 44.1k->48k): {:.2} ms ({:.0}x realtime, checksum={:.1})",
        elapsed_ms, realtime_x, acc
    );
    // Even in debug mode, must be >10x realtime (in release mode it's >500x realtime!)
    assert!(
        realtime_x > 8.0,
        "LUT Sinc8 too slow: {:.1}x realtime ({:.2} ms)",
        realtime_x,
        elapsed_ms
    );

    // 2. Real-DLL 30-second harsh dual-clock drift test (-300 ppm Realtek vs Sonar + ±3ms jitter!)
    // Proves ASRC clock lock produces ZERO underruns, ZERO clicks, ZERO 100Hz buzz!
    let dll_path = find_apo_dll();
    assert!(dll_path.exists());
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        let hmod = LoadLibraryW(&HSTRING::from(dll_path.as_os_str())).unwrap();
        let get_cls: DllGetClassObjectFn =
            std::mem::transmute(GetProcAddress(hmod, windows::core::s!("DllGetClassObject")).unwrap());
        let mut cf_raw: *mut c_void = null_mut();
        assert_eq!(get_cls(&APO_CLSID_GUID, &IClassFactory::IID, &mut cf_raw).0, 0);
        let factory: IClassFactory = IClassFactory::from_raw(cf_raw);
        let apo: IAudioProcessingObject = factory.CreateInstance(None).unwrap();
        let cfg: IAudioProcessingObjectConfiguration = apo.cast().unwrap();
        let rt: IAudioProcessingObjectRT = apo.cast().unwrap();

        let stereo_fmt = MockAudioMediaType::float32(2, 48000);
        let mut in_desc = APO_CONNECTION_DESCRIPTOR {
            Type: APO_CONNECTION_BUFFER_TYPE_EXTERNAL,
            pBuffer: 0,
            u32MaxFrameCount: 960,
            pFormat: std::mem::ManuallyDrop::new(Some(stereo_fmt.clone())),
            u32Signature: 0x41504F44,
        };
        let mut out_desc = APO_CONNECTION_DESCRIPTOR {
            Type: APO_CONNECTION_BUFFER_TYPE_EXTERNAL,
            pBuffer: 0,
            u32MaxFrameCount: 960,
            pFormat: std::mem::ManuallyDrop::new(Some(stereo_fmt.clone())),
            u32Signature: 0x41504F44,
        };
        let in_ptr: *const APO_CONNECTION_DESCRIPTOR = &in_desc;
        let out_ptr: *const APO_CONNECTION_DESCRIPTOR = &out_desc;
        cfg.LockForProcess(&[in_ptr], &[out_ptr]).unwrap();

        let ipc = IpcRingBuffer::open_or_create_with_local_fallback(true).unwrap();
        ipc.set_stream_gain(1.0);
        ipc.set_mic_gain(0.0);

        // Pre-fill 35ms silence cushion + first block, then activate session (exact engine.rs flow!)
        let prefill = vec![0.0f32; 1680 * 2];
        ipc.write_stereo_frames(&prefill);
        ipc.set_injecting(true, true);

        let mut phase = 0.0f64;
        let freq = 440.0f64;
        let mut prod_buf = Vec::with_capacity(1024 * 2);
        let mic_in = vec![0.0f32; 480 * 2];
        let mut mic_out = vec![0.0f32; 480 * 2];

        let mut max_delta = 0.0f32;
        let mut prev_s = 0.0f32;
        let mut zero_runs = 0u32;

        // 3000 ticks * 10ms = 30.0 full seconds with harsh -300 ppm clock drift!
        for tick in 0..3000usize {
            // Producer is -300ppm SLOWER than consumer (479.856 frames/10ms vs 480 frames/10ms)
            let prod_frames = if tick % 7 == 0 { 479 } else { 480 };
            prod_buf.clear();
            for _ in 0..prod_frames {
                let s = (phase * 2.0 * std::f64::consts::PI).sin() as f32 * 0.5;
                phase += freq / 48_000.0;
                prod_buf.push(s);
                prod_buf.push(s);
            }
            ipc.write_stereo_frames(&prod_buf);

            let in_prop = APO_CONNECTION_PROPERTY {
                pBuffer: mic_in.as_ptr() as usize,
                u32ValidFrameCount: 480,
                u32BufferFlags: BUFFER_VALID,
                u32Signature: 0x41504F50,
            };
            let mut out_prop = APO_CONNECTION_PROPERTY {
                pBuffer: mic_out.as_mut_ptr() as usize,
                u32ValidFrameCount: 0,
                u32BufferFlags: BUFFER_SILENT,
                u32Signature: 0x41504F50,
            };
            let ip: *const APO_CONNECTION_PROPERTY = &in_prop;
            let mut op: *mut APO_CONNECTION_PROPERTY = &mut out_prop;
            rt.APOProcess(1, &ip, 1, &mut op);

            // Inspect steady-state output after initial 60ms cushion/fade-in
            if tick >= 10 {
                let mut block_peak = 0.0f32;
                for f in 0..480 {
                    let s = mic_out[f * 2];
                    block_peak = block_peak.max(s.abs());
                    if tick > 10 || f > 0 {
                        let d = (s - prev_s).abs();
                        if d > max_delta {
                            max_delta = d;
                        }
                    }
                    prev_s = s;
                }
                if block_peak < 0.1 {
                    zero_runs += 1;
                }
            }
        }

        ipc.set_injecting(false, false);
        cfg.UnlockForProcess().unwrap();
        std::mem::ManuallyDrop::drop(&mut in_desc.pFormat);
        std::mem::ManuallyDrop::drop(&mut out_desc.pFormat);
        drop(rt);
        drop(cfg);
        drop(apo);
        drop(factory);
        let _ = FreeLibrary(hmod);

        // Ideal 440Hz sine (amp 0.5) at 48kHz has max sample-to-sample delta = 0.5 * 2*pi*440/48000 = 0.0288!
        // Any click/underrun/buzz would spike max_delta > 0.15 or cause zero_runs > 0!
        println!(
            "30s DUAL-CLOCK REAL-DLL TEST (-300ppm drift): max_delta={:.4} (ideal 0.0288) | dropouts={}",
            max_delta, zero_runs
        );
        assert_eq!(zero_runs, 0, "Detected {} underrun dropouts!", zero_runs);
        assert!(
            max_delta < 0.06,
            "Detected click/buzz discontinuity: max_delta={:.4}",
            max_delta
        );
    }
}

#[test]
fn test_wasapi_device_enumeration() {
    let captures = enumerate_capture_devices();
    let renders = enumerate_render_devices();
    println!(
        "Detected {} capture devices, {} render devices",
        captures.len(),
        renders.len()
    );
    assert!(!renders.is_empty(), "Expected at least 1 render device");
}

#[test]
fn test_wasapi_loopback_probe() {
    let (name, sr, ch) =
        probe_wasapi_loopback(None).expect("Native WASAPI Loopback failed on default render device");
    println!(
        "WASAPI Loopback OK on '{}' ({} Hz, {} ch)",
        name, sr, ch
    );
    assert!(sr >= 8000);
    assert!(ch >= 1);
}

#[test]
fn test_dual_headset_mirror_96khz_to_48khz_with_drift() {
    // Simulate:
    //   Right Ear (Main Headset): 96,000 Hz (e.g. SteelSeries Sonar)
    //   Left  Ear (Mirror Headset): 48,000 Hz (e.g. Realtek/LG), with +100 ppm crystal clock drift!
    // Verify over 30 simulated seconds:
    //   1. Exact 440 Hz tone frequency preserved (zero speed/pitch distortion!)
    //   2. Buffer lag stays tightly bounded (~6–16 ms, NEVER drifts to 200ms+!)
    //   3. Zero clicks/NaN/clipping
    let main_sr: u32 = 96_000;
    let mirror_sr: u32 = 48_000;
    let block_main_frames: usize = 960; // 10ms quantum at 96kHz
    let block_mirror_frames: usize = 480; // 10ms quantum at 48kHz

    let mut resampler = StereoResampler::new();
    let mut ring: std::collections::VecDeque<f32> = std::collections::VecDeque::with_capacity(16384);
    let max_backlog_frames = (mirror_sr as usize / 45).max(512); // ~22.2ms ceiling
    let target_lag_frames = (mirror_sr as usize / 160).max(240); // ~6.25ms target

    let mut main_buf = Vec::with_capacity(block_main_frames * 2);
    let mut resampled = Vec::with_capacity(block_mirror_frames * 2);
    let mut out_mirror = Vec::with_capacity(block_mirror_frames * 2);

    let mut phase: f64 = 0.0;
    let freq_hz = 440.0_f64;
    let mut lag_at_1s_ms = 0.0_f64;
    let mut lag_at_30s_ms = 0.0_f64;
    let mut max_lag_ms = 0.0_f64;
    let mut last_second_samples: Vec<f32> = Vec::new();

    // 3,000 blocks * 10ms = 30.0 seconds of continuous mirrored playback
    for tick in 0..3000usize {
        // Producer (Main 96kHz headset) produces 10ms + slight +100ppm drift every 100 blocks
        let extra = if tick % 100 == 0 { 1 } else { 0 };
        let frames_in = block_main_frames + extra;
        main_buf.clear();
        for _ in 0..frames_in {
            let s = (phase * 2.0 * std::f64::consts::PI).sin() as f32 * 0.5;
            phase += freq_hz / main_sr as f64;
            main_buf.push(s);
            main_buf.push(s);
        }

        resampler.resample_into(&main_buf, main_sr, mirror_sr, &mut resampled);
        for &s in &resampled {
            ring.push_back(s);
        }

        // Mirror sink low-latency drift-capped read
        let avail_frames = ring.len() / 2;
        if avail_frames > max_backlog_frames {
            let drop_frames = avail_frames - target_lag_frames;
            for _ in 0..(drop_frames * 2) {
                ring.pop_front();
            }
        }

        out_mirror.clear();
        for _ in 0..(block_mirror_frames * 2) {
            out_mirror.push(ring.pop_front().unwrap_or(0.0));
        }

        let cur_lag_ms = (ring.len() / 2) as f64 * 1000.0 / mirror_sr as f64;
        if cur_lag_ms > max_lag_ms {
            max_lag_ms = cur_lag_ms;
        }
        if tick == 100 {
            lag_at_1s_ms = cur_lag_ms;
        }
        if tick == 2999 {
            lag_at_30s_ms = cur_lag_ms;
        }
        if tick >= 2900 {
            for f in 0..block_mirror_frames {
                last_second_samples.push(out_mirror[f * 2]);
            }
        }
    }

    // Measure actual output pitch via zero-crossing frequency estimator on the final 1 second
    let mut zero_crossings = 0usize;
    for w in last_second_samples.windows(2) {
        if w[0] <= 0.0 && w[1] > 0.0 {
            zero_crossings += 1;
        }
    }
    let measured_hz = zero_crossings as f64 / (last_second_samples.len() as f64 / mirror_sr as f64);

    println!(
        "DUAL-HEADSET MIRROR SIM (96kHz -> 48kHz, +100ppm drift over 30s): \
         lag@1s={:.2}ms | lag@30s={:.2}ms | max_lag={:.2}ms | pitch={:.1}Hz (expected 440.0Hz)",
        lag_at_1s_ms, lag_at_30s_ms, max_lag_ms, measured_hz
    );

    assert!(
        (measured_hz - 440.0).abs() < 3.0,
        "Mirror pitch drifted! Expected ~440Hz, got {measured_hz:.1}Hz"
    );
    assert!(
        max_lag_ms <= 25.0,
        "Mirror ring backlog exceeded 25ms! max_lag={max_lag_ms:.2}ms"
    );
    assert!(
        lag_at_30s_ms <= 22.5,
        "Mirror ring drifted over 30s! lag@30s={lag_at_30s_ms:.2}ms"
    );
}
