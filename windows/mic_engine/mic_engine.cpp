/*
 * mic_engine.cpp — Native WASAPI mic monitoring engine for SongSpread.
 *
 * Architecture: Two independent DUPLEX devices sharing the same mic input.
 *   1. Monitor duplex: mic → headphones (self-monitoring)
 *   2. VC duplex: mic → VB-Cable (Discord)
 *
 * Why duplex instead of capture + ring buffer?
 *   In WASAPI Shared Mode, capture and playback devices may negotiate
 *   different sample rates. A ring buffer won't do rate conversion,
 *   causing "electrified" distortion. Duplex mode lets miniaudio handle
 *   all format/channel/rate conversion internally.
 *
 * WASAPI Shared Mode allows multiple clients to capture from the same mic.
 */

#define MINIAUDIO_IMPLEMENTATION
#define MA_ENABLE_WASAPI
#define MA_NO_DSOUND
#define MA_NO_WINMM
#define MA_NO_JACK
#define MA_NO_COREAUDIO
#define MA_NO_AAUDIO
#define MA_NO_OPENSL
#define MA_NO_WEBAUDIO
#define MA_NO_PULSEAUDIO
#define MA_NO_ALSA
#define MA_NO_OSS
#define MA_NO_SNDIO
#define MA_NO_AUDIO4
#define MA_NO_CUSTOM
#define MA_NO_NULL

#include "miniaudio.h"
#include "mic_engine.h"
#include "mix_ring_buffer.h"
#include "playback_engine.h"

#include <atomic>
#include <cmath>
#include <cstring>
#include <cstdio>
#include <string>

// ---------------------------------------------------------------------------
// Global state
// ---------------------------------------------------------------------------
static ma_context g_context;
static bool       g_contextInited = false;

// Monitor duplex: mic → headphones
static ma_device  g_monitorDevice;
static bool       g_monitorInited = false;

// VC duplex: mic → VB-Cable
static ma_device  g_vcDevice;
static bool       g_vcInited = false;

// Metering & control
static std::atomic<float> g_volume{1.0f};
static std::atomic<float> g_peak{0.0f};
static std::atomic<float> g_rms{0.0f};
static std::atomic<bool>  g_running{false};

