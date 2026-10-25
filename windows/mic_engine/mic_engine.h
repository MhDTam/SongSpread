#ifndef MIC_ENGINE_H
#define MIC_ENGINE_H

#ifdef MIC_ENGINE_EXPORTS
#define MIC_ENGINE_API __declspec(dllexport)
#else
#define MIC_ENGINE_API __declspec(dllimport)
#endif

#ifdef __cplusplus
extern "C" {
#endif

/// Enumerate WASAPI audio devices.
/// Writes a JSON string into `outBuf` with capture and playback devices.
/// Returns the number of bytes written, or -1 on error.
MIC_ENGINE_API int mic_engine_get_devices(char* outBuf, int bufLen);

/// Start mic monitoring.
/// `captureDeviceName` — mic friendly name (UTF-8). NULL = system default.
/// `monitorDeviceName` — headphone output for self-monitoring. NULL = system default.
/// `vcOutputDeviceName` — virtual cable output for Discord. NULL = skip (no VC output).
/// `bufferFrames` — latency control. 480 recommended (~10ms at 48kHz).
/// Returns 0 on success, non-zero on error.
MIC_ENGINE_API int mic_engine_start(
    const char* captureDeviceName,
    const char* monitorDeviceName,
    const char* vcOutputDeviceName,
    int bufferFrames);

/// Stop all streams. Safe to call even if not running.
MIC_ENGINE_API void mic_engine_stop(void);

/// Set the monitoring volume gain. 0.0 = mute, 1.0 = unity, 2.0 = +6dB boost.
MIC_ENGINE_API void mic_engine_set_volume(float gain);

/// Get the current peak amplitude (0.0–1.0) since last read.
/// Resets the peak after reading.
MIC_ENGINE_API float mic_engine_get_peak(void);

/// Get the current RMS level (0.0–1.0) for smoother metering.
MIC_ENGINE_API float mic_engine_get_rms(void);

/// Returns 1 if the capture stream is running, 0 otherwise.
MIC_ENGINE_API int mic_engine_is_running(void);

#ifdef __cplusplus
}
#endif

#endif /* MIC_ENGINE_H */
