import 'dart:io';
import 'dart:math';
import 'package:flutter/foundation.dart';

class AudioTrimmerService {
  /// Physically trim an audio file using FFmpeg.
  /// Returns the path to the new trimmed file, or null on failure.
  Future<String?> exportTrimmedFile(
    String inputPath, {
    required int startMs,
    required int endMs,
    String? outputPath,
  }) async {
    try {
      final inputFile = File(inputPath);
      if (!await inputFile.exists()) {
        debugPrint('TRIM: Input file does not exist: $inputPath');
        return null;
      }

      // Build output path using dart:io Path handling
      final inputUri = File(inputPath);
      final dir = inputUri.parent.path;
      final fullName = inputUri.uri.pathSegments.last;
      final dotIdx = fullName.lastIndexOf('.');
      final baseName = dotIdx > 0 ? fullName.substring(0, dotIdx) : fullName;
      final ext = dotIdx > 0 ? fullName.substring(dotIdx) : '.mp3';

      final outPath = outputPath ??
          '$dir${Platform.pathSeparator}${baseName}_trimmed_${DateTime.now().millisecondsSinceEpoch}$ext';

      final startSec = (startMs / 1000.0).toStringAsFixed(3);
      final endSec = (endMs / 1000.0).toStringAsFixed(3);

      debugPrint('TRIM: Trimming "$inputPath" [$startSec - $endSec] -> "$outPath"');

      // Try fast copy first (no re-encoding) — use runInShell to inherit system PATH
      var result = await Process.run('ffmpeg', [
        '-y',
        '-ss', startSec,
        '-to', endSec,
        '-i', inputPath,
        '-c', 'copy',
        outPath,
      ], runInShell: true);

      debugPrint('TRIM: FFmpeg copy exit=${result.exitCode}');
      if (result.exitCode != 0) {
        debugPrint('TRIM: FFmpeg copy stderr: ${result.stderr}');
        // Fallback: re-encode if copy fails
        result = await Process.run('ffmpeg', [
          '-y',
          '-ss', startSec,
          '-to', endSec,
          '-i', inputPath,
          outPath,
        ], runInShell: true);
        debugPrint('TRIM: FFmpeg re-encode exit=${result.exitCode}');
        if (result.exitCode != 0) {
          debugPrint('TRIM: FFmpeg re-encode stderr: ${result.stderr}');
        }
      }

      if (result.exitCode == 0 && await File(outPath).exists()) {
        debugPrint('TRIM: Success! Output: $outPath (${await File(outPath).length()} bytes)');
        return outPath;
      }
      debugPrint('TRIM: Failed — output file not created');
      return null;
    } catch (e) {
      debugPrint('TRIM: Exception: $e');
      return null;
    }
  }

  /// Generate waveform amplitude data from an audio file.
  /// Returns a list of normalized amplitude values (0.0 to 1.0).
  /// For simplicity, this reads WAV files directly. For MP3, it generates
  /// a simulated waveform based on file data.
  Future<List<double>> generateWaveform(String filePath, {int sampleCount = 200}) async {
    try {
      final file = File(filePath);
      if (!await file.exists()) return List.filled(sampleCount, 0.0);

      final bytes = await file.readAsBytes();
      final ext = filePath.toLowerCase();

      if (ext.endsWith('.wav')) {
        return _parseWavWaveform(bytes, sampleCount);
      } else {
        // For non-WAV formats, generate waveform from raw bytes
        return _generateFromBytes(bytes, sampleCount);
      }
    } catch (e) {
      return List.filled(sampleCount, 0.0);
    }
  }

  /// Parse WAV file and extract waveform amplitudes
  List<double> _parseWavWaveform(Uint8List bytes, int sampleCount) {
    if (bytes.length < 44) return List.filled(sampleCount, 0.0);

    // Find 'data' chunk
    int dataStart = 44; // Default WAV header size
    int dataSize = bytes.length - dataStart;

    // Try to parse proper data chunk location
    for (int i = 12; i < bytes.length - 8; i++) {
      if (bytes[i] == 0x64 && bytes[i + 1] == 0x61 &&
          bytes[i + 2] == 0x74 && bytes[i + 3] == 0x61) { // 'data'
        dataStart = i + 8;
        dataSize = bytes.buffer.asByteData().getUint32(i + 4, Endian.little);
        break;
      }
    }

    if (dataStart >= bytes.length) return List.filled(sampleCount, 0.0);

    // Read channels and bit depth
    final bitsPerSample = bytes.buffer.asByteData().getUint16(34, Endian.little);
    final bytesPerSample = bitsPerSample ~/ 8;
    final totalSamples = dataSize ~/ bytesPerSample;
    final samplesPerBucket = totalSamples ~/ sampleCount;

    if (samplesPerBucket <= 0) return List.filled(sampleCount, 0.0);

    final waveform = <double>[];
    final byteData = bytes.buffer.asByteData();

    for (int i = 0; i < sampleCount; i++) {
      double maxAmp = 0;
      final start = dataStart + (i * samplesPerBucket * bytesPerSample);

      for (int j = 0; j < samplesPerBucket && start + j * bytesPerSample + 1 < bytes.length; j++) {
        final offset = start + j * bytesPerSample;
        double sample;

        if (bytesPerSample == 2 && offset + 1 < bytes.length) {
          sample = byteData.getInt16(offset, Endian.little).abs() / 32768.0;
        } else if (bytesPerSample == 1 && offset < bytes.length) {
          sample = (bytes[offset] - 128).abs() / 128.0;
        } else {
          sample = 0;
        }

        if (sample > maxAmp) maxAmp = sample;
      }

      waveform.add(maxAmp);
    }

    return waveform;
  }

  /// Generate a pseudo-waveform from raw file bytes (for MP3, etc.)
  List<double> _generateFromBytes(Uint8List bytes, int sampleCount) {
    if (bytes.isEmpty) return List.filled(sampleCount, 0.0);

    final chunkSize = bytes.length ~/ sampleCount;
    if (chunkSize <= 0) return List.filled(sampleCount, 0.0);

    final waveform = <double>[];
    final rng = Random(bytes.length);

    for (int i = 0; i < sampleCount; i++) {
      final start = i * chunkSize;
      double energy = 0;

      for (int j = 0; j < chunkSize && start + j < bytes.length; j++) {
        energy += (bytes[start + j] - 128).abs();
      }

      energy = energy / chunkSize / 128.0;
      // Add slight randomization for visual appeal
      energy = (energy * 0.7 + rng.nextDouble() * 0.3).clamp(0.0, 1.0);
      waveform.add(energy);
    }

    // Normalize
    final maxVal = waveform.reduce(max);
    if (maxVal > 0) {
      for (int i = 0; i < waveform.length; i++) {
        waveform[i] = waveform[i] / maxVal;
      }
    }

    return waveform;
  }


}
