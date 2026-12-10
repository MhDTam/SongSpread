pub mod decoder;
pub mod devices;
pub mod engine;
pub mod loopback;
pub mod resampler;

pub use decoder::{
    decode_audio_file, head_prefix_cache_stats, probe_duration_ms, probe_waveform_and_duration,
    stream_decode_audio_file, warm_head_prefix_cache, DecodedClip, PrefixedMediaSource,
    ProgressivePcm,
};
pub use devices::{
    enumerate_capture_devices, enumerate_render_devices, launch_installer_elevated,
    query_registry_apo_status, ApoSystemStatus, AudioDeviceInfo,
};
pub use engine::{
    AudioEngine, InjectionMode, PlayRequest, PlaybackController, PlaybackMode, PlaybackStatus,
};
pub use loopback::probe_wasapi_loopback;
