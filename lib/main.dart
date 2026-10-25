import 'dart:io';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:media_kit/media_kit.dart';
import 'package:window_manager/window_manager.dart';
import 'app.dart';
import 'services/storage_service.dart';
import 'providers/soundboard_providers.dart';
import 'providers/settings_providers.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import 'services/hotkey_service.dart';
import 'providers/hotkey_providers.dart';
import 'providers/audio_providers.dart' show audioEngineProvider, positionProvider;

void main() async {
  WidgetsFlutterBinding.ensureInitialized();

  // Initialize media_kit
  MediaKit.ensureInitialized();

  // Initialize window manager
  await windowManager.ensureInitialized();
  
  // Initialize hotkey manager
  await hotKeyManager.unregisterAll();

  const windowOptions = WindowOptions(
    size: Size(1280, 800),
    minimumSize: Size(960, 640),
    center: true,
    backgroundColor: Color(0xFF0F0F1A),
    titleBarStyle: TitleBarStyle.hidden,
    title: 'SongSpread',
  );

  await windowManager.waitUntilReadyToShow(windowOptions, () async {
    await windowManager.show();
    await windowManager.focus();
    await windowManager.setPreventClose(true);
  });

  // Initialize storage
  final storage = StorageService();
  await storage.init();

  runApp(
    ProviderScope(
      overrides: [
        storageServiceProvider.overrideWithValue(storage),
      ],
      child: const _AppInitializer(),
    ),
  );
}

/// Widget that handles async initialization of providers
class _AppInitializer extends ConsumerStatefulWidget {
  const _AppInitializer();

  @override
  ConsumerState<_AppInitializer> createState() => _AppInitializerState();
}

class _AppInitializerState extends ConsumerState<_AppInitializer> with WindowListener {
  bool _initialized = false;

  @override
  void initState() {
    super.initState();
    windowManager.addListener(this);
    _init();
  }

  @override
  void dispose() {
    windowManager.removeListener(this);
    super.dispose();
  }

  @override
  void onWindowClose() async {
    // Hide immediately so user thinks it's closed instantly
    await windowManager.hide();
    
    // Final save of current playback position (non-blocking, short timeout)
    try {
      final engine = ref.read(audioEngineProvider);
      final pos = engine.position;
      // We use the lightweight autosave here. No need to wait for full routing logic.
      await ref.read(audioSettingsProvider.notifier).autosavePosition(pos.inMilliseconds)
          .timeout(const Duration(milliseconds: 300));
    } catch (_) {
      // Ignore errors on close to ensure we don't hang
    }
    
    // Now actually close the process
    await windowManager.destroy();
    exit(0);
  }

  Future<void> _init() async {
    // Load absolute minimum data in parallel
    try {
      await Future.wait([
        ref.read(clipsProvider.notifier).loadClips(),
        ref.read(boardsProvider.notifier).loadBoards(),
        ref.read(audioSettingsProvider.notifier).loadSettings(),
      ]);
    } catch (e) {
      debugPrint('INIT_ERROR: $e');
    }

    // UI is ready to show!
    if (mounted) {
      setState(() => _initialized = true);
    }

    // Register hotkeys in background so they don't block the startup screen
    _registerHotkeysBackground();
  }

  Future<void> _registerHotkeysBackground() async {
    final service = ref.read(hotkeyServiceProvider);
    final clips = ref.read(clipsProvider);
    
    // Register all hotkeys concurrently
    final futures = <Future>[];
    for (final clip in clips) {
      if (clip.hotkeyLabel != null) {
        final hotKey = parseHotkeyFromLabel(clip.hotkeyLabel!);
        if (hotKey != null) {
          futures.add(service.registerHotkey(
            clipId: clip.id,
            hotKey: hotKey,
            label: clip.hotkeyLabel!,
          ).catchError((e) {
            debugPrint('Failed to register saved hotkey for clip ${clip.id}: $e');
          }));
        }
      }
    }
    await Future.wait(futures);

    // Register hardware media keys (Play/Pause, Next, Prev)
    try {
      await service.registerHardwareMediaKeys();
    } catch (e) {
      debugPrint('MEDIA_KEYS: Failed to register hardware media keys: $e');
    }
  }

  @override
  Widget build(BuildContext context) {
    // Periodic autosave for playback position (every 10 seconds)
    // This allows onWindowClose to be instant and non-blocking.
    ref.listen<AsyncValue<Duration>>(positionProvider, (prev, next) {
      final pos = next.valueOrNull;
      if (pos != null) {
        final lastSec = prev?.valueOrNull?.inSeconds ?? -1;
        final currSec = pos.inSeconds;
        if (currSec % 10 == 0 && currSec != lastSec) {
          ref.read(audioSettingsProvider.notifier).autosavePosition(pos.inMilliseconds);
        }
      }
    });

    if (!_initialized) {
      return MaterialApp(
        debugShowCheckedModeBanner: false,
        home: Scaffold(
          backgroundColor: const Color(0xFF0F0F1A),
          body: Center(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              children: [
                Icon(Icons.graphic_eq_rounded,
                    color: const Color(0xFFD4A853), size: 48),
                const SizedBox(height: 16),
                const Text(
                  'SongSpread',
                  style: TextStyle(
                    color: Colors.white,
                    fontSize: 24,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 24),
                const SizedBox(
                  width: 24,
                  height: 24,
                  child: CircularProgressIndicator(
                    strokeWidth: 2,
                    color: Color(0xFFD4A853),
                  ),
                ),
              ],
            ),
          ),
        ),
      );
    }

    return const SongSpreadApp();
  }
}
