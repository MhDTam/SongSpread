import 'dart:io';
import 'package:path/path.dart' as p;
import 'package:file_picker/file_picker.dart';
import '../models/sound_clip.dart';
import 'package:uuid/uuid.dart';
import 'package:media_kit/media_kit.dart';

class FileManagerService {
  static const List<String> supportedExtensions = ['mp3', 'wav', 'ogg', 'flac', 'aac', 'wma'];
  final Uuid _uuid = const Uuid();

  /// Validate if a file path is a supported audio file
  bool isSupported(String path) {
    final ext = p.extension(path).replaceAll('.', '').toLowerCase();
    return supportedExtensions.contains(ext);
  }

  /// Open file picker and return selected audio file paths
  Future<List<String>> pickAudioFiles() async {
    final result = await FilePicker.platform.pickFiles(
      type: FileType.custom,
      allowedExtensions: supportedExtensions,
      allowMultiple: true,
    );

    if (result == null) return [];
    return result.paths.whereType<String>().toList();
  }

  /// Create sound clips from file paths (after validation)
  Future<List<SoundClip>> createClipsFromPaths(List<String> paths) async {
    final validPaths = paths.where((p) => isSupported(p)).toList();
    if (validPaths.isEmpty) return [];

    final clips = <SoundClip>[];

    for (final filePath in validPaths) {
      final name = p.basenameWithoutExtension(filePath);
      int? durationMs;

      try {
        final player = Player();
        await player.setVolume(0); // mute so we don't hear anything
        await player.open(Media(filePath)); // play: true so mpv parses the file
        // Wait for duration via stream event
        final detected = await player.stream.duration
            .firstWhere((d) => d.inMilliseconds > 0)
            .timeout(const Duration(seconds: 3), onTimeout: () => Duration.zero);
        durationMs = detected.inMilliseconds > 0 ? detected.inMilliseconds : null;
        await player.dispose();
      } catch (_) {}

      clips.add(SoundClip(
        id: _uuid.v4(),
        name: _formatName(name),
        filePath: filePath,
        category: 'All Sounds',
        durationMs: durationMs,
      ));
    }

    return clips;
  }

  /// Process dropped file paths (from desktop_drop)
  Future<List<String>> processDroppedPaths(List<String> paths) async {
    final audioPaths = <String>[];
    for (final path in paths) {
      if (await FileSystemEntity.isDirectory(path)) {
        // Recursively find audio files in directory
        final dir = Directory(path);
        await for (final entity in dir.list(recursive: true)) {
          if (entity is File && isSupported(entity.path)) {
            audioPaths.add(entity.path);
          }
        }
      } else if (isSupported(path)) {
        audioPaths.add(path);
      }
    }
    return audioPaths;
  }

  /// Format a filename into a display name
  String _formatName(String fileName) {
    return fileName
        .replaceAll(RegExp(r'[-_]'), ' ')
        .replaceAll(RegExp(r'\s+'), ' ')
        .trim()
        .split(' ')
        .map((word) => word.isNotEmpty
            ? '${word[0].toUpperCase()}${word.substring(1).toLowerCase()}'
            : '')
        .join(' ');
  }

  /// Get file size in human readable format
  String getFileSize(String filePath) {
    try {
      final file = File(filePath);
      final bytes = file.lengthSync();
      if (bytes < 1024) return '$bytes B';
      if (bytes < 1024 * 1024) return '${(bytes / 1024).toStringAsFixed(1)} KB';
      return '${(bytes / (1024 * 1024)).toStringAsFixed(1)} MB';
    } catch (_) {
      return 'Unknown';
    }
  }

  /// Check if file exists
  bool fileExists(String path) => File(path).existsSync();
}
