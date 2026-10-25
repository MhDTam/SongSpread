import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../providers/audio_providers.dart';
import '../providers/soundboard_providers.dart';
import '../services/audio_engine_service.dart';

class SoundCard extends ConsumerStatefulWidget {
  final SoundClip clip;
  final VoidCallback? onTap;
  final VoidCallback? onEdit;
  final VoidCallback? onDelete;
  final VoidCallback? onTrim;
  final VoidCallback? onAssignHotkey;
  final bool isLargeCard;

  const SoundCard({
    super.key,
    required this.clip,
    this.onTap,
    this.onEdit,
    this.onDelete,
    this.onTrim,
    this.onAssignHotkey,
    this.isLargeCard = false,
  });

  @override
  ConsumerState<SoundCard> createState() => _SoundCardState();
}

class _SoundCardState extends ConsumerState<SoundCard>
    with SingleTickerProviderStateMixin {
  bool _hovered = false;
  late AnimationController _glowController;

  @override
  void initState() {
    super.initState();
    _glowController = AnimationController(
      vsync: this,
      duration: const Duration(milliseconds: 1500),
    );
    _glowController.repeat(reverse: true);
  }

  @override
  void dispose() {
    _glowController.dispose();
    super.dispose();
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
        child: AnimatedBuilder(
          animation: _glowController,
          builder: (context, child) {
            return AnimatedContainer(
              duration: const Duration(milliseconds: 200),
              decoration: BoxDecoration(
                color: isSelected 
                    ? AppColors.primary.withValues(alpha: 0.2)
                    : (_hovered
                        ? AppColors.cardHover
                        : widget.clip.color.withValues(alpha: 0.5)),
                borderRadius: BorderRadius.circular(AppTheme.borderRadius),
                border: Border.all(
                  color: isSelected 
                      ? AppColors.primary 
                      : (isCurrentlyPlaying
                          ? AppColors.primary.withValues(alpha: 0.5)
                          : (_hovered ? AppColors.borderActive : AppColors.border)),
                  width: (isCurrentlyPlaying || isSelected) ? 2 : 1,
                ),
                boxShadow: isCurrentlyPlaying
                    ? [
                        BoxShadow(
                          color: AppColors.primary
                              .withValues(alpha: 0.5),
                          blurRadius: 20,
                          spreadRadius: 2,
                        ),
                      ]
                    : (_hovered
                        ? [
                            BoxShadow(
                              color: Colors.black.withValues(alpha: 0.5),
                              blurRadius: 12,
                              offset: const Offset(0, 4),
                            ),
                          ]
                        : null),
              ),
              child: child,
            );
          },
          child: Stack(
            children: [
              Padding(
                padding: EdgeInsets.all(widget.isLargeCard ? 20 : 16),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    // Emoji / visual area
                    if (widget.isLargeCard) ...[
                      Expanded(
                        child: Center(
                          child: _buildVisualArea(isCurrentlyPlaying),
                        ),
                      ),
                      const SizedBox(height: 12),
                    ],
                    // Name
                    Padding(
                      padding: EdgeInsets.only(right: showCheckbox ? 24.0 : 0.0), // make room for checkbox
                      child: Text(
                        widget.clip.name.toUpperCase(),
                        style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: widget.isLargeCard ? 18 : 14,
                          fontWeight: FontWeight.w800,
                          letterSpacing: 0.5,
                        ),
                        maxLines: widget.isLargeCard ? 2 : 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ),
                    if (widget.clip.description != null) ...[
                      const SizedBox(height: 4),
                      Text(
                        widget.clip.description!,
                        style: TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 12,
                        ),
                        maxLines: 2,
                        overflow: TextOverflow.ellipsis,
                      ),
                    ],
                    const Spacer(),
                    Row(
                      mainAxisAlignment: MainAxisAlignment.spaceBetween,
                      crossAxisAlignment: CrossAxisAlignment.end,
                      children: [
                        // Hotkey badge
                        if (widget.clip.hotkeyLabel != null)
                          Row(
                            children: [
                              Text(
                                'HOTKEY: ',
                                style: TextStyle(
                                  color: AppColors.textHint,
                                  fontSize: 11,
                                  fontWeight: FontWeight.w600,
                                  letterSpacing: 0.5,
                                ),
                              ),
                              Text(
                                widget.clip.hotkeyLabel!,
                                style: TextStyle(
                                  color: AppColors.textSecondary,
                                  fontSize: 11,
                                  fontWeight: FontWeight.w600,
                                ),
                              ),
                            ],
                          )
                        else
                          const SizedBox(),
                        
                        // Duration
                        Text(
                          widget.clip.formattedDuration,
                          style: TextStyle(
                            color: AppColors.textHint,
                            fontSize: 12,
                            fontFamily: 'monospace',
                            fontWeight: FontWeight.w500,
                          ),
                        ),
                      ],
                    ),
                  ],
                ),
              ),
              if (showCheckbox)
                Positioned(
                  top: 8,
                  right: 8,
                  child: Theme(
                    data: ThemeData(
                      unselectedWidgetColor: AppColors.textHint,
                    ),
                    child: Checkbox(
                      value: isSelected,
                      activeColor: AppColors.primary,
                      checkColor: AppColors.background,
                      onChanged: (val) => _toggleSelection(selectedClips),
                      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(4)),
                    ),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _buildVisualArea(bool isCurrentlyPlaying) {
    if (widget.clip.emoji != null && widget.clip.emoji!.isNotEmpty) {
      return Text(
        widget.clip.emoji!,
        style: TextStyle(fontSize: widget.isLargeCard ? 64 : 32),
      );
    }

    return AnimatedContainer(
      duration: const Duration(milliseconds: 300),
      width: widget.isLargeCard ? 80 : 40,
      height: widget.isLargeCard ? 80 : 40,
      decoration: BoxDecoration(
        color: widget.clip.color.withValues(alpha: 0.5),
        shape: BoxShape.circle,
        boxShadow: isCurrentlyPlaying
            ? [
                BoxShadow(
                  color: AppColors.primary.withValues(alpha: 0.5),
                  blurRadius: 20,
                ),
              ]
            : null,
      ),
      child: Icon(
        isCurrentlyPlaying
            ? Icons.volume_up_rounded
            : Icons.music_note_rounded,
        color: isCurrentlyPlaying ? AppColors.primary : AppColors.textHint,
        size: widget.isLargeCard ? 36 : 20,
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
        _menuItem('play', Icons.play_arrow_rounded, 'Play'),
        _menuItem('edit', Icons.edit_rounded, 'Edit'),
        _menuItem('trim', Icons.content_cut_rounded, 'Trim Audio'),
        _menuItem('hotkey', Icons.keyboard_rounded, 'Assign Hotkey'),
        const PopupMenuDivider(),
        _menuItem('delete', Icons.delete_rounded, 'Delete', isDestructive: true),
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
              color: isDestructive ? AppColors.error : AppColors.textSecondary),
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

