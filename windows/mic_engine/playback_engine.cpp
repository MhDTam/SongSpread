#include "playback_engine.h"
#include "miniaudio.h"
#include "mix_ring_buffer.h"
#include "../apo/ipc_ring_buffer.h"

#include <string>
#include <vector>
#include <mutex>
#include <memory>
#include <atomic>
#include <iostream>

#define MAX_SOUNDS 128

struct SoundInstance {
    int id;
    ma_sound sound;
    bool isActive;
};

// Global State
static ma_engine g_engine;
static ma_device g_device;
static IpcRingBuffer g_ipcBuffer;
static std::mutex g_soundsMutex;
static SoundInstance g_sounds[MAX_SOUNDS];
static std::atomic<int> g_nextSoundId(1);
static bool g_initialized = false;
static std::atomic<float> g_streamGain(1.0f);  // Gain for stream (what Discord hears)
static std::atomic<float> g_monitorGain(1.0f); // Gain for monitor (what user hears in headphones)
static std::atomic<float> g_peak(0.0f);
static std::atomic<float> g_rms(0.0f);

// In-process ring buffer: playback engine writes mixed clip audio here,
// mic engine's VC callback reads and mixes it with mic audio.
static MixRingBuffer g_mixRingBuffer;

// Shared context — provided by mic_engine via playback_init_with_context()
static ma_context* g_sharedContext = nullptr;

// Own context fallback (only if mic_engine didn't provide one)
static ma_context g_ownContext;
static bool g_ownContextInited = false;

static bool g_deviceInited = false;

// ─────────────────────────────────────────────────────────
// AUDIO MIRRORING (MULTI-HEADSET)
// ─────────────────────────────────────────────────────────
struct MirrorInstance {
    std::string deviceId;
    ma_device device;
    MixRingBuffer buffer;
    std::atomic<float> gain{1.0f};
    std::atomic<float> peak{0.0f};
    bool inited{false};

    MirrorInstance(const std::string& id) : deviceId(id) {}
    ~MirrorInstance() {
        if (inited) {
            ma_device_uninit(&device);
        }
    }
};

static std::mutex g_mirrorsMutex;
static std::vector<std::shared_ptr<MirrorInstance>> g_mirrors;

// Mirror device callback logic
static void mirror_device_callback(ma_device* pDevice, void* pOutput, const void* pInput, ma_uint32 frameCount)
{
    (void)pInput;
    MirrorInstance* inst = (MirrorInstance*)pDevice->pUserData;
    if (!inst || !pOutput) return;

    float* pFramesOut = (float*)pOutput;
    
    // Read from the instances private buffer
    ma_uint32 read = inst->buffer.read(pFramesOut, frameCount);
    
    // Zero out any unreachable frames
    if (read < frameCount) {
        memset(pFramesOut + (read * 2), 0, (frameCount - read) * 2 * sizeof(float));
    }

    // Apply volume/gain
    float g = inst->gain.load(std::memory_order_relaxed);
    float peak = 0.0f;
    ma_uint64 totalSamples = (ma_uint64)frameCount * 2;
    for (ma_uint64 i = 0; i < totalSamples; i++) {
        pFramesOut[i] *= g;
        float a = fabsf(pFramesOut[i]);
        if (a > peak) peak = a;
    }

    // Update peak for UI metering
    float prevPeak = inst->peak.load(std::memory_order_relaxed);
    if (peak > prevPeak) inst->peak.store(peak, std::memory_order_relaxed);
}

// Get the active context (shared or own)
static ma_context* get_context()
{
    if (g_sharedContext) return g_sharedContext;
    if (g_ownContextInited) return &g_ownContext;
    return nullptr;
}

