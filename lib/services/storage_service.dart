import 'dart:convert';
import 'dart:io';
import 'package:path_provider/path_provider.dart';
import 'package:path/path.dart' as p;
import '../models/sound_clip.dart';
import '../models/soundboard.dart';
import '../models/audio_settings.dart';

class StorageService {
  static const String _clipsFile = 'clips.json';
  static const String _boardsFile = 'boards.json';
  static const String _settingsFile = 'settings.json';

  late Directory _dataDir;
  late Directory _audioDir;

  Future<void> init() async {
    final appData = await getApplicationSupportDirectory();
    _dataDir = Directory(p.join(appData.path, 'SongSpread'));
    _audioDir = Directory(p.join(_dataDir.path, 'audio'));
    if (!await _dataDir.exists()) await _dataDir.create(recursive: true);
    if (!await _audioDir.exists()) await _audioDir.create(recursive: true);
  }

  String get dataPath => _dataDir.path;
  String get audioPath => _audioDir.path;

  // --- Sound Clips ---
  Future<List<SoundClip>> loadClips() async {
    final file = File(p.join(_dataDir.path, _clipsFile));
    if (!await file.exists()) return [];
    try {
      final jsonStr = await file.readAsString();
      final List<dynamic> jsonList = jsonDecode(jsonStr);
      return jsonList
          .map((e) => SoundClip.fromJson(e as Map<String, dynamic>))
          .toList();
    } catch (e) {
      return [];
    }
  }

  Future<void> saveClips(List<SoundClip> clips) async {
    final file = File(p.join(_dataDir.path, _clipsFile));
    final jsonStr = jsonEncode(clips.map((c) => c.toJson()).toList());
    await file.writeAsString(jsonStr, flush: true);
  }

  // --- Soundboards ---
  Future<List<Soundboard>> loadBoards() async {
    final file = File(p.join(_dataDir.path, _boardsFile));
    if (!await file.exists()) return [];
    try {
      final jsonStr = await file.readAsString();
      final List<dynamic> jsonList = jsonDecode(jsonStr);
      return jsonList
          .map((e) => Soundboard.fromJson(e as Map<String, dynamic>))
          .toList();
    } catch (e) {
      return [];
    }
  }

  Future<void> saveBoards(List<Soundboard> boards) async {
    final file = File(p.join(_dataDir.path, _boardsFile));
    final jsonStr = jsonEncode(boards.map((b) => b.toJson()).toList());
    await file.writeAsString(jsonStr, flush: true);
  }

  // --- Audio Settings ---
  Future<AudioSettings> loadSettings() async {
    final file = File(p.join(_dataDir.path, _settingsFile));
    if (!await file.exists()) return AudioSettings();
    try {
      final jsonStr = await file.readAsString();
      return AudioSettings.fromJson(jsonDecode(jsonStr));
    } catch (e) {
      return AudioSettings();
    }
  }

  Future<void> saveSettings(AudioSettings settings) async {
    final file = File(p.join(_dataDir.path, _settingsFile));
    await file.writeAsString(jsonEncode(settings.toJson()), flush: true);
  }

  // --- Export / Import for Cloud Sync ---
  Future<String> exportAllToJson() async {
    final clips = await loadClips();
    final boards = await loadBoards();
    final settings = await loadSettings();
    return jsonEncode({
      'clips': clips.map((c) => c.toJson()).toList(),
      'boards': boards.map((b) => b.toJson()).toList(),
      'settings': settings.toJson(),
      'exportedAt': DateTime.now().toIso8601String(),
    });
  }

  Future<void> importFromJson(String jsonStr) async {
    final data = jsonDecode(jsonStr) as Map<String, dynamic>;
    if (data.containsKey('clips')) {
      final clips = (data['clips'] as List)
          .map((e) => SoundClip.fromJson(e))
          .toList();
      await saveClips(clips);
    }
    if (data.containsKey('boards')) {
      final boards = (data['boards'] as List)
          .map((e) => Soundboard.fromJson(e))
          .toList();
      await saveBoards(boards);
    }
    if (data.containsKey('settings')) {
      final settings = AudioSettings.fromJson(data['settings']);
      await saveSettings(settings);
    }
  }

  /// Copy an audio file to the app's audio directory
  Future<String> copyAudioFile(String sourcePath) async {
    final source = File(sourcePath);
    final fileName = p.basename(sourcePath);
    final dest = File(p.join(_audioDir.path, fileName));

    // Handle name conflicts
    if (await dest.exists()) {
      final name = p.basenameWithoutExtension(fileName);
      final ext = p.extension(fileName);
      var counter = 1;
      File newDest;
      do {
        newDest = File(p.join(_audioDir.path, '${name}_$counter$ext'));
        counter++;
      } while (await newDest.exists());
      await source.copy(newDest.path);
      return newDest.path;
    }

    await source.copy(dest.path);
    return dest.path;
  }
}
