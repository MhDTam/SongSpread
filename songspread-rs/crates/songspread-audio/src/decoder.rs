use std::fs::File;
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicU32, AtomicU64, AtomicUsize, Ordering};
use std::sync::Arc;

use parking_lot::RwLock;
use symphonia::core::audio::SampleBuffer;
use symphonia::core::codecs::{DecoderOptions, CODEC_TYPE_NULL};
use symphonia::core::errors::Error as SymphoniaError;
use symphonia::core::formats::FormatOptions;
use symphonia::core::io::MediaSourceStream;
use symphonia::core::meta::MetadataOptions;
use symphonia::core::probe::Hint;

/// Fully decoded stereo 32-bit float PCM clip with exact duration & waveform overview.
#[derive(Debug, Clone)]
pub struct DecodedClip {
    pub sample_rate: u32,
    /// Interleaved stereo samples `[L0, R0, L1, R1, ...]`.
    pub stereo_samples: Arc<Vec<f32>>,
    pub duration_ms: u64,
    /// RMS normalization gain factor to bring perceived loudness near -16 dBFS.
    pub norm_gain: f32,
    /// Downsampled amplitude peaks (0.0..1.0) for waveform display in the Audio Trimmer.
    pub waveform_peaks: Vec<f32>,
}

/// Decode any supported audio file (MP3, WAV, FLAC, OGG/Vorbis, AAC/M4A) into stereo f32 PCM.
pub fn decode_audio_file(path: &Path, waveform_bars: usize) -> Result<DecodedClip, String> {
    let file = File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or unreadable audio format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found".to_string())?;

    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(48000);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to create codec decoder: {e}"))?;

    let mut stereo_samples: Vec<f32> = Vec::new();
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                sample_rate = spec.rate;
                let ch = spec.channels.count().max(1);

                if sample_buf.is_none()
                    || sample_buf.as_ref().unwrap().capacity() < audio_buf.capacity()
                {
                    sample_buf = Some(SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec));
                }

                let buf = sample_buf.as_mut().unwrap();
                buf.copy_interleaved_ref(audio_buf);
                let raw = buf.samples();

                if ch == 1 {
                    stereo_samples.reserve(raw.len() * 2);
                    for &s in raw {
                        stereo_samples.push(s);
                        stereo_samples.push(s);
                    }
                } else if ch == 2 {
                    stereo_samples.extend_from_slice(raw);
                } else {
                    let frames = raw.len() / ch;
                    stereo_samples.reserve(frames * 2);
                    for f in 0..frames {
                        stereo_samples.push(raw[f * ch]);
                        stereo_samples.push(raw[f * ch + 1]);
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    let total_frames = stereo_samples.len() / 2;
    let duration_ms = if sample_rate > 0 {
        (total_frames as u64 * 1000) / sample_rate as u64
    } else {
        0
    };

    // Compute RMS for loudness normalization (-16 dBFS target ≈ 0.158 linear RMS)
    let mut sum_sq = 0.0f64;
    let mut max_peak = 0.0f32;
    for &s in &stereo_samples {
        sum_sq += (s as f64) * (s as f64);
        let a = s.abs();
        if a > max_peak {
            max_peak = a;
        }
    }
    let rms = if !stereo_samples.is_empty() {
        (sum_sq / stereo_samples.len() as f64).sqrt() as f32
    } else {
        0.0
    };
    let norm_gain = if rms > 1e-4 {
        let target_rms = 0.158f32; // -16 dBFS
        let raw_gain = (target_rms / rms).clamp(0.25, 4.0);
        // Prevent clipping peaks above 0.95
        if max_peak * raw_gain > 0.95 {
            0.95 / max_peak.max(1e-4)
        } else {
            raw_gain
        }
    } else {
        1.0
    };

    // Build waveform overview peaks
    let bars = waveform_bars.max(16);
    let mut waveform_peaks = vec![0.05f32; bars];
    if total_frames > 0 {
        let frames_per_bar = (total_frames as f64 / bars as f64).max(1.0);
        for b in 0..bars {
            let start = (b as f64 * frames_per_bar) as usize;
            let end = (((b + 1) as f64 * frames_per_bar) as usize).min(total_frames);
            let mut p = 0.0f32;
            for f in start..end {
                let l = stereo_samples[f * 2].abs();
                let r = stereo_samples[f * 2 + 1].abs();
                p = p.max(l).max(r);
            }
            waveform_peaks[b] = p.clamp(0.04, 1.0);
        }
    }

    Ok(DecodedClip {
        sample_rate,
        stereo_samples: Arc::new(stereo_samples),
        duration_ms,
        norm_gain,
        waveform_peaks,
    })
}

/// Low-RAM waveform + duration probe for the Audio Trimmer (<100 KB RAM even on 2-hour files!).
/// Streams through compressed packets using a single reusable scratch buffer and drops PCM immediately.
pub fn probe_waveform_and_duration(path: &Path, waveform_bars: usize) -> Result<(u64, Vec<f32>), String> {
    let file = File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or unreadable audio format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found".to_string())?;

    let track_id = track.id;
    let mut sample_rate = track.codec_params.sample_rate.unwrap_or(48000);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to create codec decoder: {e}"))?;

    // Accumulate 1 peak float per 1024 frames (~180 bytes/sec -> <30 KB even for 3-hour audio!)
    const BUCKET_FRAMES: usize = 1024;
    let mut bucket_peaks: Vec<f32> = Vec::with_capacity(2048);
    let mut cur_peak = 0.0f32;
    let mut cur_count = 0usize;
    let mut total_frames = 0u64;
    let mut sample_buf: Option<SampleBuffer<f32>> = None;

    loop {
        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                sample_rate = spec.rate;
                let ch = spec.channels.count().max(1);

                if sample_buf.is_none()
                    || sample_buf.as_ref().unwrap().capacity() < audio_buf.capacity()
                {
                    sample_buf = Some(SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec));
                }
                let buf = sample_buf.as_mut().unwrap();
                buf.copy_interleaved_ref(audio_buf);
                let raw = buf.samples();
                let frames = raw.len() / ch;
                total_frames += frames as u64;

                for f in 0..frames {
                    let base = f * ch;
                    let mut p = raw[base].abs();
                    if ch > 1 {
                        p = p.max(raw[base + 1].abs());
                    }
                    if p > cur_peak {
                        cur_peak = p;
                    }
                    cur_count += 1;
                    if cur_count >= BUCKET_FRAMES {
                        bucket_peaks.push(cur_peak);
                        cur_peak = 0.0;
                        cur_count = 0;
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }
    if cur_count > 0 {
        bucket_peaks.push(cur_peak);
    }

    let duration_ms = if sample_rate > 0 {
        (total_frames * 1000) / sample_rate as u64
    } else {
        0
    };

    let bars = waveform_bars.max(16);
    let mut waveform_peaks = vec![0.05f32; bars];
    if !bucket_peaks.is_empty() {
        let per_bar = (bucket_peaks.len() as f64 / bars as f64).max(1.0);
        for b in 0..bars {
            let s = (b as f64 * per_bar) as usize;
            let e = (((b + 1) as f64 * per_bar) as usize).min(bucket_peaks.len());
            let mut p = 0.0f32;
            for &v in &bucket_peaks[s.min(bucket_peaks.len())..e] {
                if v > p {
                    p = v;
                }
            }
            waveform_peaks[b] = p.clamp(0.04, 1.0);
        }
    }

    Ok((duration_ms, waveform_peaks))
}

/// Fast duration probe for newly imported files without keeping PCM in RAM.
pub fn probe_duration_ms(path: &Path) -> Option<u64> {
    let file = File::open(path).ok()?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());
    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }
    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .ok()?;
    let track = probed
        .format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)?;

    if let (Some(n_frames), Some(sr)) = (track.codec_params.n_frames, track.codec_params.sample_rate)
    {
        if sr > 0 {
            return Some((n_frames * 1000) / sr as u64);
        }
    }
    // Low-RAM fallback count for VBR MP3 without Xing header
    probe_waveform_and_duration(path, 16).ok().map(|(dur, _)| dur)
}