// ---------------------------------------------------------------------------
// Device Callback — pumps the headless engine and writes to ring buffer
// ---------------------------------------------------------------------------
static void playback_device_callback(ma_device* pDevice, void* pOutput, const void* pInput, ma_uint32 frameCount)
{
    (void)pInput;
    if (pOutput == NULL) return;

    float* pFramesOut = (float*)pOutput;

    // 1. Read mixed audio from the engine
    ma_engine_read_pcm_frames(&g_engine, pFramesOut, frameCount, NULL);

    // 1b. Compute metering (Peak/RMS)
    float peak = 0.0f;
    float sumSq = 0.0f;
    ma_uint64 totalSamples = (ma_uint64)frameCount * 2;
    for (ma_uint64 i = 0; i < totalSamples; i++) {
        float sample = pFramesOut[i];
        float a = fabsf(sample);
        if (a > peak) peak = a;
        sumSq += sample * sample;
    }

    float prevPeak = g_peak.load(std::memory_order_relaxed);
    float streamGain = g_streamGain.load(std::memory_order_relaxed);
    float adjustedPeak = peak * streamGain;
    if (adjustedPeak > prevPeak) g_peak.store(adjustedPeak, std::memory_order_relaxed);
    
    float rms = sqrtf(sumSq / static_cast<float>(totalSamples > 0 ? totalSamples : 1));
    g_rms.store(rms, std::memory_order_relaxed);

    // 2. Capture RAW audio to in-process ring buffer (pre-gain, for mic injection)
    g_mixRingBuffer.write(pFramesOut, frameCount);

    // 2b. Broadcast to active mirrors
    {
        std::lock_guard<std::mutex> lock(g_mirrorsMutex);
        for (auto& mirror : g_mirrors) {
            mirror->buffer.write(pFramesOut, frameCount);
        }
    }

    // 3. Apply MONITOR gain (what the user hears in headphones)
    float monGain = g_monitorGain.load(std::memory_order_relaxed);
    if (monGain < 0.999f || monGain > 1.001f) {
        ma_uint64 totalSamples = (ma_uint64)frameCount * 2; // stereo
        for (ma_uint64 i = 0; i < totalSamples; i++) {
            pFramesOut[i] *= monGain;
        }
    }

    // 4. Legacy IPC buffer for APO (kept for backward compat, low overhead)
    if (g_ipcBuffer.IsValid()) {
        SharedMemoryBlock* block = g_ipcBuffer.Get();
        if (block) {
            block->header.isActive.store(true, std::memory_order_relaxed);
            const uint32_t channels = 2;
            const uint32_t capacity = RING_BUFFER_SIZE_FRAMES;
            const float gain = g_streamGain.load(std::memory_order_relaxed);
            
            uint32_t writeIdx = block->header.writeIndex.load(std::memory_order_relaxed) % capacity;
            for (ma_uint32 f = 0; f < frameCount; ++f) {
                for (ma_uint32 c = 0; c < channels; ++c) {
                    float sample = pFramesOut[f * channels + c];
                    if (monGain > 0.001f) sample /= monGain;
                    block->audioData[writeIdx * channels + c] = sample * gain;
                }
                writeIdx = (writeIdx + 1) % capacity;
            }
            block->header.writeIndex.store(writeIdx, std::memory_order_release);
        }
    }
}

// ---------------------------------------------------------------------------
// Helpers
// ---------------------------------------------------------------------------
static bool find_device_id(ma_device_type type, const char* friendlyName, ma_device_id* outId)
{
    ma_context* ctx = get_context();
    if (!ctx) return false;
    if (friendlyName == nullptr || friendlyName[0] == '\0') return false;

    ma_device_info* pPlayback;
    ma_uint32 playbackCount;
    ma_device_info* pCapture;
    ma_uint32 captureCount;

    if (ma_context_get_devices(ctx, &pPlayback, &playbackCount, &pCapture, &captureCount) != MA_SUCCESS) {
        return false;
    }

    ma_device_info* pDevices = (type == ma_device_type_capture) ? pCapture : pPlayback;
    ma_uint32 deviceCount = (type == ma_device_type_capture) ? captureCount : playbackCount;

    // Exact match first
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strcmp(pDevices[i].name, friendlyName) == 0) {
            *outId = pDevices[i].id;
            return true;
        }
    }
    // Substring: device name contains search string
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strstr(pDevices[i].name, friendlyName)) {
            *outId = pDevices[i].id;
            return true;
        }
    }
    // Reverse substring: search string contains device name
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        if (strstr(friendlyName, pDevices[i].name)) {
            *outId = pDevices[i].id;
            return true;
        }
    }
    // Match by ID string (wide compare)
    for (ma_uint32 i = 0; i < deviceCount; i++) {
        // Convert input UTF-8 name to wide for comparison if it might be an ID
        wchar_t wideId[64];
        MultiByteToWideChar(CP_UTF8, 0, friendlyName, -1, wideId, 64);
        if (wcscmp(pDevices[i].id.wasapi, wideId) == 0) {
            *outId = pDevices[i].id;
            return true;
        }
    }
    return false;
}

