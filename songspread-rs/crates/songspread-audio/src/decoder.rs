use std::fs::File;
use std::path::Path;
use std::sync::Arc;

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
    // Fallback to full decode count for VBR MP3 without Xing header
    decode_audio_file(path, 32).ok().map(|d| d.duration_ms)
}
