import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../models/audio_settings.dart';
import '../services/virtual_audio_cable_service.dart';
import '../services/mic_engine_service.dart';
import '../services/cloud_sync_service.dart';
import '../services/obs_integration_service.dart';
import 'soundboard_providers.dart' show storageServiceProvider, clipsProvider;
import 'audio_providers.dart' show audioEngineProvider, micEngineProvider, masterVolumeProvider, monitorVolumeProvider, systemInputDevicesProvider, systemPlaybackDevicesProvider, MicRoutingStatus;
import 'window_mode_providers.dart' show miniModeOpacityProvider;

// Audio settings
final audioSettingsProvider =
    StateNotifierProvider<AudioSettingsNotifier, AudioSettings>((ref) {
  return AudioSettingsNotifier(ref);
});

class AudioSettingsNotifier extends StateNotifier<AudioSettings> {
  final Ref _ref;

  AudioSettingsNotifier(this._ref) : super(AudioSettings()) {
    // Re-apply routing whenever system devices are updated (e.g. after refresh)
    _ref.listen(systemInputDevicesProvider, (_, __) => _applyAudioRouting(state));
    _ref.listen(systemPlaybackDevicesProvider, (_, __) => _applyAudioRouting(state));
    
    final engine = _ref.read(audioEngineProvider);
    engine.audioDevicesStream.listen((devices) {
      if (devices.isNotEmpty) {
        _applyAudioRouting(state);
      }
    });
  }

  Future<void> loadSettings() async {
    final storage = _ref.read(storageServiceProvider);
    state = await storage.loadSettings();
    // Restore saved values to their providers
    _ref.read(miniModeOpacityProvider.notifier).state = state.miniPlayerOpacity;
    _ref.read(masterVolumeProvider.notifier).state = state.masterVolume;
    _ref.read(monitorVolumeProvider.notifier).state = state.monitorVolume;
    // Apply saved volumes to engine
    final engine = _ref.read(audioEngineProvider);
    engine.setStreamVolume(state.masterVolume * 100);
    engine.setMonitorVolume(state.monitorVolume * 100);
    _applyAudioRouting(state);

    // Restore last played clip if exists
    if (state.lastPlayedClipId != null) {
      try {
        final clips = _ref.read(clipsProvider);
        final clip = clips.firstWhere((c) => c.id == state.lastPlayedClipId);
        // Do not await this, let it load in background for faster UI startup
        engine.restorePlaybackState(clip, state.lastPlayedPositionMs);
      } catch (_) {
        // Clip might have been deleted
      }
    }
  }

  Future<void> updateSettings(AudioSettings settings) async {
    state = settings;

    final storage = _ref.read(storageServiceProvider);
    await storage.saveSettings(settings);

    // Always re-apply routing whenever settings change
    _applyAudioRouting(state);
  }

  /// Lightweight autosave for playback position to avoid heavy I/O on exit
  Future<void> autosavePosition(int positionMs) async {
    if (state.lastPlayedPositionMs == positionMs) return;
    
    final updated = state.copyWith(lastPlayedPositionMs: positionMs);
    state = updated;
    
    // Persist to disk in background
    final storage = _ref.read(storageServiceProvider);
    await storage.saveSettings(updated);
  }