// ---------------------------------------------------------------------------
// Init with shared context (called by mic_engine after its context is ready)
// ---------------------------------------------------------------------------
PLAYBACK_API int playback_init_with_context(ma_context* sharedCtx)
{
    if (g_initialized) return 0;

    g_sharedContext = sharedCtx;

    // Open or Create IPC Ring Buffer
    g_ipcBuffer.OpenOrCreate(true);

    // Configure INTERNAL engine (Headless — we pump it ourselves)
    ma_engine_config engineConfig = ma_engine_config_init();
    engineConfig.noDevice = MA_TRUE;
    engineConfig.channels = 2;
    engineConfig.sampleRate = 48000;

    ma_result res = ma_engine_init(&engineConfig, &g_engine);
    if (res != MA_SUCCESS) {
        std::cerr << "PLAYBACK: Failed to init engine: " << res << std::endl;
        return -2;
    }

    // Reset Sounds state
    {
        std::lock_guard<std::mutex> lock(g_soundsMutex);
        for (int i = 0; i < MAX_SOUNDS; ++i) {
            g_sounds[i].isActive = false;
        }
    }

    g_initialized = true;

    // Attempt to start with default device
    playback_set_device(NULL);

    return 0;
}

// ---------------------------------------------------------------------------
// Standalone init (fallback when mic_engine is not available)
// ---------------------------------------------------------------------------
PLAYBACK_API int playback_init()
{
    if (g_initialized) return 0;

    // Create own context as fallback
    ma_backend backends[] = { ma_backend_wasapi };
    if (ma_context_init(backends, 1, NULL, &g_ownContext) != MA_SUCCESS) {
        // Try with default backends
        if (ma_context_init(NULL, 0, NULL, &g_ownContext) != MA_SUCCESS) {
            return -1;
        }
    }
    g_ownContextInited = true;

    return playback_init_with_context(&g_ownContext);
}

PLAYBACK_API void playback_uninit()
{
    if (!g_initialized) return;

    if (g_deviceInited) {
        ma_device_uninit(&g_device);
        g_deviceInited = false;
    }

    {
        std::lock_guard<std::mutex> lock(g_soundsMutex);
        for (int i = 0; i < MAX_SOUNDS; ++i) {
            if (g_sounds[i].isActive) {
                ma_sound_uninit(&g_sounds[i].sound);
                g_sounds[i].isActive = false;
            }
        }
    }

    ma_engine_uninit(&g_engine);
    
    // Only uninit context if we own it
    if (g_ownContextInited) {
        ma_context_uninit(&g_ownContext);
        g_ownContextInited = false;
    }
    g_sharedContext = nullptr;

    g_ipcBuffer.Close();
    g_initialized = false;
}

