import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:shared_preferences/shared_preferences.dart';
import '../theme/app_theme.dart';

final themeProvider = StateNotifierProvider<ThemeNotifier, AppThemeType>((ref) {
  return ThemeNotifier();
});

class ThemeNotifier extends StateNotifier<AppThemeType> {
  static const _prefsKey = 'app_theme_selection';

  ThemeNotifier() : super(AppThemeType.darkGold) {
    _applyTheme(state);
    _loadTheme();
  }

  Future<void> _loadTheme() async {
    try {
      final prefs = await SharedPreferences.getInstance();
      final savedIndex = prefs.getInt(_prefsKey);
      if (savedIndex != null && savedIndex >= 0 && savedIndex < AppThemeType.values.length) {
        final type = AppThemeType.values[savedIndex];
        _applyTheme(type);
        state = type;
      }
    } catch (_) {}
  }

  Future<void> setTheme(AppThemeType type) async {
    _applyTheme(type);
    state = type;

    try {
      final prefs = await SharedPreferences.getInstance();
      await prefs.setInt(_prefsKey, type.index);
    } catch (_) {}
  }

  void _applyTheme(AppThemeType type) {
    final data = AppThemes.all[type] ?? AppThemes.darkGold;
    AppColors.setCurrent(data);
  }
}
