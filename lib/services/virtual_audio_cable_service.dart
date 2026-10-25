import 'dart:io';
import 'package:flutter/foundation.dart';
import 'package:path_provider/path_provider.dart';
import 'package:record/record.dart';
import '../services/audio_engine_service.dart';

/// Service that interfaces with the audio engine to detect virtual audio cables
/// and configure audio routing for mic injection.
class VirtualAudioCableService {
  final AudioEngineService _engine;
  final AudioRecorder _audioRecorder = AudioRecorder();
  bool _isInitialized = false;

  bool get isInitialized => _isInitialized;
  List<AudioDevice> get playbackDevices => _engine.audioDevices;

  /// Known virtual audio cable device name patterns
  static const List<String> _virtualCablePatterns = [
    'cable',
    'vb-audio',
    'voicemeeter',
    'vac ', // VAC 4.x
    'voice meeter',
    'sonar',
    'steelseries',
  ];

  VirtualAudioCableService(this._engine);

  /// Initialize the service
  Future<void> initialize() async {
    _isInitialized = true;
  }

  /// Get a list of system input devices (Microphones)
  Future<List<InputDevice>> getInputDevices() async {
    try {
      // the record package requires asking for hasPermission, but on Windows 
      // desktop the permission is usually granted implicitly.
      if (await _audioRecorder.hasPermission()) {
        final devices = await _audioRecorder.listInputDevices();
        return devices;
      }
      return [];
    } catch (e) {
      return [];
    }
  }

  /// Check if any virtual audio cable is detected
  bool hasVirtualCable() {
    return _engine.audioDevices.any((d) => 
      isVirtualCableDevice(d.name) || isVirtualCableDevice(d.description));
  }

  /// Get detected virtual cable devices
  List<AudioDevice> getVirtualCableDevices() {
    return _engine.audioDevices
        .where((d) => isVirtualCableDevice(d.name) || isVirtualCableDevice(d.description)) 
        .toList();
  }

  /// Get the first detected virtual cable device
  AudioDevice? getVirtualCableDevice() {
    final devices = getVirtualCableDevices();
    if (devices.isEmpty) {
      debugPrint('VIRTUAL_CABLE: No virtual cable devices found.');
      return null;
    }

    // Prefer VB-Cable or VoiceMeeter over Sonar if both exist
    final noSonar = devices.where((d) => 
      !d.name.toLowerCase().contains('sonar') && !d.description.toLowerCase().contains('sonar') && 
      !d.name.toLowerCase().contains('steelseries') && !d.description.toLowerCase().contains('steelseries')
    );
    if (noSonar.isNotEmpty) {
       debugPrint('VIRTUAL_CABLE: Selected non-Sonar cable: ${noSonar.first.name} - ${noSonar.first.description}');
       return noSonar.first;
    }
    debugPrint('VIRTUAL_CABLE: Selected fallback cable: ${devices.first.name} - ${devices.first.description}');
    return devices.first;
  }

  /// Get a SteelSeries Sonar device for routing (prefer Aux or Media, else first)
  AudioDevice? getSonarDevice() {
    final devices = getVirtualCableDevices().where((d) => 
      d.name.toLowerCase().contains('sonar') || d.description.toLowerCase().contains('sonar') || 
      d.name.toLowerCase().contains('steelseries') || d.description.toLowerCase().contains('steelseries')
    ).toList();
    
    if (devices.isEmpty) return null;

    final aux = devices.where((d) => d.name.toLowerCase().contains('aux') || d.description.toLowerCase().contains('aux'));
    if (aux.isNotEmpty) return aux.first;

    final media = devices.where((d) => d.name.toLowerCase().contains('media') || d.description.toLowerCase().contains('media'));
    if (media.isNotEmpty) return media.first;

    return devices.first;
  }

  /// Check if a device name matches known virtual cable patterns
  bool isVirtualCableDevice(String deviceName) {
    final lower = deviceName.toLowerCase();
    return _virtualCablePatterns.any((pattern) => lower.contains(pattern));
  }

  /// Get the VB-Cable download URL
  String get vbCableDownloadUrl => 'https://vb-audio.com/Cable/';

  /// Downloads, extracts, and runs the VB-Cable installer with admin privileges.
  Future<void> installVBCable(void Function(double progress) onProgress) async {
    try {
      final tempDir = await getTemporaryDirectory();
      final zipFile = File('${tempDir.path}\\VBCable.zip');
      final extractDir = Directory('${tempDir.path}\\VBCableExtra');

      // 1. Download
      if (!await zipFile.exists()) {
        onProgress(0.1);
        final request = await HttpClient().getUrl(Uri.parse(
            'https://download.vb-audio.com/Download_CABLE/VBCABLE_Driver_Pack43.zip'));
        final response = await request.close();
        final bytes = <int>[];
        final total = response.contentLength;
        int downloaded = 0;
        await for (var chunk in response) {
          bytes.addAll(chunk);
          downloaded += chunk.length;
          if (total > 0) {
            onProgress(0.1 + (0.4 * (downloaded / total)));
          }
        }
        await zipFile.writeAsBytes(bytes);
      }

      // 2. Extract using PowerShell
      onProgress(0.6);
      if (await extractDir.exists()) {
        await extractDir.delete(recursive: true);
      }
      await Process.run('powershell', [
        '-Command',
        'Expand-Archive -Path "${zipFile.path}" -DestinationPath "${extractDir.path}" -Force'
      ]);

      // 3. Install
      onProgress(0.8);
      final exeFile = '${extractDir.path}\\VBCABLE_Setup_x64.exe';
      await Process.run('powershell', [
        '-Command',
        'Start-Process "$exeFile" -ArgumentList "-h", "-i" -Verb RunAs -Wait'
      ]);

      onProgress(1.0);
    } catch (e) {
      throw Exception('Failed to install VB-Cable: $e');
    }
  }

  void dispose() {
    _isInitialized = false;
    _audioRecorder.dispose();
  }
}
