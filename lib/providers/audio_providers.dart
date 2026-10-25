import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../services/audio_engine_service.dart';
import '../services/mic_engine_service.dart';
import '../models/sound_clip.dart';

enum MicRoutingStatus {
  stopped,
  searching,
  missingCable,
  active,
  error
}

// Audio Engine singleton provider
final audioEngineProvider = Provider<AudioEngineService>((ref) {
  final engine = AudioEngineService();
  ref.onDispose(() => engine.dispose());
  return engine;
});

// Native Mic Engine singleton provider (WASAPI via miniaudio)
final micEngineProvider = Provider<MicEngineService>((ref) {
  final service = MicEngineService();
  service.initialize();
  ref.onDispose(() => service.dispose());
  return service;
});

// Mic peak level stream (0.0–1.0, ~30fps)
final micPeakProvider = StreamProvider<double>((ref) {
  return ref.watch(micEngineProvider).peakStream;
});

// Playback peak level stream (0.0–1.0, ~30fps)
final playbackPeakProvider = StreamProvider<double>((ref) {
  return ref.watch(audioEngineProvider).peakStream;
});

// Per-mirror peak level stream
final mirrorPeakProvider = StreamProvider.family<double, String>((ref, deviceId) {
  return ref.watch(audioEngineProvider).getMirrorPeakStream(deviceId);
});

// Mic running status stream
final micRunningProvider = StreamProvider<bool>((ref) {
  return ref.watch(micEngineProvider).runningStream;
});

// Playback status stream
final playbackStatusProvider = StreamProvider<PlaybackStatus>((ref) {
  final engine = ref.watch(audioEngineProvider);
  return engine.statusStream;
});

// Current position stream
final positionProvider = StreamProvider<Duration>((ref) {
  final engine = ref.watch(audioEngineProvider);
  return engine.positionStream;
});

// Current duration stream
final durationProvider = StreamProvider<Duration>((ref) {
  final engine = ref.watch(audioEngineProvider);
  return engine.durationStream;
});

// Currently playing clip
final currentClipProvider = StreamProvider<SoundClip?>((ref) {
  final engine = ref.watch(audioEngineProvider);
  return engine.currentClipStream;
});

// Volume state
final masterVolumeProvider = StateProvider<double>((ref) => 0.8);
final monitorVolumeProvider = StateProvider<double>((ref) => 0.8);

// Loop mode
final loopModeProvider = StateProvider<LoopMode>((ref) => LoopMode.off);

// Playback mode
final playbackModeProvider = StateProvider<PlaybackMode>((ref) => PlaybackMode.interrupt);

// Is playing derived
final isPlayingProvider = Provider<bool>((ref) {
  final status = ref.watch(playbackStatusProvider);
  return status.valueOrNull == PlaybackStatus.playing;
});

// System Input Devices stream (directly from miniaudio for exact name matching)
final systemInputDevicesProvider = FutureProvider<List<NativeAudioDevice>>((ref) async {
  final micEngine = ref.read(micEngineProvider);
  final devices = micEngine.getDevices().capture;
  return [
    NativeAudioDevice(name: '(Default Device)', id: 'Default', isDefault: true),
    ...devices,
  ];
});

final systemPlaybackDevicesProvider = FutureProvider<List<NativeAudioDevice>>((ref) async {
  final micEngine = ref.read(micEngineProvider);
  final devices = micEngine.getDevices().playback;
  return [
    NativeAudioDevice(name: '(Default Device)', id: 'Default', isDefault: true),
    ...devices,
  ];
});
