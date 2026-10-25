import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:desktop_drop/desktop_drop.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../providers/audio_providers.dart';
import '../providers/soundboard_providers.dart';
import '../widgets/sound_card.dart';
import '../providers/settings_providers.dart';
import '../widgets/sound_list_tile.dart';
import '../widgets/edit_sound_dialog.dart';
import 'audio_trimmer_screen.dart';
import 'hotkeys_screen.dart'; // Added for HotkeyCaptureDialog
import 'package:selection_marquee/selection_marquee.dart';
import '../widgets/volume_mixer_dialog.dart';
import '../widgets/volume_meter.dart';

class SoundboardScreen extends ConsumerStatefulWidget {
  const SoundboardScreen({super.key});

  @override
  ConsumerState<SoundboardScreen> createState() => _SoundboardScreenState();
}

class _SoundboardScreenState extends ConsumerState<SoundboardScreen> {
  bool _isDragging = false;
  final SelectionController _selectionController = SelectionController();
  final GlobalKey _marqueeKey = GlobalKey();
  final ScrollController _scrollController = ScrollController();

  @override
  void initState() {
    super.initState();
    _selectionController.selectedListenable.addListener(() {
      // Sync from marquee to riverpod
      ref.read(selectedClipsProvider.notifier).state = _selectionController.selectedListenable.value;
    });
  }

