use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, Ordering};
use std::sync::{Arc, OnceLock};
use std::time::{Duration, Instant};

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{BufferSize, Device, SampleFormat, Stream, StreamConfig};
use parking_lot::Mutex;
use songspread_ipc::{soft_clip, IpcRingBuffer};

use crate::decoder::{
    decode_audio_file, probe_waveform_and_duration, stream_decode_audio_file,
    warm_head_prefix_cache, DecodedClip, PcmReadCursor, ProgressivePcm,
};
use crate::devices::{query_registry_apo_status, ApoSystemStatus};
use crate::loopback::LoopbackMirrorHandle;
use crate::resampler::{sinc16_stereo_at, StereoResampler};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackStatus {
    Idle,
    Playing,
    Paused,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaybackMode {
    Interrupt,
    Overlap,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InjectionMode {
    /// Zero-latency native Rust User-Mode APO (`songspread_apo.dll`) directly on the real microphone.
    NativeApo,
    /// Legacy/fallback mode: captures mic + mixes clips into VB-Audio Virtual Cable.
    VirtualCable,
}

#[derive(Debug, Clone)]
pub struct PlayRequest {
    pub clip_id: String,
    pub file_path: String,
    pub trim_start_ms: u64,
    pub trim_end_ms: u64,
    pub volume_db: f32,
    pub normalize: bool,
    pub loop_single: bool,
}

struct ActiveVoice {
    req: PlayRequest,
    pcm: Arc<ProgressivePcm>,
    mon_cursor: PcmReadCursor,
    apo_cursor: PcmReadCursor,
    /// Current playback frame position in `pcm.sample_rate` units for the monitor stream.
    pos_frames: f64,
    /// Independent direct playback cursor for the APO broadcast stream (zero double resampling!).
    apo_pos_frames: f64,
    start_frame: usize,
    /// Explicit trim end frame (`0` = play until end of stream).
    trim_end_frame: usize,
    gain: f32,
    loop_single: bool,
    /// Micro-fade counter (`0..fade_in_frames`) for click-free playback starts even on mid-wave trims.
    played_out_frames: u32,
    apo_played_out_frames: u32,
}

/// Lock-free single-producer single-consumer stereo float ring buffer for Mirror / VB-Cable streams.
struct LocalRingBuffer {
    buf: Vec<AtomicU32>,
    mask: usize,
    write_pos: AtomicU64,
    read_pos: AtomicU64,
}

impl LocalRingBuffer {
    fn new(capacity_frames_pow2: usize) -> Self {
        let cap = capacity_frames_pow2.next_power_of_two();
        let mut buf = Vec::with_capacity(cap * 2);
        for _ in 0..(cap * 2) {
            buf.push(AtomicU32::new(0));
        }
        Self {
            buf,
            mask: cap - 1,
            write_pos: AtomicU64::new(0),
            read_pos: AtomicU64::new(0),
        }
    }

    fn write_stereo(&self, interleaved: &[f32]) {
        let frames = interleaved.len() / 2;
        if frames == 0 {
            return;
        }
        let mut w = self.write_pos.load(Ordering::Relaxed);
        for f in 0..frames {
            let slot = ((w as usize) & self.mask) * 2;
            self.buf[slot].store(interleaved[f * 2].to_bits(), Ordering::Relaxed);
            self.buf[slot + 1].store(interleaved[f * 2 + 1].to_bits(), Ordering::Relaxed);
            w = w.wrapping_add(1);
        }
        self.write_pos.store(w, Ordering::Release);
    }

    fn clear(&self) {
        let w = self.write_pos.load(Ordering::Acquire);
        self.read_pos.store(w, Ordering::Release);
    }

    fn read_stereo(&self, out: &mut [f32]) -> usize {
        self.read_stereo_low_latency(out, 2400, 480)
    }

    /// Low-latency consumer read with automatic clock-drift cap (never accumulates >max_backlog_frames).
    fn read_stereo_low_latency(
        &self,
        out: &mut [f32],
        max_backlog_frames: u64,
        target_frames: u64,
    ) -> usize {
        let req_frames = out.len() / 2;
        let w = self.write_pos.load(Ordering::Acquire);
        let mut r = self.read_pos.load(Ordering::Relaxed);

        let cap_frames = max_backlog_frames.max(req_frames as u64 + target_frames);
        if w.saturating_sub(r) > cap_frames {
            r = w.saturating_sub(target_frames.max(req_frames as u64));
        }

        let avail = (w.saturating_sub(r) as usize).min(req_frames);
        for f in 0..avail {
            let slot = ((r as usize) & self.mask) * 2;
            out[f * 2] = f32::from_bits(self.buf[slot].load(Ordering::Relaxed));
            out[f * 2 + 1] = f32::from_bits(self.buf[slot + 1].load(Ordering::Relaxed));
            r = r.wrapping_add(1);
        }
        for f in avail..req_frames {
            out[f * 2] = 0.0;
            out[f * 2 + 1] = 0.0;
        }
        self.read_pos.store(r, Ordering::Release);
        avail
    }
}

struct MirrorSink {
    device_name: String,
    sample_rate: u32,
    resampler: StereoResampler,
    scratch: Vec<f32>,
    ring: Arc<LocalRingBuffer>,
    gain: Arc<AtomicU32>,
    peak: Arc<AtomicU32>,
    dead: Arc<AtomicBool>,
}

struct MirrorStreamEntry {
    device_name: String,
    _stream: Stream,
}

struct SharedEngineState {
    voices: Mutex<Vec<ActiveVoice>>,
    paused: AtomicBool,
    loop_single: AtomicBool,
    playback_mode: Mutex<PlaybackMode>,
    injection_mode: Mutex<InjectionMode>,
    injection_enabled: AtomicBool,
    monitor_enabled: AtomicBool,

    stream_gain_bits: AtomicU32,
    monitor_gain_bits: AtomicU32,
    mic_gain_bits: AtomicU32,

    // Independent live peak meters (f32 bits)
    mic_peak_bits: AtomicU32,
    monitor_peak_bits: AtomicU32,
    stream_peak_bits: AtomicU32,

    // Monitor stream watchdog (auto-recovers after Audiosrv restart or device unplug)
    monitor_cb_ticks: AtomicU64,
    monitor_stream_dead: AtomicBool,
    loading_clip_id: Mutex<Option<String>>,
    active_request_gen: AtomicU64,
    active_decode_cancel: Mutex<Option<Arc<AtomicBool>>>,
    pending_reloop: Mutex<Option<PlayRequest>>,
    last_error: Mutex<Option<String>>,

    // Primary playback telemetry for UI progress bar
    primary_clip_id: Mutex<Option<String>>,
    primary_pos_ms: AtomicU64,
    primary_dur_ms: AtomicU64,

    // Lock-free Shared Memory IPC to Rust APO (OnceLock => ZERO mutex contention in real-time audio callback!)
    ipc: OnceLock<IpcRingBuffer>,
    last_ipc_retry: Mutex<Instant>,
    last_apo_heartbeat: AtomicU64,
    last_apo_beat_time: Mutex<Instant>,

    // Ring buffer fed to Virtual Cable fallback output stream
    vc_clip_ring: Arc<LocalRingBuffer>,
    // Ring buffer fed from physical mic capture in Virtual Cable mode
    vc_mic_ring: Arc<LocalRingBuffer>,

    // Active multi-headset audio mirror sinks (Send+Sync)
    mirrors: Mutex<Vec<MirrorSink>>,
    // true = capture ALL PC audio via zero-setup WASAPI Loopback (~10ms); false = Soundboard clips only
    mirror_all_pc_audio: AtomicBool,
}

impl SharedEngineState {
    fn new() -> Self {
        let ipc = OnceLock::new();
        if let Some(buf) = IpcRingBuffer::open_or_create(true) {
            let _ = ipc.set(buf);
        }
        Self {
            voices: Mutex::new(Vec::new()),
            paused: AtomicBool::new(false),
            loop_single: AtomicBool::new(false),
            playback_mode: Mutex::new(PlaybackMode::Interrupt),
            injection_mode: Mutex::new(InjectionMode::NativeApo),
            injection_enabled: AtomicBool::new(true),
            monitor_enabled: AtomicBool::new(true),
            stream_gain_bits: AtomicU32::new(0.8f32.to_bits()),
            monitor_gain_bits: AtomicU32::new(0.8f32.to_bits()),
            mic_gain_bits: AtomicU32::new(1.0f32.to_bits()),
            mic_peak_bits: AtomicU32::new(0.0f32.to_bits()),
            monitor_peak_bits: AtomicU32::new(0.0f32.to_bits()),
            stream_peak_bits: AtomicU32::new(0.0f32.to_bits()),
            monitor_cb_ticks: AtomicU64::new(0),
            monitor_stream_dead: AtomicBool::new(false),
            loading_clip_id: Mutex::new(None),
            active_request_gen: AtomicU64::new(0),
            active_decode_cancel: Mutex::new(None),
            pending_reloop: Mutex::new(None),
            last_error: Mutex::new(None),
            primary_clip_id: Mutex::new(None),
            primary_pos_ms: AtomicU64::new(0),
            primary_dur_ms: AtomicU64::new(0),
            ipc,
            last_ipc_retry: Mutex::new(Instant::now() - Duration::from_secs(5)),
            last_apo_heartbeat: AtomicU64::new(0),
            last_apo_beat_time: Mutex::new(Instant::now() - Duration::from_secs(60)),
            vc_clip_ring: Arc::new(LocalRingBuffer::new(32768)),
            vc_mic_ring: Arc::new(LocalRingBuffer::new(16384)),
            mirrors: Mutex::new(Vec::new()),
            mirror_all_pc_audio: AtomicBool::new(true),
        }
    }

    fn ensure_ipc(&self) {
        if self.ipc.get().is_some() {
            return;
        }
        let mut retry = self.last_ipc_retry.lock();
        if retry.elapsed() >= Duration::from_millis(500) {
            *retry = Instant::now();
            if let Some(buf) = IpcRingBuffer::open_or_create(true) {
                let _ = self.ipc.set(buf);
            }
        }
    }
}

/// Thread-safe (`Send + Sync`) lightweight playback handle obtained from `AudioEngine::controller()`.
/// Allows background threads (such as the Win32 `WM_HOTKEY` thread when the window is minimized)
/// to trigger clips, pause/resume, or stop audio in <1ms without holding `!Send` WASAPI streams.
#[derive(Clone)]
pub struct PlaybackController {
    shared: Arc<SharedEngineState>,
    cache: Arc<Mutex<HashMap<String, DecodedClip>>>,
}

impl PlaybackController {
    pub fn play(&self, req: PlayRequest) {
        AudioEngine::play_streaming(&self.shared, &self.cache, req);
    }

    pub fn stop(&self) {
        self.shared.active_request_gen.fetch_add(1, Ordering::AcqRel);
        if let Some(c) = self.shared.active_decode_cancel.lock().take() {
            c.store(true, Ordering::Release);
        }
        *self.shared.loading_clip_id.lock() = None;
        {
            let mut voices = self.shared.voices.lock();
            for v in voices.iter() {
                v.pcm.cancel_decoding();
            }
            voices.clear();
        }
        self.shared.paused.store(false, Ordering::Release);
        self.shared.primary_pos_ms.store(0, Ordering::Relaxed);
        if let Some(ipc) = self.shared.ipc.get() {
            ipc.set_injecting(false, false);
        }
        for m in self.shared.mirrors.lock().iter() {
            m.ring.clear();
        }
    }

    pub fn status(&self) -> PlaybackStatus {
        let has_voices = !self.shared.voices.lock().is_empty();
        if !has_voices {
            PlaybackStatus::Idle
        } else if self.shared.paused.load(Ordering::Acquire) {
            PlaybackStatus::Paused
        } else {
            PlaybackStatus::Playing
        }
    }

    pub fn toggle_pause(&self) {
        match self.status() {
            PlaybackStatus::Playing => {
                self.shared.paused.store(true, Ordering::Release);
                if let Some(ipc) = self.shared.ipc.get() {
                    ipc.set_injecting(false, false);
                }
            }
            PlaybackStatus::Paused => {
                if !self.shared.voices.lock().is_empty() {
                    // Let `render_block` atomically write fresh pre-fill cushion + Block 0
                    // before bumping `session_id` (prevents 35ms pre-pause repetition!).
                    self.shared.paused.store(false, Ordering::Release);
                }
            }
            PlaybackStatus::Idle => {}
        }
    }

    pub fn current_clip_id(&self) -> Option<String> {
        self.shared.primary_clip_id.lock().clone()
    }
}

pub struct AudioEngine {
    shared: Arc<SharedEngineState>,
    cache: Arc<Mutex<HashMap<String, DecodedClip>>>,
    monitor_stream: Mutex<Option<Stream>>,
    monitor_device_name: Mutex<Option<String>>,
    preferred_monitor_name: Mutex<Option<String>>,
    last_watchdog_state: Mutex<(u64, Instant)>,
    vc_capture_stream: Mutex<Option<Stream>>,
    vc_output_stream: Mutex<Option<Stream>>,
    mirror_streams: Mutex<Vec<MirrorStreamEntry>>,
    loopback: Mutex<Option<LoopbackMirrorHandle>>,
    vc_active: AtomicBool,
}

impl AudioEngine {
    pub fn new() -> Self {
        let shared = Arc::new(SharedEngineState::new());
        let engine = Self {
            shared,
            cache: Arc::new(Mutex::new(HashMap::new())),
            monitor_stream: Mutex::new(None),
            monitor_device_name: Mutex::new(None),
            preferred_monitor_name: Mutex::new(None),
            last_watchdog_state: Mutex::new((0, Instant::now())),
            vc_capture_stream: Mutex::new(None),
            vc_output_stream: Mutex::new(None),
            mirror_streams: Mutex::new(Vec::new()),
            loopback: Mutex::new(None),
            vc_active: AtomicBool::new(false),
        };
        let _ = engine.start_monitor_stream(None);
        engine
    }

    /// Return a `Send + Sync` controller handle for instant background hotkey execution.
    pub fn controller(&self) -> PlaybackController {
        PlaybackController {
            shared: Arc::clone(&self.shared),
            cache: Arc::clone(&self.cache),
        }
    }

    /// Check if the WASAPI monitor stream died (e.g., after `Audiosrv` restarted when attaching APO)
    /// and automatically reopen it so playback never gets stuck at 00:00!
    pub fn ensure_monitor_stream_alive(&self) {
        let dead = self.shared.monitor_stream_dead.load(Ordering::Acquire);
        let missing = self.monitor_stream.lock().is_none();
        let ticks = self.shared.monitor_cb_ticks.load(Ordering::Acquire);

        let stalled = {
            let mut wd = self.last_watchdog_state.lock();
            if ticks != wd.0 {
                *wd = (ticks, Instant::now());
                false
            } else {
                wd.1.elapsed() >= Duration::from_millis(1600)
            }
        };

        if dead || missing || stalled {
            let pref = self.preferred_monitor_name.lock().clone();
            if self.start_monitor_stream(pref.as_deref()).is_ok() {
                let mut wd = self.last_watchdog_state.lock();
                *wd = (self.shared.monitor_cb_ticks.load(Ordering::Acquire), Instant::now());
            }
        }

        // Also auto-recover any dead Audio Mirror streams (e.g. after Audiosrv restart)
        let dead_mirrors: Vec<(String, f32)> = self
            .shared
            .mirrors
            .lock()
            .iter()
            .filter(|m| m.dead.load(Ordering::Acquire))
            .map(|m| (m.device_name.clone(), f32::from_bits(m.gain.load(Ordering::Relaxed))))
            .collect();
        for (name, gain) in dead_mirrors {
            self.remove_mirror_device(&name);
            let _ = self.add_mirror_device(&name, gain);
        }
    }

    /// Start or switch the primary WASAPI monitor output stream (also acts as the master audio clock).
    pub fn start_monitor_stream(&self, preferred_name: Option<&str>) -> Result<String, String> {
        *self.preferred_monitor_name.lock() = preferred_name.map(|s| s.to_string());
        *self.monitor_stream.lock() = None;
        self.shared
            .monitor_stream_dead
            .store(false, Ordering::Release);

        let host = cpal::default_host();
        let device = find_output_device(&host, preferred_name)
            .or_else(|| host.default_output_device())
            .ok_or_else(|| "No Windows audio playback device found".to_string())?;

        let dev_name = device.name().unwrap_or_else(|_| "Default Output".to_string());
        let supported = device
            .default_output_config()
            .map_err(|e| format!("Failed to query output device config: {e}"))?;

        let sample_rate = supported.sample_rate().0;
        let channels = supported.channels() as usize;
        let sample_format = supported.sample_format();
        let mut config: StreamConfig = supported.into();
        // Use OS default WASAPI shared buffer (eliminates 20ms starvation/crackling under Discord/Game load)
        config.buffer_size = BufferSize::Default;

        let shared = Arc::clone(&self.shared);
        let shared_err = Arc::clone(&self.shared);
        let mut apo_resampler = StereoResampler::new();
        let mut mix_scratch: Vec<f32> = Vec::with_capacity(2048);
        let mut apo_scratch: Vec<f32> = Vec::with_capacity(2048);

        let err_fn = move |err| {
            eprintln!("[SongSpread Audio] Monitor stream invalidated/error: {err}");
            shared_err
                .monitor_stream_dead
                .store(true, Ordering::Release);
        };

        let mut was_injecting = false;
        let mut apo_frame_accum: f64 = 0.0;
        let mut prefill_zeros: Vec<f32> = Vec::new();
        // Work around cpal 0.15.3's Windows bug (`SetThreadPriority(HANDLE(GetCurrentThreadId()))` fails!)
        // by elevating this WASAPI audio thread to true MMCSS "Pro Audio" + TIME_CRITICAL on first tick.
        let mut rt_guard: Option<MmcssProAudioGuard> = None;
        let mut render_block = move |frame_count: usize, out_stereo: &mut Vec<f32>| -> bool {
            if rt_guard.is_none() {
                rt_guard = Some(MmcssProAudioGuard::elevate_current_thread());
            }
            shared.monitor_cb_ticks.fetch_add(1, Ordering::Relaxed);

            let paused = shared.paused.load(Ordering::Relaxed);
            let mut any_active = false;

            // Zero-work idle fast path: when paused or no voices active, skip all mixing,
            // peak scanning, soft-clipping, and IPC writes (~5ns instead of 100k+ float ops/sec!).
            if paused {
                if was_injecting {
                    was_injecting = false;
                    if let Some(ipc_buf) = shared.ipc.get() {
                        ipc_buf.set_injecting(false, false);
                    }
                }
                return false;
            }

            // Determine live APO mic sample rate BEFORE rendering voices so we can render
            // a true Direct Single-Pass APO buffer (100% bit-exact when clip_sr == apo_sr!).
            let mode = *shared.injection_mode.lock();
            let inj_enabled = shared.injection_enabled.load(Ordering::Relaxed);
            let apo_sr_opt: Option<u32> = if mode == InjectionMode::NativeApo && inj_enabled {
                shared.ipc.get().map(|b| b.get_apo_sample_rate())
            } else {
                None
            };
            let need_direct_apo = matches!(apo_sr_opt, Some(sr) if sr != sample_rate && sr > 0);
            let apo_target_sr = apo_sr_opt.unwrap_or(sample_rate);
            let apo_frames = if need_direct_apo {
                apo_frame_accum += (frame_count as f64) * (apo_target_sr as f64) / (sample_rate as f64);
                let n = apo_frame_accum.floor() as usize;
                apo_frame_accum -= n as f64;
                n
            } else {
                apo_frame_accum = 0.0;
                0
            };

            {
                let mut voices = shared.voices.lock();
                if voices.is_empty() {
                    drop(voices);
                    if was_injecting {
                        was_injecting = false;
                        if let Some(ipc_buf) = shared.ipc.get() {
                            ipc_buf.set_injecting(false, false);
                        }
                    }
                    return false;
                }

                out_stereo.clear();
                out_stereo.resize(frame_count * 2, 0.0);
                if need_direct_apo {
                    apo_scratch.clear();
                    apo_scratch.resize(apo_frames * 2, 0.0);
                }

                let mut i = 0;
                while i < voices.len() {
                    let is_last = i + 1 == voices.len();
                    let v = &mut voices[i];
                    let avail_frames = v.pcm.available_frames();
                    let is_done = v.pcm.is_finished();
                    let min_f = v.start_frame.max(v.pcm.base_frame()).min(avail_frames);
                    let end_f = if v.trim_end_frame > min_f {
                        v.trim_end_frame.min(avail_frames)
                    } else {
                        avail_frames
                    };
                    let reached_final_end = is_done
                        || (v.trim_end_frame > min_f && avail_frames >= v.trim_end_frame);

                    if end_f <= min_f {
                        if reached_final_end {
                            voices.remove(i);
                        } else {
                            i += 1;
                        }
                        continue;
                    }

                    let clip_sr = v.pcm.sample_rate;
                    let step = clip_sr as f64 / sample_rate as f64;
                    let fade_in_frames = ((sample_rate as u32) * 3 / 1000).max(48);
                    let mut finished = false;

                    // Render Monitor path using studio 16-tap Windowed-Sinc (bit-exact when clip_sr == sample_rate)
                    for f in 0..frame_count {
                        let idx0 = v.pos_frames.floor() as usize;
                        if idx0 >= end_f {
                            if !reached_final_end {
                                break;
                            }
                            if v.loop_single || shared.loop_single.load(Ordering::Relaxed) {
                                if v.pcm.has_frame_resident(v.start_frame) {
                                    v.pos_frames = v.start_frame as f64;
                                } else {
                                    if let Some(mut slot) = shared.pending_reloop.try_lock() {
                                        *slot = Some(v.req.clone());
                                    }
                                    finished = true;
                                    break;
                                }
                            } else {
                                finished = true;
                                break;
                            }
                        }
                        let (raw_l, raw_r) = sinc16_stereo_at(
                            min_f,
                            end_f,
                            v.pos_frames,
                            clip_sr,
                            sample_rate,
                            |idx| v.pcm.sample_at(idx, &mut v.mon_cursor),
                        );

                        // Smooth 3ms anti-click fade-in at clip start
                        let env = if v.played_out_frames < fade_in_frames {
                            v.played_out_frames += 1;
                            v.played_out_frames as f32 / fade_in_frames as f32
                        } else {
                            1.0
                        };

                        let g = v.gain * env;
                        out_stereo[f * 2] += raw_l * g;
                        out_stereo[f * 2 + 1] += raw_r * g;
                        v.pos_frames += step;
                        any_active = true;
                    }

                    // Direct Single-Pass APO path when monitor SR != mic APO SR (ZERO double resampling!)
                    if need_direct_apo {
                        let apo_step = clip_sr as f64 / apo_target_sr as f64;
                        let apo_fade = ((apo_target_sr) * 3 / 1000).max(48);
                        for f in 0..apo_frames {
                            let idx0 = v.apo_pos_frames.floor() as usize;
                            if idx0 >= end_f {
                                if !reached_final_end {
                                    break;
                                }
                                if v.loop_single || shared.loop_single.load(Ordering::Relaxed) {
                                    if v.pcm.has_frame_resident(v.start_frame) {
                                        v.apo_pos_frames = v.start_frame as f64;
                                    } else {
                                        break;
                                    }
                                } else {
                                    break;
                                }
                            }
                            let (raw_l, raw_r) = sinc16_stereo_at(
                                min_f,
                                end_f,
                                v.apo_pos_frames,
                                clip_sr,
                                apo_target_sr,
                                |idx| v.pcm.sample_at(idx, &mut v.apo_cursor),
                            );
                            let env = if v.apo_played_out_frames < apo_fade {
                                v.apo_played_out_frames += 1;
                                v.apo_played_out_frames as f32 / apo_fade as f32
                            } else {
                                1.0
                            };
                            let g = v.gain * env;
                            apo_scratch[f * 2] += raw_l * g;
                            apo_scratch[f * 2 + 1] += raw_r * g;
                            v.apo_pos_frames += apo_step;
                        }
                    } else {
                        v.apo_pos_frames = v.pos_frames;
                        v.apo_played_out_frames = v.played_out_frames;
                    }

                    if is_last {
                        let pos_ms = ((v.pos_frames / clip_sr as f64) * 1000.0) as u64;
                        shared.primary_pos_ms.store(pos_ms, Ordering::Relaxed);
                        let d_ms = v.pcm.duration_ms();
                        if d_ms > 0 {
                            shared.primary_dur_ms.store(d_ms, Ordering::Relaxed);
                        }
                    }

                    if finished {
                        voices.remove(i);
                    } else {
                        i += 1;
                    }
                }
            }

            let stream_gain = f32::from_bits(shared.stream_gain_bits.load(Ordering::Relaxed));
            let monitor_gain = if shared.monitor_enabled.load(Ordering::Relaxed) {
                f32::from_bits(shared.monitor_gain_bits.load(Ordering::Relaxed))
            } else {
                0.0
            };

            let mut raw_peak = 0.0f32;
            for &s in out_stereo.iter() {
                let a = s.abs();
                if a > raw_peak {
                    raw_peak = a;
                }
            }

            let mon_peak = (raw_peak * monitor_gain).min(1.0);
            let prev_mon = f32::from_bits(shared.monitor_peak_bits.load(Ordering::Relaxed));
            if mon_peak > prev_mon {
                shared
                    .monitor_peak_bits
                    .store(mon_peak.to_bits(), Ordering::Relaxed);
            }

            let inj_enabled = shared.injection_enabled.load(Ordering::Relaxed);
            let st_peak = if inj_enabled {
                (raw_peak * stream_gain).min(1.0)
            } else {
                0.0
            };
            let prev_st = f32::from_bits(shared.stream_peak_bits.load(Ordering::Relaxed));
            if st_peak > prev_st {
                shared
                    .stream_peak_bits
                    .store(st_peak.to_bits(), Ordering::Relaxed);
            }

            // 1. Feed Native Rust APO Shared Memory IPC (0ms latency, 100% lock-free, Direct Single-Pass!)
            if mode == InjectionMode::NativeApo {
                if let Some(ipc_buf) = shared.ipc.get() {
                    ipc_buf.set_stream_gain(stream_gain);
                    let mic_gain =
                        f32::from_bits(shared.mic_gain_bits.load(Ordering::Relaxed));
                    ipc_buf.set_mic_gain(mic_gain);

                    if inj_enabled && any_active {
                        // On a brand-new playback burst, pre-fill 18ms of clean silence cushion BEFORE
                        // writing Block 0 and bumping `session_id`! Tight 18ms stays well below the
                        // 30ms human echo threshold (Haas effect) while keeping zero initial underrun.
                        let starting_burst = !was_injecting;
                        if starting_burst {
                            let lead_frames = ((apo_target_sr as usize) * 18 / 1000).max(512);
                            prefill_zeros.clear();
                            prefill_zeros.resize(lead_frames * 2, 0.0);
                            ipc_buf.write_stereo_frames(&prefill_zeros);
                        }

                        if need_direct_apo {
                            ipc_buf.write_stereo_frames(&apo_scratch);
                        } else {
                            let apo_sr = ipc_buf.get_apo_sample_rate();
                            if apo_sr == sample_rate {
                                ipc_buf.write_stereo_frames(out_stereo);
                            } else {
                                apo_resampler.resample_into(
                                    out_stereo,
                                    sample_rate,
                                    apo_sr,
                                    &mut apo_scratch,
                                );
                                ipc_buf.write_stereo_frames(&apo_scratch);
                            }
                        }
                        ipc_buf.set_injecting(true, starting_burst);
                        was_injecting = true;
                    } else {
                        ipc_buf.set_injecting(false, false);
                        was_injecting = false;
                    }
                }
            } else {
                if inj_enabled && any_active {
                    let scaled: Vec<f32> = out_stereo.iter().map(|&s| s * stream_gain).collect();
                    shared.vc_clip_ring.write_stereo(&scaled);
                }
                if let Some(ipc_buf) = shared.ipc.get() {
                    ipc_buf.set_injecting(false, false);
                }
            }

            // 2. Broadcast resampled soundboard mix to mirrors ONLY in Soundboard-Only mode.
            // In All-PC-Audio mode, native WASAPI Loopback captures the main headphones output
            // (all games/music/Discord + SongSpread clips) together in exact sync without doubling!
            if any_active && !shared.mirror_all_pc_audio.load(Ordering::Relaxed) {
                if let Some(mut mirrors) = shared.mirrors.try_lock() {
                    for m in mirrors.iter_mut() {
                        m.resampler.resample_into(
                            out_stereo,
                            sample_rate,
                            m.sample_rate,
                            &mut m.scratch,
                        );
                        m.ring.write_stereo(&m.scratch);
                    }
                }
            }

            for s in out_stereo.iter_mut() {
                *s = soft_clip(*s * monitor_gain);
            }
            true
        };

        let stream = match sample_format {
            SampleFormat::F32 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [f32], _| {
                        let frames = data.len() / channels.max(1);
                        if render_block(frames, &mut mix_scratch) {
                            write_f32_channels(&mix_scratch, data, channels);
                        } else {
                            data.fill(0.0);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build f32 monitor stream: {e}"))?,
            SampleFormat::I16 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [i16], _| {
                        let frames = data.len() / channels.max(1);
                        if render_block(frames, &mut mix_scratch) {
                            write_i16_channels(&mix_scratch, data, channels);
                        } else {
                            data.fill(0);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build i16 monitor stream: {e}"))?,
            SampleFormat::U16 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [u16], _| {
                        let frames = data.len() / channels.max(1);
                        if render_block(frames, &mut mix_scratch) {
                            write_u16_channels(&mix_scratch, data, channels);
                        } else {
                            data.fill(32768);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build u16 monitor stream: {e}"))?,
            SampleFormat::I32 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [i32], _| {
                        let frames = data.len() / channels.max(1);
                        if render_block(frames, &mut mix_scratch) {
                            write_i32_channels(&mix_scratch, data, channels);
                        } else {
                            data.fill(0);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build i32 monitor stream: {e}"))?,
            SampleFormat::F64 => device
                .build_output_stream(
                    &config,
                    move |data: &mut [f64], _| {
                        let frames = data.len() / channels.max(1);
                        if render_block(frames, &mut mix_scratch) {
                            write_f64_channels(&mix_scratch, data, channels);
                        } else {
                            data.fill(0.0);
                        }
                    },
                    err_fn,
                    None,
                )
                .map_err(|e| format!("Failed to build f64 monitor stream: {e}"))?,
            other => {
                return Err(format!("Unsupported output sample format: {:?}", other));
            }
        };

        stream
            .play()
            .map_err(|e| format!("Failed to play monitor stream: {e}"))?;

        *self.monitor_stream.lock() = Some(stream);
        *self.monitor_device_name.lock() = Some(dev_name.clone());
        self.sync_loopback_state(true);
        Ok(dev_name)
    }

    /// Start Virtual Cable Fallback routing (Physical Mic -> Mix with Clips -> VB-Cable Input).
    pub fn start_virtual_cable_routing(
        &self,
        mic_name: Option<&str>,
        vb_cable_input_name: Option<&str>,
    ) -> Result<(), String> {
        self.stop_virtual_cable_routing();

        let host = cpal::default_host();
        let mic_dev = find_input_device(&host, mic_name)
            .or_else(|| host.default_input_device())
            .ok_or_else(|| "No microphone device found".to_string())?;

        let vc_dev = find_output_device(&host, vb_cable_input_name)
            .or_else(|| find_vb_cable_output(&host))
            .ok_or_else(|| "VB-Audio Virtual Cable (CABLE Input) not found".to_string())?;

        // 1. Capture physical mic into `vc_mic_ring`
        let in_cfg = mic_dev
            .default_input_config()
            .map_err(|e| format!("Mic config error: {e}"))?;
        let in_ch = in_cfg.channels() as usize;
        let in_fmt = in_cfg.sample_format();
        let in_stream_cfg: StreamConfig = in_cfg.into();
        let shared_in = Arc::clone(&self.shared);

        let cap_stream = match in_fmt {
            SampleFormat::F32 => mic_dev
                .build_input_stream(
                    &in_stream_cfg,
                    move |data: &[f32], _| {
                        push_mic_f32(&shared_in, data, in_ch);
                    },
                    |e| eprintln!("[SongSpread VC Mic] error: {e}"),
                    None,
                )
                .map_err(|e| format!("Mic stream build failed: {e}"))?,
            SampleFormat::I16 => mic_dev
                .build_input_stream(
                    &in_stream_cfg,
                    move |data: &[i16], _| {
                        let f: Vec<f32> = data.iter().map(|&s| s as f32 / 32768.0).collect();
                        push_mic_f32(&shared_in, &f, in_ch);
                    },
                    |e| eprintln!("[SongSpread VC Mic] error: {e}"),
                    None,
                )
                .map_err(|e| format!("Mic i16 stream build failed: {e}"))?,
            other => return Err(format!("Unsupported mic sample format: {:?}", other)),
        };

        // 2. Output mixed (mic + clips) to VB-Cable Input
        let out_cfg = vc_dev
            .default_output_config()
            .map_err(|e| format!("VC output config error: {e}"))?;
        let out_ch = out_cfg.channels() as usize;
        let out_fmt = out_cfg.sample_format();
        let out_stream_cfg: StreamConfig = out_cfg.into();
        let shared_out = Arc::clone(&self.shared);

        let mut mic_buf = Vec::<f32>::new();
        let mut clip_buf = Vec::<f32>::new();
        let mut mix_buf = Vec::<f32>::new();

        let mut render_vc = move |frames: usize, out_mix: &mut Vec<f32>| {
            mic_buf.resize(frames * 2, 0.0);
            clip_buf.resize(frames * 2, 0.0);
            out_mix.resize(frames * 2, 0.0);

            shared_out.vc_mic_ring.read_stereo(&mut mic_buf);
            shared_out.vc_clip_ring.read_stereo(&mut clip_buf);

            let mic_gain = f32::from_bits(shared_out.mic_gain_bits.load(Ordering::Relaxed));
            for i in 0..(frames * 2) {
                out_mix[i] = soft_clip(mic_buf[i] * mic_gain + clip_buf[i]);
            }
        };

        let out_stream = match out_fmt {
            SampleFormat::F32 => vc_dev
                .build_output_stream(
                    &out_stream_cfg,
                    move |data: &mut [f32], _| {
                        let frames = data.len() / out_ch.max(1);
                        render_vc(frames, &mut mix_buf);
                        write_f32_channels(&mix_buf, data, out_ch);
                    },
                    |e| eprintln!("[SongSpread VC Out] error: {e}"),
                    None,
                )
                .map_err(|e| format!("VC output stream failed: {e}"))?,
            SampleFormat::I16 => vc_dev
                .build_output_stream(
                    &out_stream_cfg,
                    move |data: &mut [i16], _| {
                        let frames = data.len() / out_ch.max(1);
                        render_vc(frames, &mut mix_buf);
                        write_i16_channels(&mix_buf, data, out_ch);
                    },
                    |e| eprintln!("[SongSpread VC Out] error: {e}"),
                    None,
                )
                .map_err(|e| format!("VC i16 output stream failed: {e}"))?,
            other => return Err(format!("Unsupported VC output format: {:?}", other)),
        };

        cap_stream.play().map_err(|e| format!("Mic play failed: {e}"))?;
        out_stream.play().map_err(|e| format!("VC play failed: {e}"))?;

        *self.vc_capture_stream.lock() = Some(cap_stream);
        *self.vc_output_stream.lock() = Some(out_stream);
        self.vc_active.store(true, Ordering::Release);
        Ok(())
    }

    pub fn stop_virtual_cable_routing(&self) {
        *self.vc_capture_stream.lock() = None;
        *self.vc_output_stream.lock() = None;
        self.vc_active.store(false, Ordering::Release);
    }

    pub fn is_vc_routing_active(&self) -> bool {
        self.vc_active.load(Ordering::Acquire)
    }

    /// Add an extra headset mirror stream (Audio Mirror feature) with per-device resampling,
    /// <10ms drift-capped latency, and full sample-format support (F32/I16/U16/I32/F64).
    pub fn add_mirror_device(&self, device_name: &str, gain: f32) -> Result<(), String> {
        {
            let mirrors = self.shared.mirrors.lock();
            if mirrors.iter().any(|m| m.device_name == device_name) {
                return Ok(());
            }
        }
        let host = cpal::default_host();
        let dev = find_output_device(&host, Some(device_name))
            .ok_or_else(|| format!("Mirror device not found: {device_name}"))?;
        let cfg = dev
            .default_output_config()
            .map_err(|e| format!("Mirror config error: {e}"))?;
        let sr = cfg.sample_rate().0.max(8000);
        let ch = cfg.channels() as usize;
        let fmt = cfg.sample_format();
        let stream_cfg: StreamConfig = cfg.into();

        // Compact 8192-frame ring with tight ~10ms target & ~35ms max backlog so mirror stays
        // in crisp sync with main headphones with zero accumulating clock drift!
        let ring = Arc::new(LocalRingBuffer::new(8192));
        let ring_cb = Arc::clone(&ring);
        let gain_atom = Arc::new(AtomicU32::new(gain.to_bits()));
        let gain_cb = Arc::clone(&gain_atom);
        let peak_atom = Arc::new(AtomicU32::new(0.0f32.to_bits()));
        let peak_cb = Arc::clone(&peak_atom);
        let dead_atom = Arc::new(AtomicBool::new(false));
        let dead_err = Arc::clone(&dead_atom);

        let max_backlog = (sr as u64 / 45).max(512);
        let target_lag = (sr as u64 / 160).max(240);

        let mut scratch = Vec::<f32>::with_capacity(2048);
        let pull = move |frames: usize, out_scratch: &mut Vec<f32>| {
            out_scratch.resize(frames * 2, 0.0);
            ring_cb.read_stereo_low_latency(out_scratch, max_backlog, target_lag);
            let g = f32::from_bits(gain_cb.load(Ordering::Relaxed));
            let mut pk = 0.0f32;
            for s in out_scratch.iter_mut() {
                *s = soft_clip(*s * g);
                pk = pk.max(s.abs());
            }
            let prev = f32::from_bits(peak_cb.load(Ordering::Relaxed));
            if pk > prev {
                peak_cb.store(pk.to_bits(), Ordering::Relaxed);
            }
        };

        let err_cb = move |e| {
            eprintln!("[SongSpread Mirror] stream invalidated/error: {e}");
            dead_err.store(true, Ordering::Release);
        };

        let stream = match fmt {
            SampleFormat::F32 => dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [f32], _| {
                        let frames = data.len() / ch.max(1);
                        pull(frames, &mut scratch);
                        write_f32_channels(&scratch, data, ch);
                    },
                    err_cb,
                    None,
                )
                .map_err(|e| format!("Mirror build failed: {e}"))?,
            SampleFormat::I16 => dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [i16], _| {
                        let frames = data.len() / ch.max(1);
                        pull(frames, &mut scratch);
                        write_i16_channels(&scratch, data, ch);
                    },
                    err_cb,
                    None,
                )
                .map_err(|e| format!("Mirror i16 build failed: {e}"))?,
            SampleFormat::U16 => dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [u16], _| {
                        let frames = data.len() / ch.max(1);
                        pull(frames, &mut scratch);
                        write_u16_channels(&scratch, data, ch);
                    },
                    err_cb,
                    None,
                )
                .map_err(|e| format!("Mirror u16 build failed: {e}"))?,
            SampleFormat::I32 => dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [i32], _| {
                        let frames = data.len() / ch.max(1);
                        pull(frames, &mut scratch);
                        write_i32_channels(&scratch, data, ch);
                    },
                    err_cb,
                    None,
                )
                .map_err(|e| format!("Mirror i32 build failed: {e}"))?,
            SampleFormat::F64 => dev
                .build_output_stream(
                    &stream_cfg,
                    move |data: &mut [f64], _| {
                        let frames = data.len() / ch.max(1);
                        pull(frames, &mut scratch);
                        write_f64_channels(&scratch, data, ch);
                    },
                    err_cb,
                    None,
                )
                .map_err(|e| format!("Mirror f64 build failed: {e}"))?,
            other => return Err(format!("Unsupported mirror format: {:?}", other)),
        };

        stream.play().map_err(|e| format!("Mirror play failed: {e}"))?;
        self.shared.mirrors.lock().push(MirrorSink {
            device_name: device_name.to_string(),
            sample_rate: sr,
            resampler: StereoResampler::new(),
            scratch: Vec::with_capacity(2048),
            ring,
            gain: gain_atom,
            peak: peak_atom,
            dead: dead_atom,
        });
        self.mirror_streams.lock().push(MirrorStreamEntry {
            device_name: device_name.to_string(),
            _stream: stream,
        });
        self.sync_loopback_state(false);
        Ok(())
    }

    pub fn remove_mirror_device(&self, device_name: &str) {
        self.mirror_streams
            .lock()
            .retain(|m| m.device_name != device_name);
        self.shared
            .mirrors
            .lock()
            .retain(|m| m.device_name != device_name);
        self.sync_loopback_state(false);
    }

    /// Switch Audio Mirror source between All PC Audio (native WASAPI Loopback, ~10ms, no Stereo Mix)
    /// and Soundboard Clips Only.
    pub fn set_mirror_all_pc_audio(&self, enabled: bool) {
        self.shared
            .mirror_all_pc_audio
            .store(enabled, Ordering::Relaxed);
        for m in self.shared.mirrors.lock().iter() {
            m.ring.clear();
        }
        self.sync_loopback_state(true);
    }

    /// Returns `(is_active, source_device_name, last_error)` for native WASAPI Loopback mirroring.
    pub fn mirror_loopback_info(&self) -> (bool, String, Option<String>) {
        if let Some(lb) = self.loopback.lock().as_ref() {
            (lb.is_active(), lb.source_name(), lb.last_error())
        } else {
            (false, String::new(), None)
        }
    }

    fn sync_loopback_state(&self, force_restart: bool) {
        let want = self.shared.mirror_all_pc_audio.load(Ordering::Relaxed)
            && !self.shared.mirrors.lock().is_empty();

        let mut guard = self.loopback.lock();
        if !want {
            if let Some(handle) = guard.take() {
                drop(guard);
                handle.stop();
            }
            return;
        }

        if guard.is_some() && !force_restart {
            return;
        }
        let old = guard.take();
        drop(guard);
        if let Some(h) = old {
            h.stop();
        }

        let pref = self.preferred_monitor_name.lock().clone();
        let shared_cb = Arc::clone(&self.shared);
        let handle = LoopbackMirrorHandle::start(pref, move |stereo, sr, source_name| {
            if let Some(mut mirrors) = shared_cb.mirrors.try_lock() {
                for m in mirrors.iter_mut() {
                    if m.device_name.eq_ignore_ascii_case(source_name) {
                        continue;
                    }
                    m.resampler
                        .resample_into(stereo, sr, m.sample_rate, &mut m.scratch);
                    m.ring.write_stereo(&m.scratch);
                }
            }
        });
        *self.loopback.lock() = Some(handle);
    }

    pub fn set_mirror_gain(&self, device_name: &str, gain: f32) {
        if let Some(m) = self
            .shared
            .mirrors
            .lock()
            .iter()
            .find(|m| m.device_name == device_name)
        {
            m.gain
                .store(gain.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
        }
    }

    pub fn take_mirror_peak(&self, device_name: &str) -> f32 {
        if let Some(m) = self
            .shared
            .mirrors
            .lock()
            .iter()
            .find(|m| m.device_name == device_name)
        {
            f32::from_bits(m.peak.swap(0.0f32.to_bits(), Ordering::Relaxed))
        } else {
            0.0
        }
    }

    /// Low-RAM waveform + duration probe for the Audio Trimmer (<100 KB RAM even on 2-hour files!).
    pub fn probe_waveform(&self, file_path: &str, bars: usize) -> Result<(u64, Vec<f32>), String> {
        probe_waveform_and_duration(Path::new(file_path), bars)
    }

    /// Decode and cache short clips only (<= 15s, total cache capped at 16 MB).
    pub fn get_or_decode(&self, file_path: &str) -> Result<DecodedClip, String> {
        if let Some(cached) = self.cache.lock().get(file_path) {
            return Ok(cached.clone());
        }
        let decoded = decode_audio_file(Path::new(file_path), 180)?;
        let clip_bytes = decoded.stereo_samples.len() * std::mem::size_of::<f32>();
        // Never pin long multi-minute tracks (>6 MB decoded) in RAM!
        if clip_bytes <= 6 * 1024 * 1024 {
            let mut cache = self.cache.lock();
            let total_bytes: usize = cache
                .values()
                .map(|c| c.stereo_samples.len() * std::mem::size_of::<f32>())
                .sum();
            if total_bytes + clip_bytes > 16 * 1024 * 1024 || cache.len() >= 24 {
                cache.clear();
            }
            cache.insert(file_path.to_string(), decoded.clone());
        }
        Ok(decoded)
    }

    /// Pre-warm 128 KiB head prefixes (~3 MB max RAM) on a background thread for <2ms clip starts.
    pub fn warm_clip_prefixes(&self, paths: Vec<String>) {
        let pbs: Vec<PathBuf> = paths.into_iter().map(PathBuf::from).collect();
        warm_head_prefix_cache(pbs);
    }

    pub fn play(&self, req: PlayRequest) -> Result<(), String> {
        // Ensure monitor clock stream is alive (recovers automatically after Audiosrv restart!)
        self.ensure_monitor_stream_alive();
        Self::play_streaming(&self.shared, &self.cache, req);
        Ok(())
    }

    /// Instant-start playback (<2ms even on 20-minute tracks on spinning HDDs!):
    /// - Cached short clips start in <0.1ms (zero copy).
    /// - Streamed tracks read their first 128 KiB (~4–8s of MP3) from RAM prefix cache and
    ///   use O(1) demuxer `format.seek(SeekMode::Coarse)` for <15ms seeking to any minute!
    fn play_streaming(
        shared: &Arc<SharedEngineState>,
        cache: &Arc<Mutex<HashMap<String, DecodedClip>>>,
        req: PlayRequest,
    ) {
        let start_ms = req.trim_start_ms;
        Self::play_streaming_at(shared, cache, req, start_ms, false);
    }

    fn play_streaming_at(
        shared: &Arc<SharedEngineState>,
        cache: &Arc<Mutex<HashMap<String, DecodedClip>>>,
        req: PlayRequest,
        seek_start_ms: u64,
        force_replace: bool,
    ) {
        let replace_existing = force_replace || *shared.playback_mode.lock() == PlaybackMode::Interrupt;
        let my_gen = shared.active_request_gen.fetch_add(1, Ordering::AcqRel) + 1;

        if replace_existing {
            if let Some(prev) = shared.active_decode_cancel.lock().take() {
                prev.store(true, Ordering::Release);
            }
        }

        // Fast path: already decoded in RAM cache (<0.1ms start!)
        if let Some(clip) = cache.lock().get(&req.file_path).cloned() {
            let pcm = ProgressivePcm::from_decoded(&clip);
            *shared.loading_clip_id.lock() = None;
            Self::enqueue_voice(shared, &req, pcm, seek_start_ms, replace_existing);
            return;
        }

        // Progressive streaming path with 128 KiB RAM head prefix + O(1) demuxer seek
        let cancel = Arc::new(AtomicBool::new(false));
        *shared.active_decode_cancel.lock() = Some(Arc::clone(&cancel));
        *shared.loading_clip_id.lock() = Some(req.clip_id.clone());
        *shared.primary_clip_id.lock() = Some(req.clip_id.clone());

        let shared_bg = Arc::clone(shared);
        let cancel_bg = Arc::clone(&cancel);
        std::thread::spawn(move || {
            let shared_ready = Arc::clone(&shared_bg);
            let req_ready = req.clone();
            let res = stream_decode_audio_file(
                Path::new(&req.file_path),
                seek_start_ms,
                cancel_bg,
                move |pcm| {
                    let still_wanted = !replace_existing
                        || shared_ready.active_request_gen.load(Ordering::Acquire) == my_gen;
                    if still_wanted {
                        *shared_ready.loading_clip_id.lock() = None;
                        Self::enqueue_voice(
                            &shared_ready,
                            &req_ready,
                            pcm,
                            seek_start_ms,
                            replace_existing,
                        );
                    } else {
                        pcm.cancel_decoding();
                    }
                },
            );
            if let Err(e) = res {
                if shared_bg.active_request_gen.load(Ordering::Acquire) == my_gen {
                    *shared_bg.loading_clip_id.lock() = None;
                    *shared_bg.last_error.lock() = Some(format!("Decode failed: {e}"));
                }
            }
        });
    }

    fn enqueue_voice(
        shared: &SharedEngineState,
        req: &PlayRequest,
        pcm: Arc<ProgressivePcm>,
        seek_start_ms: u64,
        replace_existing: bool,
    ) {
        let sr = pcm.sample_rate.max(1) as u64;
        let trim_start_frame = ((req.trim_start_ms * sr) / 1000) as usize;
        let seek_frame = ((seek_start_ms * sr) / 1000) as usize;
        let play_frame = pcm.effective_start_frame().max(seek_frame);
        let trim_end_frame = if req.trim_end_ms > req.trim_start_ms {
            ((req.trim_end_ms * sr) / 1000) as usize
        } else {
            0
        };

        let db_gain = 10.0f32.powf(req.volume_db / 20.0);
        let gain = db_gain * if req.normalize { pcm.norm_gain() } else { 1.0 };
        let dur_ms = pcm.duration_ms();
        let actual_pos_ms = (play_frame as u64 * 1000) / sr;

        let voice = ActiveVoice {
            req: req.clone(),
            pcm,
            mon_cursor: PcmReadCursor::new(),
            apo_cursor: PcmReadCursor::new(),
            pos_frames: play_frame as f64,
            apo_pos_frames: play_frame as f64,
            start_frame: trim_start_frame,
            trim_end_frame,
            gain,
            loop_single: req.loop_single,
            played_out_frames: 0,
            apo_played_out_frames: 0,
        };

        {
            let mut voices = shared.voices.lock();
            if replace_existing {
                for old in voices.iter() {
                    old.pcm.cancel_decoding();
                }
                voices.clear();
            }
            voices.push(voice);
        }

        shared.paused.store(false, Ordering::Release);
        *shared.primary_clip_id.lock() = Some(req.clip_id.clone());
        shared
            .primary_pos_ms
            .store(actual_pos_ms, Ordering::Relaxed);
        if dur_ms > 0 {
            shared.primary_dur_ms.store(dur_ms, Ordering::Relaxed);
        }
    }

    pub fn is_loading(&self) -> bool {
        self.shared.loading_clip_id.lock().is_some()
    }

    pub fn take_last_error(&self) -> Option<String> {
        self.shared.last_error.lock().take()
    }

    /// Briefly open a 2-second silent capture stream on the chosen mic to wake `audiodg.exe`
    /// and verify that `songspread_apo.dll` loads and reports a live heartbeat.
    pub fn wake_apo_probe(&self, mic_name: Option<String>) {
        std::thread::spawn(move || {
            let host = cpal::default_host();
            let Some(dev) = find_input_device(&host, mic_name.as_deref())
                .or_else(|| host.default_input_device())
            else {
                return;
            };
            let Ok(cfg) = dev.default_input_config() else {
                return;
            };
            let fmt = cfg.sample_format();
            let scfg: StreamConfig = cfg.into();
            let stream = match fmt {
                SampleFormat::F32 => dev.build_input_stream(&scfg, |_: &[f32], _| {}, |_| {}, None),
                SampleFormat::I16 => dev.build_input_stream(&scfg, |_: &[i16], _| {}, |_| {}, None),
                SampleFormat::U16 => dev.build_input_stream(&scfg, |_: &[u16], _| {}, |_| {}, None),
                _ => return,
            };
            if let Ok(s) = stream {
                let _ = s.play();
                std::thread::sleep(Duration::from_secs(2));
            }
        });
    }

    pub fn stop(&self) {
        self.shared.active_request_gen.fetch_add(1, Ordering::AcqRel);
        if let Some(c) = self.shared.active_decode_cancel.lock().take() {
            c.store(true, Ordering::Release);
        }
        *self.shared.loading_clip_id.lock() = None;
        {
            let mut voices = self.shared.voices.lock();
            for v in voices.iter() {
                v.pcm.cancel_decoding();
            }
            voices.clear();
        }
        self.shared.paused.store(false, Ordering::Release);
        self.shared.primary_pos_ms.store(0, Ordering::Relaxed);
        if let Some(ipc) = self.shared.ipc.get() {
            ipc.set_injecting(false, false);
        }
        for m in self.shared.mirrors.lock().iter() {
            m.ring.clear();
        }
    }

    pub fn pause(&self) {
        self.shared.paused.store(true, Ordering::Release);
        if let Some(ipc) = self.shared.ipc.get() {
            ipc.set_injecting(false, false);
        }
    }

    pub fn resume(&self) {
        if !self.shared.voices.lock().is_empty() {
            // Let `render_block` atomically write fresh pre-fill cushion + Block 0
            // before bumping `session_id` (prevents 35ms pre-pause repetition!).
            self.shared.paused.store(false, Ordering::Release);
        }
    }

    pub fn toggle_pause(&self) {
        if self.status() == PlaybackStatus::Playing {
            self.pause();
        } else if self.status() == PlaybackStatus::Paused {
            self.resume();
        }
    }

    /// Returns true if timestamp `ms` is already resident in the active voice's RAM window
    /// (allowing 0ms live scrubbing without any disk seek).
    pub fn is_position_resident(&self, ms: u64) -> bool {
        let voices = self.shared.voices.lock();
        if let Some(v) = voices.last() {
            let target_idx = ((ms as f64 * v.pcm.sample_rate as f64) / 1000.0).max(0.0) as usize;
            let avail = v.pcm.available_frames();
            target_idx >= v.start_frame
                && target_idx < avail
                && v.pcm.has_frame_resident(target_idx)
        } else {
            false
        }
    }

    pub fn seek_ms(&self, ms: u64) {
        let mut restream_req: Option<(PlayRequest, u64)> = None;
        {
            let mut voices = self.shared.voices.lock();
            if let Some(v) = voices.last_mut() {
                let mut clamped_ms = ms.max(v.req.trim_start_ms);
                if v.req.trim_end_ms > v.req.trim_start_ms {
                    clamped_ms = clamped_ms.min(v.req.trim_end_ms);
                }
                let target_f = (clamped_ms as f64 * v.pcm.sample_rate as f64) / 1000.0;
                let target_idx = target_f.max(0.0) as usize;
                let avail = v.pcm.available_frames();
                if target_idx >= v.start_frame
                    && target_idx < avail
                    && v.pcm.has_frame_resident(target_idx)
                {
                    let max_f = if v.trim_end_frame > v.start_frame {
                        v.trim_end_frame.min(avail)
                    } else {
                        avail
                    };
                    let clamped =
                        target_f.clamp(v.start_frame as f64, max_f.max(v.start_frame) as f64);
                    v.pos_frames = clamped;
                    v.apo_pos_frames = clamped;
                    v.played_out_frames = 0;
                    v.apo_played_out_frames = 0;
                    self.shared.primary_pos_ms.store(clamped_ms, Ordering::Relaxed);
                } else {
                    // Outside resident window -> O(1) demuxer seek re-stream (<15ms!) preserving real trim_start_ms!
                    self.shared.primary_pos_ms.store(clamped_ms, Ordering::Relaxed);
                    restream_req = Some((v.req.clone(), clamped_ms));
                }
            }
        }
        if let Some((req, target_ms)) = restream_req {
            Self::play_streaming_at(&self.shared, &self.cache, req, target_ms, true);
        }
    }

    /// Consume any pending long-track loop restart requested by the audio callback.
    pub fn service_background_tasks(&self) {
        if let Some(req) = self.shared.pending_reloop.lock().take() {
            Self::play_streaming(&self.shared, &self.cache, req);
        }
    }

    pub fn status(&self) -> PlaybackStatus {
        let empty = self.shared.voices.lock().is_empty();
        if empty {
            PlaybackStatus::Idle
        } else if self.shared.paused.load(Ordering::Acquire) {
            PlaybackStatus::Paused
        } else {
            PlaybackStatus::Playing
        }
    }

    pub fn current_clip_id(&self) -> Option<String> {
        self.shared.primary_clip_id.lock().clone()
    }

    pub fn position_ms(&self) -> u64 {
        self.shared.primary_pos_ms.load(Ordering::Relaxed)
    }

    pub fn duration_ms(&self) -> u64 {
        self.shared.primary_dur_ms.load(Ordering::Relaxed)
    }

    pub fn set_stream_volume(&self, vol: f32) {
        self.shared
            .stream_gain_bits
            .store(vol.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_monitor_volume(&self, vol: f32) {
        self.shared
            .monitor_gain_bits
            .store(vol.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_mic_gain(&self, vol: f32) {
        self.shared
            .mic_gain_bits
            .store(vol.clamp(0.0, 2.0).to_bits(), Ordering::Relaxed);
    }

    pub fn set_monitor_enabled(&self, enabled: bool) {
        self.shared
            .monitor_enabled
            .store(enabled, Ordering::Relaxed);
    }

    pub fn set_injection_enabled(&self, enabled: bool) {
        self.shared
            .injection_enabled
            .store(enabled, Ordering::Relaxed);
        if !enabled {
            if let Some(ipc) = self.shared.ipc.get() {
                ipc.set_injecting(false, false);
            }
        }
    }

    pub fn set_injection_mode(&self, mode: InjectionMode) {
        *self.shared.injection_mode.lock() = mode;
    }

    pub fn set_playback_mode(&self, mode: PlaybackMode) {
        *self.shared.playback_mode.lock() = mode;
    }

    pub fn set_loop_single(&self, loop_single: bool) {
        self.shared
            .loop_single
            .store(loop_single, Ordering::Relaxed);
        for v in self.shared.voices.lock().iter_mut() {
            v.loop_single = loop_single;
        }
    }

    /// Take independent real-time peaks `(mic, monitor, stream)` for smooth UI metering.
    pub fn take_peaks(&self) -> (f32, f32, f32) {
        self.shared.ensure_ipc();
        let mode = *self.shared.injection_mode.lock();
        let mic = if mode == InjectionMode::NativeApo {
            self.shared
                .ipc
                .get()
                .map(|ipc| ipc.take_mic_peak())
                .unwrap_or(0.0)
        } else {
            f32::from_bits(
                self.shared
                    .mic_peak_bits
                    .swap(0.0f32.to_bits(), Ordering::Relaxed),
            )
        };
        let monitor = f32::from_bits(
            self.shared
                .monitor_peak_bits
                .swap(0.0f32.to_bits(), Ordering::Relaxed),
        );
        let stream = f32::from_bits(
            self.shared
                .stream_peak_bits
                .swap(0.0f32.to_bits(), Ordering::Relaxed),
        );
        (mic.clamp(0.0, 1.0), monitor.clamp(0.0, 1.0), stream.clamp(0.0, 1.0))
    }

    /// Inspect combined Registry + Live IPC status of the Rust APO for the selected microphone.
    pub fn poll_apo_status(&self, device_guid: Option<&str>) -> ApoSystemStatus {
        self.shared.ensure_ipc();
        let mut status = query_registry_apo_status(device_guid);

        if let Some(ipc) = self.shared.ipc.get() {
            status.ipc_connected = true;
            status.apo_sample_rate = ipc.get_apo_sample_rate();
            status.apo_channels = ipc.get_apo_channels();
            status.apo_active_instances = ipc.get_apo_active_instances();

            let h = &ipc.block().header;
            status.diag_init_calls = h.diag_init_calls.load(Ordering::Relaxed);
            status.diag_is_in_calls = h.diag_is_in_calls.load(Ordering::Relaxed);
            status.diag_is_out_calls = h.diag_is_out_calls.load(Ordering::Relaxed);
            status.diag_lock_calls = h.diag_lock_calls.load(Ordering::Relaxed);
            let tb = h.diag_last_fmt_tag_bits.load(Ordering::Relaxed);
            status.diag_last_fmt_tag = (tb >> 16) as u16;
            status.diag_last_fmt_bits = (tb & 0xFFFF) as u16;
            let cs = h.diag_last_fmt_ch_sr.load(Ordering::Relaxed);
            status.diag_last_fmt_ch = (cs >> 24) as u8;
            status.diag_last_fmt_sr = cs & 0x00FF_FFFF;

            let beat = ipc.get_apo_heartbeat();
            let prev = self.shared.last_apo_heartbeat.swap(beat, Ordering::Relaxed);
            let mut last_t = self.shared.last_apo_beat_time.lock();
            if beat != prev && beat > 0 {
                *last_t = Instant::now();
            }
            status.apo_live =
                status.apo_active_instances > 0 || last_t.elapsed() < Duration::from_secs(2);
        }

        status
    }
}

// ---------------------------------------------------------------------------
// CPAL device & format conversion helpers
// ---------------------------------------------------------------------------

fn push_mic_f32(shared: &SharedEngineState, data: &[f32], channels: usize) {
    let ch = channels.max(1);
    let frames = data.len() / ch;
    let mut stereo = Vec::with_capacity(frames * 2);
    let mut peak = 0.0f32;

    if ch == 1 {
        for &s in data {
            stereo.push(s);
            stereo.push(s);
            peak = peak.max(s.abs());
        }
    } else {
        for f in 0..frames {
            let l = data[f * ch];
            let r = data[f * ch + 1];
            stereo.push(l);
            stereo.push(r);
            peak = peak.max(l.abs()).max(r.abs());
        }
    }

    shared.vc_mic_ring.write_stereo(&stereo);
    let prev = f32::from_bits(shared.mic_peak_bits.load(Ordering::Relaxed));
    if peak > prev {
        shared
            .mic_peak_bits
            .store(peak.to_bits(), Ordering::Relaxed);
    }
}

fn find_output_device(host: &cpal::Host, preferred_name: Option<&str>) -> Option<Device> {
    let name = preferred_name?;
    let devices = host.output_devices().ok()?;
    let lower = name.to_ascii_lowercase();
    for d in devices {
        if let Ok(n) = d.name() {
            if n == name || n.to_ascii_lowercase().contains(&lower) {
                return Some(d);
            }
        }
    }
    None
}

fn find_input_device(host: &cpal::Host, preferred_name: Option<&str>) -> Option<Device> {
    let name = preferred_name?;
    let devices = host.input_devices().ok()?;
    let lower = name.to_ascii_lowercase();
    for d in devices {
        if let Ok(n) = d.name() {
            if n == name || n.to_ascii_lowercase().contains(&lower) {
                return Some(d);
            }
        }
    }
    None
}

fn find_vb_cable_output(host: &cpal::Host) -> Option<Device> {
    let devices = host.output_devices().ok()?;
    for d in devices {
        if let Ok(n) = d.name() {
            let l = n.to_ascii_lowercase();
            if l.contains("cable input") || l.contains("vb-audio") {
                return Some(d);
            }
        }
    }
    None
}

fn write_f32_channels(stereo: &[f32], out: &mut [f32], ch: usize) {
    let frames = stereo.len() / 2;
    if ch == 1 {
        for f in 0..frames {
            out[f] = (stereo[f * 2] + stereo[f * 2 + 1]) * 0.5;
        }
    } else if ch == 2 {
        out[..frames * 2].copy_from_slice(&stereo[..frames * 2]);
    } else {
        for f in 0..frames {
            out[f * ch] = stereo[f * 2];
            out[f * ch + 1] = stereo[f * 2 + 1];
            for c in 2..ch {
                out[f * ch + c] = 0.0;
            }
        }
    }
}

fn write_i16_channels(stereo: &[f32], out: &mut [i16], ch: usize) {
    let frames = stereo.len() / 2;
    let to_i16 = |s: f32| -> i16 { (s.clamp(-1.0, 1.0) * 32767.0) as i16 };
    if ch == 1 {
        for f in 0..frames {
            out[f] = to_i16((stereo[f * 2] + stereo[f * 2 + 1]) * 0.5);
        }
    } else {
        for f in 0..frames {
            out[f * ch] = to_i16(stereo[f * 2]);
            out[f * ch + 1] = to_i16(stereo[f * 2 + 1]);
            for c in 2..ch {
                out[f * ch + c] = 0;
            }
        }
    }
}

fn write_u16_channels(stereo: &[f32], out: &mut [u16], ch: usize) {
    let frames = stereo.len() / 2;
    let to_u16 = |s: f32| -> u16 { ((s.clamp(-1.0, 1.0) * 0.5 + 0.5) * 65535.0) as u16 };
    if ch == 1 {
        for f in 0..frames {
            out[f] = to_u16((stereo[f * 2] + stereo[f * 2 + 1]) * 0.5);
        }
    } else {
        for f in 0..frames {
            out[f * ch] = to_u16(stereo[f * 2]);
            out[f * ch + 1] = to_u16(stereo[f * 2 + 1]);
            for c in 2..ch {
                out[f * ch + c] = 32768;
            }
        }
    }
}

fn write_i32_channels(stereo: &[f32], out: &mut [i32], ch: usize) {
    let frames = stereo.len() / 2;
    let to_i32 = |s: f32| -> i32 { (s.clamp(-1.0, 1.0) as f64 * 2_147_483_647.0) as i32 };
    if ch == 1 {
        for f in 0..frames {
            out[f] = to_i32((stereo[f * 2] + stereo[f * 2 + 1]) * 0.5);
        }
    } else {
        for f in 0..frames {
            out[f * ch] = to_i32(stereo[f * 2]);
            out[f * ch + 1] = to_i32(stereo[f * 2 + 1]);
            for c in 2..ch {
                out[f * ch + c] = 0;
            }
        }
    }
}

fn write_f64_channels(stereo: &[f32], out: &mut [f64], ch: usize) {
    let frames = stereo.len() / 2;
    if ch == 1 {
        for f in 0..frames {
            out[f] = ((stereo[f * 2] + stereo[f * 2 + 1]) * 0.5) as f64;
        }
    } else {
        for f in 0..frames {
            out[f * ch] = stereo[f * 2] as f64;
            out[f * ch + 1] = stereo[f * 2 + 1] as f64;
            for c in 2..ch {
                out[f * ch + c] = 0.0;
            }
        }
    }
}

/// Elevates the current WASAPI audio thread to true Windows MMCSS `"Pro Audio"` + `TIME_CRITICAL`
/// priority (work around `cpal 0.15.3` passing `GetCurrentThreadId()` instead of `GetCurrentThread()`
/// to `SetThreadPriority`, which silently failed and left the audio thread at Normal priority 8!).
struct MmcssProAudioGuard {
    avrt_handle: windows::Win32::Foundation::HANDLE,
}

unsafe impl Send for MmcssProAudioGuard {}

impl MmcssProAudioGuard {
    fn elevate_current_thread() -> Self {
        use windows::core::w;
        use windows::Win32::Foundation::HANDLE;
        use windows::Win32::System::Threading::{
            AvSetMmThreadCharacteristicsW, GetCurrentThread, SetThreadPriority,
            THREAD_PRIORITY_TIME_CRITICAL,
        };
        unsafe {
            let _ = SetThreadPriority(GetCurrentThread(), THREAD_PRIORITY_TIME_CRITICAL);
            let mut task_index: u32 = 0;
            let avrt_handle = AvSetMmThreadCharacteristicsW(w!("Pro Audio"), &mut task_index)
                .unwrap_or(HANDLE(std::ptr::null_mut()));
            Self { avrt_handle }
        }
    }
}

impl Drop for MmcssProAudioGuard {
    fn drop(&mut self) {
        if !self.avrt_handle.0.is_null() {
            unsafe {
                let _ = windows::Win32::System::Threading::AvRevertMmThreadCharacteristics(
                    self.avrt_handle,
                );
            }
            self.avrt_handle = windows::Win32::Foundation::HANDLE(std::ptr::null_mut());
        }
    }
}