PLAYBACK_API int playback_set_device(const char* deviceName)
{
    if (!g_initialized) return -1;

    ma_context* ctx = get_context();
    if (!ctx) return -1;

    // Stop current device
    if (g_deviceInited) {
        ma_device_uninit(&g_device);
        g_deviceInited = false;
    }

    ma_device_id* pID = NULL;
    ma_device_id id;
    if (deviceName && deviceName[0] != '\0' && strcmp(deviceName, "Default") != 0 && strcmp(deviceName, "auto") != 0) {
        if (find_device_id(ma_device_type_playback, deviceName, &id)) {
            pID = &id;
            std::cerr << "PLAYBACK: Resolved device \"" << deviceName << "\" -> found" << std::endl;
        } else {
            std::cerr << "PLAYBACK: WARNING — Could not find device \"" << deviceName << "\", falling back to default" << std::endl;
        }
    }

    ma_device_config config = ma_device_config_init(ma_device_type_playback);
    config.playback.pDeviceID = pID;
    config.playback.format = ma_format_f32;
    config.playback.channels = 2;
    config.sampleRate = 48000;
    config.dataCallback = playback_device_callback;

    if (ma_device_init(ctx, &config, &g_device) != MA_SUCCESS) {
        // Fallback to default
        if (pID != NULL) {
            std::cerr << "PLAYBACK: Device init failed, trying default..." << std::endl;
            config.playback.pDeviceID = NULL;
            if (ma_device_init(ctx, &config, &g_device) != MA_SUCCESS) {
                std::cerr << "PLAYBACK: FATAL — Default device also failed!" << std::endl;
                return -2;
            }
        } else {
            return -2;
        }
    }

    g_deviceInited = true;
    if (ma_device_start(&g_device) != MA_SUCCESS) {
        std::cerr << "PLAYBACK: Failed to start device!" << std::endl;
        return -3;
    }

    std::cerr << "PLAYBACK: Device started OK — " << g_device.playback.name << std::endl;
    return 0;
}

PLAYBACK_API int playback_play_clip(const char* filePath)
{
    if (!g_initialized || filePath == NULL) return -1;

    std::lock_guard<std::mutex> lock(g_soundsMutex);

    // Find free slot
    int slot = -1;
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (!g_sounds[i].isActive) {
            slot = i;
            break;
        }
    }

    if (slot == -1) {
        return -2; 
    }

    int id = g_nextSoundId.fetch_add(1);

    // Convert UTF-8 path to wide string for Windows Unicode support
    int wideLen = MultiByteToWideChar(CP_UTF8, 0, filePath, -1, NULL, 0);
    if (wideLen <= 0) {
        std::cerr << "PLAYBACK: Failed to convert path to wide string" << std::endl;
        return -3;
    }
    std::vector<wchar_t> widePath(wideLen);
    MultiByteToWideChar(CP_UTF8, 0, filePath, -1, widePath.data(), wideLen);

    ma_result res = ma_sound_init_from_file_w(&g_engine, widePath.data(), 0, NULL, NULL, &g_sounds[slot].sound);
    if (res != MA_SUCCESS) {
        std::cerr << "PLAYBACK: Failed to load file. Result: " << res << std::endl;
        return -3;
    }

    g_sounds[slot].id = id;
    g_sounds[slot].isActive = true;

    ma_sound_start(&g_sounds[slot].sound);

    return id;
}

PLAYBACK_API void playback_stop_clip(int clipId)
{
    if (!g_initialized || clipId < 0) return;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            ma_sound_stop(&g_sounds[i].sound);
            ma_sound_uninit(&g_sounds[i].sound);
            g_sounds[i].isActive = false;
            break;
        }
    }
}

PLAYBACK_API void playback_set_volume(int clipId, float volume)
{
    if (!g_initialized || clipId < 0) return;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            ma_sound_set_volume(&g_sounds[i].sound, volume);
            break;
        }
    }
}

PLAYBACK_API int playback_is_playing(int clipId)
{
    if (!g_initialized || clipId < 0) return 0;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            if (ma_sound_at_end(&g_sounds[i].sound)) {
                return 0;
            }
            return ma_sound_is_playing(&g_sounds[i].sound) ? 1 : 0;
        }
    }
    return 0;
}

PLAYBACK_API void playback_stop_all()
{
    if (!g_initialized) return;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive) {
            ma_sound_stop(&g_sounds[i].sound);
            ma_sound_uninit(&g_sounds[i].sound);
            g_sounds[i].isActive = false;
        }
    }
    
    if (g_ipcBuffer.IsValid()) {
        SharedMemoryBlock* block = g_ipcBuffer.Get();
        if (block) {
            block->header.isActive.store(false, std::memory_order_relaxed);
        }
    }
}

