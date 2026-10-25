import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../providers/soundboard_providers.dart';
import '../providers/audio_providers.dart';
import '../providers/settings_providers.dart';
import '../models/sound_clip.dart';

import '../widgets/edit_sound_dialog.dart';
import 'hotkeys_screen.dart'; // For HotkeyCaptureDialog

class SoundEffectsScreen extends ConsumerWidget {
  final String category;
  const SoundEffectsScreen({super.key, required this.category});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // Set category filter
    WidgetsBinding.instance.addPostFrameCallback((_) {
      ref.read(selectedCategoryProvider.notifier).state = category;
    });

    final clips = ref.watch(filteredClipsProvider);

    return Padding(
      padding: const EdgeInsets.all(32),
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Text(category,
              style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 32,
                  fontWeight: FontWeight.w800)),
          const SizedBox(height: 6),
          Text('Browse your $category collection.',
              style: TextStyle(
                  color: AppColors.textSecondary, fontSize: 14)),
          const SizedBox(height: 32),
          Expanded(
            child: clips.isEmpty
                ? Center(
                    child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Icon(Icons.music_off_rounded,
                          size: 64, color: AppColors.textHint),
                      const SizedBox(height: 16),
                      Text('No sounds in this category',
                          style: TextStyle(
                              color: AppColors.textSecondary,
                              fontSize: 18,
                              fontWeight: FontWeight.w600)),
                      const SizedBox(height: 8),
                      Text(
                          'Add sounds and assign them to "$category".',
                          style: TextStyle(
                              color: AppColors.textHint, fontSize: 14)),
                    ],
                  ))
                : GridView.builder(
                    gridDelegate:
                        const SliverGridDelegateWithFixedCrossAxisCount(
                            crossAxisCount: 3,
                            childAspectRatio: 1.5,
                            crossAxisSpacing: 16,
                            mainAxisSpacing: 16),
                    itemCount: clips.length,
                    itemBuilder: (ctx, i) {
                      final clip = clips[i];
                      return _CategorySoundCard(
                        clip: clip,
                        onTap: () {
                          final engine = ref.read(audioEngineProvider);
                          final volume = ref.read(masterVolumeProvider);
                          final monitorVol = ref.read(audioSettingsProvider).monitorVolume;
                          engine.play(clip, volume: volume, monitorVolume: monitorVol);
                        },
                        onEdit: () {
                          showDialog(
                            context: context,
                            builder: (_) => EditSoundDialog(clip: clip),
                          );
                        },
                        onDelete: () {
                          ref
                              .read(clipsProvider.notifier)
                              .removeClip(clip.id);
                          ScaffoldMessenger.of(context).showSnackBar(
                            SnackBar(
                              content:
                                  Text('"${clip.name}" deleted'),
                              behavior: SnackBarBehavior.floating,
                            ),
                          );
                        },
                        onAssignHotkey: () {
                          showDialog(
                            context: context,
                            barrierDismissible: false,
                            builder: (_) => HotkeyCaptureDialog(clip: clip),
                          );
                        },
                      );
                    },
                  ),
          ),
        ],
      ),
    );
  }
}

class _CategorySoundCard extends StatefulWidget {
  final SoundClip clip;
  final VoidCallback onTap;
  final VoidCallback onEdit;
  final VoidCallback onDelete;
  final VoidCallback onAssignHotkey;

  const _CategorySoundCard({
    required this.clip,
    required this.onTap,
    required this.onEdit,
    required this.onDelete,
    required this.onAssignHotkey,
  });

  @override
  State<_CategorySoundCard> createState() => _CategorySoundCardState();
}

class _CategorySoundCardState extends State<_CategorySoundCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        onSecondaryTapDown: (details) {
          _showContextMenu(context, details.globalPosition);
        },
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 200),
          decoration: BoxDecoration(
            color: _hovered
                ? AppColors.cardHover
                : widget.clip.color.withValues(alpha: 0.5),
            borderRadius: BorderRadius.circular(16),
            border: Border.all(
              color: _hovered
                  ? AppColors.borderActive
                  : AppColors.border,
            ),
            boxShadow: _hovered
                ? [
                    BoxShadow(
                      color: Colors.black.withValues(alpha: 0.5),
                      blurRadius: 12,
                      offset: const Offset(0, 4),
                    ),
                  ]
                : null,
          ),
          padding: const EdgeInsets.all(16),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  if (widget.clip.emoji != null)
                    Text(widget.clip.emoji!,
                        style: const TextStyle(fontSize: 28))
                  else
                    Icon(Icons.music_note_rounded,
                        color: AppColors.textHint, size: 28),
                  const Spacer(),
                  if (_hovered)
                    Icon(Icons.play_circle_filled_rounded,
                        color: AppColors.primary, size: 28),
                ],
              ),
              const Spacer(),
              Text(widget.clip.name,
                  style: TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 14,
                      fontWeight: FontWeight.w700),
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis),
              if (widget.clip.hotkeyLabel != null)
                Text('HOTKEY: ${widget.clip.hotkeyLabel}',
                    style: TextStyle(
                        color: AppColors.textHint, fontSize: 11)),
            ],
          ),
        ),
      ),
    );
  }

  void _showContextMenu(BuildContext context, Offset position) {
    showMenu<String>(
      context: context,
      position: RelativeRect.fromLTRB(
        position.dx,
        position.dy,
        position.dx + 1,
        position.dy + 1,
      ),
      color: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(12),
        side: BorderSide(color: AppColors.border),
      ),
      items: [
        PopupMenuItem(
            value: 'play',
            child: Row(children: [
              Icon(Icons.play_arrow_rounded,
                  size: 18, color: AppColors.textSecondary),
              const SizedBox(width: 10),
              Text('Play',
                  style: TextStyle(
                      color: AppColors.textPrimary, fontSize: 13)),
            ])),
        PopupMenuItem(
            value: 'edit',
            child: Row(children: [
              Icon(Icons.edit_rounded,
                  size: 18, color: AppColors.textSecondary),
              const SizedBox(width: 10),
              Text('Edit',
                  style: TextStyle(
                      color: AppColors.textPrimary, fontSize: 13)),
            ])),
        PopupMenuItem(
            value: 'hotkey',
            child: Row(children: [
              Icon(Icons.keyboard_rounded,
                  size: 18, color: AppColors.textSecondary),
              const SizedBox(width: 10),
              Text('Assign Hotkey',
                  style: TextStyle(
                      color: AppColors.textPrimary, fontSize: 13)),
            ])),
        const PopupMenuDivider(),
        PopupMenuItem(
            value: 'delete',
            child: Row(children: [
              Icon(Icons.delete_rounded,
                  size: 18, color: AppColors.error),
              const SizedBox(width: 10),
              Text('Delete',
                  style: TextStyle(
                      color: AppColors.error, fontSize: 13)),
            ])),
      ],
    ).then((value) {
      switch (value) {
        case 'play':
          widget.onTap();
          break;
        case 'edit':
          widget.onEdit();
          break;
        case 'hotkey':
          widget.onAssignHotkey();
          break;
        case 'delete':
          widget.onDelete();
          break;
      }
    });
  }
}
