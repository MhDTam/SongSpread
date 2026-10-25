import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
// import 'package:record/record.dart'; // No longer needed
import '../theme/app_theme.dart';
import '../models/audio_settings.dart';
import '../providers/audio_providers.dart';
import '../providers/settings_providers.dart';
import '../services/mic_engine_service.dart';
/// Compact quick-setup bar — select mic + headphones, and you're ready to go.
/// Supports multiple headsets for local multiplayer.
/// Shows a VB-Cable install banner when no virtual cable is detected.
class QuickSetupBar extends ConsumerStatefulWidget {
  const QuickSetupBar({super.key});

  @override
  ConsumerState<QuickSetupBar> createState() => _QuickSetupBarState();
}

class _QuickSetupBarState extends ConsumerState<QuickSetupBar> {
  bool _collapsed = false;
  bool _installingCable = false;
  double _installProgress = 0;

  @override
  Widget build(BuildContext context) {
    final settings = ref.watch(audioSettingsProvider);
    final hasCable = ref.watch(virtualCableServiceProvider).hasVirtualCable();
    final inputDevicesAsync = ref.watch(systemInputDevicesProvider);
    final hasMic = settings.selectedInputDeviceId != null;
    final hasHeadphones = settings.selectedMonitorDeviceId != null;
    final isReady = hasCable && hasMic && hasHeadphones;

    return Column(
      children: [
        // VB-Cable install banner (only when no cable detected)
        if (!hasCable) _buildInstallBanner(),

        // Setup bar
        AnimatedContainer(
          duration: const Duration(milliseconds: 250),
          curve: Curves.easeOutCubic,
          margin: const EdgeInsets.fromLTRB(32, 12, 32, 0),
          padding: _collapsed
              ? const EdgeInsets.symmetric(horizontal: 16, vertical: 8)
              : const EdgeInsets.all(16),
          decoration: BoxDecoration(
            color: AppColors.card,
            borderRadius: BorderRadius.circular(14),
            border: Border.all(
              color: isReady
                  ? AppColors.success.withValues(alpha: 0.4)
                  : AppColors.primary.withValues(alpha: 0.4),
            ),
          ),
          child: _collapsed
              ? _buildCollapsedBar(isReady, settings)
              : _buildExpandedBar(settings, inputDevicesAsync, hasCable),
        ),
      ],
    );
  }

