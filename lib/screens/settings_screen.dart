import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import 'package:url_launcher/url_launcher_string.dart';
import '../theme/app_theme.dart';
import '../providers/settings_providers.dart';
import '../providers/audio_providers.dart';
import '../providers/theme_provider.dart';
import '../providers/soundboard_providers.dart';
import '../models/audio_settings.dart';
import '../widgets/volume_meter.dart';

class SettingsScreen extends ConsumerStatefulWidget {
  const SettingsScreen({super.key});

  @override
  ConsumerState<SettingsScreen> createState() => _SettingsScreenState();
}

class _SettingsScreenState extends ConsumerState<SettingsScreen> {
  bool _showDebugTable = false;

  @override
  Widget build(BuildContext context) {
    final settings = ref.watch(audioSettingsProvider);

    return SingleChildScrollView(
      padding: const EdgeInsets.all(32),
      child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
        Text('Settings',
            style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 32,
                fontWeight: FontWeight.w800)),
        const SizedBox(height: 6),
        Text(
            'Configure audio devices, theme, and application preferences.',
            style:
                TextStyle(color: AppColors.textSecondary, fontSize: 14)),
        const SizedBox(height: 32),

        // AUDIO DEVICES — simple section
        _sectionHeader('Audio Devices', Icons.headset_mic_rounded),
        const SizedBox(height: 16),
        _card(children: [
          // Microphone dropdown
          _simpleDeviceSelector(
            title: 'Your Microphone',
            subtitle: 'Your voice routes through VB-Cable so games hear you + clips.',
            icon: Icons.mic_rounded,
            value: settings.selectedInputDeviceId,
            isInput: true,
            onChanged: (v) {
              ref.read(micEngineProvider).stop();
              ref.read(audioSettingsProvider.notifier)
                  .updateSettings(settings.copyWith(selectedInputDeviceId: v));
            },
          ),
          // Mic → VB-Cable status + peak meter
          if (settings.selectedInputDeviceId != null) ...[
            const SizedBox(height: 12),
            _buildMicMonitorSection(settings),
          ],
          const SizedBox(height: 24),

          // Headphones dropdown
          _simpleDeviceSelector(
            title: 'Your Headphones',
            subtitle: 'Choose where you hear the sounds.',
            icon: Icons.headphones_rounded,
            value: settings.selectedMonitorDeviceId,
            isInput: false,
            onChanged: (v) => ref
                .read(audioSettingsProvider.notifier)
                .updateSettings(settings.copyWith(selectedMonitorDeviceId: v)),
          ),
          const SizedBox(height: 12),
          Consumer(
            builder: (context, ref, child) {
              final peak = ref.watch(playbackPeakProvider).valueOrNull ?? 0.0;
              return VolumeMeter(value: peak, label: 'PLAYBACK LEVEL');
            },
          ),
          const SizedBox(height: 20),
          Divider(color: AppColors.border),
          const SizedBox(height: 12),

          // Refresh + Debug
          Row(
            children: [
              TextButton.icon(
                onPressed: () {
                  ref.invalidate(audioEngineProvider);
                  ref.invalidate(systemInputDevicesProvider);
                },
                icon: const Icon(Icons.refresh_rounded, size: 16),
                label: const Text('Refresh Devices', style: TextStyle(fontSize: 12)),
                style: TextButton.styleFrom(foregroundColor: AppColors.primary),
              ),
              const Spacer(),
              TextButton.icon(
                onPressed: () => setState(() => _showDebugTable = !_showDebugTable),
                icon: Icon(_showDebugTable ? Icons.expand_less_rounded : Icons.bug_report_rounded, size: 14),
                label: Text(_showDebugTable ? 'Hide Debug' : 'Show Debug', style: const TextStyle(fontSize: 10)),
                style: TextButton.styleFrom(foregroundColor: AppColors.textHint),
              ),
            ],
          ),
          if (_showDebugTable) ...[ 
            const SizedBox(height: 8),
            _buildDebugDeviceTable(),
          ],
        ]),
        const SizedBox(height: 24),

        // Discord / Voice Chat Integration
        _sectionHeader('Discord & Voice Chat', Icons.campaign_rounded),
        const SizedBox(height: 6),
        Text(
          'To let Discord hear your clips, install VB-Audio Virtual Cable. Then configure SongSpread: select your Mic, select your Headphones, and enable Mic Injection in your Mic settings above.',
          style: TextStyle(color: AppColors.textSecondary, fontSize: 12),
        ),
        const SizedBox(height: 16),
        _card(children: [
          Row(
            children: [
              Icon(Icons.info_outline_rounded, color: AppColors.primary, size: 20),
              const SizedBox(width: 12),
              Expanded(
                child: Text(
                  'In Discord, set your Input Device to "CABLE Output (VB-Audio Virtual Cable)" so your friends can hear both you and your clips.',
                  style: TextStyle(color: AppColors.textPrimary, fontSize: 12),
                ),
              ),
            ],
          ),
        ]),
        const SizedBox(height: 24),

        // AUDIO MIRROR — multi-headset support
        _sectionHeader('Audio Mirror', Icons.headset_rounded),
        const SizedBox(height: 6),
        Text(
          'Share your PC audio with another headset — great for gaming with a friend on the same PC.',
          style: TextStyle(color: AppColors.textSecondary, fontSize: 12),
        ),
        const SizedBox(height: 16),
        _card(children: [
          _AudioMirrorSection(),
        ]),
        const SizedBox(height: 24),

        // APPEARANCE
        _sectionHeader('Appearance', Icons.palette_rounded),
        const SizedBox(height: 16),
        _card(children: [
          Text('App Theme', style: TextStyle(color: AppColors.textPrimary, fontSize: 13, fontWeight: FontWeight.w600)),
          const SizedBox(height: 4),
          Text('Personalize the colors and vibe of SongSpread', style: TextStyle(color: AppColors.textHint, fontSize: 12)),
          const SizedBox(height: 16),
          Wrap(
            spacing: 10,
            runSpacing: 10,
            children: AppThemeType.values.map((type) {
              final data = AppThemes.all[type]!;
              final isSelected = ref.watch(themeProvider) == type;
              return _ThemeCard(
                themeData: data,
                isSelected: isSelected,
                onTap: () => ref.read(themeProvider.notifier).setTheme(type),
              );
            }).toList(),
          ),
        ]),

        const SizedBox(height: 24),

        // ABOUT
        _sectionHeader('About', Icons.info_outline_rounded),
        const SizedBox(height: 16),
        _card(children: [
          Row(children: [
            Icon(Icons.graphic_eq_rounded,
                color: AppColors.primary, size: 28),
            const SizedBox(width: 12),
            Column(
                crossAxisAlignment: CrossAxisAlignment.start,
                children: [
                  Text('SongSpread',
                      style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 16,
                          fontWeight: FontWeight.w700)),
                  Text('v1.0.0 · A modern soundpad for Windows',
                      style: TextStyle(
                          color: AppColors.textHint, fontSize: 12)),
                ]),
          ]),
        ]),
        const SizedBox(height: 32),
        Center(
          child: TextButton.icon(
            onPressed: () => _resetDefaults(ref),
            icon: Icon(Icons.restore_rounded, color: AppColors.error, size: 20),
            label: Text('Reset to Defaults', style: TextStyle(color: AppColors.error, fontSize: 14)),
          ),
        ),
        const SizedBox(height: 32),
      ]),
    );
  }

  Widget _buildMicMonitorSection(AudioSettings settings) {
    final status = ref.watch(micRoutingStatusProvider);
    
    Color statusColor;
    String statusText;
    bool showMeter = false;

    switch (status) {
      case MicRoutingStatus.active:
        statusColor = AppColors.success;
        statusText = 'Mic Routing Active';
        showMeter = true;
        break;
      case MicRoutingStatus.searching:
        statusColor = Colors.amber;
        statusText = 'Searching for devices...';
        break;
      case MicRoutingStatus.missingCable:
        statusColor = AppColors.error;
        statusText = 'VB-Audio Virtual Cable not found';
        break;
      case MicRoutingStatus.error:
        statusColor = AppColors.error;
        statusText = 'Hardware Error';
        break;
      case MicRoutingStatus.stopped:
        statusColor = AppColors.textHint;
        statusText = 'Mic Routing Stopped';
        break;
    }

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Status indicator row with integrated toggle
        Row(
          children: [
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: statusColor,
                boxShadow: (status == MicRoutingStatus.active || status == MicRoutingStatus.searching) ? [
                  BoxShadow(
                    color: statusColor.withValues(alpha: 0.5),
                    blurRadius: 6,
                  ),
                ] : [],
              ),
            ),
            const SizedBox(width: 8),
            Text(
              statusText,
              style: TextStyle(
                color: statusColor,
                fontSize: 11,
                fontWeight: FontWeight.w600,
                letterSpacing: 0.3,
              ),
            ),
            const Spacer(),
            SizedBox(
              height: 24,
              child: Switch(
                value: settings.micInjectionEnabled,
                onChanged: (val) {
                  ref.read(audioSettingsProvider.notifier).updateSettings(
                    settings.copyWith(micInjectionEnabled: val)
                  );
                },
                activeThumbColor: AppColors.primary,
                activeTrackColor: AppColors.primary.withValues(alpha: 0.3),
                inactiveThumbColor: AppColors.textSecondary,
                inactiveTrackColor: AppColors.surfaceVariant,
              ),
            ),
          ],
        ),

        // Download Button (only if missing)
        if (status == MicRoutingStatus.missingCable) ...[
          const SizedBox(height: 12),
          Container(
            padding: const EdgeInsets.all(12),
            decoration: BoxDecoration(
              color: AppColors.error.withValues(alpha: 0.1),
              borderRadius: BorderRadius.circular(8),
              border: Border.all(color: AppColors.error.withValues(alpha: 0.2)),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: [
                Text(
                  'Install VB-Cable so Discord can hear you and your clips at the same time.',
                  style: TextStyle(color: AppColors.textSecondary, fontSize: 11),
                ),
                const SizedBox(height: 10),
                SizedBox(
                  height: 32,
                  child: ElevatedButton.icon(
                    onPressed: () => launchUrlString('https://vb-audio.com/Cable/'),
                    icon: const Icon(Icons.download_rounded, size: 16),
                    label: const Text('Download VB-Cable', style: TextStyle(fontSize: 12)),
                    style: ElevatedButton.styleFrom(
                      backgroundColor: AppColors.error,
                      foregroundColor: Colors.white,
                      elevation: 0,
                      shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(6)),
                    ),
                  ),
                ),
              ],
            ),
          ),
        ],

        if (showMeter) ...[
          const SizedBox(height: 12),
          Consumer(
            builder: (context, ref, child) {
              final peak = ref.watch(micPeakProvider).valueOrNull ?? 0.0;
              return VolumeMeter(value: peak, label: 'MICROPHONE LEVEL');
            },
          ),
          const SizedBox(height: 12),

          // Volume slider
          Row(
            children: [
              Icon(Icons.volume_up_rounded, color: AppColors.textSecondary, size: 16),
              const SizedBox(width: 8),
              Text('Mic Volume (Discord)', style: TextStyle(color: AppColors.textSecondary, fontSize: 12)),
              const Spacer(),
              Text('${(settings.micMonitorVolume * 100).round()}%',
                  style: TextStyle(color: AppColors.textHint, fontSize: 11)),
            ],
          ),
          Slider(
            value: settings.micMonitorVolume,
            min: 0.0,
            max: 1.0,
            activeColor: AppColors.primary,
            inactiveColor: AppColors.surfaceVariant,
            onChanged: (v) {
              ref.read(micEngineProvider).setVolume(v);
              ref.read(audioSettingsProvider.notifier)
                  .updateSettings(settings.copyWith(micMonitorVolume: v));
            },
          ),
        ],
      ],
    );
  }


  Future<void> _resetDefaults(WidgetRef ref) async {
    final act = await showDialog<bool>(
      context: context,
      builder: (c) => AlertDialog(
        backgroundColor: AppColors.surface,
        title: Text('Reset Settings?', style: TextStyle(color: AppColors.textPrimary)),
        content: Text('This will reset your audio routing, theme, and hotkeys. Are you sure?', style: TextStyle(color: AppColors.textSecondary)),
        actions: [
          TextButton(onPressed: () => Navigator.pop(c, false), child: Text('Cancel', style: TextStyle(color: AppColors.textHint))),
          TextButton(onPressed: () => Navigator.pop(c, true), child: Text('Reset', style: TextStyle(color: AppColors.error))),
        ],
      ),
    );
    if (act == true) {
      final prefs = await SharedPreferences.getInstance();
      await prefs.clear();
      // Reload defaults
      ref.read(audioSettingsProvider.notifier).loadSettings();
      ref.read(themeProvider.notifier).setTheme(AppThemeType.darkGold);
      ref.read(viewModeProvider.notifier).setMode(ViewMode.list);
      ref.read(sortModeProvider.notifier).setMode(SortMode.dateDesc);
      // Restart hint
      if (mounted) {
        ScaffoldMessenger.of(context).showSnackBar(
          SnackBar(content: Text('Settings Reset. Please restart the app for all changes to take effect.'), backgroundColor: AppColors.success),
        );
      }
    }
  }

  Widget _sectionHeader(String title, IconData icon) => Row(children: [
        Icon(icon, color: AppColors.primary, size: 22),
        const SizedBox(width: 10),
        Text(title,
            style: TextStyle(
                color: AppColors.textPrimary,
                fontSize: 18,
                fontWeight: FontWeight.w700)),
      ]);

  Widget _card({required List<Widget> children}) => Container(
      padding: const EdgeInsets.all(20),
      decoration: BoxDecoration(
          color: AppColors.card,
          borderRadius: BorderRadius.circular(16),
          border: Border.all(color: AppColors.border)),
      child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: children));

  Widget _simpleDeviceSelector({
    required String title,
    required String subtitle,
    required IconData icon,
    required String? value,
    required bool isInput,
    required ValueChanged<String?> onChanged,
  }) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Row(children: [
          Icon(icon, color: AppColors.primary, size: 20),
          const SizedBox(width: 10),
          Text(title, style: TextStyle(color: AppColors.textPrimary, fontSize: 15, fontWeight: FontWeight.w600)),
        ]),
        const SizedBox(height: 4),
        Text(subtitle, style: TextStyle(color: AppColors.textHint, fontSize: 12)),
        const SizedBox(height: 12),
        if (isInput)
          _buildInputDropdown(value, onChanged)
        else
          _buildOutputDropdown(value, onChanged),
      ],
    );
  }

  Widget _buildInputDropdown(String? value, ValueChanged<String?> onChanged) {
    final inputDevicesAsync = ref.watch(systemInputDevicesProvider);
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.symmetric(horizontal: 12),
      decoration: BoxDecoration(
        color: AppColors.surfaceVariant,
        borderRadius: BorderRadius.circular(10),
        border: Border.all(color: AppColors.border),
      ),
      child: inputDevicesAsync.when(
        data: (inputs) {
           return DropdownButtonHideUnderline(
             child: DropdownButton<String>(
               value: (value != null && inputs.any((d) => d.name == value)) ? value : null,
               hint: Text('Select Microphone', style: TextStyle(color: AppColors.textHint, fontSize: 13)),
               isExpanded: true,
               dropdownColor: AppColors.surfaceVariant,
               items: inputs.map((d) => DropdownMenuItem(
                 value: d.name,
                 child: Text(d.name, style: TextStyle(color: AppColors.textPrimary, fontSize: 13)),
               )).toList(),
               onChanged: onChanged,
             ),
           );
        },
        loading: () => Padding(padding: const EdgeInsets.all(12), child: Text('Loading...', style: TextStyle(color: AppColors.textHint))),
        error: (_, __) => const Text('Error loading mics'),
      ),
    );
  }

  Widget _buildOutputDropdown(String? value, ValueChanged<String?> onChanged) {
    return StreamBuilder(
      stream: ref.read(audioEngineProvider).audioDevicesStream,
      initialData: ref.read(audioEngineProvider).audioDevices,
      builder: (context, snapshot) {
        final devices = (snapshot.data ?? []).where((d) => d.name != 'auto').toList();

        return Container(
          width: double.infinity,
          padding: const EdgeInsets.symmetric(horizontal: 12),
          decoration: BoxDecoration(
            color: AppColors.surfaceVariant,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(color: AppColors.border),
          ),
          child: DropdownButtonHideUnderline(
            child: DropdownButton<String>(
              value: (value != null && devices.any((d) => d.name == value)) ? value : null,
              hint: Text('Select Headphones', style: TextStyle(color: AppColors.textHint, fontSize: 13)),
              isExpanded: true,
              dropdownColor: AppColors.surfaceVariant,
              items: devices.map((d) => DropdownMenuItem(
                value: d.name,
                child: Text(d.description, style: TextStyle(color: AppColors.textPrimary, fontSize: 13)),
              )).toList(),
              onChanged: onChanged,
            ),
          ),
        );
      },
    );
  }

  Widget _buildDebugDeviceTable() {
    return Container(
      width: double.infinity,
      padding: const EdgeInsets.all(8),
      decoration: BoxDecoration(
        color: Colors.black26,
        borderRadius: BorderRadius.circular(8),
        border: Border.all(color: AppColors.border),
      ),
      child: StreamBuilder(
        stream: ref.read(audioEngineProvider).audioDevicesStream,
        initialData: ref.read(audioEngineProvider).audioDevices,
        builder: (context, snapshot) {
          final devices = snapshot.data ?? [];
          return Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Total enumerated by media_kit: ${devices.length}', style: const TextStyle(color: Colors.white, fontSize: 10, fontWeight: FontWeight.bold)),
              const SizedBox(height: 8),
              SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Table(
                  defaultColumnWidth: const IntrinsicColumnWidth(),
                  border: TableBorder.all(color: Colors.white10),
                  children: [
                    const TableRow(children: [
                      Padding(padding: EdgeInsets.all(4), child: Text('NAME (ID)', style: TextStyle(color: Colors.white54, fontSize: 9))),
                      Padding(padding: EdgeInsets.all(4), child: Text('DESCRIPTION', style: TextStyle(color: Colors.white54, fontSize: 9))),
                    ]),
                    ...devices.map((d) => TableRow(children: [
                      Padding(padding: EdgeInsets.all(4), child: SelectableText(d.name, style: const TextStyle(color: Colors.white70, fontSize: 10))),
                      Padding(padding: EdgeInsets.all(4), child: SelectableText(d.description, style: const TextStyle(color: Colors.white70, fontSize: 10))),
                    ])),
                  ],
                ),
              ),
            ],
          );
        },
      ),
    );
  }
}