// ---------------------------------------------------------------------------
// Monitor callback — copies mic input to headphone output
// Also computes peak/RMS metering.
// ---------------------------------------------------------------------------
static void monitor_data_callback(ma_device* pDevice, void* pOutput, const void* pInput, ma_uint32 frameCount)
{
    (void)pDevice;

    if (pInput == NULL || pOutput == NULL) return;

    const float* in  = static_cast<const float*>(pInput);
    float*       out = static_cast<float*>(pOutput);
    const float  vol = g_volume.load(std::memory_order_relaxed);

    // Use the device's actual playback channel count for output
    const ma_uint32 outChannels = pDevice->playback.channels;
    const ma_uint32 inChannels  = pDevice->capture.channels;
    const ma_uint32 totalOut    = frameCount * outChannels;

    float peak = 0.0f;
    float sumSq = 0.0f;

    if (inChannels == outChannels) {
        // Same channel count — direct copy with volume
        for (ma_uint32 i = 0; i < totalOut; i++) {
            float sample = in[i] * vol;
            out[i] = sample;
            float a = fabsf(sample);
            if (a > peak) peak = a;
            sumSq += sample * sample;
        }
    } else if (inChannels == 1 && outChannels == 2) {
        // Mono → Stereo upmix
        for (ma_uint32 f = 0; f < frameCount; f++) {
            float sample = in[f] * vol;
            out[f * 2 + 0] = sample;
            out[f * 2 + 1] = sample;
            float a = fabsf(sample);
            if (a > peak) peak = a;
            sumSq += sample * sample;
        }
    } else {
        // Fallback: copy what we can
        ma_uint32 minCh = (inChannels < outChannels) ? inChannels : outChannels;
        for (ma_uint32 f = 0; f < frameCount; f++) {
            for (ma_uint32 c = 0; c < outChannels; c++) {
                float sample = (c < inChannels) ? in[f * inChannels + c] * vol : 0.0f;
                out[f * outChannels + c] = sample;
                float a = fabsf(sample);
                if (a > peak) peak = a;
                sumSq += sample * sample;
            }
        }
    }

    // Update peak (max since last read)
    float prevPeak = g_peak.load(std::memory_order_relaxed);
    if (peak > prevPeak) {
        g_peak.store(peak, std::memory_order_relaxed);
    }

    // Update RMS
    ma_uint32 totalSamples = (inChannels == outChannels) ? totalOut : frameCount;
    float rms = sqrtf(sumSq / static_cast<float>(totalSamples > 0 ? totalSamples : 1));
    g_rms.store(rms, std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// VC callback — copies mic input to VB-Cable output
// Also computes metering when monitor device is not running.
// ---------------------------------------------------------------------------
static void vc_data_callback(ma_device* pDevice, void* pOutput, const void* pInput, ma_uint32 frameCount)
{
    (void)pDevice;

    if (pInput == NULL || pOutput == NULL) return;

    const float* in  = static_cast<const float*>(pInput);
    float*       out = static_cast<float*>(pOutput);
    const float  vol = g_volume.load(std::memory_order_relaxed);

    const ma_uint32 outChannels = pDevice->playback.channels;
    const ma_uint32 inChannels  = pDevice->capture.channels;

    // Only compute metering if monitor device isn't doing it
    const bool doMetering = !g_monitorInited;
    float peak = 0.0f;
    float sumSq = 0.0f;

    // Step 1: Copy mic audio to output (same as before)
    if (inChannels == outChannels) {
        ma_uint32 total = frameCount * outChannels;
        for (ma_uint32 i = 0; i < total; i++) {
            float sample = in[i] * vol;
            out[i] = sample;
            if (doMetering) {
                float a = fabsf(sample);
                if (a > peak) peak = a;
                sumSq += sample * sample;
            }
        }
    } else if (inChannels == 1 && outChannels == 2) {
        for (ma_uint32 f = 0; f < frameCount; f++) {
            float sample = in[f] * vol;
            out[f * 2 + 0] = sample;
            out[f * 2 + 1] = sample;
            if (doMetering) {
                float a = fabsf(sample);
                if (a > peak) peak = a;
                sumSq += sample * sample;
            }
        }
    } else {
        for (ma_uint32 f = 0; f < frameCount; f++) {
            for (ma_uint32 c = 0; c < outChannels; c++) {
                float sample = (c < inChannels) ? in[f * inChannels + c] * vol : 0.0f;
                out[f * outChannels + c] = sample;
                if (doMetering) {
                    float a = fabsf(sample);
                    if (a > peak) peak = a;
                    sumSq += sample * sample;
                }
            }
        }
    }

    // Step 2: Mix clip audio from the playback engine's ring buffer
    MixRingBuffer* pMixBuf = playback_get_mix_ring_buffer();
    if (pMixBuf && pMixBuf->available() > 0) {
        float streamGain = playback_get_stream_gain();
        pMixBuf->readAndMix(out, frameCount, outChannels, streamGain);
    }

    // Step 3: Update metering
    if (doMetering) {
        float prevPeak = g_peak.load(std::memory_order_relaxed);
        if (peak > prevPeak) g_peak.store(peak, std::memory_order_relaxed);
        ma_uint32 totalSamples = frameCount * ((inChannels == outChannels) ? outChannels : 1);
        g_rms.store(sqrtf(sumSq / (float)(totalSamples > 0 ? totalSamples : 1)), std::memory_order_relaxed);
    }
}

// ---------------------------------------------------------------------------
// Ensure context
// ---------------------------------------------------------------------------
static bool ensure_context()
{
    if (g_contextInited) return true;

    ma_context_config ctxConfig = ma_context_config_init();
    ma_backend backends[] = { ma_backend_wasapi };

    if (ma_context_init(backends, 1, &ctxConfig, &g_context) != MA_SUCCESS) {
        return false;
    }
    g_contextInited = true;

    // Share our WASAPI context with the playback engine so both use the
    // same session. This prevents device contention on real hardware.
    playback_init_with_context(&g_context);

    return true;
}

// ---------------------------------------------------------------------------
// Find device by name
// ---------------------------------------------------------------------------
static bool find_device_id(ma_device_type type, const char* friendlyName, ma_device_id* outId)
{
    if (!ensure_context()) return false;
    if (friendlyName == nullptr || friendlyName[0] == '\0') return false;

    ma_device_info* pPlayback;
    ma_uint32 playbackCount;
    ma_device_info* pCapture;
    ma_uint32 captureCount;

    if (ma_context_get_devices(&g_context, &pPlayback, &playbackCount, &pCapture, &captureCount) != MA_SUCCESS)
        return false;

    ma_device_info* pDevices;
    ma_uint32 deviceCount;

    if (type == ma_device_type_capture) {
        pDevices = pCapture;
        deviceCount = captureCount;
    } else {
        pDevices = pPlayback;
        deviceCount = playbackCount;
    }

    // Exact match
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strcmp(pDevices[i].name, friendlyName) == 0) {
            *outId = pDevices[i].id;
            return true;
        }
    }

    // Substring: device name contains search string
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strstr(pDevices[i].name, friendlyName) != nullptr) {
            *outId = pDevices[i].id;
            return true;
        }
    }

    // Reverse substring
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strstr(friendlyName, pDevices[i].name) != nullptr) {
            *outId = pDevices[i].id;
            return true;
        }
    }

    return false;
}

