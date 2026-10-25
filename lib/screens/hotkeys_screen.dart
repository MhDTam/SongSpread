import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../models/global_hotkeys.dart';
import '../providers/soundboard_providers.dart';
import '../providers/hotkey_providers.dart';
import '../widgets/global_hotkey_capture_dialog.dart';

class HotkeysScreen extends ConsumerWidget {
  const HotkeysScreen({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    // We only care about clips that have hotkeys assigned
    final clips = ref.watch(clipsProvider);
    final hotkeyClips =
        clips.where((c) => c.hotkeyLabel != null).toList();
    final service = ref.read(hotkeyServiceProvider);
    
    // Watch bindings to trigger rebuilds when they change
    ref.watch(hotkeyBindingsProvider);

    return Padding(
      padding: const EdgeInsets.all(32),
      child: DefaultTabController(
        length: 2,
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            Text('Global Hotkeys',
                style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 32,
                    fontWeight: FontWeight.w800)),
            const SizedBox(height: 6),
            Text(
                'Assign keyboard shortcuts to control SongSpread from any application.',
                style: TextStyle(
                    color: AppColors.textSecondary, fontSize: 14)),
            const SizedBox(height: 24),
            TabBar(
              dividerColor: AppColors.border,
              indicatorColor: AppColors.primary,
              labelColor: AppColors.primary,
              unselectedLabelColor: AppColors.textHint,
              tabs: const [
                Tab(text: 'Media Controls'),
                Tab(text: 'Soundboard Clips'),
              ],
            ),
            const SizedBox(height: 16),
            Expanded(
              child: TabBarView(
                children: [
                  _MediaHotkeysTab(),
                  hotkeyClips.isEmpty
                      ? Center(
                          child: Column(
                          mainAxisAlignment: MainAxisAlignment.center,
                          children: [
                            Icon(Icons.keyboard_rounded,
                                size: 64, color: AppColors.textHint),
                            const SizedBox(height: 16),
                            Text('No clip hotkeys assigned',
                                style: TextStyle(
                                    color: AppColors.textSecondary,
                                    fontSize: 18,
                                    fontWeight: FontWeight.w600)),
                            const SizedBox(height: 8),
                            Text(
                                'Right-click any sound to assign a hotkey.',
                                style: TextStyle(
                                    color: AppColors.textHint, fontSize: 14)),
                          ],
                        ))
                      : ListView.separated(
                          itemCount: hotkeyClips.length,
                          separatorBuilder: (_, __) => Divider(
                              color: AppColors.border, height: 1),
                          itemBuilder: (ctx, i) {
                            final clip = hotkeyClips[i];
                            final isActive = service.bindings.containsKey(clip.id);
                            return _HotkeyTile(
                              clip: clip,
                              isActive: isActive,
                              onReassign: () => _assignHotkey(context, ref, clip),
                              onRemove: () => _removeHotkey(ref, clip),
                            );
                          },
                        ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }

  void _assignHotkey(
      BuildContext context, WidgetRef ref, SoundClip clip) {
    showDialog(
      context: context,
      barrierDismissible: false,
      builder: (_) => HotkeyCaptureDialog(clip: clip),
    );
  }

  void _removeHotkey(WidgetRef ref, SoundClip clip) async {
    final service = ref.read(hotkeyServiceProvider);
    await service.unregisterForClip(clip.id);

    final newClip = clip.copyWith(hotkeyLabel: null);
    ref.read(clipsProvider.notifier).updateClip(newClip);
    
    ref.read(hotkeyBindingsProvider.notifier).state = Map.of(service.bindings);
  }
}

class _MediaHotkeysTab extends ConsumerWidget {
  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final hotkeys = ref.watch(globalHotkeysProvider);
    
    return ListView(
      children: [
        _mediaRow(context, ref, 'Play / Pause', hotkeys.playPause, (h) => hotkeys.copyWith(playPause: h, clearPlayPause: h == null)),
        _mediaRow(context, ref, 'Play Next Sound', hotkeys.nextClip, (h) => hotkeys.copyWith(nextClip: h, clearNextClip: h == null)),
        _mediaRow(context, ref, 'Play Previous Sound', hotkeys.previousClip, (h) => hotkeys.copyWith(previousClip: h, clearPreviousClip: h == null)),
        _mediaRow(context, ref, 'Monitor Volume Up (+10%)', hotkeys.monitorVolumeUp, (h) => hotkeys.copyWith(monitorVolumeUp: h, clearMonitorVolumeUp: h == null)),
        _mediaRow(context, ref, 'Monitor Volume Down (-10%)', hotkeys.monitorVolumeDown, (h) => hotkeys.copyWith(monitorVolumeDown: h, clearMonitorVolumeDown: h == null)),
        _mediaRow(context, ref, 'Stream Volume Up (+10%)', hotkeys.masterVolumeUp, (h) => hotkeys.copyWith(masterVolumeUp: h, clearMasterVolumeUp: h == null)),
        _mediaRow(context, ref, 'Stream Volume Down (-10%)', hotkeys.masterVolumeDown, (h) => hotkeys.copyWith(masterVolumeDown: h, clearMasterVolumeDown: h == null)),
      ],
    );
  }

  Widget _mediaRow(BuildContext context, WidgetRef ref, String label, HotKey? currentKey, GlobalHotkeys Function(HotKey?) copyFn) {
    return Column(
      children: [
        Padding(
          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
          child: Row(
            children: [
              Expanded(
                child: Text(label, style: TextStyle(color: AppColors.textPrimary, fontSize: 16)),
              ),
              if (currentKey != null)
                Container(
                  padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
                  decoration: BoxDecoration(
                    color: AppColors.surface,
                    borderRadius: BorderRadius.circular(6),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Text(
                    _getLabel(currentKey),
                    style: TextStyle(color: AppColors.textPrimary, fontSize: 13, fontFamily: 'monospace', fontWeight: FontWeight.w600),
                  ),
                ),
              const SizedBox(width: 16),
              IconButton(
                icon: const Icon(Icons.edit_rounded, size: 20),
                color: AppColors.textSecondary,
                tooltip: 'Assign Hotkey',
                onPressed: () {
                  showDialog(
                    context: context,
                    builder: (_) => GlobalHotkeyCaptureDialog(
                      actionLabel: label,
                      currentKey: currentKey,
                      onSave: (val) {
                        ref.read(globalHotkeysProvider.notifier).updateHotkeys(copyFn(val));
                      },
                    ),
                  );
                },
              ),
              if (currentKey != null)
                IconButton(
                  icon: const Icon(Icons.delete_rounded, size: 20),
                  color: AppColors.error,
                  tooltip: 'Remove',
                  onPressed: () {
                    ref.read(globalHotkeysProvider.notifier).updateHotkeys(copyFn(null));
                  },
                )
              else 
                const SizedBox(width: 40),
            ],
          ),
        ),
        Divider(color: AppColors.border, height: 1),
      ],
    );
  }
  
  String _getLabel(HotKey key) {
    final labelParts = <String>[];
    if (key.modifiers != null) {
      for (var mod in key.modifiers!) { labelParts.add(mod.name.toUpperCase()); }
    }
    labelParts.add(key.key.keyLabel.toUpperCase());
    return labelParts.join('+');
  }
}

class _HotkeyTile extends StatefulWidget {
  final SoundClip clip;
  final bool isActive;
  final VoidCallback onReassign;
  final VoidCallback onRemove;

  const _HotkeyTile({
    required this.clip,
    required this.isActive,
    required this.onReassign,
    required this.onRemove,
  });

  @override
  State<_HotkeyTile> createState() => _HotkeyTileState();
}

class _HotkeyTileState extends State<_HotkeyTile> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
        color: _hovered ? AppColors.surfaceVariant : Colors.transparent,
        child: Row(
          children: [
            Container(
              width: 40,
              height: 40,
              decoration: BoxDecoration(
                color: widget.clip.color.withValues(alpha: 0.5),
                borderRadius: BorderRadius.circular(8),
              ),
              child: Center(
                child: widget.clip.emoji != null
                    ? Text(widget.clip.emoji!,
                        style: const TextStyle(fontSize: 20))
                    : Icon(Icons.music_note_rounded,
                        color: widget.clip.color),
              ),
            ),
            const SizedBox(width: 16),
            Expanded(
              child: Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text(widget.clip.name,
                      style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 14,
                          fontWeight: FontWeight.w600)),
                  if (widget.clip.description?.isNotEmpty ?? false)
                    Text(widget.clip.description!,
                        style: TextStyle(
                            color: AppColors.textSecondary, fontSize: 12)),
                ],
              ),
            ),
            const SizedBox(width: 16),
            // Status Indicator
            if (widget.isActive)
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                decoration: BoxDecoration(
                  color: AppColors.success.withValues(alpha: 0.5),
                  borderRadius: BorderRadius.circular(4),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(Icons.check_circle_rounded, size: 12, color: AppColors.success),
                    const SizedBox(width: 4),
                    Text('Active', style: TextStyle(color: AppColors.success, fontSize: 11, fontWeight: FontWeight.w600)),
                  ],
                ),
              )
            else
              Container(
                padding: const EdgeInsets.symmetric(horizontal: 8, vertical: 4),
                decoration: BoxDecoration(
                  color: AppColors.error.withValues(alpha: 0.5),
                  borderRadius: BorderRadius.circular(4),
                ),
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Icon(Icons.error_outline_rounded, size: 12, color: AppColors.error),
                    const SizedBox(width: 4),
                    Text('Failed', style: TextStyle(color: AppColors.error, fontSize: 11, fontWeight: FontWeight.w600)),
                  ],
                ),
              ),
            const SizedBox(width: 16),
            // Hotkey Label
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 6),
              decoration: BoxDecoration(
                color: AppColors.surface,
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: AppColors.border),
              ),
              child: Text(
                widget.clip.hotkeyLabel!,
                style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 13,
                    fontFamily: 'monospace',
                    fontWeight: FontWeight.w600),
              ),
            ),
            const SizedBox(width: 16),
            if (_hovered) ...[
              IconButton(
                icon: const Icon(Icons.edit_rounded, size: 20),
                color: AppColors.textSecondary,
                tooltip: 'Reassign Hotkey',
                onPressed: widget.onReassign,
              ),
              IconButton(
                icon: const Icon(Icons.delete_rounded, size: 20),
                color: AppColors.error,
                tooltip: 'Remove Hotkey',
                onPressed: widget.onRemove,
              ),
            ] else
              const SizedBox(width: 80), // Reserve space for buttons
          ],
        ),
      ),
    );
  }
}

