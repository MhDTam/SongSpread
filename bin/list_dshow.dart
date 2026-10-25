// ignore_for_file: avoid_print
import 'dart:io';

void main() async {
  print('Running FFmpeg to list DShow devices...');
  final result = await Process.run('ffmpeg', ['-list_devices', 'true', '-f', 'dshow', '-i', 'dummy']);
  
  print('--- STDOUT ---');
  print(result.stdout);
  
  print('--- STDERR ---');
  print(result.stderr);
}
