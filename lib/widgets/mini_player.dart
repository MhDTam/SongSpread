import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:window_manager/window_manager.dart';
import '../theme/app_theme.dart';
import '../providers/audio_providers.dart';
import '../providers/soundboard_providers.dart';
import '../providers/settings_providers.dart';
import '../services/audio_engine_service.dart';
import '../providers/window_mode_providers.dart';
import 'volume_meter.dart';

class MiniPlayer extends ConsumerStatefulWidget {
  const MiniPlayer({super.key});

  @override
  ConsumerState<MiniPlayer> createState() => _MiniPlayerState();
}

class _MiniPlayerState extends ConsumerState<MiniPlayer>
    with SingleTickerProviderStateMixin {
  String? _activePopout;

  Future<void> _togglePopout(String type) async {
    if (_activePopout == type) {
      setState(() => _activePopout = null);
      await windowManager.setSize(const Size(WindowModeManager.miniWidth, WindowModeManager.miniHeight));
    } else {
      setState(() => _activePopout = type);
      await windowManager.setSize(const Size(WindowModeManager.miniWidth, WindowModeManager.miniHeightWithSlider));
    }
  }

  bool _isHovered = false;

  late AnimationController _pulseController;

  @override
  void initState() {
    super.initState();
    _pulseController = AnimationController(
      vsync: this,
      duration: const Duration(seconds: 2),
    )..repeat(reverse: true);
  }

  @override
  void dispose() {
    _pulseController.dispose();
    super.dispose();
  }

  String _formatDuration(Duration d) {
    final minutes = d.inMinutes;
    final seconds = d.inSeconds % 60;
    return '${minutes.toString().padLeft(2, '0')}:${seconds.toString().padLeft(2, '0')}';
  }

  void _playPrevious() {
    final clips = ref.read(filteredClipsProvider);
    final currentClip = ref.read(audioEngineProvider).currentClip;
    if (clips.isEmpty) return;
    if (currentClip == null) {
      _playClipAtIndex(clips.length - 1, clips);
      return;
    }
    final currentIndex = clips.indexWhere((c) => c.id == currentClip.id);
    final prevIndex = currentIndex <= 0 ? clips.length - 1 : currentIndex - 1;
    _playClipAtIndex(prevIndex, clips);
  }

  void _playNext() {
    final clips = ref.read(filteredClipsProvider);
    final currentClip = ref.read(audioEngineProvider).currentClip;
    if (clips.isEmpty) return;
    if (currentClip == null) {
      _playClipAtIndex(0, clips);
      return;
    }
    final currentIndex = clips.indexWhere((c) => c.id == currentClip.id);
    final nextIndex = currentIndex >= clips.length - 1 ? 0 : currentIndex + 1;
    _playClipAtIndex(nextIndex, clips);
  }

  void _playClipAtIndex(int index, List clips) {
    final clip = clips[index];
    final engine = ref.read(audioEngineProvider);
    final volume = ref.read(masterVolumeProvider);
    final monitorVol = ref.read(audioSettingsProvider).monitorVolume;
    engine.play(clip, volume: volume, monitorVolume: monitorVol);
    // Save last played clip ID
    final s = ref.read(audioSettingsProvider);
    ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(lastPlayedClipId: clip.id));
  }

  void _cycleLoopMode() {
    final engine = ref.read(audioEngineProvider);
    final current = ref.read(loopModeProvider);
    final next = current == LoopMode.off ? LoopMode.single : LoopMode.off;
    ref.read(loopModeProvider.notifier).state = next;
    engine.setLoopMode(next);
  }

  @override
  Widget build(BuildContext context) {
    final currentClip = ref.watch(currentClipProvider);
    final status = ref.watch(playbackStatusProvider);
    final duration = ref.watch(durationProvider);
    final volume = ref.watch(masterVolumeProvider);
    final monitorVol = ref.watch(monitorVolumeProvider);
    final rMode = ref.watch(audioSettingsProvider).activeRoutingMode;
    final loopMode = ref.watch(loopModeProvider);
    final isMiniMode = ref.watch(isMiniModeProvider);
    final miniModeOpacity = ref.watch(miniModeOpacityProvider);

    final clip = currentClip.valueOrNull;
    final isPlaying = status.valueOrNull == PlaybackStatus.playing;
    final dur = duration.valueOrNull ?? Duration.zero;

    // Calculate trim-aware values for parts not dependent on real-time position
    final trimStartMs = clip?.trimStartMs ?? 0;
    final trimEndMs = (clip != null && clip.trimEndMs > 0) ? clip.trimEndMs : dur.inMilliseconds;
    final effectiveDurationMs = trimEndMs - trimStartMs;
    final effectiveDuration = Duration(milliseconds: effectiveDurationMs > 0 ? effectiveDurationMs : 0);

    if (isMiniMode) {
      final bgAlpha = _isHovered ? 0.98 : miniModeOpacity;

      // ─── Glassmorphic Metallic Mini Player ───
      return Stack(
        children: [
          // Main content with drag
          GestureDetector(
            onPanStart: (_) => windowManager.startDragging(),
            child: MouseRegion(
              onEnter: (_) => setState(() => _isHovered = true),
              onExit: (_) => setState(() => _isHovered = false),
              child: AnimatedContainer(
            duration: const Duration(milliseconds: 300),
            curve: Curves.easeOutCubic,
            height: _activePopout != null ? 120 : 78,
            decoration: BoxDecoration(
              color: AppColors.miniPlayerBg.withValues(alpha: bgAlpha),
              borderRadius: BorderRadius.circular(20),
              boxShadow: [
                if (bgAlpha > 0.05)
                  BoxShadow(
                    color: Colors.black.withValues(alpha: 0.5 * bgAlpha),
                    blurRadius: 20,
                    spreadRadius: 1,
                    offset: const Offset(0, 6),
                  ),
              ],
            ),
            child: Column(
              mainAxisSize: MainAxisSize.min,
              children: [
                // ─── Main bar ───
                Container(
                  height: 70,
                  margin: const EdgeInsets.fromLTRB(4, 4, 4, 0),
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(16),
                    gradient: LinearGradient(
                      begin: Alignment.topLeft,
                      end: Alignment.bottomRight,
                      colors: [
                        AppColors.primary.withValues(alpha: 0.08 * bgAlpha),
                        AppColors.surface.withValues(alpha: 0.15 * bgAlpha),
                        AppColors.primary.withValues(alpha: 0.05 * bgAlpha),
                      ],
                      stops: const [0.0, 0.5, 1.0],
                    ),
                  ),
                  child: Stack(
                    children: [
                      // Song title at top center
                      if (clip != null && _activePopout == null)
                        Positioned(
                          top: 2,
                          left: 68,
                          right: 40,
                          child: Text(
                            clip.name,
                            style: TextStyle(
                              color: AppColors.textSecondary,
                              fontSize: 11,
                              fontWeight: FontWeight.w500,
                              letterSpacing: 0.3,
                            ),
                            maxLines: 1,
                            overflow: TextOverflow.ellipsis,
                            textAlign: TextAlign.center,
                          ),
                        ),

                      // Controls Row
                      Positioned.fill(
                        child: Padding(
                          padding: const EdgeInsets.symmetric(horizontal: 10),
                          child: Row(
                            children: [
                              // Album art
                              Container(
                                width: 46,
                                height: 46,
                                decoration: BoxDecoration(
                                  borderRadius: BorderRadius.circular(12),
                                  gradient: clip != null ? LinearGradient(
                                    colors: [
                                      clip.color.withValues(alpha: 0.6),
                                      clip.color.withValues(alpha: 0.2),
                                      AppColors.surface,
                                    ],
                                    begin: Alignment.topLeft,
                                    end: Alignment.bottomRight,
                                  ) : LinearGradient(
                                    colors: [AppColors.surfaceVariant, AppColors.surface],
                                  ),
                                  border: Border.all(
                                    color: AppColors.border,
                                    width: 1,
                                  ),
                                  boxShadow: [
                                    BoxShadow(
                                      color: Colors.black.withValues(alpha: 0.3),
                                      blurRadius: 6,
                                      offset: const Offset(0, 2),
                                    ),
                                  ],
                                ),
                                child: Center(
                                  child: clip != null && clip.emoji != null
                                      ? Text(clip.emoji!, style: const TextStyle(fontSize: 20))
                                      : Icon(Icons.music_note_rounded,
                                          color: AppColors.textSecondary, size: 22),
                                ),
                              ),
                              const SizedBox(width: 12),
                              _GlassIconButton(icon: Icons.skip_previous_rounded, size: 22, onTap: _playPrevious),
                              const SizedBox(width: 6),
                              // Gold play button with hover-only glow
                              _GoldPlayButton(
                                isPlaying: isPlaying,
                                onTap: () => ref.read(audioEngineProvider).togglePlayPause(),
                              ),
                              const SizedBox(width: 6),
                              _GlassIconButton(icon: Icons.skip_next_rounded, size: 22, onTap: _playNext),
                              const SizedBox(width: 10),
                              _GlassIconButton(
                                icon: loopMode == LoopMode.single ? Icons.repeat_one_rounded : Icons.repeat_rounded,
                                size: 17, onTap: _cycleLoopMode, isActive: loopMode != LoopMode.off,
                              ),
                              const SizedBox(width: 4),
                              _GlassIconButton(icon: Icons.music_note_rounded, size: 17, onTap: () => _togglePopout('volume'), isActive: _activePopout == 'volume'),
                              const SizedBox(width: 4),
                              _GlassIconButton(icon: Icons.headphones_rounded, size: 17, onTap: () => _togglePopout('monitor'), isActive: _activePopout == 'monitor'),
                              const SizedBox(width: 4),
                              _GlassIconButton(icon: Icons.settings_rounded, size: 17, onTap: () => _togglePopout('opacity'), isActive: _activePopout == 'opacity'),
                              const SizedBox(width: 4),
                              _GlassIconButton(icon: Icons.open_in_full_rounded, size: 17, onTap: () => WindowModeManager.toggleMiniMode(ref)),
                              // Separator
                              Padding(
                                padding: const EdgeInsets.symmetric(horizontal: 5),
                                child: Container(width: 1, height: 20, color: AppColors.border),
                              ),
                              _GlassIconButton(icon: Icons.close_rounded, size: 17, onTap: () => windowManager.close()),
                            ],
                          ),
                        ),
                      ),

                      // Audio Meters (Mic & Playback)
                      Positioned(
                        bottom: 6,
                        left: 14,
                        right: 14,
                        child: Row(
                          children: [
                            Expanded(
                              child: Consumer(
                                builder: (context, ref, child) {
                                  final peak = ref.watch(micPeakProvider).valueOrNull ?? 0.0;
                                  return VolumeMeter(value: peak, height: 2);
                                },
                              ),
                            ),
                            const SizedBox(width: 8),
                            Expanded(
                              child: Consumer(
                                builder: (context, ref, child) {
                                  final peak = ref.watch(playbackPeakProvider).valueOrNull ?? 0.0;
                                  return VolumeMeter(value: peak, height: 2);
                                },
                              ),
                            ),
                          ],
                        ),
                      ),

                      // Thin gold progress bar at bottom
                      Positioned(
                        bottom: 0, left: 12, right: 12,
                        child: SizedBox(
                          height: 3,
                          child: ClipRRect(
                            borderRadius: BorderRadius.circular(2),
                            child: Stack(
                              children: [
                                Container(color: AppColors.border),
                                Consumer(
                                  builder: (context, ref, child) {
                                    final pos = ref.watch(positionProvider).valueOrNull ?? Duration.zero;
                                    final effectivePosMs = (pos.inMilliseconds - trimStartMs).clamp(0, effectiveDurationMs);
                                    final prog = effectiveDurationMs > 0 ? (effectivePosMs / effectiveDurationMs).clamp(0.0, 1.0) : 0.0;
                                    return FractionallySizedBox(
                                      widthFactor: prog,
                                      alignment: Alignment.centerLeft,
                                      child: Container(
                                        decoration: BoxDecoration(
                                          gradient: LinearGradient(colors: [AppColors.primary, AppColors.primaryLight]),
                                          borderRadius: BorderRadius.circular(2),
                                        ),
                                      ),
                                    );
                                  },
                                ),
                              ],
                            ),
                          ),
                        ),
                      ),
                    ],
                  ),
                ),

                // ─── Slider popout below ───
                if (_activePopout != null)
                  Container(
                    height: 38,
                    margin: const EdgeInsets.fromLTRB(12, 4, 12, 4),
                    padding: const EdgeInsets.symmetric(horizontal: 12),
                    decoration: BoxDecoration(
                      borderRadius: BorderRadius.circular(10),
                      color: AppColors.surface.withValues(alpha: 0.4),
                    ),
                    child: Row(
                      children: [
                        Icon(
                          _activePopout == 'volume' ? Icons.music_note_rounded
                              : _activePopout == 'monitor' ? Icons.headphones_rounded
                              : Icons.opacity_rounded,
                          color: AppColors.primary, size: 16,
                        ),
                        const SizedBox(width: 8),
                        Expanded(
                          child: SliderTheme(
                            data: SliderTheme.of(context).copyWith(
                              trackHeight: 3,
                              thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6),
                              overlayShape: const RoundSliderOverlayShape(overlayRadius: 12),
                              activeTrackColor: AppColors.primary,
                              thumbColor: AppColors.primaryLight,
                              inactiveTrackColor: AppColors.border,
                              overlayColor: AppColors.primarySubtle,
                            ),
                            child: Slider(
                              value: _activePopout == 'volume' ? volume : _activePopout == 'monitor' ? monitorVol : miniModeOpacity,
                              min: 0.0,
                              max: 1.0,
                              onChanged: (v) {
                                if (_activePopout == 'volume') {
                                  ref.read(masterVolumeProvider.notifier).state = v;
                                  ref.read(audioEngineProvider).setVolume(v);
                                } else if (_activePopout == 'monitor') {
                                  ref.read(monitorVolumeProvider.notifier).state = v;
                                  ref.read(audioEngineProvider).setMonitorVolume(v);
                                } else if (_activePopout == 'opacity') {
                                  ref.read(miniModeOpacityProvider.notifier).state = v;
                                }
                              },
                              onChangeEnd: (v) {
                                final s = ref.read(audioSettingsProvider);
                                if (_activePopout == 'volume') {
                                  ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(masterVolume: v));
                                } else if (_activePopout == 'monitor') {
                                  ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(monitorVolume: v));
                                } else if (_activePopout == 'opacity') {
                                  ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(miniPlayerOpacity: v));
                                }
                              },
                            ),
                          ),
                        ),
                        SizedBox(
                          width: 36,
                          child: Text(
                            _activePopout == 'volume' ? '${(volume * 100).round()}%'
                                : _activePopout == 'monitor' ? '${(monitorVol * 100).round()}%'
                                : '${(miniModeOpacity * 100).round()}%',
                            style: TextStyle(color: AppColors.textSecondary, fontSize: 10, fontWeight: FontWeight.w600),
                            textAlign: TextAlign.right,
                          ),
                        ),
                        // Reset default button (only in opacity mode)
                        if (_activePopout == 'opacity')
                          GestureDetector(
                            onTap: () {
                              ref.read(miniModeOpacityProvider.notifier).state = 0.85;
                              final s = ref.read(audioSettingsProvider);
                              ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(miniPlayerOpacity: 0.85));
                            },
                            child: MouseRegion(
                              cursor: SystemMouseCursors.click,
                              child: Padding(
                                padding: const EdgeInsets.only(left: 6),
                                child: Icon(Icons.restart_alt_rounded, size: 16, color: AppColors.textHint),
                              ),
                            ),
                          ),
                      ],
                    ),
                  ),
              ],
            ),
          ),
         ),
        ),
          // ─── Resize edges (invisible, 4px zones) ───
          // Left edge
          Positioned(left: 0, top: 8, bottom: 8, width: 4,
            child: MouseRegion(cursor: SystemMouseCursors.resizeLeft,
              child: GestureDetector(onPanStart: (_) => windowManager.startResizing(ResizeEdge.left)))),
          // Right edge
          Positioned(right: 0, top: 8, bottom: 8, width: 4,
            child: MouseRegion(cursor: SystemMouseCursors.resizeRight,
              child: GestureDetector(onPanStart: (_) => windowManager.startResizing(ResizeEdge.right)))),
          // Bottom edge
          Positioned(bottom: 0, left: 8, right: 8, height: 4,
            child: MouseRegion(cursor: SystemMouseCursors.resizeDown,
              child: GestureDetector(onPanStart: (_) => windowManager.startResizing(ResizeEdge.bottom)))),
          // Bottom-right corner
          Positioned(right: 0, bottom: 0, width: 8, height: 8,
            child: MouseRegion(cursor: SystemMouseCursors.resizeDownRight,
              child: GestureDetector(onPanStart: (_) => windowManager.startResizing(ResizeEdge.bottomRight)))),
          // Bottom-left corner
          Positioned(left: 0, bottom: 0, width: 8, height: 8,
            child: MouseRegion(cursor: SystemMouseCursors.resizeDownLeft,
              child: GestureDetector(onPanStart: (_) => windowManager.startResizing(ResizeEdge.bottomLeft)))),
        ],
      );
    }

    return Column(
      mainAxisSize: MainAxisSize.min,
      children: [
        // Seekable progress bar
        Consumer(
          builder: (context, ref, child) {
            final pos = ref.watch(positionProvider).valueOrNull ?? Duration.zero;
            final effectivePosMs = (pos.inMilliseconds - trimStartMs).clamp(0, effectiveDurationMs);
            final prog = effectiveDurationMs > 0 ? (effectivePosMs / effectiveDurationMs).clamp(0.0, 1.0) : 0.0;
            return _SeekableProgressBar(
              progress: prog,
              duration: effectiveDuration,
              isActive: clip != null,
              onSeek: (fraction) {
                if (effectiveDurationMs > 0) {
                  final seekMs = trimStartMs + (fraction * effectiveDurationMs).round();
                  final clampedMs = seekMs.clamp(trimStartMs, trimEndMs);
                  ref.read(audioEngineProvider).seek(Duration(milliseconds: clampedMs));
                }
              },
            );
          },
        ),
        // Main controls bar
        Container(
          height: 68,
          decoration: BoxDecoration(
            color: AppColors.miniPlayerBg,
          ),
          child: Row(
            children: [
              const SizedBox(width: 16),
              // Clip info
              if (clip != null) ...[
                Container(
                  width: 42,
                  height: 42,
                  decoration: BoxDecoration(
                    color: clip.color.withValues(alpha: 0.5),
                    borderRadius: BorderRadius.circular(10),
                    border: Border.all(color: AppColors.border),
                  ),
                  child: Center(
                    child: clip.emoji != null
                        ? Text(clip.emoji!,
                            style: const TextStyle(fontSize: 20))
                        : Icon(Icons.music_note_rounded,
                            color: AppColors.primary, size: 20),
                  ),
                ),
                const SizedBox(width: 12),
                SizedBox(
                  width: 160,
                  child: Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    crossAxisAlignment: CrossAxisAlignment.start,
                    children: [
                      Text(
                        clip.name,
                        style: TextStyle(
                          color: AppColors.textPrimary,
                          fontSize: 13,
                          fontWeight: FontWeight.w600,
                        ),
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                      ),
                      const SizedBox(height: 2),
                      Consumer(
                        builder: (context, ref, child) {
                          final pos = ref.watch(positionProvider).valueOrNull ?? Duration.zero;
                          final effectivePosMs = (pos.inMilliseconds - trimStartMs).clamp(0, effectiveDurationMs);
                          final effPos = Duration(milliseconds: effectivePosMs > 0 ? effectivePosMs : 0);
                          return Text(
                            '${_formatDuration(effPos)} / ${_formatDuration(effectiveDuration)}',
                            style: TextStyle(
                              color: AppColors.textHint,
                              fontSize: 11,
                              fontFamily: 'monospace',
                            ),
                          );
                        },
                      ),
                    ],
                  ),
                ),
              ] else ...[
                SizedBox(
                  width: 210,
                  child: Text(
                    'No sound playing',
                    style: TextStyle(
                      color: AppColors.textHint,
                      fontSize: 13,
                    ),
                  ),
                ),
              ],
              const Spacer(),
              // Transport controls
              _ControlButton(
                icon: Icons.skip_previous_rounded,
                size: 22,
                onTap: _playPrevious,
                tooltip: 'Previous',
              ),
              const SizedBox(width: 4),
              // Stop button
              _ControlButton(
                icon: Icons.stop_rounded,
                size: 22,
                onTap: () => ref.read(audioEngineProvider).stop(),
                tooltip: 'Stop',
              ),
              const SizedBox(width: 4),
              // Play/Pause button
              GestureDetector(
                onTap: () {
                  final engine = ref.read(audioEngineProvider);
                  engine.togglePlayPause();
                },
                child: AnimatedBuilder(
                  animation: _pulseController,
                  builder: (context, child) {
                    return Container(
                      width: 42,
                      height: 42,
                      decoration: BoxDecoration(
                        color: AppColors.primary,
                        shape: BoxShape.circle,
                        boxShadow: isPlaying
                            ? [
                                BoxShadow(
                                  color: AppColors.primary.withValues(alpha: 0.5),
                                  blurRadius: 16,
                                  offset: const Offset(0, 2),
                                ),
                              ]
                            : [
                                BoxShadow(
                                  color: AppColors.primary.withValues(alpha: 0.5),
                                  blurRadius: 8,
                                  offset: const Offset(0, 2),
                                ),
                              ],
                      ),
                      child: Icon(
                        isPlaying
                            ? Icons.pause_rounded
                            : Icons.play_arrow_rounded,
                        color: AppColors.background,
                        size: 26,
                      ),
                    );
                  },
                ),
              ),
              const SizedBox(width: 4),
              _ControlButton(
                icon: Icons.skip_next_rounded,
                size: 22,
                onTap: _playNext,
                tooltip: 'Next',
              ),
              const SizedBox(width: 4),
              // Repeat toggle
              _ControlButton(
                icon: loopMode == LoopMode.single
                    ? Icons.repeat_one_rounded
                    : Icons.repeat_rounded,
                size: 20,
                onTap: _cycleLoopMode,
                isActive: loopMode != LoopMode.off,
                tooltip: loopMode == LoopMode.single ? 'Repeat: One' : 'Repeat: Off',
              ),
              const Spacer(),
              // Volume section (Hidden in Mini Mode to conserve space)
              if (!isMiniMode) ...[
                if (rMode == 'sonar') ...[
                  Icon(
                    volume > 0.5 ? Icons.volume_up_rounded : (volume > 0 ? Icons.volume_down_rounded : Icons.volume_off_rounded),
                    color: AppColors.textSecondary,
                    size: 18,
                  ),
                  SizedBox(
                    width: 160,
                    child: SliderTheme(
                      data: SliderTheme.of(context).copyWith(trackHeight: 3, thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 5)),
                      child: Slider(
                        value: volume,
                        onChanged: (v) {
                          ref.read(masterVolumeProvider.notifier).state = v;
                          ref.read(audioEngineProvider).setVolume(v);
                        },
                        onChangeEnd: (v) {
                          final s = ref.read(audioSettingsProvider);
                          ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(masterVolume: v));
                        },
                      ),
                    ),
                  ),
                  SizedBox(width: 34, child: Text('${(volume * 100).round()}%', style: TextStyle(color: AppColors.textHint, fontSize: 10, fontWeight: FontWeight.w600))),
                ] else ...[
                  // Dual Sliders: Stream
                  Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Text('STREAM', style: TextStyle(color: AppColors.primary, fontSize: 8, fontWeight: FontWeight.w800)),
                      Row(
                        children: [
                          Icon(Icons.music_note_rounded, color: AppColors.textSecondary, size: 14),
                          SizedBox(
                            width: 100,
                            child: SliderTheme(
                              data: SliderTheme.of(context).copyWith(trackHeight: 2, thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 4)),
                              child: Slider(
                                value: volume,
                                onChanged: (v) {
                                  ref.read(masterVolumeProvider.notifier).state = v;
                                  ref.read(audioEngineProvider).setStreamVolume(v * 100);
                                },
                                onChangeEnd: (v) {
                                  final s = ref.read(audioSettingsProvider);
                                  ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(masterVolume: v));
                                },
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                  SizedBox(width: 24, child: Text('${(volume * 100).round()}%', style: TextStyle(color: AppColors.textHint, fontSize: 9, fontWeight: FontWeight.w600))),
                  const SizedBox(width: 8),
                  // Dual Sliders: Monitoring
                  Column(
                    mainAxisAlignment: MainAxisAlignment.center,
                    children: [
                      Text('MONITOR', style: TextStyle(color: AppColors.textSecondary, fontSize: 8, fontWeight: FontWeight.w800)),
                      Row(
                        children: [
                          Icon(Icons.headphones_rounded, color: AppColors.textSecondary, size: 14),
                          SizedBox(
                            width: 100,
                            child: SliderTheme(
                              data: SliderTheme.of(context).copyWith(trackHeight: 2, thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 4)),
                              child: Slider(
                                value: monitorVol,
                                onChanged: (v) {
                                  ref.read(monitorVolumeProvider.notifier).state = v;
                                  ref.read(audioEngineProvider).setMonitorVolume(v * 100);
                                },
                                onChangeEnd: (v) {
                                  final s = ref.read(audioSettingsProvider);
                                  ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(monitorVolume: v));
                                },
                              ),
                            ),
                          ),
                        ],
                      ),
                    ],
                  ),
                  SizedBox(width: 24, child: Text('${(monitorVol * 100).round()}%', style: TextStyle(color: AppColors.textHint, fontSize: 9, fontWeight: FontWeight.w600))),
                ],
                const SizedBox(width: 8),
                const SizedBox(width: 8),
                Container(width: 1, height: 24, color: AppColors.border),
                const SizedBox(width: 8),
                _ControlButton(
                  icon: Icons.picture_in_picture_alt_rounded,
                  size: 20,
                  onTap: () => WindowModeManager.toggleMiniMode(ref),
                  tooltip: 'Overlay Mini Player',
                ),
              ],
              const SizedBox(width: 16),
            ],
          ),
        ),
      ],
    );
  }
}

