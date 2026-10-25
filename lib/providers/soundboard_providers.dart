import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../models/sound_clip.dart';
import '../models/soundboard.dart';
import '../services/storage_service.dart';
import '../services/file_manager_service.dart';
import 'package:uuid/uuid.dart';

// Storage service provider
final storageServiceProvider = Provider<StorageService>((ref) {
  return StorageService();
});

// File manager service provider
final fileManagerProvider = Provider<FileManagerService>((ref) {
  return FileManagerService();
});

// All clips state
final clipsProvider = StateNotifierProvider<ClipsNotifier, List<SoundClip>>((ref) {
  return ClipsNotifier(ref);
});

class ClipsNotifier extends StateNotifier<List<SoundClip>> {
  final Ref _ref;
  ClipsNotifier(this._ref) : super([]);

  Future<void> loadClips() async {
    final storage = _ref.read(storageServiceProvider);
    state = await storage.loadClips();
  }

  Future<void> addClip(SoundClip clip) async {
    state = [...state, clip];
    await _save();
  }

  Future<void> addClips(List<SoundClip> clips) async {
    state = [...state, ...clips];
    await _save();
  }

  Future<void> updateClip(SoundClip updated) async {
    state = state.map((c) => c.id == updated.id ? updated : c).toList();
    await _save();
  }

  Future<void> removeClip(String clipId) async {
    state = state.where((c) => c.id != clipId).toList();
    await _save();
  }

  Future<void> removeClips(List<String> clipIds) async {
    state = state.where((c) => !clipIds.contains(c.id)).toList();
    await _save();
  }

  Future<void> _save() async {
    final storage = _ref.read(storageServiceProvider);
    await storage.saveClips(state);
  }
}

// Soundboards state
final boardsProvider = StateNotifierProvider<BoardsNotifier, List<Soundboard>>((ref) {
  return BoardsNotifier(ref);
});

class BoardsNotifier extends StateNotifier<List<Soundboard>> {
  final Ref _ref;
  static const _uuid = Uuid();

  BoardsNotifier(this._ref) : super([]);

  Future<void> loadBoards() async {
    final storage = _ref.read(storageServiceProvider);
    state = await storage.loadBoards();
    if (state.isEmpty) {
      // Create default soundboard
      state = [
        Soundboard(
          id: _uuid.v4(),
          name: 'All Sounds',
          isDefault: true,
        ),
      ];
      await _save();
    }
  }

  Future<void> addBoard(Soundboard board) async {
    state = [...state, board];
    await _save();
  }

  Future<void> updateBoard(Soundboard updated) async {
    state = state.map((b) => b.id == updated.id ? updated : b).toList();
    await _save();
  }

  Future<void> removeBoard(String boardId) async {
    state = state.where((b) => b.id != boardId && !b.isDefault).toList();
    await _save();
  }

  Future<void> _save() async {
    final storage = _ref.read(storageServiceProvider);
    await storage.saveBoards(state);
  }
}

// Search query
final searchQueryProvider = StateProvider<String>((ref) => '');

// Sort mode
enum SortMode { nameAsc, nameDesc, dateAsc, dateDesc }

// Persistent Sort Mode
final sortModeProvider = StateNotifierProvider<SortModeNotifier, SortMode>((ref) {
  return SortModeNotifier();
});

class SortModeNotifier extends StateNotifier<SortMode> {
  SortModeNotifier() : super(SortMode.dateDesc) { // Changed from SortMode.newest to SortMode.dateDesc to match existing enum
    _load();
  }

  Future<void> _load() async {
    final prefs = await SharedPreferences.getInstance();
    final val = prefs.getString('ui_sort_mode');
    if (val != null) {
      state = SortMode.values.firstWhere((e) => e.toString() == val, orElse: () => SortMode.dateDesc); // Changed from SortMode.newest to SortMode.dateDesc
    }
  }

  Future<void> setMode(SortMode mode) async {
    state = mode;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('ui_sort_mode', mode.toString());
  }
}

// Filtered clips based on search, category, and sort
final filteredClipsProvider = Provider<List<SoundClip>>((ref) {
  final clips = ref.watch(clipsProvider);
  final query = ref.watch(searchQueryProvider).toLowerCase();
  final category = ref.watch(selectedCategoryProvider);
  final sortMode = ref.watch(sortModeProvider);

  var filtered = clips.toList();

  // Filter by category
  if (category != 'All Sounds') {
    filtered = filtered.where((c) => c.category == category).toList();
  }

  // Filter by search query
  if (query.isNotEmpty) {
    filtered = filtered.where((c) {
      return c.name.toLowerCase().contains(query) ||
          (c.description?.toLowerCase().contains(query) ?? false) ||
          (c.hotkeyLabel?.toLowerCase().contains(query) ?? false);
    }).toList();
  }

  // Sort
  switch (sortMode) {
    case SortMode.nameAsc:
      filtered.sort((a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()));
      break;
    case SortMode.nameDesc:
      filtered.sort((a, b) => b.name.toLowerCase().compareTo(a.name.toLowerCase()));
      break;
    case SortMode.dateAsc:
      filtered.sort((a, b) => a.createdAt.compareTo(b.createdAt));
      break;
    case SortMode.dateDesc:
      filtered.sort((a, b) => b.createdAt.compareTo(a.createdAt));
      break;
  }

  return filtered;
});

// View mode (grid/list)
// Persistent View Mode
final viewModeProvider = StateNotifierProvider<ViewModeNotifier, ViewMode>((ref) {
  return ViewModeNotifier();
});

class ViewModeNotifier extends StateNotifier<ViewMode> {
  ViewModeNotifier() : super(ViewMode.list) {
    _load();
  }

  Future<void> _load() async {
    final prefs = await SharedPreferences.getInstance();
    final val = prefs.getString('ui_view_mode_v2');
    if (val != null) {
      state = ViewMode.values.firstWhere((e) => e.toString() == val, orElse: () => ViewMode.list);
    }
  }

  Future<void> setMode(ViewMode mode) async {
    state = mode;
    final prefs = await SharedPreferences.getInstance();
    await prefs.setString('ui_view_mode_v2', mode.toString());
  }
}

enum ViewMode { grid, list }

// Selected category
final selectedCategoryProvider = StateProvider<String>((ref) => 'All Sounds');

// Available categories (dynamic from clips)
final categoriesProvider = Provider<List<String>>((ref) {
  final clips = ref.watch(clipsProvider);
  final categories = <String>{'All Sounds'};
  for (final clip in clips) {
    if (clip.category.isNotEmpty) {
      categories.add(clip.category);
    }
  }
  final list = categories.toList()..sort();
  // Ensure 'All Sounds' is first
  list.remove('All Sounds');
  list.insert(0, 'All Sounds');
  return list;
});

// Multi-selection state
final selectedClipsProvider = StateProvider<Set<String>>((ref) => {});
