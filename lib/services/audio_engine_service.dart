import 'dart:async';
import '../models/sound_clip.dart';
import 'playback_engine_ffi.dart';

enum PlaybackStatus { idle, playing, paused }
enum LoopMode { off, single }
enum PlaybackMode { interrupt, overlap }

/// Helper class for audio devices, compatible with media_kit's API used elsewhere
class AudioDevice {
  final String id;
  final String label;
  const AudioDevice(this.id, this.label);
  
  // Compatibility getters for legacy code
  String get name => label;
  String get description => label;
}

class AudioEngineService {
  late final PlaybackEngineFfi _ffiEngine;
  int _currentFfiId = -1;
  SoundClip? _currentClip;
  Timer? _trimEndTimer;
  Timer? _pollingTimer;

  // ─────────────────────────────────────────────────────────
  // AUDIO MIRROR — Capture and play to extra headsets
  // ─────────────────────────────────────────────────────────
  final Set<String> _activeMirrorIds = {};
  final Map<String, StreamController<double>> _mirrorPeakControllers = {};

  Stream<double> getMirrorPeakStream(String deviceId) {
    return _mirrorPeakControllers.putIfAbsent(deviceId, () => StreamController<double>.broadcast()).stream;
  }

  LoopMode _loopMode = LoopMode.off;
  PlaybackMode _playbackMode = PlaybackMode.interrupt;

  final StreamController<PlaybackStatus> _statusController = StreamController<PlaybackStatus>.broadcast();
  final StreamController<Duration> _positionController = StreamController<Duration>.broadcast();
  final StreamController<Duration> _durationController = StreamController<Duration>.broadcast();
  final StreamController<SoundClip?> _currentClipController = StreamController<SoundClip?>.broadcast();
  final StreamController<double> _peakController = StreamController<double>.broadcast();
  final StreamController<double> _rmsController = StreamController<double>.broadcast();

  Stream<PlaybackStatus> get statusStream => _statusController.stream;
  Stream<Duration> get positionStream => _positionController.stream;
  Stream<Duration> get durationStream => _durationController.stream;
  Stream<SoundClip?> get currentClipStream => _currentClipController.stream;
  Stream<double> get peakStream => _peakController.stream;
  Stream<double> get rmsStream => _rmsController.stream;
  
  // Legacy stream getters for backward compatibility
  Stream<List<AudioDevice>> get audioDevicesStream => const Stream.empty();
  Stream<AudioDevice> get audioDeviceStream => const Stream.empty();

  PlaybackStatus _status = PlaybackStatus.idle;
  PlaybackStatus get status => _status;
  SoundClip? get currentClip => _currentClip;
  LoopMode get loopMode => _loopMode;
  PlaybackMode get playbackMode => _playbackMode;

  Duration _position = Duration.zero;
  Duration _duration = Duration.zero;
  Duration get position => _position;
  Duration get duration => _duration;

  AudioEngineService() {
    _ffiEngine = PlaybackEngineFfi()..init();
  }

  /// Get native output devices from the FFI engine
  List<AudioDevice> get audioDevices {
    final nativeDevices = _ffiEngine.getOutputDevices();
    return nativeDevices.map((d) => AudioDevice(d['id']!, d['name']!)).toList();
  }

  void _startPolling() {
    _pollingTimer?.cancel();
    _pollingTimer = Timer.periodic(const Duration(milliseconds: 16), (timer) {
      if (_currentFfiId >= 0) {
        final isPlaying = _ffiEngine.isPlaying(_currentFfiId);
        final pos = _ffiEngine.getPosition(_currentFfiId);
        _position = pos;
        _positionController.add(pos);

        // Handle Trim End manually
        if (_currentClip != null && _currentClip!.trimEndMs > 0) {
          if (pos.inMilliseconds >= _currentClip!.trimEndMs - 15) {
            if (_loopMode == LoopMode.single) {
              _replayCurrentClip();
            } else {
              stop();
            }
            return;
          }
        }

        // Track finished naturally
        if (!isPlaying && _position.inMilliseconds > 0) {
          if (_loopMode == LoopMode.single && _currentClip != null) {
            _replayCurrentClip();
          } else {
            _status = PlaybackStatus.idle;
            _statusController.add(_status);
            _currentFfiId = -1;
          }
        }

        // Update Metering
        _peakController.add(_ffiEngine.getPeak());
        _rmsController.add(_ffiEngine.getRms());
      }

      // Mirror Metering
      for (final id in _activeMirrorIds) {
        final peak = _ffiEngine.getMirrorPeak(id);
        _mirrorPeakControllers[id]?.add(peak);
      }
    });
  }

  // --- Volume Control ---

  void setStreamVolume(double volume) {
    _ffiEngine.setStreamGain(volume / 100.0);
  }

