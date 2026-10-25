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
  await Future.delayed(Duration(seconds: 3));
  
  final devices = player.state.audioDevices;
  final logFile = File('audio_devices_debug.txt');
  final buffer = StringBuffer();
  
  buffer.writeln('--- AUDIO DEVICES DEBUG LOG ---');
  buffer.writeln('Timestamp: ${DateTime.now()}');
  buffer.writeln('Total Devices: ${devices.length}');
  buffer.writeln('');
  
  for (var i = 0; i < devices.length; i++) {
    final d = devices[i];
    buffer.writeln('Device #$i:');
    buffer.writeln('  Name (ID): ${d.name}');
    buffer.writeln('  Description: ${d.description}');
    buffer.writeln('  ---');
  }
  
  await logFile.writeAsString(buffer.toString());
  print('DEBUG LOG CREATED: audio_devices_debug.txt');
  
  exit(0);
}