class _SeekableProgressBar extends StatefulWidget {
  final double progress;
  final Duration duration;
  final bool isActive;
  final ValueChanged<double> onSeek;

  const _SeekableProgressBar({
    required this.progress,
    required this.duration,
    required this.isActive,
    required this.onSeek,
  });

  @override
  State<_SeekableProgressBar> createState() => _SeekableProgressBarState();
}

class _SeekableProgressBarState extends State<_SeekableProgressBar> {
  bool _hovered = false;
  bool _dragging = false;
  double? _dragFraction;

  @override
  Widget build(BuildContext context) {
    final displayProgress = _dragFraction ?? widget.progress;

    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      cursor: widget.isActive
          ? SystemMouseCursors.click
          : SystemMouseCursors.basic,
      child: GestureDetector(
        onTapDown: widget.isActive
            ? (details) {
                final box = context.findRenderObject() as RenderBox;
                final fraction =
                    (details.localPosition.dx / box.size.width).clamp(0.0, 1.0);
                widget.onSeek(fraction);
              }
            : null,
        onHorizontalDragStart: widget.isActive
            ? (details) {
                setState(() => _dragging = true);
              }
            : null,
        onHorizontalDragUpdate: widget.isActive
            ? (details) {
                final box = context.findRenderObject() as RenderBox;
                final fraction =
                    (details.localPosition.dx / box.size.width).clamp(0.0, 1.0);
                setState(() => _dragFraction = fraction);
              }
            : null,
        onHorizontalDragEnd: widget.isActive
            ? (details) {
                if (_dragFraction != null) {
                  widget.onSeek(_dragFraction!);
                }
                setState(() {
                  _dragging = false;
                  _dragFraction = null;
                });
              }
            : null,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          height: _hovered || _dragging ? 6 : 3,
          decoration: BoxDecoration(
            color: AppColors.border,
          ),
          child: Align(
            alignment: Alignment.centerLeft,
            child: FractionallySizedBox(
              widthFactor: displayProgress,
              child: Container(
                decoration: BoxDecoration(
                  gradient: LinearGradient(
                    colors: [
                      AppColors.primary.withValues(alpha: 0.5),
                      AppColors.primary,
                    ],
                  ),
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

/// Gold metallic play button with hover-only glow
class _GoldPlayButton extends StatefulWidget {
  final bool isPlaying;
  final VoidCallback onTap;

  const _GoldPlayButton({required this.isPlaying, required this.onTap});

  @override
  State<_GoldPlayButton> createState() => _GoldPlayButtonState();
}

class _GoldPlayButtonState extends State<_GoldPlayButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 200),
          width: 34,
          height: 34,
          decoration: BoxDecoration(
            shape: BoxShape.circle,
            gradient: LinearGradient(
              begin: Alignment.topLeft,
              end: Alignment.bottomRight,
              colors: [
                AppColors.primaryLight,
                AppColors.primary,
                AppColors.primaryDark,
              ],
            ),
            border: Border.all(
              color: AppColors.primary.withValues(alpha: 0.5),
              width: 1,
            ),
            boxShadow: [
              if (_hovered)
                BoxShadow(
                  color: AppColors.primary.withValues(alpha: 0.4),
                  blurRadius: 14,
                  spreadRadius: 2,
                ),
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.25),
                blurRadius: 6,
                offset: const Offset(0, 3),
              ),
            ],
          ),
          child: Icon(
            widget.isPlaying ? Icons.pause_rounded : Icons.play_arrow_rounded,
            color: AppColors.background,
            size: 20,
          ),
        ),
      ),
    );
  }
}

