import 'dart:ffi' as ffi;
import 'dart:io';
import 'package:ffi/ffi.dart';
import 'package:flutter/foundation.dart';

// --- FFI Signature Definitions ---

typedef PlaybackInitC = ffi.Int32 Function();
typedef PlaybackInitDart = int Function();

typedef PlaybackUninitC = ffi.Void Function();
typedef PlaybackUninitDart = void Function();

typedef PlaybackPlayClipC = ffi.Int32 Function(ffi.Pointer<Utf8> filePath);
typedef PlaybackPlayClipDart = int Function(ffi.Pointer<Utf8> filePath);

typedef PlaybackStopClipC = ffi.Void Function(ffi.Int32 clipId);
typedef PlaybackStopClipDart = void Function(int clipId);

typedef PlaybackSetVolumeC = ffi.Void Function(ffi.Int32 clipId, ffi.Float volume);
typedef PlaybackSetVolumeDart = void Function(int clipId, double volume);

typedef PlaybackIsPlayingC = ffi.Int32 Function(ffi.Int32 clipId);
typedef PlaybackIsPlayingDart = int Function(int clipId);

typedef PlaybackGetDurationC = ffi.Float Function(ffi.Int32 clipId);
typedef PlaybackGetDurationDart = double Function(int clipId);

typedef PlaybackGetPositionC = ffi.Float Function(ffi.Int32 clipId);
typedef PlaybackGetPositionDart = double Function(int clipId);

typedef PlaybackSeekC = ffi.Void Function(ffi.Int32 clipId, ffi.Float positionSeconds);
typedef PlaybackSeekDart = void Function(int clipId, double positionSeconds);

typedef PlaybackStopAllC = ffi.Void Function();
typedef PlaybackStopAllDart = void Function();

typedef PlaybackSetStreamGainC = ffi.Void Function(ffi.Float gain);
typedef PlaybackSetStreamGainDart = void Function(double gain);

typedef PlaybackSetMonitorGainC = ffi.Void Function(ffi.Float gain);
typedef PlaybackSetMonitorGainDart = void Function(double gain);

typedef PlaybackSetDeviceC = ffi.Int32 Function(ffi.Pointer<Utf8> deviceName);
typedef PlaybackSetDeviceDart = int Function(ffi.Pointer<Utf8> deviceName);

typedef PlaybackGetDeviceCountC = ffi.Int32 Function();
typedef PlaybackGetDeviceCountDart = int Function();

typedef PlaybackGetDeviceNameC = ffi.Int32 Function(ffi.Int32 index, ffi.Pointer<Utf8> nameBuffer, ffi.Int32 bufferSize);
typedef PlaybackGetDeviceNameDart = int Function(int index, ffi.Pointer<Utf8> nameBuffer, int bufferSize);

typedef PlaybackGetDeviceIdC = ffi.Int32 Function(ffi.Int32 index, ffi.Pointer<Utf8> idBuffer, ffi.Int32 bufferSize);
typedef PlaybackGetDeviceIdDart = int Function(int index, ffi.Pointer<Utf8> idBuffer, int bufferSize);

typedef PlaybackGetPeakC = ffi.Float Function();
typedef PlaybackGetPeakDart = double Function();

typedef PlaybackGetRmsC = ffi.Float Function();
typedef PlaybackGetRmsDart = double Function();

typedef PlaybackGetDeviceIdByNameC = ffi.Int32 Function(ffi.Pointer<Utf8> name, ffi.Pointer<Utf8> idBuffer, ffi.Int32 bufferSize);
typedef PlaybackGetDeviceIdByNameDart = int Function(ffi.Pointer<Utf8> name, ffi.Pointer<Utf8> idBuffer, int bufferSize);

typedef PlaybackAddMirrorC = ffi.Int32 Function(ffi.Pointer<Utf8> deviceId);
typedef PlaybackAddMirrorDart = int Function(ffi.Pointer<Utf8> deviceId);

typedef PlaybackRemoveMirrorC = ffi.Void Function(ffi.Pointer<Utf8> deviceId);
typedef PlaybackRemoveMirrorDart = void Function(ffi.Pointer<Utf8> deviceId);

typedef PlaybackSetMirrorVolumeC = ffi.Void Function(ffi.Pointer<Utf8> deviceId, ffi.Float volume);
typedef PlaybackSetMirrorVolumeDart = void Function(ffi.Pointer<Utf8> deviceId, double volume);

typedef PlaybackGetMirrorPeakC = ffi.Float Function(ffi.Pointer<Utf8> deviceId);
typedef PlaybackGetMirrorPeakDart = double Function(ffi.Pointer<Utf8> deviceId);

/// A Dart wrapper around the new native C++ playback engine (miniaudio).
class PlaybackEngineFfi {
  static const String _libName = 'mic_engine.dll'; // Reusing the same DLL
  late final ffi.DynamicLibrary _dylib;

