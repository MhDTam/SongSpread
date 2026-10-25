import 'dart:async';
import 'dart:io';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:flutter/services.dart';
import 'package:flutter/foundation.dart';

class HotkeyBinding {
  final String clipId;
  final HotKey hotKey;
  final String label;

  HotkeyBinding({
    required this.clipId,
    required this.hotKey,
    required this.label,
  });
}

enum MediaAction { playPause, next, prev, streamVolUp, streamVolDown, masterVolUp, masterVolDown }

class HotkeyService {
  final Map<String, HotkeyBinding> _bindings = {};
  final Map<MediaAction, HotKey> _mediaBindings = {};
  final void Function(String clipId)? onHotkeyTriggered;
  final void Function(MediaAction action)? onMediaActionTriggered;

  // Custom mapping for Windows VK codes to bypass uni_platform bug
  int? _getWindowsVkCode(LogicalKeyboardKey key) {
    if (key == LogicalKeyboardKey.mediaPlayPause) return 0xB3;
    if (key == LogicalKeyboardKey.mediaTrackNext) return 0xB0;
    if (key == LogicalKeyboardKey.mediaTrackPrevious) return 0xB1;
    if (key == LogicalKeyboardKey.mediaStop) return 0xB2;
    
    // Numpad
    if (key == LogicalKeyboardKey.numpad0) return 0x60;
    if (key == LogicalKeyboardKey.numpad1) return 0x61;
    if (key == LogicalKeyboardKey.numpad2) return 0x62;
    if (key == LogicalKeyboardKey.numpad3) return 0x63;
    if (key == LogicalKeyboardKey.numpad4) return 0x64;
    if (key == LogicalKeyboardKey.numpad5) return 0x65;
    if (key == LogicalKeyboardKey.numpad6) return 0x66;
    if (key == LogicalKeyboardKey.numpad7) return 0x67;
    if (key == LogicalKeyboardKey.numpad8) return 0x68;
    if (key == LogicalKeyboardKey.numpad9) return 0x69;
    
    // Basic A-Z
    if (key.keyId >= LogicalKeyboardKey.keyA.keyId && key.keyId <= LogicalKeyboardKey.keyZ.keyId) {
      return (key.keyId - 0x61) + 0x41; // A-Z are 0x41-0x5A
    }
    // Basic 0-9
    if (key.keyId >= LogicalKeyboardKey.digit0.keyId && key.keyId <= LogicalKeyboardKey.digit9.keyId) {
      return (key.keyId - LogicalKeyboardKey.digit0.keyId) + 0x30;
    }
    // F1-F24
    if (key.keyId >= LogicalKeyboardKey.f1.keyId && key.keyId <= LogicalKeyboardKey.f24.keyId) {
      return (key.keyId - LogicalKeyboardKey.f1.keyId) + 0x70;
    }
    
    // Fallback for symbols/other keys
    return key.keyId & 0xFFFF;
  }

  HotkeyService({this.onHotkeyTriggered, this.onMediaActionTriggered});

  Map<String, HotkeyBinding> get bindings => Map.unmodifiable(_bindings);
  Map<MediaAction, HotKey> get mediaBindings => Map.unmodifiable(_mediaBindings);

  Future<void> registerHotkey({
    required String clipId,
    required HotKey hotKey,
    required String label,
  }) async {
    // Unregister existing binding for this clip
    await unregisterForClip(clipId);

    try {
      // Use inapp scope to skip the broken platform channel call in hotkey_manager
      final hotKeyWithId = HotKey(
        key: hotKey.key,
        modifiers: hotKey.modifiers ?? [],
        identifier: clipId,
        scope: HotKeyScope.inapp,
      );

      // Register dart side mappings
      await hotKeyManager.register(
        hotKeyWithId,
        keyDownHandler: (_) {
          onHotkeyTriggered?.call(clipId);
        },
      );

      // Explicitly register via Windows method channel bypassing uni_platform
      if (Platform.isWindows && hotKey.key is LogicalKeyboardKey) {
        final vkCode = _getWindowsVkCode(hotKey.key as LogicalKeyboardKey);
        if (vkCode != null) {
          const channel = MethodChannel('dev.leanflutter.plugins/hotkey_manager');
          await channel.invokeMethod('register', {
            'keyCode': vkCode,
            'modifiers': hotKeyWithId.modifiers?.map((e) => e.name).toList() ?? [],
            'identifier': hotKeyWithId.identifier,
          });
        }
      }

      _bindings[clipId] = HotkeyBinding(
        clipId: clipId,
        hotKey: hotKeyWithId,
        label: label,
      );
    } catch (e) {
      rethrow;
    }
  }

  Future<void> unregisterForClip(String clipId) async {
    final binding = _bindings[clipId];
    if (binding != null) {
      await hotKeyManager.unregister(binding.hotKey);
      _bindings.remove(clipId);
    }
  }