class _ThemeCard extends StatefulWidget {
  final AppThemeData themeData;
  final bool isSelected;
  final VoidCallback onTap;

  const _ThemeCard({
    required this.themeData,
    required this.isSelected,
    required this.onTap,
  });

  @override
  State<_ThemeCard> createState() => _ThemeCardState();
}

class _ThemeCardState extends State<_ThemeCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final t = widget.themeData;
    final colors = t.previewColors;

    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 200),
          curve: Curves.easeOutCubic,
          width: 130,
          height: 88,
          decoration: BoxDecoration(
            borderRadius: BorderRadius.circular(12),
            border: Border.all(
              color: widget.isSelected
                  ? t.primary
                  : (_hovered ? t.primary.withValues(alpha: 0.4) : AppColors.border),
              width: widget.isSelected ? 2 : 1,
            ),
            boxShadow: widget.isSelected
                ? [
                    BoxShadow(
                      color: t.primary.withValues(alpha: 0.3),
                      blurRadius: 12,
                      spreadRadius: 1,
                    ),
                  ]
                : (_hovered
                    ? [
                        BoxShadow(
                          color: t.primary.withValues(alpha: 0.15),
                          blurRadius: 8,
                        ),
                      ]
                    : []),
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                colors.isNotEmpty ? colors[0] : t.background,
                colors.length > 2 ? colors[2] : t.surface,
              ],
            ),
          ),
          child: Stack(
            children: [
              // Accent stripe at top
              Positioned(
                top: 0,
                left: 0,
                right: 0,
                child: Container(
                  height: 3,
                  decoration: BoxDecoration(
                    borderRadius: const BorderRadius.vertical(top: Radius.circular(11)),
                    gradient: LinearGradient(
                      colors: [
                        t.primary,
                        colors.length > 1 ? colors[1] : t.primaryLight,
                      ],
                    ),
                  ),
                ),
              ),
              // Color dots
              Positioned(
                top: 12,
                right: 10,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    _dot(t.primary),
                    const SizedBox(width: 4),
                    _dot(t.primaryLight),
                    const SizedBox(width: 4),
                    _dot(t.surface),
                  ],
                ),
              ),
              // Name + description
              Positioned(
                bottom: 10,
                left: 10,
                right: 10,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: [
                    Text(
                      t.name,
                      style: TextStyle(
                        color: t.textPrimary,
                        fontSize: 11,
                        fontWeight: FontWeight.w700,
                        letterSpacing: 0.3,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                    const SizedBox(height: 1),
                    Text(
                      t.description,
                      style: TextStyle(
                        color: t.textSecondary,
                        fontSize: 9,
                      ),
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                    ),
                  ],
                ),
              ),
              // Check indicator
              if (widget.isSelected)
                Positioned(
                  top: 10,
                  left: 10,
                  child: Container(
                    width: 20,
                    height: 20,
                    decoration: BoxDecoration(
                      color: t.primary,
                      shape: BoxShape.circle,
                      boxShadow: [
                        BoxShadow(
                          color: t.primary.withValues(alpha: 0.4),
                          blurRadius: 6,
                        ),
                      ],
                    ),
                    child: const Icon(Icons.check_rounded, color: Colors.white, size: 14),
                  ),
                ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _dot(Color color) {
    return Container(
      width: 8,
      height: 8,
      decoration: BoxDecoration(
        color: color,
        shape: BoxShape.circle,
        border: Border.all(color: Colors.white12, width: 0.5),
      ),
    );
  }
}

/// Audio Mirror section — detects Stereo Mix and lets users add extra headsets
/// that hear ALL PC audio (not just SongSpread sounds).
class _AudioMirrorSection extends ConsumerStatefulWidget {
  @override
  ConsumerState<_AudioMirrorSection> createState() => _AudioMirrorSectionState();
}

class _AudioMirrorSectionState extends ConsumerState<_AudioMirrorSection> {
  @override
  Widget build(BuildContext context) {
    final settings = ref.watch(audioSettingsProvider);
    final inputDevicesAsync = ref.watch(systemInputDevicesProvider);

    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        // Loopback source status
        _buildLoopbackStatus(inputDevicesAsync),
        const SizedBox(height: 16),

        // Active extra headsets
        ...settings.extraMonitorDeviceIds.asMap().entries.map((entry) {
          return _buildExtraHeadsetRow(settings, entry.value, entry.key);
        }),

        // Add button
        const SizedBox(height: 8),
        InkWell(
          onTap: () => _showAddHeadsetDialog(settings),
          borderRadius: BorderRadius.circular(8),
          child: Container(
            padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 10),
            decoration: BoxDecoration(
              border: Border.all(color: AppColors.border),
              borderRadius: BorderRadius.circular(8),
            ),
            child: Row(
              mainAxisSize: MainAxisSize.min,
              children: [
                Icon(Icons.add_rounded, color: AppColors.primary, size: 18),
                const SizedBox(width: 8),
                Text(
                  'Add Another Headset',
                  style: TextStyle(
                    color: AppColors.primary,
                    fontSize: 13,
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

  Widget _buildLoopbackStatus(AsyncValue inputDevicesAsync) {
    return inputDevicesAsync.when(
      data: (inputs) {
        final loopbackKeywords = ['stereo mix', 'what u hear', 'loopback', 'wave out mix', 'output mix'];
        final hasLoopback = (inputs as List).any((d) =>
            loopbackKeywords.any((k) => d.name.toLowerCase().contains(k)));

        return Container(
          padding: const EdgeInsets.all(12),
          decoration: BoxDecoration(
            color: hasLoopback
                ? AppColors.success.withValues(alpha: 0.08)
                : Colors.amber.withValues(alpha: 0.08),
            borderRadius: BorderRadius.circular(10),
            border: Border.all(
              color: hasLoopback
                  ? AppColors.success.withValues(alpha: 0.3)
                  : Colors.amber.withValues(alpha: 0.3),
            ),
          ),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Row(
                children: [
                  Container(
                    width: 8,
                    height: 8,
                    decoration: BoxDecoration(
                      shape: BoxShape.circle,
                      color: hasLoopback ? AppColors.success : Colors.amber,
                      boxShadow: [
                        BoxShadow(
                          color: (hasLoopback ? AppColors.success : Colors.amber)
                              .withValues(alpha: 0.5),
                          blurRadius: 6,
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 10),
                  Text(
                    hasLoopback
                        ? 'Stereo Mix Detected — Ready to Mirror'
                        : 'Stereo Mix Not Found',
                    style: TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 13,
                      fontWeight: FontWeight.w600,
                    ),
                  ),
                ],
              ),
              if (!hasLoopback) ...[
                const SizedBox(height: 10),
                Text(
                  'To enable Audio Mirror, you need to enable Stereo Mix:',
                  style: TextStyle(color: AppColors.textSecondary, fontSize: 12),
                ),
                const SizedBox(height: 8),
                Container(
                  padding: const EdgeInsets.all(10),
                  decoration: BoxDecoration(
                    color: AppColors.surfaceVariant,
                    borderRadius: BorderRadius.circular(8),
                  ),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      _step('1', 'Right-click the speaker icon in your taskbar'),
                      _step('2', 'Click "Sounds" then go to "Recording" tab'),
                      _step('3', 'Right-click empty area and check "Show Disabled Devices"'),
                      _step('4', 'Right-click "Stereo Mix" and click "Enable"'),
                      _step('5', 'Click OK, then click "Refresh Devices" below'),
                    ],
                  ),
                ),
                const SizedBox(height: 8),
                TextButton.icon(
                  onPressed: () {
                    ref.invalidate(systemInputDevicesProvider);
                    setState(() {});
                  },
                  icon: const Icon(Icons.refresh_rounded, size: 16),
                  label: const Text('Refresh Devices', style: TextStyle(fontSize: 12)),
                  style: TextButton.styleFrom(foregroundColor: AppColors.primary),
                ),
              ] else ...[
                const SizedBox(height: 4),
                Text(
                  'Add a headset below and it will hear everything your PC plays.',
                  style: TextStyle(color: AppColors.textHint, fontSize: 11),
                ),
              ],
            ],
          ),
        );
      },
      loading: () => Text('Checking audio devices...', style: TextStyle(color: AppColors.textHint, fontSize: 12)),
      error: (_, __) => Text('Error checking devices', style: TextStyle(color: AppColors.error, fontSize: 12)),
    );
  }

  Widget _step(String number, String text) {
    return Padding(
      padding: const EdgeInsets.symmetric(vertical: 3),
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.start,
        children: [
          Container(
            width: 20,
            height: 20,
            alignment: Alignment.center,
            decoration: BoxDecoration(
              shape: BoxShape.circle,
              color: AppColors.primary.withValues(alpha: 0.2),
            ),
            child: Text(number, style: TextStyle(color: AppColors.primary, fontSize: 11, fontWeight: FontWeight.w700)),
          ),
          const SizedBox(width: 8),
          Expanded(
            child: Text(text, style: TextStyle(color: AppColors.textSecondary, fontSize: 12)),
          ),
        ],
      ),
    );
  }

  Widget _buildExtraHeadsetRow(AudioSettings settings, String deviceId, int index) {
    // We try to find the device name from the available playback devices
    final devicesRes = ref.watch(systemPlaybackDevicesProvider);
    final label = devicesRes.maybeWhen(
      data: (list) {
        final match = list.where((d) => d.id == deviceId || d.name == deviceId);
        return match.isNotEmpty ? match.first.name : deviceId;
      },
      orElse: () => deviceId,
    );

    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Container(
        padding: const EdgeInsets.symmetric(horizontal: 14, vertical: 10),
        decoration: BoxDecoration(
          color: AppColors.surfaceVariant,
          borderRadius: BorderRadius.circular(10),
          border: Border.all(color: AppColors.border),
        ),
        child: Row(
          children: [
            Icon(Icons.headset_rounded, color: AppColors.primary, size: 18),
            const SizedBox(width: 10),
            Text(
              'Headset ${index + 2}',
              style: TextStyle(
                color: AppColors.textSecondary,
                fontSize: 12,
                fontWeight: FontWeight.w600,
              ),
            ),
            const SizedBox(width: 10),
            Expanded(
              child: Text(
                label,
                style: TextStyle(color: AppColors.textPrimary, fontSize: 13),
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
              ),
            ),
            Container(
              width: 8,
              height: 8,
              decoration: BoxDecoration(
                shape: BoxShape.circle,
                color: AppColors.success,
                boxShadow: [
                  BoxShadow(color: AppColors.success.withValues(alpha: 0.5), blurRadius: 4),
                ],
              ),
            ),
            const SizedBox(width: 12),
            // Live Mirror Meter
            Expanded(
              flex: 2,
              child: Consumer(
                builder: (context, ref, child) {
                  final peak = ref.watch(mirrorPeakProvider(deviceId)).valueOrNull ?? 0.0;
                  return VolumeMeter(value: peak, height: 4);
                },
              ),
            ),
            const SizedBox(width: 12),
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
                child: Icon(Icons.close_rounded, color: AppColors.error, size: 18),
              ),
            ),
          ],
        ),
      ),
    );
  }

  void _showAddHeadsetDialog(AudioSettings settings) {
    final devicesRes = ref.read(systemPlaybackDevicesProvider);
    final devices = devicesRes.valueOrNull?.where((d) {
      if (d.id == 'Default') return false;
      if (d.id == settings.selectedMonitorDeviceId) return false;
      if (settings.extraMonitorDeviceIds.contains(d.id)) return false;
      final lower = d.name.toLowerCase();
      if (lower.contains('cable input') || lower.contains('voicemeeter')) return false;
      return true;
    }).toList() ?? [];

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
        title: Row(
          children: [
            Icon(Icons.headset_rounded, color: AppColors.primary, size: 22),
            const SizedBox(width: 10),
            Text('Add Headset', style: TextStyle(color: AppColors.textPrimary, fontSize: 16, fontWeight: FontWeight.w700)),
          ],
        ),
        content: SizedBox(
          width: 350,
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Select the headset your friend will use:',
                  style: TextStyle(color: AppColors.textSecondary, fontSize: 13)),
              const SizedBox(height: 12),
              ...devices.map((d) => Padding(
                padding: const EdgeInsets.only(bottom: 4),
                child: ListTile(
                  leading: Icon(Icons.headset_rounded, color: AppColors.primary),
                  title: Text(d.name,
                      style: TextStyle(color: AppColors.textPrimary, fontSize: 13)),
                  shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
                  hoverColor: AppColors.primary.withValues(alpha: 0.1),
                  tileColor: AppColors.surfaceVariant,
                  onTap: () {
                    final updatedList = List<String>.from(settings.extraMonitorDeviceIds)
                      ..add(d.id);
                    ref.read(audioSettingsProvider.notifier).updateSettings(
                        settings.copyWith(extraMonitorDeviceIds: updatedList));
                    Navigator.pop(ctx);
                  },
                ),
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
}