// ---------------------------------------------------------------------------
// JSON escape helper
// ---------------------------------------------------------------------------
static std::string json_escape(const char* s)
{
    std::string result;
    while (*s) {
        switch (*s) {
            case '"':  result += "\\\""; break;
            case '\\': result += "\\\\"; break;
            case '\n': result += "\\n";  break;
            case '\r': result += "\\r";  break;
            case '\t': result += "\\t";  break;
            default:   result += *s;     break;
        }
        s++;
    }
    return result;
}

// ---------------------------------------------------------------------------
// Helper: create a duplex device config (shared mode, safe defaults)
// ---------------------------------------------------------------------------
static ma_device_config make_duplex_config(
    ma_device_id* pCaptureId,
    ma_device_id* pPlaybackId,
    ma_device_data_proc callback,
    int bufferFrames)
{
    ma_device_config config = ma_device_config_init(ma_device_type_duplex);
    config.capture.pDeviceID  = pCaptureId;
    config.capture.format     = ma_format_f32;
    config.capture.channels   = 0; // Auto-detect
    config.capture.shareMode  = ma_share_mode_shared; // Don't lock devices
    config.playback.pDeviceID = pPlaybackId;
    config.playback.format    = ma_format_f32;
    config.playback.channels  = 0; // Auto-detect
    config.playback.shareMode = ma_share_mode_shared;
    config.sampleRate         = 0; // Auto-negotiate
    config.dataCallback       = callback;
    config.performanceProfile = ma_performance_profile_low_latency;
    config.periodSizeInFrames = static_cast<ma_uint32>(bufferFrames);
    return config;
}

// ---------------------------------------------------------------------------
// API: Enumerate devices
// ---------------------------------------------------------------------------
MIC_ENGINE_API int mic_engine_get_devices(char* outBuf, int bufLen)
{
    if (!ensure_context()) return -1;

    ma_device_info* pPlaybackDevices;
    ma_uint32 playbackCount;
    ma_device_info* pCaptureDevices;
    ma_uint32 captureCount;

    if (ma_context_get_devices(&g_context, &pPlaybackDevices, &playbackCount,
                                &pCaptureDevices, &captureCount) != MA_SUCCESS) {
        return -1;
    }

    std::string json = "{\"capture\":[";
    for (ma_uint32 i = 0; i < captureCount; i++) {
        if (i > 0) json += ",";
        json += "{\"name\":\"" + json_escape(pCaptureDevices[i].name) + "\"";
        json += ",\"isDefault\":" + std::string(pCaptureDevices[i].isDefault ? "true" : "false");
        json += "}";
    }
    json += "],\"playback\":[";
    for (ma_uint32 i = 0; i < playbackCount; i++) {
        if (i > 0) json += ",";
        json += "{\"name\":\"" + json_escape(pPlaybackDevices[i].name) + "\"";
        json += ",\"isDefault\":" + std::string(pPlaybackDevices[i].isDefault ? "true" : "false");
        json += "}";
    }
    json += "]}";

    int needed = static_cast<int>(json.size()) + 1;
    if (needed > bufLen) return -needed;

    memcpy(outBuf, json.c_str(), needed);
    return needed - 1;
}