  Future<void> registerMediaAction(MediaAction action, HotKey hotKey) async {
    await unregisterMediaAction(action);
    try {
      // Use inapp scope to skip the broken platform channel call
      final hotKeyWithId = HotKey(
        key: hotKey.key,
        modifiers: hotKey.modifiers ?? [],
        identifier: 'media_${action.name}',
        scope: HotKeyScope.inapp,
      );

      await hotKeyManager.register(
        hotKeyWithId,
        keyDownHandler: (_) {
          onMediaActionTriggered?.call(action);
        },
      );

      if (Platform.isWindows && hotKey.key is LogicalKeyboardKey) {
        final vkCode = _getWindowsVkCode(hotKey.key as LogicalKeyboardKey);
        if (vkCode != null) {
          const channel = MethodChannel('dev.leanflutter.plugins/hotkey_manager');
          await channel.invokeMethod('register', {
            'keyCode': vkCode,
            'modifiers': hotKeyWithId.modifiers?.map((e) => e.name).toList() ?? [],
            'identifier': hotKeyWithId.identifier,
          });
        }
      }
      _mediaBindings[action] = hotKeyWithId;
    } catch (e) {
      rethrow;
    }
  }

  Future<void> unregisterMediaAction(MediaAction action) async {
    final key = _mediaBindings[action];
    if (key != null) {
      await hotKeyManager.unregister(key);
      _mediaBindings.remove(action);
    }
  }

  Future<void> unregisterAll() async {
    await hotKeyManager.unregisterAll();
    _bindings.clear();
    _mediaBindings.clear();
  }

  bool hasConflict(HotKey hotKey) {
    if (_bindings.values.any((b) => b.hotKey.identifier == hotKey.identifier)) {
      return true;
    }
    return _mediaBindings.values.any((key) => key.identifier == hotKey.identifier);
  }

  String? getClipIdForHotkey(HotKey hotKey) {
    for (final entry in _bindings.entries) {
      if (entry.value.hotKey.identifier == hotKey.identifier) {
        return entry.key;
      }
    }
    return null;
  }

  /// Auto-registers hardware media keys (Play/Pause, Next, Prev, Stop)
  /// using hotkey_manager, which properly routes through the native WM_HOTKEY handler.
  Future<void> registerHardwareMediaKeys() async {
    final mediaKeys = <MediaAction, LogicalKeyboardKey>{
      MediaAction.playPause: LogicalKeyboardKey.mediaPlayPause,
      MediaAction.next: LogicalKeyboardKey.mediaTrackNext,
      MediaAction.prev: LogicalKeyboardKey.mediaTrackPrevious,
    };

    for (final entry in mediaKeys.entries) {
      // Only register if no custom hotkey is already bound for this action
      if (_mediaBindings.containsKey(entry.key)) continue;
      
      try {
        final hotKey = HotKey(
          key: entry.value,
          modifiers: [], 
          identifier: 'media_${entry.key.name}',
          scope: HotKeyScope.inapp, // Skip default platform routing
        );
        await hotKeyManager.register(
          hotKey,
          keyDownHandler: (_) {
            onMediaActionTriggered?.call(entry.key);
          },
        );

        if (Platform.isWindows) {
          final vkCode = _getWindowsVkCode(entry.value);
          if (vkCode != null) {
            const channel = MethodChannel('dev.leanflutter.plugins/hotkey_manager');
            await channel.invokeMethod('register', {
              'keyCode': vkCode,
              'modifiers': [],
              'identifier': hotKey.identifier,
            });
          }
        }
        _mediaBindings[entry.key] = hotKey;
      } catch (e) {
        debugPrint('MEDIA_KEYS: Failed to register ${entry.key}: $e');
      }
    }
  }

  Future<void> dispose() async {
    await unregisterAll();
  }
}

/// Helper to build a HotKey from a label string like "Ctrl+Shift+A"
HotKey? parseHotkeyFromLabel(String label) {
  try {
    final parts = label.split('+').map((s) => s.trim().toLowerCase()).toList();
    if (parts.isEmpty) return null;

    final modifiers = <HotKeyModifier>[];
    LogicalKeyboardKey? key;

    for (final part in parts) {
      switch (part) {
        case 'ctrl':
        case 'control':
          modifiers.add(HotKeyModifier.control);
          break;
        case 'shift':
          modifiers.add(HotKeyModifier.shift);
          break;
        case 'alt':
          modifiers.add(HotKeyModifier.alt);
          break;
        case 'meta':
        case 'win':
          modifiers.add(HotKeyModifier.meta);
          break;
        default:
          // Try to find the key
          if (part.length == 1) {
            final code = part.codeUnitAt(0);
            if (code >= 97 && code <= 122) {
              // a-z
              key = LogicalKeyboardKey(code - 32 + 0x00000041 - 0x41 + 65);
            } else if (code >= 48 && code <= 57) {
              // 0-9
              key = LogicalKeyboardKey(code);
            }
          } else if (part.startsWith('f') && part.length <= 3) {
            final fNum = int.tryParse(part.substring(1));
            if (fNum != null && fNum >= 1 && fNum <= 12) {
              key = LogicalKeyboardKey(0x100000000 + 0x70 + fNum - 1);
            }
          }
      }
    }

    if (key == null) return null;

    return HotKey(
      key: key,
      modifiers: modifiers.isNotEmpty ? modifiers : [],
      identifier: label, // Use the label as the identifier to avoid null errors
    );
  } catch (e) {
    return null;
  }
}