PLAYBACK_API float playback_get_duration(int clipId)
{
    if (!g_initialized || clipId < 0) return 0.0f;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            float length;
            if (ma_sound_get_length_in_seconds(&g_sounds[i].sound, &length) == MA_SUCCESS) {
                return length;
            }
            return 0.0f;
        }
    }
    return 0.0f;
}

PLAYBACK_API float playback_get_position(int clipId)
{
    if (!g_initialized || clipId < 0) return 0.0f;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            float cursor;
            if (ma_sound_get_cursor_in_seconds(&g_sounds[i].sound, &cursor) == MA_SUCCESS) {
                return cursor;
            }
            return 0.0f;
        }
    }
    return 0.0f;
}

PLAYBACK_API void playback_seek(int clipId, float positionSeconds)
{
    if (!g_initialized || clipId < 0) return;

    std::lock_guard<std::mutex> lock(g_soundsMutex);
    for (int i = 0; i < MAX_SOUNDS; ++i) {
        if (g_sounds[i].isActive && g_sounds[i].id == clipId) {
            ma_uint32 sampleRate = g_engine.sampleRate;
            ma_uint64 frameIndex = (ma_uint64)(positionSeconds * sampleRate);
            ma_sound_seek_to_pcm_frame(&g_sounds[i].sound, frameIndex);
            break;
        }
    }
}

PLAYBACK_API void playback_set_stream_gain(float gain)
{
    g_streamGain.store(gain, std::memory_order_relaxed);
}

PLAYBACK_API void playback_set_monitor_gain(float gain)
{
    g_monitorGain.store(gain, std::memory_order_relaxed);
}

// C++ accessor for the in-process mix ring buffer
MixRingBuffer* playback_get_mix_ring_buffer()
{
    return &g_mixRingBuffer;
}

// C++ accessor for the stream gain (used by mic engine's VC callback)
float playback_get_stream_gain()
{
    return g_streamGain.load(std::memory_order_relaxed);
}

// ---------------------------------------------------------------------------
// Device enumeration — uses the shared/own persistent context
// ---------------------------------------------------------------------------
PLAYBACK_API int playback_get_device_count()
{
    ma_context* ctx = get_context();
    if (!ctx) return 0;

    ma_device_info* pPlaybackInfos;
    ma_uint32 playbackCount;
    ma_device_info* pCaptureInfos;
    ma_uint32 captureCount;

    if (ma_context_get_devices(ctx, &pPlaybackInfos, &playbackCount, &pCaptureInfos, &captureCount) != MA_SUCCESS) {
        return 0;
    }

    return (int)playbackCount;
}

PLAYBACK_API int playback_get_device_name(int index, char* nameBuffer, int bufferSize)
{
    ma_context* ctx = get_context();
    if (!ctx) return -1;

    ma_device_info* pPlaybackInfos;
    ma_uint32 playbackCount;
    ma_device_info* pCaptureInfos;
    ma_uint32 captureCount;

    if (ma_context_get_devices(ctx, &pPlaybackInfos, &playbackCount, &pCaptureInfos, &captureCount) != MA_SUCCESS) {
        return -1;
    }

    if (index < 0 || index >= (int)playbackCount) {
        return -1;
    }

    strncpy_s(nameBuffer, bufferSize, pPlaybackInfos[index].name, _TRUNCATE);
    return 0;
}

PLAYBACK_API int playback_get_device_id(int index, char* idBuffer, int bufferSize)
{
    ma_context* ctx = get_context();
    if (!ctx) return -1;

    ma_device_info* pPlaybackInfos;
    ma_uint32 playbackCount;
    ma_device_info* pCaptureInfos;
    ma_uint32 captureCount;

    if (ma_context_get_devices(ctx, &pPlaybackInfos, &playbackCount, &pCaptureInfos, &captureCount) != MA_SUCCESS) {
        return -1;
    }

    if (index < 0 || index >= (int)playbackCount) {
        return -1;
    }

    // For WASAPI, the device ID is a wide string. Convert to UTF-8.
    int utf8Len = WideCharToMultiByte(CP_UTF8, 0, pPlaybackInfos[index].id.wasapi, -1, NULL, 0, NULL, NULL);
    if (utf8Len <= 0 || utf8Len > bufferSize) {
        snprintf(idBuffer, bufferSize, "%d", index);
    } else {
        WideCharToMultiByte(CP_UTF8, 0, pPlaybackInfos[index].id.wasapi, -1, idBuffer, bufferSize, NULL, NULL);
    }

    return 0;
}