  late final PlaybackInitDart _playbackInit;
  late final PlaybackUninitDart _playbackUninit;
  late final PlaybackPlayClipDart _playbackPlayClip;
  late final PlaybackStopClipDart _playbackStopClip;
  late final PlaybackSetVolumeDart _playbackSetVolume;
  late final PlaybackIsPlayingDart _playbackIsPlaying;
  late final PlaybackGetDurationDart _playbackGetDuration;
  late final PlaybackGetPositionDart _playbackGetPosition;
  late final PlaybackSeekDart _playbackSeek;
  late final PlaybackStopAllDart _playbackStopAll;
  late final PlaybackSetStreamGainDart _playbackSetStreamGain;
  late final PlaybackSetMonitorGainDart _playbackSetMonitorGain;
  late final PlaybackSetDeviceDart _playbackSetDevice;
  late final PlaybackGetDeviceCountDart _playbackGetDeviceCount;
  late final PlaybackGetDeviceNameDart _playbackGetDeviceName;
  late final PlaybackGetDeviceIdDart _playbackGetDeviceId;
  late final PlaybackGetPeakDart _playbackGetPeak;
  late final PlaybackGetRmsDart _playbackGetRms;
  late final PlaybackGetDeviceIdByNameDart _playbackGetDeviceIdByName;
  late final PlaybackAddMirrorDart _playbackAddMirror;
  late final PlaybackRemoveMirrorDart _playbackRemoveMirror;
  late final PlaybackSetMirrorVolumeDart _playbackSetMirrorVolume;
  late final PlaybackGetMirrorPeakDart _playbackGetMirrorPeak;

  bool _isInit = false;

  PlaybackEngineFfi() {
    if (!Platform.isWindows) {
      throw UnsupportedError('Native playback engine is only supported on Windows.');
    }
    _dylib = ffi.DynamicLibrary.open(_libName);

    _playbackInit = _dylib
        .lookup<ffi.NativeFunction<PlaybackInitC>>('playback_init')
        .asFunction();

    _playbackUninit = _dylib
        .lookup<ffi.NativeFunction<PlaybackUninitC>>('playback_uninit')
        .asFunction();

    _playbackPlayClip = _dylib
        .lookup<ffi.NativeFunction<PlaybackPlayClipC>>('playback_play_clip')
        .asFunction();

    _playbackStopClip = _dylib
        .lookup<ffi.NativeFunction<PlaybackStopClipC>>('playback_stop_clip')
        .asFunction();

    _playbackSetVolume = _dylib
        .lookup<ffi.NativeFunction<PlaybackSetVolumeC>>('playback_set_volume')
        .asFunction();

    _playbackIsPlaying = _dylib
        .lookup<ffi.NativeFunction<PlaybackIsPlayingC>>('playback_is_playing')
        .asFunction();

    _playbackGetDuration = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetDurationC>>('playback_get_duration')
        .asFunction();

    _playbackGetPosition = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetPositionC>>('playback_get_position')
        .asFunction();

    _playbackSeek = _dylib
        .lookup<ffi.NativeFunction<PlaybackSeekC>>('playback_seek')
        .asFunction();

    _playbackStopAll = _dylib
        .lookup<ffi.NativeFunction<PlaybackStopAllC>>('playback_stop_all')
        .asFunction();

    _playbackSetStreamGain = _dylib
        .lookup<ffi.NativeFunction<PlaybackSetStreamGainC>>('playback_set_stream_gain')
        .asFunction();

    _playbackSetMonitorGain = _dylib
        .lookup<ffi.NativeFunction<PlaybackSetMonitorGainC>>('playback_set_monitor_gain')
        .asFunction();

    _playbackSetDevice = _dylib
        .lookup<ffi.NativeFunction<PlaybackSetDeviceC>>('playback_set_device')
        .asFunction();

    _playbackGetDeviceCount = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetDeviceCountC>>('playback_get_device_count')
        .asFunction();

    _playbackGetDeviceName = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetDeviceNameC>>('playback_get_device_name')
        .asFunction();

    _playbackGetDeviceId = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetDeviceIdC>>('playback_get_device_id')
        .asFunction();

    _playbackGetPeak = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetPeakC>>('playback_get_peak')
        .asFunction();

    _playbackGetRms = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetRmsC>>('playback_get_rms')
        .asFunction();

    _playbackGetDeviceIdByName = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetDeviceIdByNameC>>('playback_get_device_id_by_name')
        .asFunction();

    _playbackAddMirror = _dylib
        .lookup<ffi.NativeFunction<PlaybackAddMirrorC>>('playback_add_mirror')
        .asFunction();

    _playbackRemoveMirror = _dylib
        .lookup<ffi.NativeFunction<PlaybackRemoveMirrorC>>('playback_remove_mirror')
        .asFunction();

    _playbackSetMirrorVolume = _dylib
        .lookup<ffi.NativeFunction<PlaybackSetMirrorVolumeC>>('playback_set_mirror_volume')
        .asFunction();

    _playbackGetMirrorPeak = _dylib
        .lookup<ffi.NativeFunction<PlaybackGetMirrorPeakC>>('playback_get_mirror_peak')
        .asFunction();
  }

