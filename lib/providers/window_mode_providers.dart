import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:window_manager/window_manager.dart';
import 'package:flutter/material.dart';

// State Provider for tracking whether we are in Mini-Player Overlay mode
final isMiniModeProvider = StateProvider<bool>((ref) => false);

// Provider for the Mini-Player overlay opacity (0.0 to 1.0)
final miniModeOpacityProvider = StateProvider<double>((ref) {
  return 0.85;
});

// Native method channel for window frame control
const _windowChannel = MethodChannel('com.songspread/window');

// Class to manage the window transitions gracefully
class WindowModeManager {
  static const double miniWidth = 410;
  static const double miniHeight = 84;
  static const double miniHeightWithSlider = 126;
  static Size? _previousSize;
  static Offset? _previousPosition;

  static Future<void> toggleMiniMode(WidgetRef ref) async {
    final currentlyMini = ref.read(isMiniModeProvider);
    final targetMini = !currentlyMini;
    
    if (targetMini) {
      // Transitioning TO Mini Mode
      _previousSize = await windowManager.getSize();
      _previousPosition = await windowManager.getPosition();

      await windowManager.setMinimumSize(const Size(200, 65));
      await windowManager.setAlwaysOnTop(true);
      await windowManager.setBackgroundColor(Colors.transparent);
      await windowManager.setHasShadow(false);
      await windowManager.setSize(const Size(miniWidth, miniHeight));
      await Future.delayed(const Duration(milliseconds: 50));
      // setAsFrameless removes the orange Windows 11 border
      await windowManager.setAsFrameless();
      ref.read(isMiniModeProvider.notifier).state = true;
    } else {
      // Transitioning FROM Mini Mode — restore the window frame
      ref.read(isMiniModeProvider.notifier).state = false;
      
      await windowManager.setMinimumSize(const Size(960, 640));
      await windowManager.setAlwaysOnTop(false);
      await windowManager.setBackgroundColor(const Color(0xFF0F0F1A));
      await windowManager.setHasShadow(true);
      if (_previousSize != null) {
        await windowManager.setSize(_previousSize!);
      }
      if (_previousPosition != null) {
        await windowManager.setPosition(_previousPosition!);
      }
      
      // Restore WS_THICKFRAME LAST — after all windowManager calls
      // so the plugin can't re-strip the frame styles
      await Future.delayed(const Duration(milliseconds: 100));
      try {
        await _windowChannel.invokeMethod('restoreFrame');
      } catch (_) {}
    }
  }
}