PLAYBACK_API float playback_get_peak() {
    if (!g_initialized) return 0.0f;
    return g_peak.exchange(0.0f, std::memory_order_relaxed);
}

PLAYBACK_API float playback_get_rms() {
    if (!g_initialized) return 0.0f;
    return g_rms.load(std::memory_order_relaxed);
}

PLAYBACK_API int playback_get_device_id_by_name(const char* name, char* idBuffer, int bufferSize)
{
    if (!name || !idBuffer) return -1;
    ma_device_id id;
    if (find_device_id(ma_device_type_playback, name, &id)) {
        // For WASAPI, convert wide ID string to UTF-8
        int utf8Len = WideCharToMultiByte(CP_UTF8, 0, id.wasapi, -1, NULL, 0, NULL, NULL);
        if (utf8Len <= 0 || utf8Len > bufferSize) return -1;
        WideCharToMultiByte(CP_UTF8, 0, id.wasapi, -1, idBuffer, bufferSize, NULL, NULL);
        return 0;
    }
    return -1;
}

PLAYBACK_API int playback_add_mirror(const char* deviceId)
{
    if (!g_initialized || !deviceId) return -1;
    
    std::lock_guard<std::mutex> lock(g_mirrorsMutex);
    
    // Check if already exists
    for (auto& m : g_mirrors) {
        if (m->deviceId == deviceId) return 0; // Already added
    }

    auto instance = std::make_shared<MirrorInstance>(deviceId);

    ma_device_config config = ma_device_config_init(ma_device_type_playback);
    config.playback.format = ma_format_f32;
    config.playback.channels = 2;
    config.sampleRate = 48000;
    config.dataCallback = mirror_device_callback;
    config.pUserData = instance.get();

    // Resolve device ID
    // Note: We use the deviceId string directly as a name matcher or we could handle hex IDs.
    // For simplicity with Dart, we'll try to find by name first.
    ma_device_id id;
    if (find_device_id(ma_device_type_playback, deviceId, &id)) {
        config.playback.pDeviceID = &id;
    }

    if (ma_device_init(get_context(), &config, &instance->device) != MA_SUCCESS) {
        return -2;
    }

    instance->inited = true;
    if (ma_device_start(&instance->device) != MA_SUCCESS) {
        return -3;
    }

    g_mirrors.push_back(instance);
    return 0;
}

PLAYBACK_API void playback_remove_mirror(const char* deviceId)
{
    if (!deviceId) return;
    std::lock_guard<std::mutex> lock(g_mirrorsMutex);
    for (auto it = g_mirrors.begin(); it != g_mirrors.end(); ++it) {
        if ((*it)->deviceId == deviceId) {
            g_mirrors.erase(it);
            break;
        }
    }
}

PLAYBACK_API void playback_set_mirror_volume(const char* deviceId, float volume)
{
    if (!deviceId) return;
    std::lock_guard<std::mutex> lock(g_mirrorsMutex);
    for (auto& m : g_mirrors) {
        if (m->deviceId == deviceId) {
            m->gain.store(volume, std::memory_order_relaxed);
            break;
        }
    }
}

PLAYBACK_API float playback_get_mirror_peak(const char* deviceId)
{
    if (!deviceId) return 0.0f;
    std::lock_guard<std::mutex> lock(g_mirrorsMutex);
    for (auto& m : g_mirrors) {
        if (m->deviceId == deviceId) {
            return m->peak.exchange(0.0f, std::memory_order_relaxed);
        }
    }
    return 0.0f;
}
