import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../providers/audio_providers.dart';
import '../providers/soundboard_providers.dart';
import '../services/audio_engine_service.dart';

class SoundListTile extends ConsumerStatefulWidget {
  final SoundClip clip;
  final VoidCallback? onTap;
  final VoidCallback? onEdit;
  final VoidCallback? onTrim;
  final VoidCallback? onAssignHotkey;
  final VoidCallback? onDelete;

  const SoundListTile({
    super.key,
    required this.clip,
    this.onTap,
    this.onEdit,
    this.onTrim,
    this.onAssignHotkey,
    this.onDelete,
  });

  @override
  ConsumerState<SoundListTile> createState() => _SoundListTileState();
}

class _SoundListTileState extends ConsumerState<SoundListTile> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final currentClip = ref.watch(currentClipProvider);
    final isPlaying = currentClip.valueOrNull?.id == widget.clip.id;
    final playbackStatus = ref.watch(playbackStatusProvider);
    final isCurrentlyPlaying =
        isPlaying && playbackStatus.valueOrNull == PlaybackStatus.playing;

    final selectedClips = ref.watch(selectedClipsProvider);
    final isSelected = selectedClips.contains(widget.clip.id);
    final showCheckbox = _hovered || selectedClips.isNotEmpty;

    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: () {
          if (selectedClips.isNotEmpty) {
            _toggleSelection(selectedClips);
          } else {
            widget.onTap?.call();
          }
        },
        onSecondaryTapDown: (details) {
          _showContextMenu(context, details.globalPosition);
        },
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          margin: const EdgeInsets.symmetric(vertical: 2),
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 10),
          decoration: BoxDecoration(
            color: isSelected 
                ? AppColors.primary.withValues(alpha: 0.2)
                : (isCurrentlyPlaying
                    ? AppColors.primary.withValues(alpha: 0.5)
                    : (_hovered ? AppColors.cardHover : Colors.transparent)),
            borderRadius: BorderRadius.circular(10),
            border: isCurrentlyPlaying || isSelected
                ? Border.all(color: AppColors.primary.withValues(alpha: 0.5))
                : null,
          ),
          child: Row(
            children: [
              // Checkbox
              if (showCheckbox)
                Padding(
                  padding: const EdgeInsets.only(right: 12.0),
                  child: Theme(
                    data: ThemeData(
                      unselectedWidgetColor: AppColors.textHint,
                    ),
                    child: SizedBox(
                      width: 20,
                      height: 20,
                      child: Checkbox(
                        value: isSelected,
                        activeColor: AppColors.primary,
                        checkColor: AppColors.background,
                        onChanged: (val) => _toggleSelection(selectedClips),
                        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(4)),
                      ),
                    ),
                  ),
                ),
              // Icon/emoji
              Container(
                width: 36,
                height: 36,
                decoration: BoxDecoration(
                  color: widget.clip.color.withValues(alpha: 0.5),
                  borderRadius: BorderRadius.circular(8),
                ),
                child: Center(
                  child: widget.clip.emoji != null
                      ? Text(widget.clip.emoji!,
                          style: const TextStyle(fontSize: 18))
                      : Icon(
                          isCurrentlyPlaying
                              ? Icons.volume_up_rounded
                              : Icons.music_note_rounded,
                          color: isCurrentlyPlaying
                              ? AppColors.primary
                              : AppColors.textHint,
                          size: 18,
                        ),
                ),
              ),
              const SizedBox(width: 12),
              // Name
              Expanded(
                flex: 3,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      widget.clip.name,
                      style: TextStyle(
                        color: isCurrentlyPlaying
                            ? AppColors.primary
                            : AppColors.textPrimary,
                        fontSize: 14,
                        fontWeight: FontWeight.w500,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    if (widget.clip.description != null &&
                        widget.clip.description!.isNotEmpty)
                      Text(
                        widget.clip.description!,
                        style: TextStyle(
                          color: AppColors.textHint,
                          fontSize: 11,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                  ],
                ),
              ),
              // Category badge
              Container(
                padding:
                    const EdgeInsets.symmetric(horizontal: 8, vertical: 3),
                decoration: BoxDecoration(
                  color: AppColors.surfaceVariant,
                  borderRadius: BorderRadius.circular(6),
                ),
                child: Text(
                  widget.clip.category,
                  style: TextStyle(
                    color: AppColors.textHint,
                    fontSize: 11,
                    fontWeight: FontWeight.w500,
                  ),
                ),
              ),
              const SizedBox(width: 12),
              // Duration
              SizedBox(
                width: 50,
                child: Text(
                  widget.clip.formattedDuration,
                  style: TextStyle(
                    color: AppColors.textHint,
                    fontSize: 12,
                    fontFamily: 'monospace',
                  ),
                ),
              ),
              // Hotkey
              if (widget.clip.hotkeyLabel != null) ...[
                const SizedBox(width: 8),
                Container(
                  padding:
                      const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
                  decoration: BoxDecoration(
                    color: AppColors.primarySubtle,
                    borderRadius: BorderRadius.circular(4),
                  ),
                  child: Text(
                    widget.clip.hotkeyLabel!,
                    style: TextStyle(
                      color: AppColors.primary,
                      fontSize: 10,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ),
              ],
              // Hover actions
              SizedBox(
                width: 80,
                child: _hovered
                    ? Row(
                        mainAxisAlignment: MainAxisAlignment.end,
                        children: [
                          _smallIconButton(
                            Icons.edit_rounded,
                            AppColors.textSecondary,
                            widget.onEdit,
                          ),
                          _smallIconButton(
                            Icons.delete_outline_rounded,
                            AppColors.error,
                            widget.onDelete,
                          ),
                        ],
                      )
                    : const SizedBox(),
              ),
            ],
          ),
        ),
      ),
    );
  }

  void _toggleSelection(Set<String> selected) {
    final newSet = Set<String>.from(selected);
    if (newSet.contains(widget.clip.id)) {
      newSet.remove(widget.clip.id);
    } else {
      newSet.add(widget.clip.id);
    }
    ref.read(selectedClipsProvider.notifier).state = newSet;
  }

  Widget _smallIconButton(
      IconData icon, Color color, VoidCallback? onTap) {
    return IconButton(
      icon: Icon(icon, size: 16),
      color: color,
      onPressed: onTap,
      splashRadius: 14,
      padding: EdgeInsets.zero,
      constraints: const BoxConstraints(minWidth: 32, minHeight: 32),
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
        _menuItem('play', Icons.play_arrow_rounded, 'Play'),
        _menuItem('edit', Icons.edit_rounded, 'Edit'),
        _menuItem('trim', Icons.content_cut_rounded, 'Trim Audio'),
        _menuItem('hotkey', Icons.keyboard_rounded, 'Assign Hotkey'),
        const PopupMenuDivider(),
        _menuItem('delete', Icons.delete_rounded, 'Delete',
            isDestructive: true),
      ],
    ).then((value) {
      switch (value) {
        case 'play':
          widget.onTap?.call();
          break;
        case 'edit':
          widget.onEdit?.call();
          break;
        case 'trim':
          widget.onTrim?.call();
          break;
        case 'hotkey':
          widget.onAssignHotkey?.call();
          break;
        case 'delete':
          widget.onDelete?.call();
          break;
      }
    });
  }

  PopupMenuItem<String> _menuItem(
    String value,
    IconData icon,
    String label, {
    bool isDestructive = false,
  }) {
    return PopupMenuItem<String>(
      value: value,
      child: Row(
        children: [
          Icon(icon,
              size: 18,
              color:
                  isDestructive ? AppColors.error : AppColors.textSecondary),
          const SizedBox(width: 10),
          Text(
            label,
            style: TextStyle(
              color: isDestructive ? AppColors.error : AppColors.textPrimary,
              fontSize: 13,
            ),
          ),
        ],
      ),
    );
  }
}
