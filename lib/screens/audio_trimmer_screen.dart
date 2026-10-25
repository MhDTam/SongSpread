import 'dart:async';
import 'package:media_kit/media_kit.dart';
import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../services/audio_trimmer_service.dart';
import '../services/audio_engine_service.dart';
import '../widgets/waveform_painter.dart';
import '../providers/soundboard_providers.dart';
import '../providers/audio_providers.dart';
import '../providers/settings_providers.dart';

class AudioTrimmerScreen extends ConsumerStatefulWidget {
  final SoundClip clip;
  const AudioTrimmerScreen({super.key, required this.clip});

  @override
  ConsumerState<AudioTrimmerScreen> createState() => _AudioTrimmerScreenState();
}

class _AudioTrimmerScreenState extends ConsumerState<AudioTrimmerScreen> {
  final AudioTrimmerService _trimmer = AudioTrimmerService();
  List<double> _waveform = [];
  bool _loading = true;
  bool _isPreviewing = false;
  double _trimStart = 0.0; // 0.0 to 1.0 normalized
  double _trimEnd = 1.0;   // 0.0 to 1.0 normalized
  int _totalDurationMs = 0;
  double _playbackPosition = 0.0; // 0.0 to 1.0 normalized
  StreamSubscription<Duration>? _positionSub;

  @override
  void initState() {
    super.initState();
    _load();
  }

  @override
  void dispose() {
    _positionSub?.cancel();
    if (_isPreviewing) {
      ref.read(audioEngineProvider).stop();
    }
    super.dispose();
  }

  Future<void> _load() async {
    // Step 1: Resolve duration — use clip metadata first, fallback to live detection
    int dur = widget.clip.durationMs ?? 0;

    if (dur <= 0) {
      // Must actually play the file silently to get duration from mpv on Windows
      try {
        final p = Player();
        await p.setVolume(0);
        await p.open(Media(widget.clip.filePath));
        final detected = await p.stream.duration
            .firstWhere((d) => d.inMilliseconds > 0)
            .timeout(const Duration(seconds: 5), onTimeout: () => Duration.zero);
        dur = detected.inMilliseconds;
        await p.dispose();
      } catch (_) {}
    }

    // Step 2: Generate waveform
    final w = await _trimmer.generateWaveform(widget.clip.filePath);

    if (mounted) {
      setState(() {
        _totalDurationMs = dur;
        _waveform = w;
        _loading = false;
        if (dur > 0 && widget.clip.trimStartMs > 0) {
          _trimStart = (widget.clip.trimStartMs / dur).clamp(0.0, 0.98);
        }
        if (dur > 0 && widget.clip.trimEndMs > 0) {
          _trimEnd = (widget.clip.trimEndMs / dur).clamp(0.02, 1.0);
        }
      });
    }
  }

  /// Convert a normalized position (0-1) to absolute milliseconds
  int _toMs(double normalized) => (_totalDurationMs * normalized).round();