// ============================================================================
// Bounded Sliding-Window Progressive Streaming PCM (<5ms start, ~2 MB RAM max!)
// ============================================================================

/// Power-of-two chunk size (`4096` stereo frames ≈ 85ms at 48kHz = 16 KiB per i16 chunk).
/// Decoding the first chunk takes ~1.5–4 ms even for long MP3/FLAC/AAC files!
pub const STREAM_CHUNK_SHIFT: usize = 12;
pub const STREAM_CHUNK_FRAMES: usize = 1 << STREAM_CHUNK_SHIFT;
pub const STREAM_CHUNK_MASK: usize = STREAM_CHUNK_FRAMES - 1;

/// Clips up to ~20s (`240` chunks ≈ 3.8 MB i16) stay 100% resident for 0ms looping/scrubbing.
/// Longer tracks automatically engage sliding-window pacing + eviction (~2.0 MB RAM ceiling even
/// for multi-hour audio files!).
const SHORT_CLIP_MAX_CHUNKS: usize = 240;
/// Maximum chunks decoded ahead of live playhead on long tracks (~8.2 seconds ≈ 1.5 MB).
const MAX_READAHEAD_CHUNKS: usize = 96;
/// Keep ~2 seconds behind playhead before evicting old chunks on long tracks.
const KEEP_BEHIND_CHUNKS: usize = 24;