  void init() {
    if (!_isInit) {
      final res = _playbackInit();
      if (res == 0) {
        _isInit = true;
      } else {
        debugPrint('PlaybackEngineFfi: Failed to initialize! error=$res');
      }
    }
  }

  void destroy() {
    if (_isInit) {
      _playbackUninit();
      _isInit = false;
    }
  }

  /// Plays a clip and returns its ID
  int playClip(String filePath) {
    init();
    debugPrint('PlaybackEngineFfi: playClip path="$filePath"');
    final pathPtr = filePath.toNativeUtf8();
    final id = _playbackPlayClip(pathPtr);
    malloc.free(pathPtr);
    debugPrint('PlaybackEngineFfi: playClip returned ID: $id');
    return id;
  }

  void stopClip(int id) {
    if (id >= 0) _playbackStopClip(id);
  }

  void setVolume(int id, double volume) {
    if (id >= 0) _playbackSetVolume(id, volume);
  }

  bool isPlaying(int id) {
    if (id < 0) return false;
    return _playbackIsPlaying(id) == 1;
  }

  Duration getDuration(int id) {
    if (id < 0) return Duration.zero;
    final sec = _playbackGetDuration(id);
    return Duration(milliseconds: (sec * 1000).toInt());
  }

  Duration getPosition(int id) {
    if (id < 0) return Duration.zero;
    final sec = _playbackGetPosition(id);
    return Duration(milliseconds: (sec * 1000).toInt());
  }

  void seek(int id, Duration position) {
    if (id >= 0) {
      _playbackSeek(id, position.inMilliseconds / 1000.0);
    }
  }

  void stopAll() {
    _playbackStopAll();
  }

  void setStreamGain(double gain) {
    _playbackSetStreamGain(gain);
  }

  void setMonitorGain(double gain) {
    _playbackSetMonitorGain(gain);
  }

  void setOutputDevice(String? name) {
    if (!_isInit) init();
    final namePtr = name?.toNativeUtf8() ?? ffi.Pointer.fromAddress(0).cast<Utf8>();
    _playbackSetDevice(namePtr);
    if (namePtr.address != 0) malloc.free(namePtr);
  }

  /// Returns list of {name, id} maps for all playback devices
  List<Map<String, String>> getOutputDevices() {
    final count = _playbackGetDeviceCount();
    final devices = <Map<String, String>>[];
    const bufSize = 512;
    final nameBuf = calloc<ffi.Uint8>(bufSize).cast<Utf8>();
    final idBuf = calloc<ffi.Uint8>(bufSize).cast<Utf8>();

    for (int i = 0; i < count; i++) {
      final nameRes = _playbackGetDeviceName(i, nameBuf, bufSize);
      final idRes = _playbackGetDeviceId(i, idBuf, bufSize);
      if (nameRes == 0 && idRes == 0) {
        devices.add({
          'name': nameBuf.toDartString(),
          'id': idBuf.toDartString(),
        });
      }
    }

    calloc.free(nameBuf);
    calloc.free(idBuf);
    return devices;
  }

  double getPeak() {
    if (!_isInit) return 0.0;
    return _playbackGetPeak();
  }

  double getRms() {
    if (!_isInit) return 0.0;
    return _playbackGetRms();
  }

  String? getDeviceIdByName(String name) {
    if (!_isInit) return null;
    final namePtr = name.toNativeUtf8();
    const bufSize = 512;
    final idBuf = calloc<ffi.Uint8>(bufSize).cast<Utf8>();
    try {
      final res = _playbackGetDeviceIdByName(namePtr, idBuf, bufSize);
      if (res >= 0) {
        return idBuf.toDartString();
      }
      return null;
    } finally {
      malloc.free(namePtr);
      calloc.free(idBuf);
    }
  }

  int addMirror(String deviceId) {
    if (!_isInit) init();
    final idPtr = deviceId.toNativeUtf8();
    try {
      return _playbackAddMirror(idPtr);
    } finally {
      malloc.free(idPtr);
    }
  }

  void removeMirror(String deviceId) {
    if (!_isInit) return;
    final idPtr = deviceId.toNativeUtf8();
    try {
      _playbackRemoveMirror(idPtr);
    } finally {
      malloc.free(idPtr);
    }
  }

  void setMirrorVolume(String deviceId, double volume) {
    if (!_isInit) return;
    final idPtr = deviceId.toNativeUtf8();
    try {
      _playbackSetMirrorVolume(idPtr, volume);
    } finally {
      malloc.free(idPtr);
    }
  }

  double getMirrorPeak(String deviceId) {
    if (!_isInit) return 0.0;
    final idPtr = deviceId.toNativeUtf8();
    try {
      return _playbackGetMirrorPeak(idPtr);
    } finally {
      malloc.free(idPtr);
    }
  }
}
