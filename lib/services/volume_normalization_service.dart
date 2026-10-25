import 'dart:math';

class VolumeNormalizationService {
  /// Analyze loudness from waveform data and return gain adjustment in dB
  double analyzeLoudness(List<double> waveform, {double targetLufs = -16.0}) {
    if (waveform.isEmpty) return 0.0;

    // Calculate RMS
    double sumSquares = 0;
    for (final sample in waveform) {
      sumSquares += sample * sample;
    }
    final rms = sqrt(sumSquares / waveform.length);

    // Estimate LUFS from RMS (simplified)
    // In reality, LUFS uses K-weighting, but this approximation works
    // for relative loudness normalization
    final estimatedLufs = 20 * log(rms) / ln10 - 3.0;

    // Calculate gain needed to reach target
    final gainDb = targetLufs - estimatedLufs;

    // Clamp to reasonable range
    return gainDb.clamp(-20.0, 20.0);
  }

  /// Apply dynamic compression parameters
  /// Returns a volume multiplier for a given sample amplitude
  double applyCompression(
    double amplitude, {
    double threshold = 0.5,
    double ratio = 4.0,
    double makeupGain = 1.0,
  }) {
    if (amplitude <= threshold) {
      return amplitude * makeupGain;
    }

    // Above threshold, reduce gain by ratio
    final overThreshold = amplitude - threshold;
    final compressed = threshold + overThreshold / ratio;
    return compressed * makeupGain;
  }

  /// Calculate the volume multiplier to apply to a clip for normalization
  double calculateNormalizationMultiplier(
    List<double> waveform, {
    double targetLufs = -16.0,
  }) {
    final gainDb = analyzeLoudness(waveform, targetLufs: targetLufs);
    return _dbToMultiplier(gainDb);
  }

  double _dbToMultiplier(double db) {
    return pow(10.0, db / 20.0).toDouble().clamp(0.1, 4.0);
  }
}
