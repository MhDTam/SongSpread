import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:hotkey_manager/hotkey_manager.dart';
import '../providers/hotkey_providers.dart';
import '../theme/app_theme.dart';

class GlobalHotkeyCaptureDialog extends ConsumerStatefulWidget {
  final String actionLabel;
  final HotKey? currentKey;
  final ValueChanged<HotKey?> onSave;

  const GlobalHotkeyCaptureDialog({
    super.key,
    required this.actionLabel,
    this.currentKey,
    required this.onSave,
  });

  @override
  ConsumerState<GlobalHotkeyCaptureDialog> createState() => _GlobalHotkeyCaptureDialogState();
}

class _GlobalHotkeyCaptureDialogState extends ConsumerState<GlobalHotkeyCaptureDialog> {
  HotKey? _capturedHotKey;
  bool _conflict = false;

  @override
  void initState() {
    super.initState();
    _capturedHotKey = widget.currentKey;
  }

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
            Icon(Icons.keyboard_outlined, color: AppColors.primary, size: 48),
            const SizedBox(height: 16),
            Text(
              'Assign Global Hotkey',
              style: TextStyle(
                  color: AppColors.textPrimary,
                  fontSize: 22,
                  fontWeight: FontWeight.w700),
            ),
            const SizedBox(height: 8),
            Text(
              'Action: ${widget.actionLabel}',
              textAlign: TextAlign.center,
              style: TextStyle(color: AppColors.textSecondary, fontSize: 13),
            ),
            const SizedBox(height: 24),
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
                    _conflict = ref.read(hotkeyServiceProvider).hasConflict(hotKey);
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
                   Text('Hotkey already in use', style: TextStyle(color: AppColors.error, fontSize: 13)),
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
                    widget.onSave(null);
                    Navigator.of(context).pop();
                  },
                  style: TextButton.styleFrom(foregroundColor: AppColors.error),
                  child: const Text('Clear Hotkey'),
                ),
                Row(
                  children: [
                    TextButton(
                      onPressed: () => Navigator.of(context).pop(),
                      child: const Text('Cancel', style: TextStyle(color: Colors.white)),
                    ),
                    const SizedBox(width: 8),
                    ElevatedButton(
                      style: ElevatedButton.styleFrom(
                        backgroundColor: AppColors.primary,
                        foregroundColor: AppColors.background,
                      ),
                      onPressed: (_capturedHotKey == null || _conflict)
                          ? null
                          : () {
                              widget.onSave(_capturedHotKey);
                              Navigator.of(context).pop();
                            },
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
}