  /// Audio routing architecture:
  ///
  /// The playback engine outputs to the user's HEADPHONES (what they hear).
  /// The MixRingBuffer captures raw clip audio BEFORE headphone gain.
  /// The mic engine reads from MixRingBuffer + real mic → outputs to VB-Cable.
  /// Discord picks up VB-Cable as its mic input = voice + clips mixed.
  ///
  /// Step 1: Headphones — where YOU hear clips
  /// Step 2: Mic Injection — mic + clips → VB-Cable (Discord)
  /// Step 3: Volumes
  /// Step 4: Audio Mirror — extra headsets hear all PC audio
  void _applyAudioRouting(AudioSettings s) {
    final engine = _ref.read(audioEngineProvider);

    // --- Step 1: Headphones — route clip playback to user's selected headphones ---
    // The playback engine's device callback also writes raw audio to the
    // MixRingBuffer for mic injection, so Discord gets clips automatically.
    if (s.selectedMonitorDeviceId != null && s.selectedMonitorDeviceId!.isNotEmpty) {
      engine.setMonitorDeviceById(s.selectedMonitorDeviceId!);
    }
    // If no headphone selected, the engine uses the system default (set at init)

    // Monitor volume = what the user hears locally in headphones
    engine.setMonitorVolume(s.monitorVolume * 100);

    // --- Step 2: Mic Injection (Mic + Clips → VB-Cable for Discord) ---
    final micEngine = _ref.read(micEngineProvider);
    final playbackDevicesAsync = _ref.read(systemPlaybackDevicesProvider);

    if (s.micInjectionEnabled) {
      String? vcOutputName;
      
      // Search the actual system playback devices for a virtual cable
      if (playbackDevicesAsync is AsyncData<List<NativeAudioDevice>>) {
        final playbackDevices = playbackDevicesAsync.value;
        
        final cableKeywords = ['vb-audio', 'cable input', 'virtual cable', 'line 1', 'voicemeeter input'];
        for (final device in playbackDevices) {
          final lower = device.name.toLowerCase();
          if (cableKeywords.any((k) => lower.contains(k))) {
            vcOutputName = device.name;
            break;
          }
        }
      }

      if (vcOutputName != null) {
        final captureDevice = s.selectedInputDeviceId;
        debugPrint('AUDIO_ROUTING: Mic injection — capture="$captureDevice" → vcOutput="$vcOutputName"');
        micEngine.start(
          captureDeviceName: captureDevice,
          monitorDeviceName: null,
          vcOutputDeviceName: vcOutputName,
        );
      } else {
        debugPrint('AUDIO_ROUTING: Mic injection enabled but no VB-Cable found in system devices');
      }
    } else {
      micEngine.stop();
    }

    // --- Step 3: Volumes ---
    // Stream volume = what Discord hears via in-process mixing (MixRingBuffer gain)
    engine.setStreamVolume(s.masterVolume * 100);

    // --- Step 4: Audio Mirror — extra headsets hear ALL PC audio ---
    engine.setExtraMonitorDevices(s.extraMonitorDeviceIds).then((_) {
      for (final deviceId in s.extraMonitorDeviceIds) {
        final vol = s.extraMonitorVolumes[deviceId] ?? 1.0;
        engine.setMirrorVolume(deviceId, vol);
      }
    });
  }



  void toggleMicInjection(bool enabled) {
    state = state.copyWith(micInjectionEnabled: enabled);
  }

  void toggleNormalization(bool enabled) {
    state = state.copyWith(normalizationEnabled: enabled);
  }
}

// Virtual Audio Cable
final virtualCableServiceProvider = Provider<VirtualAudioCableService>((ref) {
  final engine = ref.watch(audioEngineProvider);
  final service = VirtualAudioCableService(engine);
  ref.onDispose(() => service.dispose());
  return service;
});

final micRoutingStatusProvider = Provider<MicRoutingStatus>((ref) {
  final s = ref.watch(audioSettingsProvider);
  if (!s.micInjectionEnabled) return MicRoutingStatus.stopped;

  final inputs = ref.watch(systemInputDevicesProvider);
  final playbacks = ref.watch(systemPlaybackDevicesProvider);

  if (inputs.isLoading || playbacks.isLoading) return MicRoutingStatus.searching;

  // Check if mic exists
  final micId = s.selectedInputDeviceId;
  final micExists = inputs.valueOrNull?.any((d) => d.name == micId) ?? false;
  
  if (!micExists && micId != null && micId.isNotEmpty) return MicRoutingStatus.searching;

  // Check if cable exists
  final playbackDevices = playbacks.valueOrNull ?? [];
  final cableKeywords = ['vb-audio', 'cable input', 'virtual cable', 'line 1', 'voicemeeter input'];
  final cableExists = playbackDevices.any((d) => 
    cableKeywords.any((k) => d.name.toLowerCase().contains(k)));

  if (!cableExists) return MicRoutingStatus.missingCable;

  // Finally check engine state
  final micEngine = ref.watch(micEngineProvider);
  return micEngine.isRunning ? MicRoutingStatus.active : MicRoutingStatus.error;
});

final virtualCableInitializedProvider = FutureProvider<bool>((ref) async {
  final service = ref.watch(virtualCableServiceProvider);
  await service.initialize();
  return service.isInitialized;
});

// Cloud Sync
final cloudSyncServiceProvider = Provider<CloudSyncService>((ref) {
  final service = CloudSyncService();
  ref.onDispose(() => service.dispose());
  return service;
});

final cloudSyncConnectedProvider = StateProvider<bool>((ref) => false);

// OBS Integration
final obsServiceProvider = Provider<OBSIntegrationService>((ref) {
  final service = OBSIntegrationService();
  ref.onDispose(() => service.dispose());
  return service;
});

final obsConnectedProvider = StateProvider<bool>((ref) => false);
