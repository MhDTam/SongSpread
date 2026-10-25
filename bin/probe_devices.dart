// ignore_for_file: avoid_print
import "package:record/record.dart";
import "package:media_kit/media_kit.dart";
void main() async {
  MediaKit.ensureInitialized();
  final recorder = AudioRecorder();
  final inputs = await recorder.listInputDevices();
  print("--- RECORD PACKAGE INPUTS ---");
  for (var i in inputs) {
    print(i.label);
  }
  
  final player = Player();
  print("--- MEDIA KIT OUTPUTS ---");
  for (var d in player.state.audioDevices) {
    print("${d.name} || ${d.description}");
  }
  
  await recorder.dispose();
  await player.dispose();
}

