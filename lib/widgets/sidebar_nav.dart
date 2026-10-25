import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../providers/navigation_providers.dart';
import '../providers/soundboard_providers.dart';

class SidebarNav extends ConsumerWidget {
  const SidebarNav({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final selected = ref.watch(selectedNavProvider);
    final clips = ref.watch(clipsProvider);
    final categories = ref.watch(categoriesProvider);

    return Container(
      width: 210,
      color: AppColors.sidebarBg,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          const SizedBox(height: 12),
          // Section header
          Padding(
            padding:
                const EdgeInsets.symmetric(horizontal: 20, vertical: 8),
            child: Text(
              'LIBRARY',
              style: TextStyle(
                color: AppColors.textHint,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 1.5,
              ),
            ),
          ),
          // All Sounds
          _NavItem(
            icon: Icons.graphic_eq_rounded,
            label: 'All Sounds',
            badge: '${clips.length}',
            isSelected: selected == NavItem.allSounds,
            onTap: () => ref.read(selectedNavProvider.notifier).state =
                NavItem.allSounds,
          ),
          _NavItem(
            icon: Icons.queue_music_rounded,
            label: 'Playlists',
            isSelected: selected == NavItem.playlists,
            onTap: () => ref.read(selectedNavProvider.notifier).state =
                NavItem.playlists,
          ),
          _NavItem(
            icon: Icons.keyboard_rounded,
            label: 'Hotkeys',
            badge: '${clips.where((c) => c.hotkeyLabel != null).length}',
            isSelected: selected == NavItem.hotkeys,
            onTap: () => ref.read(selectedNavProvider.notifier).state =
                NavItem.hotkeys,
          ),
          const SizedBox(height: 8),
          // Dynamic categories section
          Padding(
            padding:
                const EdgeInsets.symmetric(horizontal: 20, vertical: 6),
            child: Text(
              'CATEGORIES',
              style: TextStyle(
                color: AppColors.textHint,
                fontSize: 11,
                fontWeight: FontWeight.w700,
                letterSpacing: 1.5,
              ),
            ),
          ),
          // Dynamic category items (skip 'All Sounds' since it's shown above)
          ...categories.where((c) => c != 'All Sounds').map((category) {
            final count = clips.where((c) => c.category == category).length;
            final isSelected = _isCategorySelected(selected, category);
            return _SubNavItem(
              label: category,
              badge: '$count',
              isSelected: isSelected,
              onTap: () {
                final navItem = _categoryToNavItem(category);
                ref.read(selectedNavProvider.notifier).state = navItem;
                ref.read(selectedCategoryProvider.notifier).state = category;
              },
            );
          }),
          const Spacer(),
          // Settings
          _NavItem(
            icon: Icons.settings_rounded,
            label: 'Settings',
            isSelected: selected == NavItem.settings,
            onTap: () => ref.read(selectedNavProvider.notifier).state =
                NavItem.settings,
          ),
          const SizedBox(height: 8),
          // Add New Sound button
          Padding(
            padding: const EdgeInsets.symmetric(horizontal: 16),
            child: _AddSoundButton(),
          ),
          const SizedBox(height: 12),
        ],
      ),
    );
  }

  bool _isCategorySelected(NavItem selected, String category) {
    switch (category) {
      case 'Sound Effects':
        return selected == NavItem.soundEffects;
      case 'Game Memes':
        return selected == NavItem.gameMemes;
      case 'Voice Clips':
        return selected == NavItem.voiceClips;
      default:
        return false;
    }
  }

  NavItem _categoryToNavItem(String category) {
    switch (category) {
      case 'Sound Effects':
        return NavItem.soundEffects;
      case 'Game Memes':
        return NavItem.gameMemes;
      case 'Voice Clips':
        return NavItem.voiceClips;
      default:
        // For custom categories, use soundEffects nav but set category filter
        return NavItem.soundEffects;
    }
  }
}

class _NavItem extends StatefulWidget {
  final IconData icon;
  final String label;
  final String? badge;
  final bool isSelected;
  final VoidCallback onTap;

  const _NavItem({
    required this.icon,
    required this.label,
    this.badge,
    required this.isSelected,
    required this.onTap,
  });

  @override
  State<_NavItem> createState() => _NavItemState();
}