/// Glassmorphic icon button for the metallic mini player
class _GlassIconButton extends StatefulWidget {
  final IconData icon;
  final double size;
  final VoidCallback onTap;
  final bool isActive;

  const _GlassIconButton({
    required this.icon,
    required this.size,
    required this.onTap,
    this.isActive = false,
  });

  @override
  State<_GlassIconButton> createState() => _GlassIconButtonState();
}

class _GlassIconButtonState extends State<_GlassIconButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          padding: const EdgeInsets.all(5),
          decoration: BoxDecoration(
            color: _hovered
                ? Colors.white.withValues(alpha: 0.12)
                : Colors.transparent,
            borderRadius: BorderRadius.circular(8),
          ),
          child: Icon(
            widget.icon,
            size: widget.size,
            color: widget.isActive
                ? const Color(0xFFD4BC6A)
                : (_hovered
                    ? Colors.white.withValues(alpha: 0.9)
                    : Colors.white.withValues(alpha: 0.55)),
          ),
        ),
      ),
    );
  }
}

class _ControlButton extends StatefulWidget {
  final IconData icon;
  final double size;
  final VoidCallback onTap;
  final String? tooltip;
  final bool isActive;

  const _ControlButton({
    required this.icon,
    required this.size,
    required this.onTap,
    this.tooltip,
    this.isActive = false,
  });

