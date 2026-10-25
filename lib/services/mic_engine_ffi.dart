import 'dart:ffi';
import 'dart:io';
import 'package:ffi/ffi.dart';

/// Low-level FFI bindings to mic_engine.dll (miniaudio WASAPI duplex engine).
class MicEngineFfi {
  late final DynamicLibrary _lib;

  // Native function signatures
  late final int Function(Pointer<Utf8> outBuf, int bufLen) _getDevices;
  late final int Function(Pointer<Utf8> captureDeviceName, Pointer<Utf8> monitorDeviceName, Pointer<Utf8> vcOutputDeviceName, int bufferFrames) _start;
  late final void Function() _stop;
  late final void Function(double gain) _setVolume;
  late final double Function() _getPeak;
  late final double Function() _getRms;
  late final int Function() _isRunning;

  MicEngineFfi() {
    // Resolve the DLL path — it lives next to the executable
    final exeDir = File(Platform.resolvedExecutable).parent.path;
    final dllPath = '$exeDir\\mic_engine.dll';

    _lib = DynamicLibrary.open(dllPath);

    _getDevices = _lib
        .lookupFunction<
            Int32 Function(Pointer<Utf8>, Int32),
            int Function(Pointer<Utf8>, int)>('mic_engine_get_devices');

    _start = _lib
        .lookupFunction<
            Int32 Function(Pointer<Utf8>, Pointer<Utf8>, Pointer<Utf8>, Int32),
            int Function(Pointer<Utf8>, Pointer<Utf8>, Pointer<Utf8>, int)>('mic_engine_start');

    _stop = _lib
        .lookupFunction<Void Function(), void Function()>('mic_engine_stop');

    _setVolume = _lib
        .lookupFunction<Void Function(Float), void Function(double)>('mic_engine_set_volume');

    _getPeak = _lib
        .lookupFunction<Float Function(), double Function()>('mic_engine_get_peak');

    _getRms = _lib
        .lookupFunction<Float Function(), double Function()>('mic_engine_get_rms');

    _isRunning = _lib
        .lookupFunction<Int32 Function(), int Function()>('mic_engine_is_running');
  }

  /// Enumerate WASAPI capture and playback devices.
  /// Returns a JSON string with device info.
  String getDevices() {
    // Allocate a generous buffer for device JSON
    const bufSize = 16384;
    final buf = calloc<Uint8>(bufSize).cast<Utf8>();
    try {
      final result = _getDevices(buf, bufSize);
      if (result < 0) {
        return '{"capture":[],"playback":[]}';
      }
      return buf.toDartString(length: result);
    } finally {
      calloc.free(buf);
    }
  }

  /// Start mic monitoring.
  /// [captureDeviceName] — mic input device
  /// [monitorDeviceName] — headphone output for self-monitoring
  /// [vcOutputDeviceName] — VB-Cable output for Discord (null to skip)
  /// Returns 0 on success, negative on error.
  int start(String? captureDeviceName, String? monitorDeviceName, String? vcOutputDeviceName, {int bufferFrames = 64}) {
    final capturePtr = (captureDeviceName ?? '').toNativeUtf8();
    final monitorPtr = (monitorDeviceName ?? '').toNativeUtf8();
    final vcPtr = (vcOutputDeviceName ?? '').toNativeUtf8();
    try {
      return _start(capturePtr, monitorPtr, vcPtr, bufferFrames);
    } finally {
      calloc.free(capturePtr);
      calloc.free(monitorPtr);
      calloc.free(vcPtr);
    }
  }

  /// Stop the duplex stream.
  void stop() => _stop();

  /// Set monitoring gain (0.0–2.0).
  void setVolume(double gain) => _setVolume(gain);

  /// Read current peak (0.0–1.0). Resets after read.
  double getPeak() => _getPeak();

  /// Read current RMS (0.0–1.0).
  double getRms() => _getRms();

  /// Check if the stream is running.
  bool isRunning() => _isRunning() != 0;
}
