import 'dart:async';
import 'dart:convert';
import 'package:flutter/foundation.dart';
import 'mic_engine_ffi.dart';

/// A device reported by the native WASAPI engine.
class NativeAudioDevice {
  final String name;
  final String id;
  final bool isDefault;

  NativeAudioDevice({required this.name, required this.id, required this.isDefault});

  // Compatibility getters for legacy code
  String get label => name;
  String get description => name;

  factory NativeAudioDevice.fromJson(Map<String, dynamic> json) {
    return NativeAudioDevice(
      name: json['name'] as String? ?? '',
      id: json['id'] as String? ?? json['name'] as String? ?? '',
      isDefault: json['isDefault'] as bool? ?? false,
    );
  }

  @override
  String toString() => 'NativeAudioDevice($name, id=$id, default=$isDefault)';
}

/// Container for capture and playback device lists.
class NativeDeviceList {
  final List<NativeAudioDevice> capture;
  final List<NativeAudioDevice> playback;

  NativeDeviceList({required this.capture, required this.playback});
}

/// High-level service wrapping the native mic engine FFI.
///
/// Provides start/stop/volume control for mic→headphone monitoring,
/// and streams peak/RMS levels at ~30fps for UI metering.
class MicEngineService {
  MicEngineFfi? _ffi;
  Timer? _peakTimer;
  bool _disposed = false;

  String? _lastCaptureDevice;
  String? _lastMonitorDevice;
  String? _lastVcDevice;

  final _peakController = StreamController<double>.broadcast();
  final _rmsController = StreamController<double>.broadcast();
  final _runningController = StreamController<bool>.broadcast();

  /// Real-time peak amplitude (0.0–1.0), ~30fps updates.
  Stream<double> get peakStream => _peakController.stream;

  /// Real-time RMS level (0.0–1.0), ~30fps updates.
  Stream<double> get rmsStream => _rmsController.stream;

  /// Whether the mic engine is currently running.
  Stream<bool> get runningStream => _runningController.stream;

  /// Synchronous check if the engine is running.
  bool get isRunning {
    try {
      return _ffi?.isRunning() ?? false;
    } catch (_) {
      return false;
    }
  }

  /// Initialize the FFI bindings. Call once at app startup.
  /// Returns true if the DLL loaded successfully.
  bool initialize() {
    try {
      _ffi = MicEngineFfi();
      debugPrint('MIC_ENGINE: Native DLL loaded successfully');
      return true;
    } catch (e) {
      debugPrint('MIC_ENGINE: Failed to load native DLL: $e');
      _ffi = null;
      return false;
    }
  }

  /// Enumerate WASAPI capture and playback devices.
  NativeDeviceList getDevices() {
    if (_ffi == null) {
      return NativeDeviceList(capture: [], playback: []);
    }
    try {
      final jsonStr = _ffi!.getDevices();
      final data = jsonDecode(jsonStr) as Map<String, dynamic>;

      final capture = (data['capture'] as List<dynamic>?)
              ?.map((e) => NativeAudioDevice.fromJson(e as Map<String, dynamic>))
              .toList() ??
          [];
      final playback = (data['playback'] as List<dynamic>?)
              ?.map((e) => NativeAudioDevice.fromJson(e as Map<String, dynamic>))
              .toList() ??
          [];

      return NativeDeviceList(capture: capture, playback: playback);
    } catch (e) {
      debugPrint('MIC_ENGINE: Error enumerating devices: $e');
      return NativeDeviceList(capture: [], playback: []);
    }
  }

  /// Start mic monitoring.
  ///
  /// [captureDeviceName] — friendly name of the microphone
  /// [monitorDeviceName] — headphone output for self-monitoring
  /// [vcOutputDeviceName] — VB-Cable output for Discord (null to skip)
  bool start({String? captureDeviceName, String? monitorDeviceName, String? vcOutputDeviceName}) {
    if (_ffi == null) {
      debugPrint('MIC_ENGINE: Cannot start — DLL not loaded');
      return false;
    }

    // Guard to prevent restart loop: if already running with exact same devices, skip.
    if (isRunning &&
        _lastCaptureDevice == captureDeviceName &&
        _lastMonitorDevice == monitorDeviceName &&
        _lastVcDevice == vcOutputDeviceName) {
      return true; // Already running with these params
    }

    _lastCaptureDevice = captureDeviceName;
    _lastMonitorDevice = monitorDeviceName;
    _lastVcDevice = vcOutputDeviceName;

    debugPrint('MIC_ENGINE: Starting — capture="$captureDeviceName" monitor="$monitorDeviceName" vc="$vcOutputDeviceName"');
    final result = _ffi!.start(captureDeviceName, monitorDeviceName, vcOutputDeviceName);

    if (result == 0) {
      debugPrint('MIC_ENGINE: Started successfully');
      _runningController.add(true);
      _startPeakPolling();
      return true;
    } else {
      debugPrint('MIC_ENGINE: Failed to start (error=$result)');
      _runningController.add(false);
      return false;
    }
  }

  /// Stop mic monitoring.
  void stop() {
    _lastCaptureDevice = null;
    _lastMonitorDevice = null;
    _lastVcDevice = null;
    _stopPeakPolling();
    try {
      _ffi?.stop();
    } catch (e) {
      debugPrint('MIC_ENGINE: Error stopping: $e');
    }
    _runningController.add(false);
    _peakController.add(0.0);
    _rmsController.add(0.0);
  }

  /// Set monitoring volume (0.0 = mute, 1.0 = unity gain).
  void setVolume(double volume) {
    // Map 0.0–1.0 UI range to 0.0–2.0 native range (allows slight boost)
    final gain = (volume * 2.0).clamp(0.0, 2.0);
    try {
      _ffi?.setVolume(gain);
    } catch (_) {}
  }

  void _startPeakPolling() {
    _stopPeakPolling();
    // Poll at ~30fps for responsive metering
    _peakTimer = Timer.periodic(const Duration(milliseconds: 33), (_) {
      if (_disposed || _ffi == null) return;
      try {
        final peak = _ffi!.getPeak();
        final rms = _ffi!.getRms();
        _peakController.add(peak.clamp(0.0, 1.0));
        _rmsController.add(rms.clamp(0.0, 1.0));
      } catch (_) {}
    });
  }

  void _stopPeakPolling() {
    _peakTimer?.cancel();
    _peakTimer = null;
  }

  void dispose() {
    _disposed = true;
    stop();
    _peakController.close();
    _rmsController.close();
    _runningController.close();
  }
}