  @override
  State<_ControlButton> createState() => _ControlButtonState();
}

class _ControlButtonState extends State<_ControlButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final button = MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: GestureDetector(
        onTap: widget.onTap,
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          padding: const EdgeInsets.all(6),
          decoration: BoxDecoration(
            color: _hovered ? AppColors.border : Colors.transparent,
            borderRadius: BorderRadius.circular(6),
          ),
          child: Icon(
            widget.icon,
            size: widget.size,
            color: widget.isActive
                ? AppColors.primary
                : (_hovered ? AppColors.textPrimary : AppColors.textSecondary),
          ),
        ),
      ),
    );

    if (widget.tooltip != null) {
      return Tooltip(message: widget.tooltip!, child: button);
    }
    return button;
  }
}

/// Wrapper for AnimatedBuilder
class AnimatedBuilder extends StatelessWidget {
  final Animation<double> animation;
  final Widget Function(BuildContext, Widget?) builder;
  final Widget? child;

  const AnimatedBuilder({
    super.key,
    required this.animation,
    required this.builder,
    this.child,
  });

  @override
  Widget build(BuildContext context) {
    return _AnimatedBuilderWidget(
      listenable: animation,
      builder: builder,
      child: child,
    );
  }
}

class _AnimatedBuilderWidget extends AnimatedWidget {
  final Widget Function(BuildContext, Widget?) builder;
  final Widget? child;

  const _AnimatedBuilderWidget({
    required super.listenable,
    required this.builder,
    this.child,
  });

  @override
  Widget build(BuildContext context) {
    return builder(context, child);
  }
}