class _NavItemState extends State<_NavItem> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          margin: const EdgeInsets.symmetric(horizontal: 10, vertical: 2),
          padding:
              const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
          decoration: BoxDecoration(
            color: widget.isSelected
                ? AppColors.sidebarActive
                : (_hovered ? AppColors.border : Colors.transparent),
            borderRadius: BorderRadius.circular(10),
            border: widget.isSelected
                ? Border(
                    left: BorderSide(
                      color: AppColors.primary,
                      width: 3,
                    ),
                  )
                : null,
          ),
          child: Row(
            children: [
              Icon(
                widget.icon,
                size: 20,
                color: widget.isSelected
                    ? AppColors.primary
                    : AppColors.textSecondary,
              ),
              const SizedBox(width: 12),
              Expanded(
                child: Text(
                  widget.label,
                  style: TextStyle(
                    color: widget.isSelected
                        ? AppColors.primary
                        : AppColors.textSecondary,
                    fontSize: 14,
                    fontWeight: widget.isSelected
                        ? FontWeight.w600
                        : FontWeight.w400,
                  ),
                ),
              ),
              if (widget.badge != null && widget.badge != '0')
                Container(
                  padding: const EdgeInsets.symmetric(
                      horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                    color: widget.isSelected
                        ? AppColors.primary.withValues(alpha: 0.5)
                        : AppColors.surfaceVariant,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Text(
                    widget.badge!,
                    style: TextStyle(
                      color: widget.isSelected
                          ? AppColors.primary
                          : AppColors.textHint,
                      fontSize: 11,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _SubNavItem extends StatefulWidget {
  final String label;
  final String? badge;
  final bool isSelected;
  final VoidCallback onTap;

  const _SubNavItem({
    required this.label,
    this.badge,
    required this.isSelected,
    required this.onTap,
  });

  @override
  State<_SubNavItem> createState() => _SubNavItemState();
}

class _SubNavItemState extends State<_SubNavItem> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          margin: const EdgeInsets.symmetric(horizontal: 10, vertical: 1),
          padding: const EdgeInsets.only(
              left: 44, right: 12, top: 8, bottom: 8),
          decoration: BoxDecoration(
            color: widget.isSelected
                ? AppColors.sidebarActive
                : (_hovered ? AppColors.border : Colors.transparent),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Row(
            children: [
              Expanded(
                child: Text(
                  widget.label,
                  style: TextStyle(
                    color: widget.isSelected
                        ? AppColors.textPrimary
                        : AppColors.textSecondary,
                    fontSize: 13,
                    fontWeight: widget.isSelected
                        ? FontWeight.w500
                        : FontWeight.w400,
                  ),
                ),
              ),
              if (widget.badge != null && widget.badge != '0')
                Text(
                  widget.badge!,
                  style: TextStyle(
                    color: AppColors.textHint,
                    fontSize: 11,
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }
}

class _AddSoundButton extends ConsumerStatefulWidget {
  @override
  ConsumerState<_AddSoundButton> createState() => _AddSoundButtonState();
}

class _AddSoundButtonState extends ConsumerState<_AddSoundButton> {
  bool _hovered = false;

  Future<void> _pickAndAddSounds() async {
    final fileManager = ref.read(fileManagerProvider);
    final clipsNotifier = ref.read(clipsProvider.notifier);
    final paths = await fileManager.pickAudioFiles();
    if (paths.isNotEmpty) {
      final clips = await fileManager.createClipsFromPaths(paths);
      clipsNotifier.addClips(clips);
    }
  }

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: _pickAndAddSounds,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 200),
          padding: const EdgeInsets.symmetric(vertical: 12),
          decoration: BoxDecoration(
            color: _hovered ? AppColors.primary : Colors.transparent,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: AppColors.primary,
              width: 1.5,
            ),
          ),
          child: Row(
            mainAxisAlignment: MainAxisAlignment.center,
            children: [
              Icon(
                Icons.add_rounded,
                color:
                    _hovered ? AppColors.background : AppColors.primary,
                size: 20,
              ),
              const SizedBox(width: 6),
              Text(
                'ADD NEW SOUND',
                style: TextStyle(
                  color: _hovered
                      ? AppColors.background
                      : AppColors.primary,
                  fontSize: 12,
                  fontWeight: FontWeight.w700,
                  letterSpacing: 0.8,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }
}