  @override
  Widget build(BuildContext context) {
    return Dialog(
      backgroundColor: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: AppColors.border),
      ),
      child: Container(
        width: 800,
        height: 600,
        padding: const EdgeInsets.all(32),
        child: Column(
          crossAxisAlignment: CrossAxisAlignment.start,
          children: [
            _buildHeader(),
            const SizedBox(height: 32),
            Expanded(child: _loading ? _buildLoading() : _buildEditor()),
          ],
        ),
      ),
    );
  }

  Widget _buildHeader() {
    return Row(children: [
      Expanded(
        child: Column(crossAxisAlignment: CrossAxisAlignment.start, children: [
          Text('Audio Trimmer', style: TextStyle(
            color: AppColors.textPrimary, fontSize: 28, fontWeight: FontWeight.w800)),
          Text('Editing: ${widget.clip.name}', style: TextStyle(
            color: AppColors.textSecondary, fontSize: 14)),
          if (!_loading)
            Text('Duration: ${_fmtMs(_totalDurationMs)}', style: TextStyle(
              color: _totalDurationMs > 0 ? AppColors.success : AppColors.error,
              fontSize: 12, fontFamily: 'monospace')),
        ]),
      ),

      IconButton(
        onPressed: () => Navigator.pop(context),
        icon: Icon(Icons.close_rounded, color: AppColors.textHint),
      ),
    ]);
  }

  Widget _buildLoading() => Center(
    child: Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        CircularProgressIndicator(color: AppColors.primary),
        const SizedBox(height: 16),
        Text('Analyzing audio...', style: TextStyle(color: AppColors.textSecondary)),
      ],
    ));

  Widget _buildEditor() {
    if (_totalDurationMs <= 0) {
      return Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: [
            Icon(Icons.error_outline_rounded, color: AppColors.error, size: 48),
            const SizedBox(height: 16),
            Text('Could not determine audio duration.', 
              style: TextStyle(color: AppColors.textPrimary, fontSize: 16)),
            const SizedBox(height: 8),
            Text('This file format may not be supported for trimming.',
              style: TextStyle(color: AppColors.textSecondary, fontSize: 13)),
          ],
        ),
      );
    }

    return Column(children: [
      Expanded(
        child: Container(
          decoration: BoxDecoration(
            color: AppColors.surfaceVariant,
            borderRadius: BorderRadius.circular(16),
            border: Border.all(color: AppColors.border),
          ),
          padding: const EdgeInsets.all(20),
          child: LayoutBuilder(builder: (context, c) {
            return GestureDetector(
              // Click-to-seek on waveform during preview
              onTapDown: _isPreviewing && _totalDurationMs > 0 ? (details) {
                final fraction = (details.localPosition.dx / c.maxWidth).clamp(0.0, 1.0);
                final seekMs = (_totalDurationMs * fraction).round();
                ref.read(audioEngineProvider).seek(Duration(milliseconds: seekMs));
              } : null,
              child: Stack(children: [
              CustomPaint(
                painter: WaveformPainter(
                  amplitudes: _waveform, progress: _trimEnd,
                  activeColor: AppColors.primary,
                  inactiveColor: AppColors.textHint.withValues(alpha: 0.5)),
                child: const SizedBox.expand(),
              ),
              // Dark overlay for trimmed-out start
              Positioned(left: 0, top: 0, bottom: 0,
                width: c.maxWidth * _trimStart,
                child: Container(color: Colors.black54)),
              // Dark overlay for trimmed-out end
              Positioned(right: 0, top: 0, bottom: 0,
                width: c.maxWidth * (1 - _trimEnd),
                child: Container(color: Colors.black54)),
              // Playback position pointer (red line)
              if (_isPreviewing)
                Positioned(
                  left: c.maxWidth * _playbackPosition - 1,
                  top: 0, bottom: 0,
                  child: Container(
                    width: 2,
                    color: Colors.redAccent,
                  ),
                ),
              // Start handle
              Positioned(
                left: c.maxWidth * _trimStart - 6, top: 0, bottom: 0,
                child: GestureDetector(
                  onHorizontalDragUpdate: (d) => setState(() {
                    _trimStart = (_trimStart + d.delta.dx / c.maxWidth)
                        .clamp(0.0, _trimEnd - 0.02);
                  }),
                  child: _handle(),
                ),
              ),
              // End handle
              Positioned(
                left: c.maxWidth * _trimEnd - 6, top: 0, bottom: 0,
                child: GestureDetector(
                  onHorizontalDragUpdate: (d) => setState(() {
                    _trimEnd = (_trimEnd + d.delta.dx / c.maxWidth)
                        .clamp(_trimStart + 0.02, 1.0);
                  }),
                  child: _handle(),
                ),
              ),
            ]));
          }),
        ),
      ),
      const SizedBox(height: 20),
      // Show exact ms values
      Row(mainAxisAlignment: MainAxisAlignment.spaceBetween, children: [
        Text('Start: ${_fmtMs(_toMs(_trimStart))}  (${_toMs(_trimStart)}ms)', style: TextStyle(
          color: AppColors.textSecondary, fontSize: 13, fontFamily: 'monospace')),
        Text('End: ${_fmtMs(_toMs(_trimEnd))}  (${_toMs(_trimEnd)}ms)', style: TextStyle(
          color: AppColors.textSecondary, fontSize: 13, fontFamily: 'monospace')),
      ]),
      const SizedBox(height: 24),
      Row(mainAxisAlignment: MainAxisAlignment.center, children: [
        OutlinedButton.icon(
          onPressed: _preview,
          icon: Icon(_isPreviewing ? Icons.stop_rounded : Icons.play_arrow_rounded, size: 20),
          label: Text(_isPreviewing ? 'Stop' : 'Preview'),
          style: OutlinedButton.styleFrom(
            foregroundColor: _isPreviewing ? AppColors.error : AppColors.textPrimary,
            side: BorderSide(color: _isPreviewing ? AppColors.error.withValues(alpha: 0.5) : AppColors.border),
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 14)),
        ),
        const SizedBox(width: 16),
        ElevatedButton.icon(
          onPressed: _saveAsNew,
          icon: const Icon(Icons.copy_rounded, size: 20),
          label: const Text('Save as New'),
          style: ElevatedButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 14)),
        ),
        const SizedBox(width: 16),
        ElevatedButton.icon(
          onPressed: _save,
          icon: const Icon(Icons.save_rounded, size: 20),
          label: const Text('Save Trim'),
          style: ElevatedButton.styleFrom(
            padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 14)),
        ),
      ]),
    ]);
  }

  Widget _handle() => MouseRegion(
    cursor: SystemMouseCursors.resizeColumn,
    child: Container(width: 12, decoration: BoxDecoration(
      color: AppColors.primary, borderRadius: BorderRadius.circular(3),
      boxShadow: [BoxShadow(color: AppColors.primary.withValues(alpha: 0.5), blurRadius: 6)],
    ), child: Center(child: Container(width: 2, height: 20,
      decoration: BoxDecoration(color: Colors.white70, borderRadius: BorderRadius.circular(1))))));

  void _preview() {
    final engine = ref.read(audioEngineProvider);
    if (_isPreviewing) {
      engine.stop();
      _positionSub?.cancel();
      setState(() {
        _isPreviewing = false;
        _playbackPosition = 0.0;
      });
      return;
    }
    final volume = ref.read(masterVolumeProvider);
    final monitorVol = ref.read(audioSettingsProvider).monitorVolume;
    final previewClip = widget.clip.copyWith(
      trimStartMs: _toMs(_trimStart),
      trimEndMs: _toMs(_trimEnd),
      durationMs: _totalDurationMs,
    );
    engine.play(previewClip, volume: volume, monitorVolume: monitorVol);
    setState(() => _isPreviewing = true);

    // Track playback position for the waveform pointer
    _positionSub?.cancel();
    _positionSub = engine.positionStream.listen((pos) {
      if (!mounted) return;
      if (_totalDurationMs > 0) {
        setState(() {
          _playbackPosition = (pos.inMilliseconds / _totalDurationMs).clamp(0.0, 1.0);
        });
      }
    });

    // Auto-reset preview state when playback ends
    engine.statusStream
        .firstWhere((s) => s == PlaybackStatus.idle)
        .then((_) {
      if (mounted) {
        _positionSub?.cancel();
        setState(() {
          _isPreviewing = false;
          _playbackPosition = 0.0;
        });
      }
    }).catchError((_) {});
  }

  void _save() {
    final startMs = _toMs(_trimStart);
    final endMs = _toMs(_trimEnd);
    ref.read(clipsProvider.notifier).updateClip(widget.clip.copyWith(
      trimStartMs: startMs,
      trimEndMs: endMs,
      durationMs: _totalDurationMs,
    ));
    Navigator.pop(context);
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('Trim saved: ${_fmtMs(startMs)} - ${_fmtMs(endMs)}')));
  }

  void _saveAsNew() {
    final startMs = _toMs(_trimStart);
    final endMs = _toMs(_trimEnd);
    final newClip = SoundClip(
      id: DateTime.now().millisecondsSinceEpoch.toString(),
      name: '${widget.clip.name} (Trimmed)',
      filePath: widget.clip.filePath,
      description: widget.clip.description,
      color: widget.clip.color,
      emoji: widget.clip.emoji,
      gifUrl: widget.clip.gifUrl,
      trimStartMs: startMs,
      trimEndMs: endMs,
      volumeDb: widget.clip.volumeDb,
      isNormalized: widget.clip.isNormalized,
      category: widget.clip.category,
      durationMs: _totalDurationMs,
      createdAt: DateTime.now(),
    );
    ref.read(clipsProvider.notifier).addClip(newClip);
    Navigator.pop(context);
    ScaffoldMessenger.of(context).showSnackBar(
      SnackBar(content: Text('Saved as new clip: "${newClip.name}"')));
  }

  String _fmtMs(int ms) {
    final s = ms ~/ 1000;
    return '${(s ~/ 60).toString().padLeft(2, '0')}:${(s % 60).toString().padLeft(2, '0')}';
  }
}
