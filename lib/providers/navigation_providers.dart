import 'package:flutter_riverpod/flutter_riverpod.dart';

enum NavItem {
  allSounds,
  playlists,
  hotkeys,
  soundEffects,
  gameMemes,
  voiceClips,
  settings,
}

final selectedNavProvider = StateProvider<NavItem>((ref) => NavItem.allSounds);