  @override
  void dispose() {
    _selectionController.dispose();
    _scrollController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final clips = ref.watch(filteredClipsProvider);
    final viewMode = ref.watch(viewModeProvider);
    final category = ref.watch(selectedCategoryProvider);
    final searchQuery = ref.watch(searchQueryProvider);
    final sortMode = ref.watch(sortModeProvider);
    final selectedClips = ref.watch(selectedClipsProvider);

    _selectionController.allItemsGetter = () => clips.map((c) => c.id).toList();

    ref.listen<Set<String>>(selectedClipsProvider, (previous, next) {
      if (next.isEmpty && _selectionController.selectedListenable.value.isNotEmpty) {
        try {
          _selectionController.clear();
        } catch (_) {
          try {
            _selectionController.selectedListenable.value = {};
          } catch (_) {}
        }
      }
    });

    return DropTarget(
      onDragEntered: (_) => setState(() => _isDragging = true),
      onDragExited: (_) => setState(() => _isDragging = false),
      onDragDone: (details) async {
        setState(() => _isDragging = false);
        final paths = details.files.map((f) => f.path).toList();
        final fileManager = ref.read(fileManagerProvider);
        final scaffoldMessenger = ScaffoldMessenger.of(context);
        final audioPaths = await fileManager.processDroppedPaths(paths);
        if (audioPaths.isNotEmpty) {
          final newClips = await fileManager.createClipsFromPaths(audioPaths);
          ref.read(clipsProvider.notifier).addClips(newClips);
          if (mounted) {
            scaffoldMessenger.showSnackBar(
              SnackBar(
                content: Text('Added ${newClips.length} sound(s)'),
                behavior: SnackBarBehavior.floating,
                duration: const Duration(seconds: 2),
              ),
            );
          }
        }
      },
      child: Stack(
        children: [
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // Header
              Padding(
                padding: const EdgeInsets.fromLTRB(32, 24, 32, 4),
                child: Row(
                  children: [
                    Expanded(
                      child: Column(
                        crossAxisAlignment: CrossAxisAlignment.start,
                        children: [
                          Text(
                            _getCategoryTitle(category),
                            style: TextStyle(
                              color: AppColors.textPrimary,
                              fontSize: 32,
                              fontWeight: FontWeight.w800,
                              letterSpacing: -0.5,
                            ),
                          ),
                          const SizedBox(height: 6),
                          Text(
                            _getCategoryDescription(category),
                            style: TextStyle(
                              color: AppColors.textSecondary,
                              fontSize: 14,
                            ),
                          ),
                        ],
                      ),
                    ),
                    // Live Monitor (Mic & Playback)
                    Container(
                      padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 8),
                      decoration: BoxDecoration(
                        color: AppColors.surfaceVariant.withValues(alpha: 0.5),
                        borderRadius: BorderRadius.circular(12),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: Row(
                        children: [
                          Column(
                            crossAxisAlignment: CrossAxisAlignment.start,
                            mainAxisSize: MainAxisSize.min,
                            children: [
                              Row(
                                children: [
                                  Icon(Icons.mic_rounded, color: AppColors.primary, size: 12),
                                  const SizedBox(width: 6),
                                  Consumer(
                                    builder: (context, ref, child) {
                                      final peak = ref.watch(micPeakProvider).valueOrNull ?? 0.0;
                                      return SizedBox(width: 80, child: VolumeMeter(value: peak, height: 4));
                                    },
                                  ),
                                  const SizedBox(width: 8),
                                  Icon(Icons.monitor_rounded, color: AppColors.textSecondary, size: 12),
                                  const SizedBox(width: 6),
                                  Consumer(
                                    builder: (context, ref, child) {
                                      final peak = ref.watch(playbackPeakProvider).valueOrNull ?? 0.0;
                                      // Note: In C++ we scaled the global peak by stream gain.
                                      // For true monitor level, we'd need another peak value, but for now 
                                      // the user sees the outgoing "Stream" level here as requested.
                                      return SizedBox(width: 80, child: VolumeMeter(value: peak, height: 4));
                                    },
                                  ),
                                ],
                              ),
                              const SizedBox(height: 6),
                              Row(
                                children: [
                                  Icon(Icons.music_note_rounded, color: AppColors.success, size: 12),
                                  const SizedBox(width: 6),
                                  Consumer(
                                    builder: (context, ref, child) {
                                      final peak = ref.watch(playbackPeakProvider).valueOrNull ?? 0.0;
                                      return SizedBox(width: 178, child: VolumeMeter(value: peak, height: 4));
                                    },
                                  ),
                                ],
                              ),
                            ],
                          ),
                        ],
                      ),
                    ),
                    const SizedBox(width: 12),
                    // Volume Mixer
                    if (ref.watch(audioSettingsProvider).extraMonitorDeviceIds.isNotEmpty) ...[
                      TextButton.icon(
                        onPressed: () => showVolumeMixerDialog(context),
                        icon: const Icon(Icons.tune_rounded, size: 20),
                        label: const Text('Mixer'),
                        style: TextButton.styleFrom(
                          foregroundColor: AppColors.primary,
                          backgroundColor: AppColors.surfaceVariant,
                          padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 0),
                          shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(8)),
                          minimumSize: const Size(0, 40),
                        ),
                      ),
                      const SizedBox(width: 12),
                    ],
                    // Select All button
                    TextButton.icon(
                      onPressed: () {
                        ref.read(selectedClipsProvider.notifier).state = Set.from(clips.map((c) => c.id));
                        try {
                          _selectionController.selectAll();
                        } catch (_) {}
                      },
                      icon: const Icon(Icons.checklist_rounded, size: 20),
                      label: const Text('Select All'),
                      style: TextButton.styleFrom(
                        foregroundColor: AppColors.textPrimary,
                        backgroundColor: AppColors.surfaceVariant,
                        padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 0),
                        shape: RoundedRectangleBorder(borderRadius: BorderRadius.circular(10)),
                      ),
                    ),
                    const SizedBox(width: 12),
                    // Sort button
                    _SortButton(
                      currentSort: sortMode,
                      onChanged: (mode) =>
                          ref.read(sortModeProvider.notifier).setMode(mode),
                    ),
                    const SizedBox(width: 12),
                    // View mode toggle
                    Container(
                      decoration: BoxDecoration(
                        color: AppColors.surfaceVariant,
                        borderRadius: BorderRadius.circular(10),
                        border: Border.all(color: AppColors.border),
                      ),
                      child: Row(
                        mainAxisSize: MainAxisSize.min,
                        children: [

                          _ViewToggleButton(
                            icon: Icons.grid_view_rounded,
                            isActive: viewMode == ViewMode.grid,
                            onTap: () => ref
                                .read(viewModeProvider.notifier)
                                .setMode(ViewMode.grid),
                          ),
                          _ViewToggleButton(
                            icon: Icons.view_list_rounded,
                            isActive: viewMode == ViewMode.list,
                            onTap: () => ref
                                .read(viewModeProvider.notifier)
                                .setMode(ViewMode.list),
                          ),
                        ],
                      ),
                    ),
                  ],
                ),
              ),
              // Search bar
              Padding(
                padding: const EdgeInsets.fromLTRB(32, 12, 32, 8),
                child: SizedBox(
                  height: 40,
                  child: TextField(
                    onChanged: (v) =>
                        ref.read(searchQueryProvider.notifier).state = v,
                    style: const TextStyle(fontSize: 13),
                    decoration: InputDecoration(
                      hintText: 'Search sounds...',
                      prefixIcon: const Icon(Icons.search_rounded, size: 18),
                      suffixIcon: searchQuery.isNotEmpty
                          ? IconButton(
                              icon: const Icon(Icons.close_rounded, size: 16),
                              onPressed: () => ref
                                  .read(searchQueryProvider.notifier)
                                  .state = '',
                            )
                          : null,
                      contentPadding: const EdgeInsets.symmetric(
                          horizontal: 12, vertical: 0),
                      border: OutlineInputBorder(
                        borderRadius: BorderRadius.circular(10),
                        borderSide: BorderSide(color: AppColors.border),
                      ),
                    ),
                  ),
                ),
              ),
              // Content
              Expanded(
                child: clips.isEmpty
                    ? _buildEmptyState()
                    : SelectionMarquee(
                        controller: _selectionController,
                        marqueeKey: _marqueeKey,
                        scrollController: _scrollController,
                        dragScrollBehavior: DragScrollBehavior.auto,
                        config: const SelectionConfig(
                          autoScrollSpeed: 400.0,
                          minDragDistance: 6.0,
                        ),
                        child: viewMode == ViewMode.grid
                            ? _buildGridView(clips)
                            : _buildListView(clips),
                      ),
              ),
            ],
          ),
          // Drag overlay
          if (_isDragging)
            Container(
              color: AppColors.primary.withValues(alpha: 0.5),
              child: Center(
                child: Container(
                  padding: const EdgeInsets.symmetric(
                      horizontal: 40, vertical: 24),
                  decoration: BoxDecoration(
                    color: AppColors.surface,
                    borderRadius: BorderRadius.circular(20),
                    border:
                        Border.all(color: AppColors.primary, width: 2),
                    boxShadow: [
                      BoxShadow(
                        color: AppColors.primary.withValues(alpha: 0.5),
                        blurRadius: 30,
                      ),
                    ],
                  ),
                  child: Column(
                    mainAxisSize: MainAxisSize.min,
                    children: [
                      Icon(Icons.audio_file_rounded,
                          color: AppColors.primary, size: 48),
                      const SizedBox(height: 12),
                      Text(
                        'Drop audio files here',
                        style: TextStyle(
                          color: AppColors.primary,
                          fontSize: 18,
                          fontWeight: FontWeight.w700,
                        ),
                      ),
                      const SizedBox(height: 4),
                      Text(
                        'Supports MP3, WAV, OGG, FLAC, AAC',
                        style: TextStyle(
                          color: AppColors.textSecondary,
                          fontSize: 13,
                        ),
                      ),
                    ],
                  ),
                ),
              ),
            ),
          // Selection Action Bar
          if (selectedClips.isNotEmpty)
            Align(
              alignment: Alignment.bottomCenter,
              child: _buildSelectionActionBar(selectedClips),
            ),
        ],
      ),
    );
  }

  Widget _buildSelectionActionBar(Set<String> selectedClips) {
    return Container(
      margin: const EdgeInsets.only(bottom: 24),
      padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 12),
      decoration: BoxDecoration(
        color: AppColors.surface,
        borderRadius: BorderRadius.circular(16),
        border: Border.all(color: AppColors.primary.withValues(alpha: 0.5), width: 2),
        boxShadow: [
          BoxShadow(
            color: Colors.black.withValues(alpha: 0.6),
            blurRadius: 24,
            offset: const Offset(0, 8),
          ),
          BoxShadow(
            color: AppColors.primary.withValues(alpha: 0.2),
            blurRadius: 32,
            spreadRadius: 4,
          ),
        ],
      ),
      child: Row(
        mainAxisSize: MainAxisSize.min,
        children: [
          Container(
            padding: const EdgeInsets.all(8),
            decoration: BoxDecoration(
              color: AppColors.primary.withValues(alpha: 0.2),
              shape: BoxShape.circle,
            ),
            child: Text(
              '${selectedClips.length}',
              style: TextStyle(
                color: AppColors.primary,
                fontWeight: FontWeight.w800,
                fontSize: 16,
              ),
            ),
          ),
          const SizedBox(width: 16),
          Text(
            'Sounds Selected',
            style: TextStyle(
              color: AppColors.textPrimary,
              fontWeight: FontWeight.w600,
              fontSize: 16,
            ),
          ),
          const SizedBox(width: 32),
          Container(width: 1, height: 24, color: AppColors.border),
          const SizedBox(width: 16),
          TextButton.icon(
            onPressed: () => _showBatchCategoryDialog(selectedClips),
            icon: Icon(Icons.drive_file_move_rounded, color: AppColors.textPrimary, size: 20),
            label: Text('Move', style: TextStyle(color: AppColors.textPrimary)),
            style: TextButton.styleFrom(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            ),
          ),
          const SizedBox(width: 8),
          TextButton.icon(
            onPressed: () => _confirmBatchDelete(selectedClips),
            icon: Icon(Icons.delete_rounded, color: AppColors.error, size: 20),
            label: Text('Delete', style: TextStyle(color: AppColors.error)),
            style: TextButton.styleFrom(
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            ),
          ),
          const SizedBox(width: 8),
          ElevatedButton.icon(
            onPressed: () {
              ref.read(selectedClipsProvider.notifier).state = {};
            },
            icon: const Icon(Icons.close_rounded, size: 20),
            label: const Text('Cancel'),
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.surfaceVariant,
              foregroundColor: AppColors.textPrimary,
              padding: const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
            ),
          ),
        ],
      ),
    );
  }

  void _confirmBatchDelete(Set<String> selectedIds) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Delete Selected Sounds'),
        content: Text('Are you sure you want to permanently delete these ${selectedIds.length} sounds?'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Cancel'),
          ),
          ElevatedButton(
            onPressed: () {
              ref.read(clipsProvider.notifier).removeClips(selectedIds.toList());
              ref.read(selectedClipsProvider.notifier).state = {};
              Navigator.pop(ctx);
              ScaffoldMessenger.of(context).showSnackBar(
                SnackBar(
                  content: Text('${selectedIds.length} sounds deleted'),
                  behavior: SnackBarBehavior.floating,
                  duration: const Duration(seconds: 2),
                ),
              );
            },
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.error,
            ),
            child: const Text('Delete All'),
          ),
        ],
      ),
    );
  }

  void _showBatchCategoryDialog(Set<String> selectedIds) {
    final clips = ref.read(clipsProvider);
    final categories = <String>{'All Sounds', 'Sound Effects', 'Game Memes', 'Voice Clips', 'Music', 'Alerts', 'Notifications'};
    for (final c in clips) {
      categories.add(c.category);
    }
    final categoryList = categories.toList()..sort();
    
    String selectedCategory = 'All Sounds';

    showDialog(
      context: context,
      builder: (ctx) => StatefulBuilder(
        builder: (context, setState) => AlertDialog(
          backgroundColor: AppColors.surface,
          title: const Text('Move to Category'),
          content: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              Text('Select a category for ${selectedIds.length} sounds:', style: TextStyle(color: AppColors.textSecondary)),
              const SizedBox(height: 16),
              DropdownButtonFormField<String>(
                initialValue: selectedCategory,
                items: categoryList.map((c) => DropdownMenuItem(value: c, child: Text(c))).toList(),
                onChanged: (v) {
                  if (v != null) setState(() => selectedCategory = v);
                },
                decoration: const InputDecoration(),
                dropdownColor: AppColors.surface,
              ),
            ],
          ),
          actions: [
            TextButton(
              onPressed: () => Navigator.pop(ctx),
              child: const Text('Cancel'),
            ),
            ElevatedButton(
              onPressed: () {
                final allClips = ref.read(clipsProvider);
                for (final id in selectedIds) {
                  try {
                    final clip = allClips.firstWhere((c) => c.id == id);
                    ref.read(clipsProvider.notifier).updateClip(clip.copyWith(category: selectedCategory));
                  } catch (_) {}
                }
                ref.read(selectedClipsProvider.notifier).state = {};
                Navigator.pop(ctx);
                ScaffoldMessenger.of(context).showSnackBar(
                  SnackBar(
                    content: Text('Moved ${selectedIds.length} sounds to $selectedCategory'),
                    behavior: SnackBarBehavior.floating,
                    duration: const Duration(seconds: 2),
                  ),
                );
              },
              child: const Text('Move'),
            ),
          ],
        ),
      ),
    );
  }

  Widget _buildGridView(List<SoundClip> clips) {
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 32),
      child: LayoutBuilder(
        builder: (context, constraints) {
          final width = constraints.maxWidth;
          int crossAxisCount;
          if (width >= 1200) {
            crossAxisCount = 4;
          } else if (width >= 900) {
            crossAxisCount = 3;
          } else if (width >= 600) {
            crossAxisCount = 2;
          } else {
            crossAxisCount = 1;
          }

          return GridView.builder(
            controller: _scrollController,
            gridDelegate: SliverGridDelegateWithFixedCrossAxisCount(
              crossAxisCount: crossAxisCount,
              childAspectRatio: 1.5,
              crossAxisSpacing: 16,
              mainAxisSpacing: 16,
            ),
            itemCount: clips.length,
            itemBuilder: (context, index) {
              return SelectableItem(
                id: clips[index].id,
                controller: _selectionController,
                marqueeKey: _marqueeKey,
                onContextMenu: (_) => _confirmDeleteClip(clips[index]), 
                child: SoundCard(
                  clip: clips[index],
                  onTap: () {
                    if (ref.read(selectedClipsProvider).isEmpty) {
                      _playClip(clips[index]);
                    }
                  },
                  onEdit: () => _editClip(clips[index]),
                  onTrim: () => _trimClip(clips[index]),
                  onAssignHotkey: () => _assignHotkey(clips[index]),
                  onDelete: () => _confirmDeleteClip(clips[index]),
                ),
              );
            },
          );
        },
      ),
    );
  }

  Widget _buildListView(List<SoundClip> clips) {
    return ListView.builder(
      controller: _scrollController,
      padding: const EdgeInsets.symmetric(horizontal: 32, vertical: 8),
      itemCount: clips.length,
      itemBuilder: (context, index) {
        return SelectableItem(
          id: clips[index].id,
          controller: _selectionController,
          marqueeKey: _marqueeKey,
          onContextMenu: (_) => _confirmDeleteClip(clips[index]),
          child: SoundListTile(
            clip: clips[index],
            onTap: () {
              if (ref.read(selectedClipsProvider).isEmpty) {
                _playClip(clips[index]);
              }
            },
            onEdit: () => _editClip(clips[index]),
            onTrim: () => _trimClip(clips[index]),
            onAssignHotkey: () => _assignHotkey(clips[index]),
            onDelete: () => _confirmDeleteClip(clips[index]),
          ),
        );
      },
    );
  }

  Widget _buildEmptyState() {
    return Center(
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        children: [
          Container(
            width: 100,
            height: 100,
            decoration: BoxDecoration(
              color: AppColors.surfaceVariant,
              shape: BoxShape.circle,
              border: Border.all(color: AppColors.border),
            ),
            child: Icon(
              Icons.library_music_rounded,
              size: 48,
              color: AppColors.textHint,
            ),
          ),
          const SizedBox(height: 24),
          Text(
            'No sounds yet',
            style: TextStyle(
              color: AppColors.textPrimary,
              fontSize: 20,
              fontWeight: FontWeight.w700,
            ),
          ),
          const SizedBox(height: 8),
          Text(
            'Drag & drop audio files here, or click\n"Add New Sound" to get started.',
            textAlign: TextAlign.center,
            style: TextStyle(
              color: AppColors.textSecondary,
              fontSize: 14,
            ),
          ),
          const SizedBox(height: 80),
        ],
      ),
    );
  }

  void _playClip(SoundClip clip) {
    final engine = ref.read(audioEngineProvider);
    final volume = ref.read(masterVolumeProvider);
    final monitorVol = ref.read(audioSettingsProvider).monitorVolume;
    engine.play(clip, volume: volume, monitorVolume: monitorVol);
    // Save last played clip ID
    final s = ref.read(audioSettingsProvider);
    ref.read(audioSettingsProvider.notifier).updateSettings(s.copyWith(lastPlayedClipId: clip.id));
  }

  void _editClip(SoundClip clip) {
    showDialog(
      context: context,
      builder: (_) => EditSoundDialog(clip: clip),
    );
  }

  void _trimClip(SoundClip clip) {
    showDialog(
      context: context,
      builder: (_) => AudioTrimmerScreen(clip: clip),
    );
  }

  void _assignHotkey(SoundClip clip) {
    showDialog(
      context: context,
      barrierDismissible: false,
      builder: (_) => HotkeyCaptureDialog(clip: clip),
    );
  }

  void _confirmDeleteClip(SoundClip clip) {
    showDialog(
      context: context,
      builder: (ctx) => AlertDialog(
        title: const Text('Delete Sound'),
        content: Text('Are you sure you want to delete "${clip.name}"?'),
        actions: [
          TextButton(
            onPressed: () => Navigator.pop(ctx),
            child: const Text('Cancel'),
          ),
          ElevatedButton(
            onPressed: () {
              ref.read(clipsProvider.notifier).removeClip(clip.id);
              Navigator.pop(ctx);
              ScaffoldMessenger.of(context).showSnackBar(
                SnackBar(
                  content: Text('"${clip.name}" deleted'),
                  behavior: SnackBarBehavior.floating,
                  duration: const Duration(seconds: 2),
                ),
              );
            },
            style: ElevatedButton.styleFrom(
              backgroundColor: AppColors.error,
            ),
            child: const Text('Delete'),
          ),
        ],
      ),
    );
  }

  String _getCategoryTitle(String category) {
    switch (category) {
      case 'All Sounds':
        return 'Viral Sound Hub';
      case 'Sound Effects':
        return 'Sound Effects';
      case 'Game Memes':
        return 'Game Memes';
      case 'Voice Clips':
        return 'Voice Clips';
      default:
        return category;
    }
  }

  String _getCategoryDescription(String category) {
    switch (category) {
      case 'All Sounds':
        return 'A curated selection for quick-access memes and essential sound clips.';
      case 'Sound Effects':
        return 'Classic and modern sound effects for every occasion.';
      case 'Game Memes':
        return 'The most iconic gaming meme sounds all in one place.';
      case 'Voice Clips':
        return 'Voice clips and vocal sound bites ready to deploy.';
      default:
        return 'Browse and play your sound collection.';
    }
  }
}

