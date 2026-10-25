import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:window_manager/window_manager.dart';
import '../theme/app_theme.dart';
import '../providers/navigation_providers.dart';
import '../providers/soundboard_providers.dart';
import '../providers/window_mode_providers.dart';
import '../widgets/custom_title_bar.dart';
import '../widgets/sidebar_nav.dart';
import '../widgets/mini_player.dart';
import 'soundboard_screen.dart';
import 'playlists_screen.dart';
import 'hotkeys_screen.dart';
import 'settings_screen.dart';
import 'sound_effects_screen.dart';

import '../providers/settings_providers.dart';
import '../widgets/onboarding_dialog.dart';

class HomeScreen extends ConsumerStatefulWidget {
  const HomeScreen({super.key});

  @override
  ConsumerState<HomeScreen> createState() => _HomeScreenState();
}

class _HomeScreenState extends ConsumerState<HomeScreen> {
  @override
  void initState() {
    super.initState();
    
    // Show onboarding if not completed
    WidgetsBinding.instance.addPostFrameCallback((_) {
      final settings = ref.read(audioSettingsProvider);
      if (!settings.setupCompleted) {
        showDialog(
          context: context,
          barrierDismissible: false,
          builder: (context) => const OnboardingDialog(),
        );
      }
    });
  }

  @override
  Widget build(BuildContext context) {
    final navItem = ref.watch(selectedNavProvider);
    final isMiniMode = ref.watch(isMiniModeProvider);

    if (isMiniMode) {
      return const Scaffold(
        backgroundColor: Colors.transparent, // Background transparency is handled by window_manager
        body: DragToMoveArea(
          child: MiniPlayer(),
        ),
      );
    }

    return Scaffold(
      backgroundColor: AppColors.background,
      body: Column(
        children: [
          // Custom title bar
          const CustomTitleBar(),
          // Main content row
          Expanded(
            child: Row(
              children: [
                // Sidebar
                const SidebarNav(),
                // Divider
                Container(width: 1, color: AppColors.border),
                // Content area
                Expanded(
                  child: _buildContent(navItem, ref),
                ),
              ],
            ),
          ),
          // Mini player
          const MiniPlayer(),
        ],
      ),
    );
  }

  Widget _buildContent(NavItem navItem, WidgetRef ref) {
    // Reset category when switching to All Sounds
    if (navItem == NavItem.allSounds) {
      WidgetsBinding.instance.addPostFrameCallback((_) {
        ref.read(selectedCategoryProvider.notifier).state = 'All Sounds';
      });
    }

    switch (navItem) {
      case NavItem.allSounds:
        return const SoundboardScreen();
      case NavItem.playlists:
        return const PlaylistsScreen();
      case NavItem.hotkeys:
        return const HotkeysScreen();
      case NavItem.soundEffects:
        return const SoundEffectsScreen(category: 'Sound Effects');
      case NavItem.gameMemes:
        return const SoundEffectsScreen(category: 'Game Memes');
      case NavItem.voiceClips:
        return const SoundEffectsScreen(category: 'Voice Clips');
      case NavItem.settings:
        return const SettingsScreen();
    }
  }
}
