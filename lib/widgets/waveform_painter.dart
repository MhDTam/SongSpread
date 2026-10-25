import 'package:flutter/material.dart';
import 'dart:math';

class WaveformPainter extends CustomPainter {
  final List<double> amplitudes;
  final double progress;
  final Color activeColor;
  final Color inactiveColor;
  final double barWidth;
  final double barSpacing;
  final double minBarHeight;

  WaveformPainter({
    required this.amplitudes,
    this.progress = 0.0,
    this.activeColor = const Color(0xFFD4A853),
    this.inactiveColor = const Color(0x33FFFFFF),
    this.barWidth = 2.5,
    this.barSpacing = 1.5,
    this.minBarHeight = 2.0,
  });

  @override
  void paint(Canvas canvas, Size size) {
    if (amplitudes.isEmpty) return;

    final totalBarWidth = barWidth + barSpacing;
    final barCount = (size.width / totalBarWidth).floor();
    final samplesPerBar =
        amplitudes.length > barCount ? amplitudes.length ~/ barCount : 1;

    final activePaint = Paint()
      ..color = activeColor
      ..strokeCap = StrokeCap.round;

    final inactivePaint = Paint()
      ..color = inactiveColor
      ..strokeCap = StrokeCap.round;

    final centerY = size.height / 2;

    for (int i = 0; i < barCount && i * samplesPerBar < amplitudes.length; i++) {
      // Average samples for this bar
      double sum = 0;
      int count = 0;
      for (int j = i * samplesPerBar;
          j < (i + 1) * samplesPerBar && j < amplitudes.length;
          j++) {
        sum += amplitudes[j];
        count++;
      }
      final amp = count > 0 ? sum / count : 0.0;

      final barHeight = max(minBarHeight, amp * size.height * 0.8);
      final x = i * totalBarWidth + barWidth / 2;
      final isActive = (i / barCount) <= progress;

      canvas.drawLine(
        Offset(x, centerY - barHeight / 2),
        Offset(x, centerY + barHeight / 2),
        isActive ? activePaint : inactivePaint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant WaveformPainter oldDelegate) {
    return oldDelegate.progress != progress ||
        oldDelegate.amplitudes != amplitudes;
  }
}

/// Animated waveform for the mini player
class AnimatedWaveformPainter extends CustomPainter {
  final double phase;
  final Color color;
  final int barCount;

  AnimatedWaveformPainter({
    required this.phase,
    this.color = const Color(0x55FFFFFF),
    this.barCount = 60,
  });

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeCap = StrokeCap.round
      ..strokeWidth = 2;

    final barWidth = size.width / (barCount * 1.8);
    final spacing = size.width / barCount;
    final centerY = size.height / 2;

    for (int i = 0; i < barCount; i++) {
      final x = i * spacing + barWidth / 2;
      final normalizedI = i / barCount;
      final amp = (sin(normalizedI * pi * 4 + phase) * 0.3 +
              sin(normalizedI * pi * 2 + phase * 1.5) * 0.2 +
              0.5) *
          size.height *
          0.6;

      final barHeight = max(2.0, amp * (0.3 + 0.7 * sin(normalizedI * pi)));

      canvas.drawLine(
        Offset(x, centerY - barHeight / 2),
        Offset(x, centerY + barHeight / 2),
        paint,
      );
    }
  }

  @override
  bool shouldRepaint(covariant AnimatedWaveformPainter oldDelegate) {
    return oldDelegate.phase != phase;
  }
}
