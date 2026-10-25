// ignore_for_file: avoid_print
import 'package:media_kit/media_kit.dart';
import 'dart:io';

void main() async {
  // Try to find libmpv in build directory for standalone execution
  final possiblePaths = [
    r'M:\Antigravity\SongSpread\build\windows\x64\runner\Debug',
    r'M:\Antigravity\SongSpread\build\windows\x64\runner\Release',
    r'build\windows\x64\runner\Debug',
    r'build\windows\x64\runner\Release',
    '.',
  ];
  
  String? libmpvDir;
  for (final p in possiblePaths) {
    if (Directory(p).existsSync() && File('$p\\libmpv-2.dll').existsSync()) {
      libmpvDir = p;
      print('INFO: Found libmpv at $p');
      break;
    }
  }

  MediaKit.ensureInitialized(libmpv: libmpvDir);
  final player = Player();
  
  // Wait for enumeration
  await Future.delayed(Duration(seconds: 2));
  
  final devices = player.state.audioDevices;
  print('--- ALL DEVICES ---');
  for (var d in devices) {
    print('Name: ${d.name}');
    print('Desc: ${d.description}');
    print('---');
  }
  
  final patterns = ['cable', 'vb-audio', 'voicemeeter', 'virtual', 'vac'];
  final cable = devices.where((d) {
    final lower = d.description.toLowerCase();
    return patterns.any((p) => lower.contains(p));
  }).toList();
  
  if (cable.isNotEmpty) {
    print('SUCCESS: Found Virtual Cable: ${cable.first.description}');
  } else {
    print('FAILED: No Virtual Cable found in playback devices.');
  }
  
  exit(0);
}