class _SortButton extends StatefulWidget {
  final SortMode currentSort;
  final ValueChanged<SortMode> onChanged;

  const _SortButton({required this.currentSort, required this.onChanged});

  @override
  State<_SortButton> createState() => _SortButtonState();
}

class _SortButtonState extends State<_SortButton> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: PopupMenuButton<SortMode>(
        initialValue: widget.currentSort,
        onSelected: widget.onChanged,
        tooltip: 'Sort sounds',
        offset: const Offset(0, 40),
        color: AppColors.surface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(12),
          side: BorderSide(color: AppColors.border),
        ),
        itemBuilder: (_) => [
          _sortItem(SortMode.nameAsc, 'Name (A-Z)'),
          _sortItem(SortMode.nameDesc, 'Name (Z-A)'),
          _sortItem(SortMode.dateDesc, 'Newest first'),
          _sortItem(SortMode.dateAsc, 'Oldest first'),
        ],
        child: AnimatedContainer(
          duration: const Duration(milliseconds: 150),
          padding: const EdgeInsets.symmetric(horizontal: 12, vertical: 8),
          decoration: BoxDecoration(
            color: _hovered ? AppColors.border : AppColors.surfaceVariant,
            borderRadius: BorderRadius.circular(10),
            border: Border.all(color: AppColors.border),
          ),
          child: Row(
            mainAxisSize: MainAxisSize.min,
            children: [
              Icon(Icons.sort_rounded, size: 18, color: AppColors.textSecondary),
              const SizedBox(width: 6),
              Text(
                'Sort',
                style: TextStyle(
                  color: AppColors.textSecondary,
                  fontSize: 13,
                  fontWeight: FontWeight.w500,
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  PopupMenuItem<SortMode> _sortItem(SortMode mode, String label) {
    return PopupMenuItem(
      value: mode,
      child: Row(
        children: [
          if (widget.currentSort == mode)
            Icon(Icons.check_rounded, size: 16, color: AppColors.primary)
          else
            const SizedBox(width: 16),
          const SizedBox(width: 8),
          Text(label,
              style: TextStyle(
                color: widget.currentSort == mode
                    ? AppColors.primary
                    : AppColors.textPrimary,
                fontSize: 13,
              )),
        ],
      ),
    );
  }
}

class _ViewToggleButton extends StatefulWidget {
  final IconData icon;
  final bool isActive;
  final VoidCallback onTap;

  const _ViewToggleButton({
    required this.icon,
    required this.isActive,
    required this.onTap,
  });

  @override
  State<_ViewToggleButton> createState() => _ViewToggleButtonState();
}

class _ViewToggleButtonState extends State<_ViewToggleButton> {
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
          padding: const EdgeInsets.all(8),
          decoration: BoxDecoration(
            color: widget.isActive
                ? AppColors.primary.withValues(alpha: 0.5)
                : (_hovered ? AppColors.border : Colors.transparent),
            borderRadius: BorderRadius.circular(8),
          ),
          child: Icon(
            widget.icon,
            size: 20,
            color: widget.isActive ? AppColors.primary : AppColors.textHint,
          ),
        ),
      ),
    );
  }
}
