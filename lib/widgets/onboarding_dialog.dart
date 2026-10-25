import 'dart:async';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:google_fonts/google_fonts.dart';
import 'package:url_launcher/url_launcher_string.dart';
import '../theme/app_theme.dart';
import '../providers/settings_providers.dart';
import '../providers/audio_providers.dart';

class OnboardingDialog extends ConsumerStatefulWidget {
  const OnboardingDialog({super.key});

  @override
  ConsumerState<OnboardingDialog> createState() => _OnboardingDialogState();
}

class _OnboardingDialogState extends ConsumerState<OnboardingDialog> {
  int _currentStep = 0;
  bool _installing = false;
  double _installProgress = 0.0;
  String? _installError;

  // Selected devices during setup
  String? _selectedMic;
  String? _selectedOutput;

  @override
  void initState() {
    super.initState();
    // Default to system defaults if available
    _selectedMic = ref.read(audioSettingsProvider).selectedInputDeviceId;
    _selectedOutput = ref.read(audioSettingsProvider).selectedMonitorDeviceId;
  }

  @override
  Widget build(BuildContext context) {
    return Dialog(
      backgroundColor: Colors.transparent,
      insetPadding: const EdgeInsets.symmetric(horizontal: 40, vertical: 24),
      child: Container(
        width: 600,
        height: 520,
        decoration: BoxDecoration(
          color: AppColors.surface,
          borderRadius: BorderRadius.circular(AppTheme.borderRadiusLg),
          border: Border.all(color: AppColors.border),
          boxShadow: [
            BoxShadow(
              color: Colors.black.withValues(alpha: 0.5),
              blurRadius: 32,
              spreadRadius: -8,
            ),
          ],
        ),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(AppTheme.borderRadiusLg),
          child: Stack(
            children: [
              // Background Gradient
              Positioned.fill(
                child: Container(
                  decoration: BoxDecoration(
                    gradient: LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [
                        AppColors.primarySubtle.withValues(alpha: 0.1),
                        Colors.transparent,
                        AppColors.primarySubtle.withValues(alpha: 0.05),
                      ],
                    ),
                  ),
                ),
              ),

              Column(
                children: [
                  // Progress Bar at top
                  LinearProgressIndicator(
                    value: (_currentStep + 1) / 4,
                    backgroundColor: Colors.transparent,
                    color: AppColors.primary,
                    minHeight: 3,
                  ),

                  Expanded(
                    child: Padding(
                      padding: const EdgeInsets.all(40),
                      child: AnimatedSwitcher(
                        duration: const Duration(milliseconds: 300),
                        child: _buildCurrentStep(),
                      ),
                    ),
                  ),

                  // Bottom Action Bar
                  Container(
                    padding: const EdgeInsets.all(24),
                    decoration: BoxDecoration(
                      color: AppColors.background.withValues(alpha: 0.5),
                      border: Border(top: BorderSide(color: AppColors.border)),
                    ),
                    child: Row(
                      mainAxisAlignment: MainAxisAlignment.end,
                      children: [
                        if (_currentStep > 0 && !_installing)
                          TextButton(
                            onPressed: () => setState(() => _currentStep--),
                            child: Text('BACK', style: TextStyle(color: AppColors.textHint, letterSpacing: 1)),
                          ),
                        const SizedBox(width: 16),
                        if (_currentStep < 3)
                          ElevatedButton(
                            onPressed: _canGoNext() ? () => setState(() => _currentStep++) : null,
                            child: Text(_currentStep == 0 ? "LET'S START" : 'NEXT STEP'),
                          )
                        else
                          ElevatedButton(
                            onPressed: _finishSetup,
                            style: ElevatedButton.styleFrom(
                              backgroundColor: AppColors.success,
                              foregroundColor: Colors.white,
                            ),
                            child: const Text('GO TO SOUNDBOARD'),
                          ),
                      ],
                    ),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  bool _canGoNext() {
    if (_installing) return false;
    return true;
  }

  Widget _buildCurrentStep() {
    switch (_currentStep) {
      case 0:
        return _buildStepWelcome();
      case 1:
        return _buildStepCableCheck();
      case 2:
        return _buildStepDeviceSelection();
      case 3:
        return _buildStepFinish();
      default:
        return Container();
    }
  }

  Widget _buildStepWelcome() {
    return Column(
      key: const ValueKey(0),
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Icon(Icons.graphic_eq_rounded, color: AppColors.primary, size: 80),
        const SizedBox(height: 32),
        Text(
          'Welcome to SongSpread',
          style: GoogleFonts.inter(
            color: AppColors.textPrimary,
            fontSize: 28,
            fontWeight: FontWeight.w800,
          ),
        ),
        const SizedBox(height: 16),
        Text(
          'The modern soundboard for Windows. Let\'s get your audio routed correctly so you can start sharing sounds in Discord and Games.',
          textAlign: TextAlign.center,
          style: TextStyle(color: AppColors.textSecondary, fontSize: 15, height: 1.5),
        ),
      ],
    );
  }

  Widget _buildStepCableCheck() {
    final cableService = ref.read(virtualCableServiceProvider);
    final hasCable = cableService.hasVirtualCable();

    return Column(
      key: const ValueKey(1),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _stepHeader('Virtual Audio Cable', 'Required for others to hear your sounds.'),
        const SizedBox(height: 24),
        Container(
          padding: const EdgeInsets.all(20),
          decoration: BoxDecoration(
            color: AppColors.card,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: hasCable ? AppColors.success.withValues(alpha: 0.3) : AppColors.border),
          ),
          child: Row(
            children: [
              Container(
                width: 48,
                height: 48,
                decoration: BoxDecoration(
                  color: (hasCable ? AppColors.success : Colors.amber).withValues(alpha: 0.1),
                  shape: BoxShape.circle,
                ),
                child: Icon(
                  hasCable ? Icons.check_circle_rounded : Icons.warning_amber_rounded,
                  color: hasCable ? AppColors.success : Colors.amber,
                ),
              ),
              const SizedBox(width: 20),
              Expanded(
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: [
                    Text(
                      hasCable ? 'Virtual Cable Detected!' : 'No Virtual Cable Found',
                      style: TextStyle(color: AppColors.textPrimary, fontWeight: FontWeight.bold, fontSize: 16),
                    ),
                    const SizedBox(height: 4),
                    Text(
                      hasCable 
                        ? 'You are all set for high-quality mic injection.' 
                        : 'You need VB-Audio Cable to route sounds into other apps.',
                      style: TextStyle(color: AppColors.textSecondary, fontSize: 13),
                    ),
                  ],
                ),
              ),
            ],
          ),
        ),
        const SizedBox(height: 32),
        if (!hasCable) ...[
          if (_installing) ...[
            Column(
              children: [
                LinearProgressIndicator(value: _installProgress, color: AppColors.primary, backgroundColor: AppColors.border),
                const SizedBox(height: 8),
                Text('Installing VB-Cable... Please accept the Windows prompt.', 
                  style: TextStyle(color: AppColors.primary, fontSize: 12, fontWeight: FontWeight.w600)),
              ],
            ),
          ] else ...[
            SizedBox(
              width: double.infinity,
              height: 50,
              child: ElevatedButton.icon(
                onPressed: _startAutoInstall,
                icon: const Icon(Icons.bolt_rounded),
                label: const Text('INSTALL AUTOMATICALLY (RECOMMENDED)'),
                style: ElevatedButton.styleFrom(
                  backgroundColor: AppColors.primary,
                  foregroundColor: AppColors.background,
                ),
              ),
            ),
            const SizedBox(height: 12),
            Center(
              child: TextButton(
                onPressed: () => launchUrlString('https://vb-audio.com/Cable/'),
                child: Text('Download Manually', style: TextStyle(color: AppColors.textHint, fontSize: 12)),
              ),
            ),
          ],
          if (_installError != null) ...[
            const SizedBox(height: 12),
            Text(_installError!, style: TextStyle(color: AppColors.error, fontSize: 12)),
          ],
        ] else ...[
          const Spacer(),
          Center(
            child: Icon(Icons.check_circle_outline_rounded, color: AppColors.success, size: 64),
          ),
          const Spacer(),
        ],
      ],
    );
  }

  Widget _buildStepDeviceSelection() {
    return Column(
      key: const ValueKey(2),
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        _stepHeader('Device Setup', 'Where do you hear sounds, and where is your mic?'),
        const SizedBox(height: 32),
        
        // Mic Selector
        _label('Your Microphone'),
        _buildMicDropdown(),
        const SizedBox(height: 24),

        // Headphones Selector
        _label('Your Headphones'),
        _buildOutputDropdown(),
        
        const SizedBox(height: 16),
        Text(
          'Tip: You can change these anytime in the settings.',
          style: TextStyle(color: AppColors.textHint, fontSize: 11, fontStyle: FontStyle.italic),
        ),
      ],
    );
  }

  Widget _buildStepFinish() {
    return Column(
      key: const ValueKey(3),
      mainAxisAlignment: MainAxisAlignment.center,
      children: [
        Container(
          padding: const EdgeInsets.all(24),
          decoration: BoxDecoration(
            color: AppColors.success.withValues(alpha: 0.1),
            shape: BoxShape.circle,
          ),
          child: Icon(Icons.auto_awesome_rounded, color: AppColors.success, size: 80),
        ),
        const SizedBox(height: 32),
        Text(
          'You\'re Ready!',
          style: GoogleFonts.inter(
            color: AppColors.textPrimary,
            fontSize: 28,
            fontWeight: FontWeight.w800,
          ),
        ),
        const SizedBox(height: 16),
        Text(
          'SoundSpread is configured and ready. We\'ve enabled Mic Injection automatically so you can start playing sounds right away.',
          textAlign: TextAlign.center,
          style: TextStyle(color: AppColors.textSecondary, fontSize: 15, height: 1.5),
        ),
      ],
    );
  }

  Widget _stepHeader(String title, String subtitle) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        Text(title, style: TextStyle(color: AppColors.textPrimary, fontSize: 22, fontWeight: FontWeight.bold)),
        const SizedBox(height: 4),
        Text(subtitle, style: TextStyle(color: AppColors.textSecondary, fontSize: 14)),
      ],
    );
  }

  Widget _label(String text) {
    return Padding(
      padding: const EdgeInsets.only(bottom: 8),
      child: Text(text.toUpperCase(), style: TextStyle(color: AppColors.textHint, fontSize: 11, fontWeight: FontWeight.bold, letterSpacing: 1)),
    );
  }

  Widget _buildMicDropdown() {
    final inputDevicesAsync = ref.watch(systemInputDevicesProvider);
    return inputDevicesAsync.when(
      data: (inputs) => _dropdownContainer(
        child: DropdownButton<String>(
          value: (inputs.any((d) => d.name == _selectedMic)) ? _selectedMic : null,
          isExpanded: true,
          underline: Container(),
          dropdownColor: AppColors.surface,
          items: inputs.map((d) => DropdownMenuItem(
            value: d.name,
            child: Text(d.name, style: TextStyle(color: AppColors.textPrimary, fontSize: 14)),
          )).toList(),
          onChanged: (v) => setState(() => _selectedMic = v),
          hint: Text('Select Microphone', style: TextStyle(color: AppColors.textHint, fontSize: 14)),
        ),
      ),
      loading: () => const LinearProgressIndicator(),
      error: (_, __) => const Text('Error loading mics'),
    );
  }

  Widget _buildOutputDropdown() {
    final devices = ref.watch(audioEngineProvider).audioDevices.where((d) => d.name != 'auto').toList();
    return _dropdownContainer(
      child: DropdownButton<String>(
        value: (devices.any((d) => d.name == _selectedOutput)) ? _selectedOutput : null,
        isExpanded: true,
        underline: Container(),
        dropdownColor: AppColors.surface,
        items: devices.map((d) => DropdownMenuItem(
          value: d.name,
          child: Text(d.description, style: TextStyle(color: AppColors.textPrimary, fontSize: 14)),
        )).toList(),
        onChanged: (v) => setState(() => _selectedOutput = v),
        hint: Text('Select Headphones', style: TextStyle(color: AppColors.textHint, fontSize: 14)),
      ),
    );
  }

  Widget _dropdownContainer({required Widget child}) {
    return Container(
      padding: const EdgeInsets.symmetric(horizontal: 16),
      decoration: BoxDecoration(
        color: AppColors.card,
        borderRadius: BorderRadius.circular(12),
        border: Border.all(color: AppColors.border),
      ),
      child: DropdownButtonHideUnderline(child: child),
    );
  }

  Future<void> _startAutoInstall() async {
    setState(() {
      _installing = true;
      _installProgress = 0.0;
      _installError = null;
    });

    try {
      await ref.read(virtualCableServiceProvider).installVBCable((p) {
        if (mounted) setState(() => _installProgress = p);
      });
      // After install, refresh devices
      ref.invalidate(audioEngineProvider);
      ref.invalidate(systemInputDevicesProvider);
      ref.invalidate(systemPlaybackDevicesProvider);
      
      if (mounted) {
        setState(() {
          _installing = false;
          _installProgress = 1.0;
        });
      }
    } catch (e) {
      if (mounted) {
        setState(() {
          _installing = false;
          _installError = "Installation failed. Please try manual download.";
        });
      }
    }
  }

  void _finishSetup() {
    final settings = ref.read(audioSettingsProvider);
    ref.read(audioSettingsProvider.notifier).updateSettings(settings.copyWith(
      selectedInputDeviceId: _selectedMic,
      selectedMonitorDeviceId: _selectedOutput,
      micInjectionEnabled: true, // Enable by default after onboarding
      setupCompleted: true, // Mark setup as complete
    ));
    
    Navigator.of(context).pop();
  }
}
