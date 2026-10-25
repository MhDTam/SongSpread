#ifndef PLAYBACK_ENGINE_H
#define PLAYBACK_ENGINE_H

#ifdef MIC_ENGINE_EXPORTS
#define PLAYBACK_API __declspec(dllexport)
#else
#define PLAYBACK_API __declspec(dllimport)
#endif

#ifdef __cplusplus
extern "C" {
#endif

// Initialize the playback engine (standalone — creates its own WASAPI context)
PLAYBACK_API int playback_init();

// Initialize the playback engine with a shared ma_context from mic_engine.
// This avoids creating two separate WASAPI sessions on the same hardware.
// Call this INSTEAD of playback_init() when mic_engine is available.
struct ma_context;
PLAYBACK_API int playback_init_with_context(ma_context* sharedCtx);

// Uninitialize the playback engine
PLAYBACK_API void playback_uninit();

// Load & play a clip. Returns an ID >= 0, or -1 on error.
PLAYBACK_API int playback_play_clip(const char* filePath);

// Stop a currently playing clip
PLAYBACK_API void playback_stop_clip(int clipId);

// Set volume of a clip (0.0 to 1.0)
PLAYBACK_API void playback_set_volume(int clipId, float volume);

// Check if a clip is currently playing
PLAYBACK_API int playback_is_playing(int clipId);

// Get duration in seconds
PLAYBACK_API float playback_get_duration(int clipId);

// Get current position in seconds
PLAYBACK_API float playback_get_position(int clipId);

// Seek to a position in seconds
PLAYBACK_API void playback_seek(int clipId, float positionSeconds);

// Stop all clips
PLAYBACK_API void playback_stop_all();

// Real-time audio metering (Peak and RMS)
PLAYBACK_API float playback_get_peak();
PLAYBACK_API float playback_get_rms();

// Set the stream gain (volume for IPC/APO mic injection, 0.0 to 1.0+)
PLAYBACK_API void playback_set_stream_gain(float gain);

// Set the monitor gain (volume for local headphone output, 0.0 to 1.0)
// This is applied AFTER ring buffer capture, so it doesn't affect Discord.
PLAYBACK_API void playback_set_monitor_gain(float gain);

// Device enumeration
PLAYBACK_API int playback_get_device_count();
PLAYBACK_API int playback_get_device_name(int index, char* nameBuffer, int bufferSize);
PLAYBACK_API int playback_get_device_id(int index, char* idBuffer, int bufferSize);
PLAYBACK_API int playback_set_device(const char* deviceName);
PLAYBACK_API int playback_get_device_id_by_name(const char* name, char* idBuffer, int bufferSize);

// Audio Mirroring (Extra Headsets)
PLAYBACK_API int playback_add_mirror(const char* deviceId);
PLAYBACK_API void playback_remove_mirror(const char* deviceId);
PLAYBACK_API void playback_set_mirror_volume(const char* deviceId, float volume);
PLAYBACK_API float playback_get_mirror_peak(const char* deviceId);

#ifdef __cplusplus
}

// C++ only: Get the in-process mix ring buffer for mic injection.
// Defined in playback_engine.cpp, consumed by mic_engine.cpp.
class MixRingBuffer;
MixRingBuffer* playback_get_mix_ring_buffer();
float playback_get_stream_gain();

#endif

#endif // PLAYBACK_ENGINE_H