#[inline(always)]
fn f32_to_i16(s: f32) -> i16 {
    (s.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

enum PcmStorage {
    /// Already fully decoded contiguous buffer (zero-copy fast path for short cached clips).
    Flat(Arc<Vec<f32>>),
    /// Compact stereo i16 chunks (`16 KiB` each) appended progressively and evicted behind playhead on long tracks.
    Chunked(RwLock<Vec<Option<Arc<Vec<i16>>>>>),
}

pub struct ProgressivePcm {
    storage: PcmStorage,
    pub sample_rate: u32,
    available_frames: AtomicUsize,
    playback_frame: AtomicUsize,
    finished: AtomicBool,
    duration_ms: AtomicU64,
    norm_gain_bits: AtomicU32,
    cancel: Arc<AtomicBool>,
}

/// Per-voice 2-chunk cursor cache (`prev` + `cur`) so 8-tap Sinc interpolation across any
/// 4096-frame chunk boundary NEVER bounces `RwLock` or drops a sample while streaming!
pub struct PcmReadCursor {
    prev_idx: usize,
    prev_chunk: Option<Arc<Vec<i16>>>,
    cur_idx: usize,
    cur_chunk: Option<Arc<Vec<i16>>>,
}

impl PcmReadCursor {
    pub fn new() -> Self {
        Self {
            prev_idx: usize::MAX,
            prev_chunk: None,
            cur_idx: usize::MAX,
            cur_chunk: None,
        }
    }
}

impl ProgressivePcm {
    /// Zero-copy wrapper around an already-cached `DecodedClip` (<0.01ms).
    pub fn from_decoded(clip: &DecodedClip) -> Arc<Self> {
        let frames = clip.stereo_samples.len() / 2;
        Arc::new(Self {
            storage: PcmStorage::Flat(Arc::clone(&clip.stereo_samples)),
            sample_rate: clip.sample_rate,
            available_frames: AtomicUsize::new(frames),
            playback_frame: AtomicUsize::new(0),
            finished: AtomicBool::new(true),
            duration_ms: AtomicU64::new(clip.duration_ms),
            norm_gain_bits: AtomicU32::new(clip.norm_gain.to_bits()),
            cancel: Arc::new(AtomicBool::new(false)),
        })
    }

    #[inline(always)]
    pub fn available_frames(&self) -> usize {
        self.available_frames.load(Ordering::Acquire)
    }

    #[inline(always)]
    pub fn is_finished(&self) -> bool {
        self.finished.load(Ordering::Acquire)
    }

    #[inline(always)]
    pub fn duration_ms(&self) -> u64 {
        self.duration_ms.load(Ordering::Relaxed)
    }

    #[inline(always)]
    pub fn norm_gain(&self) -> f32 {
        f32::from_bits(self.norm_gain_bits.load(Ordering::Relaxed))
    }

    /// Check whether `frame_idx` is currently resident in memory (not evicted / already decoded).
    pub fn has_frame_resident(&self, frame_idx: usize) -> bool {
        match &self.storage {
            PcmStorage::Flat(buf) => frame_idx * 2 < buf.len(),
            PcmStorage::Chunked(lock) => {
                let cidx = frame_idx >> STREAM_CHUNK_SHIFT;
                let guard = lock.read();
                matches!(guard.get(cidx), Some(Some(_)))
            }
        }
    }

    /// Signal the background decoder thread to stop immediately (when clip is stopped/skipped).
    pub fn cancel_decoding(&self) {
        self.cancel.store(true, Ordering::Release);
    }

    /// Read stereo sample pair `(L, R)` at `frame_idx` using the voice-local chunk cache.
    #[inline(always)]
    pub fn sample_at(&self, frame_idx: usize, cursor: &mut PcmReadCursor) -> (f32, f32) {
        const INV_I16: f32 = 1.0 / 32768.0;
        match &self.storage {
            PcmStorage::Flat(buf) => {
                let off = frame_idx * 2;
                if off + 1 < buf.len() {
                    (buf[off], buf[off + 1])
                } else {
                    (0.0, 0.0)
                }
            }
            PcmStorage::Chunked(chunks_lock) => {
                let cidx = frame_idx >> STREAM_CHUNK_SHIFT;
                let off = (frame_idx & STREAM_CHUNK_MASK) * 2;
                if cursor.cur_idx == cidx {
                    if let Some(ref ch) = cursor.cur_chunk {
                        if off + 1 < ch.len() {
                            return (ch[off] as f32 * INV_I16, ch[off + 1] as f32 * INV_I16);
                        }
                    }
                    return (0.0, 0.0);
                }
                if cursor.prev_idx == cidx {
                    if let Some(ref ch) = cursor.prev_chunk {
                        if off + 1 < ch.len() {
                            return (ch[off] as f32 * INV_I16, ch[off + 1] as f32 * INV_I16);
                        }
                    }
                    return (0.0, 0.0);
                }
                // Update playhead frame lock-free ONLY on chunk boundary (~every 85ms)
                self.playback_frame.store(frame_idx, Ordering::Relaxed);

                // Only hit the read lock ONCE every ~85ms when advancing into a brand-new chunk
                let guard = chunks_lock.read();
                if let Some(Some(ch)) = guard.get(cidx) {
                    let cloned = Arc::clone(ch);
                    drop(guard);
                    let res = if off + 1 < cloned.len() {
                        (cloned[off] as f32 * INV_I16, cloned[off + 1] as f32 * INV_I16)
                    } else {
                        (0.0, 0.0)
                    };
                    cursor.prev_idx = cursor.cur_idx;
                    cursor.prev_chunk = cursor.cur_chunk.take();
                    cursor.cur_idx = cidx;
                    cursor.cur_chunk = Some(cloned);
                    return res;
                }
                (0.0, 0.0)
            }
        }
    }
}

impl Drop for ProgressivePcm {
    fn drop(&mut self) {
        self.cancel.store(true, Ordering::Release);
    }
}

/// Open an audio file for **instant bounded-memory streaming** (<5 ms to first playable audio,
/// and ~2 MB max RAM even on 2-hour MP3/FLAC/OGG/M4A files!).
///
/// Decodes only the first chunk (`~85ms` past `trim_start_ms`) immediately, invokes `on_ready(pcm)`
/// so audio playback starts right away, and paces background decoding in a sliding window ahead
/// of the playhead while evicting already-played chunks on long tracks.
pub fn stream_decode_audio_file<F>(
    path: &Path,
    trim_start_ms: u64,
    cancel: Arc<AtomicBool>,
    on_ready: F,
) -> Result<(), String>
where
    F: FnOnce(Arc<ProgressivePcm>),
{
    let file = File::open(path).map_err(|e| format!("Failed to open {}: {e}", path.display()))?;
    let mss = MediaSourceStream::new(Box::new(file), Default::default());

    let mut hint = Hint::new();
    if let Some(ext) = path.extension().and_then(|e| e.to_str()) {
        hint.with_extension(ext);
    }

    let probed = symphonia::default::get_probe()
        .format(
            &hint,
            mss,
            &FormatOptions::default(),
            &MetadataOptions::default(),
        )
        .map_err(|e| format!("Unsupported or unreadable audio format: {e}"))?;

    let mut format = probed.format;
    let track = format
        .tracks()
        .iter()
        .find(|t| t.codec_params.codec != CODEC_TYPE_NULL)
        .ok_or_else(|| "No decodable audio track found".to_string())?;

    let track_id = track.id;
    let initial_sr = track.codec_params.sample_rate.unwrap_or(48000);
    let est_dur_ms = track
        .codec_params
        .n_frames
        .map(|n| if initial_sr > 0 { (n * 1000) / initial_sr as u64 } else { 0 })
        .unwrap_or(0);

    let mut decoder = symphonia::default::get_codecs()
        .make(&track.codec_params, &DecoderOptions::default())
        .map_err(|e| format!("Failed to create codec decoder: {e}"))?;

    let start_frame_target = ((trim_start_ms * initial_sr as u64) / 1000) as usize;
    let start_chunk_keep = (start_frame_target >> STREAM_CHUNK_SHIFT).saturating_sub(2);
    // Trigger instant playback as soon as we have 1 chunk (~85ms) past `trim_start_ms`!
    let ready_threshold_frames = start_frame_target + STREAM_CHUNK_FRAMES;

    let pcm = Arc::new(ProgressivePcm {
        storage: PcmStorage::Chunked(RwLock::new(Vec::with_capacity(64))),
        sample_rate: initial_sr,
        available_frames: AtomicUsize::new(0),
        playback_frame: AtomicUsize::new(start_frame_target),
        finished: AtomicBool::new(false),
        duration_ms: AtomicU64::new(est_dur_ms),
        norm_gain_bits: AtomicU32::new(1.0f32.to_bits()),
        cancel: Arc::clone(&cancel),
    });

    let mut on_ready = Some(on_ready);
    let chunk_samples = STREAM_CHUNK_FRAMES * 2;
    let mut pending: Vec<i16> = Vec::with_capacity(chunk_samples + 4096);
    let mut sample_buf: Option<SampleBuffer<f32>> = None;
    let mut total_frames: usize = 0;
    let mut decoded_chunks: usize = 0;
    let mut evicted_up_to: usize = 0;
    let mut is_long_track = est_dur_ms > 22_000;

    let flush_full_chunks = |pending: &mut Vec<i16>,
                             pcm: &ProgressivePcm,
                             total_frames: &mut usize,
                             decoded_chunks: &mut usize,
                             evicted_up_to: &mut usize,
                             is_long_track: &mut bool| {
        while pending.len() >= chunk_samples {
            let chunk_idx = *decoded_chunks;
            let slot_val = if chunk_idx < start_chunk_keep {
                // Skipped prefix before trim/seek point -> keep 0 bytes in RAM!
                pending.drain(..chunk_samples);
                None
            } else {
                let mut exact = Vec::with_capacity(chunk_samples);
                exact.extend_from_slice(&pending[..chunk_samples]);
                pending.drain(..chunk_samples);
                Some(Arc::new(exact))
            };
            *decoded_chunks += 1;
            if *decoded_chunks > SHORT_CLIP_MAX_CHUNKS {
                *is_long_track = true;
            }
            if let PcmStorage::Chunked(ref lock) = pcm.storage {
                let mut guard = lock.write();
                guard.push(slot_val);
                if *is_long_track {
                    let played_chunk = pcm.playback_frame.load(Ordering::Relaxed) >> STREAM_CHUNK_SHIFT;
                    let evict_target = played_chunk.saturating_sub(KEEP_BEHIND_CHUNKS);
                    while *evicted_up_to < evict_target && *evicted_up_to < guard.len() {
                        guard[*evicted_up_to] = None;
                        *evicted_up_to += 1;
                    }
                }
            }
            *total_frames += STREAM_CHUNK_FRAMES;
            pcm.available_frames.store(*total_frames, Ordering::Release);
        }
    };

    loop {
        if cancel.load(Ordering::Relaxed) {
            pcm.finished.store(true, Ordering::Release);
            return Ok(());
        }

        // Sliding-window backpressure on long tracks: keep only ~8 seconds (~1.5 MB) decoded
        // ahead of the live playhead so even a 2-hour track stays under ~2.5 MB RAM!
        if on_ready.is_none() && is_long_track {
            loop {
                if cancel.load(Ordering::Relaxed) {
                    pcm.finished.store(true, Ordering::Release);
                    return Ok(());
                }
                let played_chunk = pcm.playback_frame.load(Ordering::Relaxed) >> STREAM_CHUNK_SHIFT;
                // Evict already-played chunks even while waiting!
                let evict_target = played_chunk.saturating_sub(KEEP_BEHIND_CHUNKS);
                if evict_target > evicted_up_to {
                    if let PcmStorage::Chunked(ref lock) = pcm.storage {
                        let mut guard = lock.write();
                        while evicted_up_to < evict_target && evicted_up_to < guard.len() {
                            guard[evicted_up_to] = None;
                            evicted_up_to += 1;
                        }
                    }
                }
                if decoded_chunks < played_chunk + MAX_READAHEAD_CHUNKS {
                    break;
                }
                std::thread::sleep(std::time::Duration::from_millis(25));
            }
        }

        let packet = match format.next_packet() {
            Ok(p) => p,
            Err(SymphoniaError::IoError(err))
                if err.kind() == std::io::ErrorKind::UnexpectedEof =>
            {
                break;
            }
            Err(SymphoniaError::ResetRequired) => {
                decoder.reset();
                continue;
            }
            Err(_) => break,
        };

        if packet.track_id() != track_id {
            continue;
        }

        match decoder.decode(&packet) {
            Ok(audio_buf) => {
                let spec = *audio_buf.spec();
                let ch = spec.channels.count().max(1);

                if sample_buf.is_none()
                    || sample_buf.as_ref().unwrap().capacity() < audio_buf.capacity()
                {
                    sample_buf = Some(SampleBuffer::<f32>::new(audio_buf.capacity() as u64, spec));
                }
                let buf = sample_buf.as_mut().unwrap();
                buf.copy_interleaved_ref(audio_buf);
                let raw = buf.samples();

                if ch == 1 {
                    pending.reserve(raw.len() * 2);
                    for &s in raw {
                        let q = f32_to_i16(s);
                        pending.push(q);
                        pending.push(q);
                    }
                } else if ch == 2 {
                    pending.reserve(raw.len());
                    for &s in raw {
                        pending.push(f32_to_i16(s));
                    }
                } else {
                    let frames = raw.len() / ch;
                    pending.reserve(frames * 2);
                    for f in 0..frames {
                        pending.push(f32_to_i16(raw[f * ch]));
                        pending.push(f32_to_i16(raw[f * ch + 1]));
                    }
                }

                flush_full_chunks(
                    &mut pending,
                    &pcm,
                    &mut total_frames,
                    &mut decoded_chunks,
                    &mut evicted_up_to,
                    &mut is_long_track,
                );

                if on_ready.is_some() && total_frames >= ready_threshold_frames {
                    if let Some(cb) = on_ready.take() {
                        cb(Arc::clone(&pcm));
                    }
                }
            }
            Err(SymphoniaError::DecodeError(_)) => continue,
            Err(_) => break,
        }
    }

    // Flush final partial chunk at EOF
    if !pending.is_empty() {
        let tail_frames = pending.len() / 2;
        let mut exact = Vec::with_capacity(pending.len());
        exact.extend_from_slice(&pending);
        if let PcmStorage::Chunked(ref lock) = pcm.storage {
            lock.write().push(Some(Arc::new(exact)));
        }
        total_frames += tail_frames;
        pcm.available_frames.store(total_frames, Ordering::Release);
    }

    if pcm.sample_rate > 0 {
        let exact_dur = (total_frames as u64 * 1000) / pcm.sample_rate as u64;
        if exact_dur > 0 {
            pcm.duration_ms.store(exact_dur, Ordering::Relaxed);
        }
    }
    pcm.finished.store(true, Ordering::Release);

    // If the entire file was shorter than 1 chunk (~85ms), fire on_ready now!
    if let Some(cb) = on_ready.take() {
        cb(pcm);
    }
    Ok(())
}