  Widget _buildCollapsedBar(bool isReady, AudioSettings settings) {
    final extraCount = settings.extraMonitorDeviceIds.length;
    return GestureDetector(
      onTap: () => setState(() => _collapsed = false),
      behavior: HitTestBehavior.opaque,
      child: Row(
        children: [
          Container(
            width: 8,
            height: 8,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: isReady ? AppColors.success : Colors.amber,
              boxShadow: [
                BoxShadow(
                  color: (isReady ? AppColors.success : Colors.amber)
                      .withValues(alpha: 0.5),
                  blurRadius: 6,
                ),
              ],
            ),
          ),
          const SizedBox(width: 10),
          Text(
            isReady ? 'Audio Ready' : 'Audio Setup Needed',
            style: TextStyle(
              color: AppColors.textSecondary,
              fontSize: 12,
              fontWeight: FontWeight.w600,
            ),
          ),
          if (extraCount > 0) ...[
            const SizedBox(width: 8),
            Container(
              padding: const EdgeInsets.symmetric(horizontal: 6, vertical: 2),
              decoration: BoxDecoration(
                color: AppColors.primary.withValues(alpha: 0.2),
                borderRadius: BorderRadius.circular(10),
              ),
              child: Text(
                '+$extraCount headset${extraCount > 1 ? 's' : ''}',
                style: TextStyle(color: AppColors.primary, fontSize: 10, fontWeight: FontWeight.w700),
              ),
            ),
          ],
          const Spacer(),
          Icon(Icons.expand_more_rounded,
              color: AppColors.textHint, size: 18),
        ],
      ),
    );
  }

  Widget _buildExpandedBar(
    AudioSettings settings,
    AsyncValue<List<NativeAudioDevice>> inputDevicesAsync,
    bool hasCable,
  ) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Title row with collapse button
        Row(
          children: [
            Icon(Icons.tune_rounded, color: AppColors.primary, size: 18),
            const SizedBox(width: 8),
            Text(
              'Quick Setup',
              style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 14,
                fontWeight: FontWeight.w700,
              ),
            ),
            const Spacer(),
            _buildStatusChip(settings, hasCable),
            const SizedBox(width: 8),
            InkWell(
              onTap: () => setState(() => _collapsed = true),
              borderRadius: BorderRadius.circular(6),
              child: Padding(
                padding: const EdgeInsets.all(4),
                child: Icon(Icons.expand_less_rounded,
                    color: AppColors.textHint, size: 18),
              ),
            ),
          ],
        ),
        const SizedBox(height: 14),

        // Two dropdowns side by side
        Row(
          children: [
            // Microphone dropdown
            Expanded(
              child: _buildDeviceDropdown(
                icon: Icons.mic_rounded,
                label: 'Microphone',
                hint: 'Select your mic',
                value: settings.selectedInputDeviceId,
                isInput: true,
                inputDevicesAsync: inputDevicesAsync,
                onChanged: (v) {
                  ref.read(audioSettingsProvider.notifier).updateSettings(
                      settings.copyWith(selectedInputDeviceId: v));
                },
              ),
            ),
            const SizedBox(width: 16),
            // Headphones dropdown
            Expanded(
              child: _buildDeviceDropdown(
                icon: Icons.headphones_rounded,
                label: 'Headphones',
                hint: 'Select your headset',
                value: settings.selectedMonitorDeviceId,
                isInput: false,
                onChanged: (v) {
                  ref.read(audioSettingsProvider.notifier).updateSettings(
                      settings.copyWith(selectedMonitorDeviceId: v));
                },
              ),
            ),
          ],
        ),

        // Extra headsets section
        const SizedBox(height: 12),
        _buildExtraHeadsets(settings),
      ],
    );
  }

  Widget _buildExtraHeadsets(AudioSettings settings) {
    final extras = settings.extraMonitorDeviceIds;

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Existing extra headsets
        ...extras.asMap().entries.map((entry) {
          final index = entry.key;
          final deviceId = entry.value;
          return _buildExtraHeadsetRow(settings, deviceId, index);
        }),

        // Add button
        const SizedBox(height: 4),
        InkWell(
          onTap: () => _showAddHeadsetDialog(settings),
          borderRadius: BorderRadius.circular(8),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 8),
            decoration: BoxDecoration(
              border: Border.all(
                color: AppColors.border,
                style: BorderStyle.solid,
              ),
              borderRadius: BorderRadius.circular(8),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.add_rounded, color: AppColors.primary, size: 16),
                const SizedBox(width: 6),
                Text(
                  'Add Another Headset',
                  style: TextStyle(
                    color: AppColors.primary,
                    fontSize: 12,
                    fontWeight: FontWeight.w600,
                  ),
                ),
              ],
            ),
          ),
        ),
      ],
    );
  }

  Widget _buildExtraHeadsetRow(AudioSettings settings, String deviceId, int index) {
    // Look up device description
    final devices = ref.read(audioEngineProvider).audioDevices;
    final match = devices.where((d) => d.name == deviceId);
    final label = match.isNotEmpty ? match.first.description : deviceId;

    return Padding(
      padding: const EdgeInsets.only(bottom: 6),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
        decoration: BoxDecoration(
          color: AppColors.surfaceVariant,
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: AppColors.border),
        ),
        child: Row(
          children: [
            Icon(Icons.headset_rounded, color: AppColors.primary, size: 16),
            const SizedBox(width: 8),
            Text(
              'Headset ${index + 2}',
              style: TextStyle(
                color: AppColors.textSecondary,
                fontSize: 11,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(width: 8),
            Expanded(
              child: Text(
                label,
                style: TextStyle(color: AppColors.textPrimary, fontSize: 12),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
            InkWell(
              onTap: () {
                final updatedList = List<String>.from(settings.extraMonitorDeviceIds)
                  ..removeAt(index);
                ref.read(audioSettingsProvider.notifier).updateSettings(
                    settings.copyWith(extraMonitorDeviceIds: updatedList));
              },
              borderRadius: BorderRadius.circular(12),
              child: Padding(
                padding: const EdgeInsets.all(4),
                child: Icon(Icons.close_rounded, color: AppColors.error, size: 16),
              ),
            ),
          ],
        ),
      ),
    );
  }

  void _showAddHeadsetDialog(AudioSettings settings) {
    final devices = ref.read(audioEngineProvider).audioDevices.where((d) {
      if (d.name == 'auto') return false;
      // Don't show primary headphones or already-added extras
      if (d.name == settings.selectedMonitorDeviceId) return false;
      if (settings.extraMonitorDeviceIds.contains(d.name)) return false;
      // Hide virtual cables
      final lower = d.description.toLowerCase();
      if (lower.contains('cable input') || lower.contains('voicemeeter')) return false;
      return true;
    }).toList();

    if (devices.isEmpty) {
      ScaffoldMessenger.of(context).showSnackBar(
        SnackBar(
          content: const Text('No additional audio devices found. Plug in another headset.'),
          backgroundColor: AppColors.error,
        ),
      );
      return;
    }

    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        backgroundColor: AppColors.surface,
        title: Text('Add Headset', style: TextStyle(color: AppColors.textPrimary, fontSize: 16, fontWeight: FontWeight.w700)),
        content: SizedBox(
          width: 300,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Select the headset to add:', style: TextStyle(color: AppColors.textSecondary, fontSize: 13)),
              const SizedBox(height: 12),
              ...devices.map((d) => ListTile(
                leading: Icon(Icons.headset_rounded, color: AppColors.primary),
                title: Text(d.description, style: TextStyle(color: AppColors.textPrimary, fontSize: 13)),
                shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
                hoverColor: AppColors.primary.withValues(alpha: 0.1),
                onTap: () {
                  final updatedList = List<String>.from(settings.extraMonitorDeviceIds)
                    ..add(d.name);
                  ref.read(audioSettingsProvider.notifier).updateSettings(
                      settings.copyWith(extraMonitorDeviceIds: updatedList));
                  Navigator.pop(ctx);
                },
              )),
            ],
          ),
        ),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: Text('Cancel', style: TextStyle(color: AppColors.textHint)),
          ),
        ],
      ),
    );
  }

  Widget _buildStatusChip(AudioSettings settings, bool hasCable) {
    final hasMic = settings.selectedInputDeviceId != null;
    final hasHeadphones = settings.selectedMonitorDeviceId != null;
    final isReady = hasCable && hasMic && hasHeadphones;

    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 10, vertical: 4),
      decoration: BoxDecoration(
        color: isReady
            ? AppColors.success.withValues(alpha: 0.15)
            : Colors.amber.withValues(alpha: 0.15),
        borderRadius: BorderRadius.circular(20),
        border: Border.all(
          color: isReady
              ? AppColors.success.withValues(alpha: 0.3)
              : Colors.amber.withValues(alpha: 0.3),
        ),
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            width: 6,
            height: 6,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: isReady ? AppColors.success : Colors.amber,
            ),
          ),
          const SizedBox(width: 6),
          Text(
            isReady
                ? 'Ready'
                : !hasCable
                    ? 'No Virtual Cable'
                    : !hasMic
                        ? 'Select Mic'
                        : 'Select Headphones',
            style: TextStyle(
              color: isReady ? AppColors.success : Colors.amber,
              fontSize: 11,
              fontWeight: FontWeight.w700,
            ),
          ),
        ],
      ),
    );
  }

  Widget _buildDeviceDropdown({
    required IconData icon,
    required String label,
    required String hint,
    required String? value,
    required bool isInput,
    AsyncValue<List<NativeAudioDevice>>? inputDevicesAsync,
    required ValueChanged<String?> onChanged,
  }) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(
          children: [
            Icon(icon, color: AppColors.primary, size: 16),
            const SizedBox(width: 6),
            Text(label,
                style: TextStyle(
                  color: AppColors.textSecondary,
                  fontSize: 11,
                  fontWeight: FontWeight.w600,
                  letterSpacing: 0.3,
                )),
          ],
        ),
        const SizedBox(height: 6),
        Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: 10),
          decoration: BoxDecoration(
            color: AppColors.surfaceVariant,
            borderRadius: BorderRadius.circular(8),
            border: Border.all(color: AppColors.border),
          ),
          child: isInput
              ? _buildInputItems(value, hint, inputDevicesAsync, onChanged)
              : _buildOutputItems(value, hint, onChanged),
        ),
      ],
    );
  }

  Widget _buildInputItems(String? value, String hint,
      AsyncValue<List<NativeAudioDevice>>? inputDevicesAsync,
      ValueChanged<String?> onChanged) {
    if (inputDevicesAsync == null) {
      return _placeholderDropdown(hint);
    }
    return inputDevicesAsync.when(
      data: (inputs) {
        // Filter out virtual cable devices from mic list
        final filtered = inputs.where((d) =>
            !d.name.toLowerCase().contains('cable') &&
            !d.name.toLowerCase().contains('virtual') &&
            !d.name.toLowerCase().contains('voicemeeter')).toList();
        return DropdownButtonHideUnderline(
          child: DropdownButton<String>(
            value: (value != null && filtered.any((d) => d.name == value))
                ? value
                : null,
            hint: Text(hint,
                style: TextStyle(color: AppColors.textHint, fontSize: 12)),
            isExpanded: true,
            dropdownColor: AppColors.surfaceVariant,
            icon: Icon(Icons.keyboard_arrow_down_rounded,
                color: AppColors.textHint, size: 18),
            items: filtered
                .map((d) => DropdownMenuItem(
                      value: d.name,
                      child: Text(d.name,
                          style: TextStyle(
                              color: AppColors.textPrimary, fontSize: 12),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis),
                    ))
                .toList(),
            onChanged: onChanged,
          ),
        );
      },
      loading: () => _placeholderDropdown('Loading mics...'),
      error: (_, __) => _placeholderDropdown('Error loading mics'),
    );
  }

  Widget _buildOutputItems(
      String? value, String hint, ValueChanged<String?> onChanged) {
    return StreamBuilder(
      stream: ref.read(audioEngineProvider).audioDevicesStream,
      initialData: ref.read(audioEngineProvider).audioDevices,
      builder: (context, snapshot) {
        final devices = (snapshot.data ?? []).where((d) {
          if (d.name == 'auto') return false;
          // Hide virtual cables from headphones list
          final lower = d.description.toLowerCase();
          if (lower.contains('cable input') || lower.contains('voicemeeter')) {
            return false;
          }
          return true;
        }).toList();

        return DropdownButtonHideUnderline(
          child: DropdownButton<String>(
            value: (value != null && devices.any((d) => d.name == value))
                ? value
                : null,
            hint: Text(hint,
                style: TextStyle(color: AppColors.textHint, fontSize: 12)),
            isExpanded: true,
            dropdownColor: AppColors.surfaceVariant,
            icon: Icon(Icons.keyboard_arrow_down_rounded,
                color: AppColors.textHint, size: 18),
            items: devices
                .map((d) => DropdownMenuItem(
                      value: d.name,
                      child: Text(d.description,
                          style: TextStyle(
                              color: AppColors.textPrimary, fontSize: 12),
                          maxLines: 1,
                          overflow: TextOverflow.ellipsis),
                    ))
                .toList(),
            onChanged: onChanged,
          ),
        );
      },
    );
  }

  Widget _placeholderDropdown(String text) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 12),
      child: Text(text,
          style: TextStyle(color: AppColors.textHint, fontSize: 12)),
    );
  }

  Widget _buildInstallBanner() {
    return Container(
      margin: const EdgeInsets.fromLTRB(32, 12, 32, 0),
      padding: const EdgeInsets.all(14),
      decoration: BoxDecoration(
        color: Colors.amber.withValues(alpha: 0.08),
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: Colors.amber.withValues(alpha: 0.3)),
      ),
      child: Row(
        children: [
          Icon(Icons.warning_amber_rounded, color: Colors.amber, size: 22),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'VB-Cable Not Installed',
                  style: TextStyle(
                    color: AppColors.textPrimary,
                    fontSize: 13,
                    fontWeight: FontWeight.w700,
                  ),
                ),
                const SizedBox(height: 2),
                Text(
                  'Install VB-Cable to use sounds as a virtual mic in Discord & games.',
                  style: TextStyle(
                    color: AppColors.textSecondary,
                    fontSize: 11,
                  ),
                ),
              ],
            ),
          ),
          const SizedBox(width: 12),
          if (_installingCable)
            SizedBox(
              width: 100,
              child: Column(
                children: [
                  LinearProgressIndicator(
                    value: _installProgress,
                    backgroundColor: AppColors.background,
                    color: Colors.amber,
                    borderRadius: BorderRadius.circular(4),
                  ),
                  const SizedBox(height: 4),
                  Text(
                    _installProgress < 0.5
                        ? 'Downloading...'
                        : _installProgress < 0.7
                            ? 'Extracting...'
                            : 'Installing...',
                    style: TextStyle(
                        color: AppColors.textHint, fontSize: 9),
                  ),
                ],
              ),
            )
          else
            ElevatedButton.icon(
              onPressed: _installVBCable,
              icon: const Icon(Icons.download_rounded, size: 14),
              label: const Text('Install'),
              style: ElevatedButton.styleFrom(
                backgroundColor: Colors.amber,
                foregroundColor: Colors.black87,
                padding:
                    const EdgeInsets.symmetric(horizontal: 14, vertical: 8),
                textStyle: const TextStyle(
                    fontSize: 12, fontWeight: FontWeight.w700),
                shape: RoundedRectangleBorder(
                    borderRadius: BorderRadius.circular(8)),
              ),
            ),
        ],
      ),
    );
  }

  Future<void> _installVBCable() async {
    setState(() {
      _installingCable = true;
      _installProgress = 0;
    });
    try {
      final vac = ref.read(virtualCableServiceProvider);
      await vac.installVBCable((p) {
        if (mounted) setState(() => _installProgress = p);
      });
      await Future.delayed(const Duration(seconds: 3));
      if (mounted) {
        ref.invalidate(systemInputDevicesProvider);
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: const Text('VB-Cable installed successfully!'),
            backgroundColor: AppColors.success,
          ),
        );
      }
    } catch (e) {
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(
            content: Text('Install failed: $e'),
            backgroundColor: AppColors.error,
          ),
        );
      }
    } finally {
      if (mounted) setState(() => _installingCable = false);
    }
  }
}