  void setMonitorVolume(double volume) {
    _ffiEngine.setMonitorGain(volume / 100.0);
  }

  void setVolume(double volume) {
    // Legacy generic setVolume (used by hotkeys)
    setStreamVolume(volume);
    setMonitorVolume(volume);
  }

  // --- Device Control ---

  void setOutputDevice(dynamic device) {
    if (device is String) {
      _ffiEngine.setOutputDevice(device);
    } else if (device is AudioDevice) {
      _ffiEngine.setOutputDevice(device.label);
    }
  }

  void setMonitorDeviceById(String deviceId) {
    _ffiEngine.setOutputDevice(deviceId);
  }

  // --- Playback Controls ---

  void _replayCurrentClip() async {
    if (_currentClip == null) return;
    _trimEndTimer?.cancel();
    final clip = _currentClip!;
    _ffiEngine.stopClip(_currentFfiId);
    _currentFfiId = _ffiEngine.playClip(clip.filePath);
    if (clip.trimStartMs > 0) {
      _ffiEngine.seek(_currentFfiId, Duration(milliseconds: clip.trimStartMs));
    }
  }

  Future<void> play(SoundClip clip, {double volume = 100.0, double monitorVolume = 100.0, int? seekToMs}) async {
    if (_playbackMode == PlaybackMode.interrupt) {
      stop();
    }
    
    _currentClip = clip;
    _currentClipController.add(clip);
    _status = PlaybackStatus.playing;
    _statusController.add(_status);

    _currentFfiId = _ffiEngine.playClip(clip.filePath);
    
    final startPosMs = seekToMs ?? clip.trimStartMs;
    if (startPosMs > 0) {
      seek(Duration(milliseconds: startPosMs));
    }

    _duration = _ffiEngine.getDuration(_currentFfiId);
    _durationController.add(_duration);
    
    _startPolling();
  }

  Future<void> pause() async {
    if (_status == PlaybackStatus.playing || _currentFfiId >= 0) {
      _trimEndTimer?.cancel();
      if (_currentFfiId >= 0) {
        _ffiEngine.stopClip(_currentFfiId);
        _currentFfiId = -1;
      }
      _status = PlaybackStatus.paused;
      _statusController.add(_status);
    }
  }

  Future<void> resume() async {
    if (_currentClip != null) {
      await play(_currentClip!, seekToMs: _position.inMilliseconds);
    }
  }

  Future<void> togglePlayPause() async {
    if (_status == PlaybackStatus.playing) {
      await pause();
    } else {
      await resume();
    }
  }

  Future<void> stop() async {
    _trimEndTimer?.cancel();
    if (_currentFfiId >= 0) {
      _ffiEngine.stopClip(_currentFfiId);
      _currentFfiId = -1;
    }
    _status = PlaybackStatus.idle;
    _statusController.add(_status);
    _position = Duration.zero;
    _positionController.add(Duration.zero);
  }

  void seek(Duration position) {
    if (_currentFfiId >= 0) {
      _ffiEngine.seek(_currentFfiId, position);
    }
  }

  // --- Mirroring ---

  Future<void> setExtraMonitorDevices(List<String> deviceIds) async {
    final toRemove = _activeMirrorIds.where((id) => !deviceIds.contains(id)).toList();
    for (final id in toRemove) {
      _ffiEngine.removeMirror(id);
      _activeMirrorIds.remove(id);
      _mirrorPeakControllers[id]?.close();
      _mirrorPeakControllers.remove(id);
    }

    for (final id in deviceIds) {
      if (!_activeMirrorIds.contains(id)) {
        final res = _ffiEngine.addMirror(id);
        if (res == 0) _activeMirrorIds.add(id);
      }
    }
  }

  void setMirrorVolume(String deviceId, double volume) {
    _ffiEngine.setMirrorVolume(deviceId, volume / 100.0);
  }

  // Legacy for settings providers
  void setLoopbackSource(String? deviceName) {}

  // --- State Restoration ---

  Future<void> restorePlaybackState(SoundClip clip, int positionMs) async {
    _currentClip = clip;
    _currentClipController.add(clip);
    await play(clip, seekToMs: positionMs);
    await pause();
  }

  void setLoopMode(LoopMode mode) {
    _loopMode = mode;
  }

  void setPlaybackMode(PlaybackMode mode) {
    _playbackMode = mode;
  }

  void dispose() {
    _trimEndTimer?.cancel();
    _pollingTimer?.cancel();
    _ffiEngine.destroy();
    for (final ctrl in _mirrorPeakControllers.values) {
      ctrl.close();
    }
    _statusController.close();
    _positionController.close();
    _durationController.close();
    _currentClipController.close();
    _peakController.close();
    _rmsController.close();
  }
}
