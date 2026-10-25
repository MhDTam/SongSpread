import 'dart:convert';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../models/global_hotkeys.dart';
import '../services/audio_engine_service.dart';
import '../services/hotkey_service.dart';
import 'audio_providers.dart';
import 'soundboard_providers.dart';
import 'settings_providers.dart';

final hotkeyServiceProvider = Provider<HotkeyService>((ref) {
  final service = HotkeyService(
    onHotkeyTriggered: (clipId) {
      final clips = ref.read(clipsProvider);
      try {
        final clip = clips.firstWhere((c) => c.id == clipId);
        final engine = ref.read(audioEngineProvider);
        final settings = ref.read(audioSettingsProvider);
        engine.play(clip, volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
      } catch (_) {}
    },
    onMediaActionTriggered: (action) {
      final engine = ref.read(audioEngineProvider);
      final settingsNotifier = ref.read(audioSettingsProvider.notifier);
      final settings = ref.read(audioSettingsProvider);
      final clips = ref.read(filteredClipsProvider);
      
      switch (action) {
        case MediaAction.playPause:
          if (engine.status == PlaybackStatus.playing && engine.currentClip != null) {
            engine.pause();
          } else if (engine.status == PlaybackStatus.paused && engine.currentClip != null) {
            engine.resume();
          } else if (clips.isNotEmpty) {
            // Nothing is playing and we aren't paused on a clip. Start the first one.
            engine.play(clips.first, volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
          }
          break;
        case MediaAction.next:
          if (clips.isEmpty) return;
          if (engine.currentClip == null) {
            engine.play(clips.first, volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
          } else {
            final idx = clips.indexOf(engine.currentClip!);
            if (idx >= 0 && idx < clips.length - 1) {
              engine.play(clips[idx+1], volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
            } else if (idx == clips.length - 1) {
              engine.play(clips.first, volume: settings.masterVolume, monitorVolume: settings.monitorVolume); // loop to start
            }
          }
          break;
        case MediaAction.prev:
          if (clips.isEmpty) return;
          if (engine.currentClip == null) {
            engine.play(clips.last, volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
          } else {
            final idx = clips.indexOf(engine.currentClip!);
            if (idx > 0) {
              engine.play(clips[idx-1], volume: settings.masterVolume, monitorVolume: settings.monitorVolume);
            } else if (idx == 0) {
              engine.play(clips.last, volume: settings.masterVolume, monitorVolume: settings.monitorVolume); // loop to end
            }
          }
          break;
        case MediaAction.streamVolUp:
          final currentVol = ref.read(monitorVolumeProvider);
          final nV = (currentVol + 0.1).clamp(0.0, 1.0);
          ref.read(monitorVolumeProvider.notifier).state = nV;
          settingsNotifier.updateSettings(settings.copyWith(monitorVolume: nV));
          engine.setMonitorVolume(nV);
          break;
        case MediaAction.streamVolDown:
          final currentVol = ref.read(monitorVolumeProvider);
          final nV = (currentVol - 0.1).clamp(0.0, 1.0);
          ref.read(monitorVolumeProvider.notifier).state = nV;
          settingsNotifier.updateSettings(settings.copyWith(monitorVolume: nV));
          engine.setMonitorVolume(nV);
          break;
        case MediaAction.masterVolUp:
          final currentVol = ref.read(masterVolumeProvider);
          final nV = (currentVol + 0.1).clamp(0.0, 1.0);
          ref.read(masterVolumeProvider.notifier).state = nV;
          engine.setVolume(nV);
          settingsNotifier.updateSettings(settings.copyWith(masterVolume: nV));
          break;
        case MediaAction.masterVolDown:
          final currentVol = ref.read(masterVolumeProvider);
          final nV = (currentVol - 0.1).clamp(0.0, 1.0);
          ref.read(masterVolumeProvider.notifier).state = nV;
          engine.setVolume(nV);
          settingsNotifier.updateSettings(settings.copyWith(masterVolume: nV));
          break;
      }
    },
  );
  ref.onDispose(() => service.dispose());
  return service;
});

final globalHotkeysProvider = StateNotifierProvider<GlobalHotkeysNotifier, GlobalHotkeys>((ref) {
  return GlobalHotkeysNotifier(ref);
});

class GlobalHotkeysNotifier extends StateNotifier<GlobalHotkeys> {
  static const _prefsKey = 'global_hotkeys_v1';
  final Ref ref;

  GlobalHotkeysNotifier(this.ref) : super(const GlobalHotkeys()) {
    _load();
  }

  Future<void> _load() async {
    final prefs = await SharedPreferences.getInstance();
    final jsonStr = prefs.getString(_prefsKey);
    if (jsonStr != null) {
      try {
        final decoded = json.decode(jsonStr);
        final loaded = GlobalHotkeys.fromJson(decoded);
        state = loaded;
        _registerAll(loaded);
      } catch (_) {}
    }
  }

  Future<void> updateHotkeys(GlobalHotkeys newHotkeys) async {
    state = newHotkeys;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString(_prefsKey, json.encode(newHotkeys.toJson()));
    await _registerAll(newHotkeys);
  }

  Future<void> _registerAll(GlobalHotkeys keys) async {
    final svc = ref.read(hotkeyServiceProvider);
    if (keys.playPause != null) {
      await svc.registerMediaAction(MediaAction.playPause, keys.playPause!);
    }
    if (keys.nextClip != null) {
      await svc.registerMediaAction(MediaAction.next, keys.nextClip!);
    }
    if (keys.previousClip != null) {
      await svc.registerMediaAction(MediaAction.prev, keys.previousClip!);
    }
    if (keys.monitorVolumeUp != null) {
      await svc.registerMediaAction(MediaAction.streamVolUp, keys.monitorVolumeUp!);
    }
    if (keys.monitorVolumeDown != null) {
      await svc.registerMediaAction(MediaAction.streamVolDown, keys.monitorVolumeDown!);
    }
    if (keys.masterVolumeUp != null) {
      await svc.registerMediaAction(MediaAction.masterVolUp, keys.masterVolumeUp!);
    }
    if (keys.masterVolumeDown != null) {
      await svc.registerMediaAction(MediaAction.masterVolDown, keys.masterVolumeDown!);
    }
  }
}

final hotkeyBindingsProvider =
    StateProvider<Map<String, HotkeyBinding>>((ref) {
  return ref.watch(hotkeyServiceProvider).bindings;
});