// ---------------------------------------------------------------------------
// API: Start
// ---------------------------------------------------------------------------
MIC_ENGINE_API int mic_engine_start(
    const char* captureDeviceName,
    const char* monitorDeviceName,
    const char* vcOutputDeviceName,
    int bufferFrames)
{
    if (g_running.load()) {
        mic_engine_stop();
    }

    if (!ensure_context()) return -1;

    if (bufferFrames <= 0) bufferFrames = 480; // ~10ms at 48kHz — safe default

    // Resolve capture device ID
    ma_device_id captureId;
    ma_device_id* pCaptureId = nullptr;
    if (captureDeviceName && captureDeviceName[0] != '\0' && strcmp(captureDeviceName, "Default") != 0 && strcmp(captureDeviceName, "auto") != 0) {
        if (find_device_id(ma_device_type_capture, captureDeviceName, &captureId)) {
            pCaptureId = &captureId;
        }
    }

    // Resolve monitor (headphone) device ID
    ma_device_id monitorId;
    ma_device_id* pMonitorId = nullptr;
    if (monitorDeviceName && monitorDeviceName[0] != '\0' && strcmp(monitorDeviceName, "Default") != 0 && strcmp(monitorDeviceName, "auto") != 0) {
        if (find_device_id(ma_device_type_playback, monitorDeviceName, &monitorId)) {
            pMonitorId = &monitorId;
        }
    }

    // -----------------------------------------------------------------------
    // 1. Monitor duplex: mic → headphones (OPTIONAL — only if requested)
    // -----------------------------------------------------------------------
    if (monitorDeviceName && monitorDeviceName[0] != '\0') {
        ma_device_config monConfig = make_duplex_config(pCaptureId, pMonitorId, monitor_data_callback, bufferFrames);
        if (ma_device_init(&g_context, &monConfig, &g_monitorDevice) == MA_SUCCESS) {
            g_monitorInited = true;
        }
    }

    // -----------------------------------------------------------------------
    // 2. VC duplex: mic → VB-Cable (for Discord)
    // -----------------------------------------------------------------------
    if (vcOutputDeviceName && vcOutputDeviceName[0] != '\0') {
        ma_device_id vcId;
        ma_device_id* pVcId = nullptr;
        if (find_device_id(ma_device_type_playback, vcOutputDeviceName, &vcId)) {
            pVcId = &vcId;
        }

        if (pVcId) {
            ma_device_config vcConfig = make_duplex_config(pCaptureId, pVcId, vc_data_callback, bufferFrames);
            if (ma_device_init(&g_context, &vcConfig, &g_vcDevice) == MA_SUCCESS) {
                g_vcInited = true;
            }
        }
    }

    // Need at least one device to be useful
    if (!g_monitorInited && !g_vcInited) {
        return -2;
    }

    // -----------------------------------------------------------------------
    // 3. Start devices
    // -----------------------------------------------------------------------
    g_peak.store(0.0f, std::memory_order_relaxed);
    g_rms.store(0.0f, std::memory_order_relaxed);

    if (g_monitorInited) {
        if (ma_device_start(&g_monitorDevice) != MA_SUCCESS) {
            ma_device_uninit(&g_monitorDevice);
            g_monitorInited = false;
        }
    }

    if (g_vcInited) {
        if (ma_device_start(&g_vcDevice) != MA_SUCCESS) {
            ma_device_uninit(&g_vcDevice);
            g_vcInited = false;
        }
    }

    // Check we still have at least one running
    if (!g_monitorInited && !g_vcInited) {
        return -4;
    }

    g_running.store(true, std::memory_order_release);
    return 0;
}

// ---------------------------------------------------------------------------
// API: Stop
// ---------------------------------------------------------------------------
MIC_ENGINE_API void mic_engine_stop(void)
{
    g_running.store(false, std::memory_order_release);

    if (g_vcInited) {
        ma_device_stop(&g_vcDevice);
        ma_device_uninit(&g_vcDevice);
        g_vcInited = false;
    }

    if (g_monitorInited) {
        ma_device_stop(&g_monitorDevice);
        ma_device_uninit(&g_monitorDevice);
        g_monitorInited = false;
    }

    g_peak.store(0.0f, std::memory_order_relaxed);
    g_rms.store(0.0f, std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// API: Volume
// ---------------------------------------------------------------------------
MIC_ENGINE_API void mic_engine_set_volume(float gain)
{
    if (gain < 0.0f) gain = 0.0f;
    if (gain > 2.0f) gain = 2.0f;
    g_volume.store(gain, std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// API: Peak
// ---------------------------------------------------------------------------
MIC_ENGINE_API float mic_engine_get_peak(void)
{
    return g_peak.exchange(0.0f, std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// API: RMS
// ---------------------------------------------------------------------------
MIC_ENGINE_API float mic_engine_get_rms(void)
{
    return g_rms.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// API: Status
// ---------------------------------------------------------------------------
MIC_ENGINE_API int mic_engine_is_running(void)
{
    return g_running.load(std::memory_order_acquire) ? 1 : 0;
}
