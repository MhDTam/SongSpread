import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../providers/audio_providers.dart';
import '../providers/settings_providers.dart';

Future<void> showVolumeMixerDialog(BuildContext context) {
  return showDialog(
    context: context,
    builder: (ctx) => const _VolumeMixerDialog(),
  );
}

class _VolumeMixerDialog extends ConsumerWidget {
  const _VolumeMixerDialog();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final settings = ref.watch(audioSettingsProvider);
    final extras = settings.extraMonitorDeviceIds;

    return AlertDialog(
      backgroundColor: AppColors.surface,
      title: Row(
        children: [
          Icon(Icons.tune_rounded, color: AppColors.primary, size: 22),
          const SizedBox(width: 10),
          Text(
            'Volume Mixer',
            style: TextStyle(
              color: AppColors.textPrimary,
              fontSize: 16,
              fontWeight: FontWeight.w700,
            ),
          ),
        ],
      ),
      content: SizedBox(
        width: 350,
        child: Column(
          mainAxisSize: MainAxisSize.min,
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            // Primary headset volume (App Master)
            Text(
              'This controls the master app volume. NOTE: Since extra headsets mirror the entire PC, lowering this lowers the app volume for everyone.',
              style: TextStyle(color: AppColors.textHint, fontSize: 11),
            ),
            const SizedBox(height: 12),
            _HeadsetVolumeSlider(
              label: 'App Master Volume',
              icon: Icons.apps_rounded,
              initialVolume: settings.monitorVolume,
              color: AppColors.primary,
              onChanged: (v) {
                // Apply to engine immediately
                ref.read(audioEngineProvider).setMonitorVolume(v);
              },
              onChangeEnd: (v) {
                // Persist settings on drag end
                ref.read(audioSettingsProvider.notifier).updateSettings(
                    settings.copyWith(monitorVolume: v));
              },
            ),
            
            if (extras.isNotEmpty) ...[
              const SizedBox(height: 16),
              const Divider(color: Colors.white10, height: 1),
              const SizedBox(height: 16),
              
              Text(
                'Extra Headsets (Overall Volume)',
                style: TextStyle(color: AppColors.textSecondary, fontSize: 12, fontWeight: FontWeight.w600),
              ),
              const SizedBox(height: 12),
              
              // Extra headset volumes
              ...extras.asMap().entries.map((entry) {
                final index = entry.key;
                final deviceId = entry.value;
                final vol = settings.extraMonitorVolumes[deviceId] ?? 1.0;

                // Get device label
                final devices = ref.read(audioEngineProvider).audioDevices;
                final match = devices.where((d) => d.name == deviceId);
                final shortLabel = match.isNotEmpty
                    ? _shortenLabel(match.first.description)
                    : 'Headset ${index + 2}';

                return Padding(
                  padding: const EdgeInsets.only(bottom: 8),
                  child: _HeadsetVolumeSlider(
                    label: shortLabel,
                    icon: Icons.headset_rounded,
                    initialVolume: vol,
                    color: _headsetColor(index),
                    onChanged: (v) {
                      // Apply to the engine directly for immediate effect without lag
                      ref.read(audioEngineProvider).setMirrorVolume(deviceId, v);
                    },
                    onChangeEnd: (v) {
                      // Persist on drag end
                      final updated = Map<String, double>.from(settings.extraMonitorVolumes);
                      updated[deviceId] = v;
                      ref.read(audioSettingsProvider.notifier).updateSettings(
                          settings.copyWith(extraMonitorVolumes: updated));
                    },
                  ),
                );
              }),
            ],
          ],
        ),
      ),
      actions: [
        TextButton(
          onPressed: () => Navigator.pop(context),
          child: Text('Close', style: TextStyle(color: AppColors.textHint)),
        ),
      ],
    );
  }

  String _shortenLabel(String label) {
    if (label.length <= 16) return label;
    final parts = label.split(RegExp(r'[\s\(\)]'));
    if (parts.isNotEmpty && parts.first.length > 2) return parts.first;
    return '${label.substring(0, 14)}…';
  }

  Color _headsetColor(int index) {
    const colors = [
      Color(0xFF4CAF50), // Green
      Color(0xFFFF9800), // Orange
      Color(0xFF2196F3), // Blue
      Color(0xFFE91E63), // Pink
    ];
    return colors[index % colors.length];
  }
}

class _HeadsetVolumeSlider extends StatefulWidget {
  final String label;
  final IconData icon;
  final double initialVolume;
  final Color color;
  final ValueChanged<double> onChanged;
  final ValueChanged<double> onChangeEnd;

  const _HeadsetVolumeSlider({
    required this.label,
    required this.icon,
    required this.initialVolume,
    required this.color,
    required this.onChanged,
    required this.onChangeEnd,
  });

  @override
  State<_HeadsetVolumeSlider> createState() => _HeadsetVolumeSliderState();
}

class _HeadsetVolumeSliderState extends State<_HeadsetVolumeSlider> {
  late double _currentVolume;

  @override
  void initState() {
    super.initState();
    _currentVolume = widget.initialVolume;
  }

  @override
  void didUpdateWidget(covariant _HeadsetVolumeSlider oldWidget) {
    super.didUpdateWidget(oldWidget);
    // Sync external changes (e.g., initial load) if significant, otherwise rely on local dragging.
    if ((oldWidget.initialVolume - widget.initialVolume).abs() > 0.01) {
      _currentVolume = widget.initialVolume;
    }
  }

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(widget.icon, color: widget.color, size: 14),
            const SizedBox(width: 8),
            Text(
              widget.label,
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 12,
                fontWeight: FontWeight.w600,
              ),
            ),
            const Spacer(),
            Text(
              '${(_currentVolume * 100).round()}%',
              style: TextStyle(
                color: AppColors.textHint,
                fontSize: 11,
                fontWeight: FontWeight.w600,
              ),
            ),
          ],
        ),
        const SizedBox(height: 6),
        SliderTheme(
          data: SliderThemeData(
            trackHeight: 4,
            thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
            activeTrackColor: widget.color,
            inactiveTrackColor: widget.color.withValues(alpha: 0.15),
            thumbColor: widget.color,
            overlayShape: const RoundSliderOverlayShape(overlayRadius: 14),
            overlayColor: widget.color.withValues(alpha: 0.15),
          ),
          child: Slider(
            value: _currentVolume,
            min: 0,
            max: 1,
            onChanged: (v) {
              setState(() {
                _currentVolume = v;
              });
              widget.onChanged(v);
            },
            onChangeEnd: widget.onChangeEnd,
          ),
        ),
      ],
    );
  }
}