class HotkeyCaptureDialog extends ConsumerStatefulWidget {
  final SoundClip clip;

  const HotkeyCaptureDialog({super.key, required this.clip});

  @override
  ConsumerState<HotkeyCaptureDialog> createState() => _HotkeyCaptureDialogState();
}

class _HotkeyCaptureDialogState extends ConsumerState<HotkeyCaptureDialog> {
  HotKey? _capturedHotKey;
  bool _conflict = false;
  String? _conflictClipName;

  @override
  Widget build(BuildContext context) {
    return Dialog(
      backgroundColor: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: AppColors.border),
      ),
      child: Container(
        width: 400,
        padding: const EdgeInsets.all(28),
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.keyboard_rounded, color: AppColors.primary, size: 48),
            const SizedBox(height: 16),
            Text(
              'Assign Hotkey',
              style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 22,
                  fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 8),
            Text(
              'Recording for: ${widget.clip.name}',
              textAlign: TextAlign.center,
              style: TextStyle(color: AppColors.textSecondary, fontSize: 13),
            ),
            const SizedBox(height: 24),
            // The actual capture widget from hotkey_manager
            Container(
              padding: const EdgeInsets.all(16),
              decoration: BoxDecoration(
                color: AppColors.background,
                borderRadius: BorderRadius.circular(12),
                border: Border.all(
                  color: _conflict ? AppColors.error : AppColors.primary,
                  width: 2,
                ),
              ),
              child: HotKeyRecorder(
                onHotKeyRecorded: (hotKey) {
                  setState(() {
                    _capturedHotKey = hotKey;
                    _checkConflict(hotKey);
                  });
                },
              ),
            ),
            if (_conflict) ...[
              const SizedBox(height: 12),
              Row(
                mainAxisAlignment: MainAxisAlignment.center,
                children: [
                   Icon(Icons.warning_amber_rounded, color: AppColors.error, size: 16),
                   const SizedBox(width: 8),
                   Text('Already assigned to $_conflictClipName', style: TextStyle(color: AppColors.error, fontSize: 13)),
                ],
              )
            ] else ...[
              const SizedBox(height: 12),
              Text('Press any key combination...', style: TextStyle(color: AppColors.textHint, fontSize: 12)),
            ],
            const SizedBox(height: 32),
            Row(
              mainAxisAlignment: MainAxisAlignment.spaceBetween,
              children: [
                TextButton(
                  onPressed: () {
                    // Remove hotkey completely
                    final service = ref.read(hotkeyServiceProvider);
                    service.unregisterForClip(widget.clip.id);
                    
                    final newClip = widget.clip.copyWith(hotkeyLabel: null);
                    ref.read(clipsProvider.notifier).updateClip(newClip);
                    ref.read(hotkeyBindingsProvider.notifier).state = Map.of(service.bindings);
                    
                    Navigator.of(context).pop();
                  },
                  style: TextButton.styleFrom(foregroundColor: AppColors.error),
                  child: const Text('Clear Hotkey'),
                ),
                Row(
                  children: [
                    TextButton(
                      onPressed: () => Navigator.of(context).pop(),
                      child: const Text('Cancel'),
                    ),
                    const SizedBox(width: 8),
                    ElevatedButton(
                      onPressed: (_capturedHotKey == null || _conflict)
                          ? null
                          : () => _saveHotkey(),
                      child: const Text('Save'),
                    ),
                  ],
                ),
              ],
            ),
          ],
        ),
      ),
    );
  }

  void _checkConflict(HotKey hotKey) {
    final service = ref.read(hotkeyServiceProvider);
    final conflictId = service.getClipIdForHotkey(hotKey);
    // Ignore conflict if it's the same clip
    if (conflictId != null && conflictId != widget.clip.id) {
      final clips = ref.read(clipsProvider);
      final cName = clips.firstWhere((c) => c.id == conflictId, orElse: () => widget.clip).name;
      setState(() {
        _conflict = true;
        _conflictClipName = cName;
      });
    } else {
      setState(() {
        _conflict = false;
        _conflictClipName = null;
      });
    }
  }

  void _saveHotkey() async {
    if (_capturedHotKey == null) return;
    
    final service = ref.read(hotkeyServiceProvider);
    
    // Generate label from hotkey
    final labelParts = <String>[];
    if (_capturedHotKey!.modifiers != null) {
      for (var mod in _capturedHotKey!.modifiers!) {
        labelParts.add(mod.name.toUpperCase());
      }
    }
    labelParts.add(_capturedHotKey!.key.keyLabel.toUpperCase());
    final label = labelParts.join('+');

    try {
      await service.registerHotkey(
        clipId: widget.clip.id,
        hotKey: _capturedHotKey!,
        label: label,
      );
      
      final newClip = widget.clip.copyWith(hotkeyLabel: label);
      ref.read(clipsProvider.notifier).updateClip(newClip);
      ref.read(hotkeyBindingsProvider.notifier).state = Map.of(service.bindings);
      
      if (mounted) Navigator.of(context).pop();
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Failed to register hotkey: $e'), backgroundColor: AppColors.error),
        );
      }
    }
  }
}
