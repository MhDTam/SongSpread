import 'package:flutter/material.dart';
import 'package:google_fonts/google_fonts.dart';

// ─────────────────────────────────────────────────────────
//  Theme type enum
// ─────────────────────────────────────────────────────────

enum AppThemeType {
  darkGold,
  midnightAzure,
  crimsonNight,
  arcticNord,
  emeraldDusk,
  synthwave,
  royalPurple,
  monochrome,
}

// ─────────────────────────────────────────────────────────
//  Immutable theme data
// ─────────────────────────────────────────────────────────

class AppThemeData {
  final String name;
  final String description;

  // Core backgrounds
  final Color background;
  final Color surface;
  final Color surfaceVariant;
  final Color card;
  final Color cardHover;

  // Accent palette
  final Color primary;
  final Color primaryLight;
  final Color primaryDark;
  final Color primarySubtle;

  // Text
  final Color textPrimary;
  final Color textSecondary;
  final Color textHint;

  // Status
  final Color success;
  final Color error;
  final Color warning;

  // Borders & overlays
  final Color border;
  final Color borderActive;
  final Color overlay;

  // Sidebar
  final Color sidebarBg;
  final Color sidebarActive;

  // Mini player
  final Color miniPlayerBg;

  // Preview colors for the theme picker card
  final List<Color> previewColors;

  const AppThemeData({
    required this.name,
    required this.description,
    required this.background,
    required this.surface,
    required this.surfaceVariant,
    required this.card,
    required this.cardHover,
    required this.primary,
    required this.primaryLight,
    required this.primaryDark,
    required this.primarySubtle,
    required this.textPrimary,
    required this.textSecondary,
    required this.textHint,
    this.success = const Color(0xFF4CAF50),
    this.error = const Color(0xFFEF5350),
    this.warning = const Color(0xFFFF9800),
    required this.border,
    required this.borderActive,
    this.overlay = const Color(0x66000000),
    required this.sidebarBg,
    required this.sidebarActive,
    required this.miniPlayerBg,
    required this.previewColors,
  });
}

// ─────────────────────────────────────────────────────────
//  All themes
// ─────────────────────────────────────────────────────────

class AppThemes {
  AppThemes._();

  // ── 1. Dark Gold (UNCHANGED) ──
  static const darkGold = AppThemeData(
    name: 'Dark Gold',
    description: 'Warm luxury',
    background: Color(0xFF0F0F1A),
    surface: Color(0xFF1A1A2E),
    surfaceVariant: Color(0xFF16213E),
    card: Color(0xFF1E2A47),
    cardHover: Color(0xFF243354),
    primary: Color(0xFFD4A853),
    primaryLight: Color(0xFFE8C97A),
    primaryDark: Color(0xFFC9975C),
    primarySubtle: Color(0x33D4A853),
    textPrimary: Color(0xDEFFFFFF),
    textSecondary: Color(0x99FFFFFF),
    textHint: Color(0x55FFFFFF),
    border: Color(0x1AFFFFFF),
    borderActive: Color(0x33D4A853),
    sidebarBg: Color(0xFF12121F),
    sidebarActive: Color(0x1AD4A853),
    miniPlayerBg: Color(0xFF141425),
    previewColors: [Color(0xFF0F0F1A), Color(0xFFD4A853), Color(0xFF1E2A47)],
  );

  // ── 2. Midnight Azure ──
  static const midnightAzure = AppThemeData(
    name: 'Midnight Azure',
    description: 'Deep navy & ice',
    background: Color(0xFF0A1628),
    surface: Color(0xFF0F1F36),
    surfaceVariant: Color(0xFF152A45),
    card: Color(0xFF1A3050),
    cardHover: Color(0xFF213A5C),
    primary: Color(0xFF4FC3F7),
    primaryLight: Color(0xFF81D4FA),
    primaryDark: Color(0xFF0288D1),
    primarySubtle: Color(0x334FC3F7),
    textPrimary: Color(0xFFF0F4F8),
    textSecondary: Color(0xFF8EACCD),
    textHint: Color(0x5590CAF9),
    border: Color(0x1A90CAF9),
    borderActive: Color(0x444FC3F7),
    sidebarBg: Color(0xFF081220),
    sidebarActive: Color(0x1A4FC3F7),
    miniPlayerBg: Color(0xFF0C1A2E),
    previewColors: [Color(0xFF0A1628), Color(0xFF4FC3F7), Color(0xFF1A3050)],
  );

  // ── 3. Crimson Night ──
  static const crimsonNight = AppThemeData(
    name: 'Crimson Night',
    description: 'Dark charcoal & red',
    background: Color(0xFF141010),
    surface: Color(0xFF1E1818),
    surfaceVariant: Color(0xFF2A2020),
    card: Color(0xFF261C1C),
    cardHover: Color(0xFF322424),
    primary: Color(0xFFEF5350),
    primaryLight: Color(0xFFFF8A80),
    primaryDark: Color(0xFFC62828),
    primarySubtle: Color(0x33EF5350),
    textPrimary: Color(0xFFF5EDED),
    textSecondary: Color(0xFFBEA6A6),
    textHint: Color(0x55FFCDD2),
    border: Color(0x1AFFCDD2),
    borderActive: Color(0x44EF5350),
    sidebarBg: Color(0xFF110D0D),
    sidebarActive: Color(0x1AEF5350),
    miniPlayerBg: Color(0xFF161111),
    previewColors: [Color(0xFF141010), Color(0xFFEF5350), Color(0xFF261C1C)],
  );

  // ── 4. Arctic Nord ──
  static const arcticNord = AppThemeData(
    name: 'Arctic Nord',
    description: 'Cool & serene',
    background: Color(0xFF2E3440),
    surface: Color(0xFF3B4252),
    surfaceVariant: Color(0xFF434C5E),
    card: Color(0xFF3B4252),
    cardHover: Color(0xFF434C5E),
    primary: Color(0xFF88C0D0),
    primaryLight: Color(0xFF8FBCBB),
    primaryDark: Color(0xFF5E81AC),
    primarySubtle: Color(0x3388C0D0),
    textPrimary: Color(0xFFECEFF4),
    textSecondary: Color(0xFFD8DEE9),
    textHint: Color(0x77D8DEE9),
    border: Color(0x22ECEFF4),
    borderActive: Color(0x4488C0D0),
    sidebarBg: Color(0xFF272D38),
    sidebarActive: Color(0x2288C0D0),
    miniPlayerBg: Color(0xFF2E3440),
    previewColors: [Color(0xFF2E3440), Color(0xFF88C0D0), Color(0xFF5E81AC)],
  );

  // ── 5. Emerald Dusk (replaces Spotify Green) ──
  static const emeraldDusk = AppThemeData(
    name: 'Emerald Dusk',
    description: 'Forest depths',
    background: Color(0xFF0B1A14),
    surface: Color(0xFF12231B),
    surfaceVariant: Color(0xFF1A3026),
    card: Color(0xFF162B21),
    cardHover: Color(0xFF1E3A2D),
    primary: Color(0xFF66BB6A),
    primaryLight: Color(0xFF81C784),
    primaryDark: Color(0xFF388E3C),
    primarySubtle: Color(0x3366BB6A),
    textPrimary: Color(0xFFE8F5E9),
    textSecondary: Color(0xFFA5D6A7),
    textHint: Color(0x55C8E6C9),
    border: Color(0x1AC8E6C9),
    borderActive: Color(0x3366BB6A),
    sidebarBg: Color(0xFF09150F),
    sidebarActive: Color(0x1A66BB6A),
    miniPlayerBg: Color(0xFF0D1C16),
    previewColors: [Color(0xFF0B1A14), Color(0xFF66BB6A), Color(0xFF162B21)],
  );

  // ── 6. Synthwave (redesigned) ──
  static const synthwave = AppThemeData(
    name: 'Synthwave',
    description: 'Neon retro future',
    background: Color(0xFF1A1025),
    surface: Color(0xFF221538),
    surfaceVariant: Color(0xFF2D1D47),
    card: Color(0xFF261A3D),
    cardHover: Color(0xFF33224F),
    primary: Color(0xFFFF7EDB),
    primaryLight: Color(0xFFFF9CE6),
    primaryDark: Color(0xFFE052B8),
    primarySubtle: Color(0x33FF7EDB),
    textPrimary: Color(0xFFF8F0FF),
    textSecondary: Color(0xFFCBA6E8),
    textHint: Color(0x66E1BEE7),
    border: Color(0x22E1BEE7),
    borderActive: Color(0x55FF7EDB),
    sidebarBg: Color(0xFF140C1E),
    sidebarActive: Color(0x22FF7EDB),
    miniPlayerBg: Color(0xFF1A1025),
    previewColors: [Color(0xFF1A1025), Color(0xFFFF7EDB), Color(0xFF72F1B8)],
  );

  // ── 7. Royal Purple (replaces Dracula Purple) ──
  static const royalPurple = AppThemeData(
    name: 'Royal Purple',
    description: 'Regal & deep',
    background: Color(0xFF120E1C),
    surface: Color(0xFF1C1630),
    surfaceVariant: Color(0xFF261E40),
    card: Color(0xFF211A38),
    cardHover: Color(0xFF2C2348),
    primary: Color(0xFFB388FF),
    primaryLight: Color(0xFFCFAFFF),
    primaryDark: Color(0xFF7C4DFF),
    primarySubtle: Color(0x33B388FF),
    textPrimary: Color(0xFFF3EEFF),
    textSecondary: Color(0xFFB0A3C7),
    textHint: Color(0x55D1C4E9),
    border: Color(0x1AD1C4E9),
    borderActive: Color(0x44B388FF),
    sidebarBg: Color(0xFF0E0A16),
    sidebarActive: Color(0x22B388FF),
    miniPlayerBg: Color(0xFF140F20),
    previewColors: [Color(0xFF120E1C), Color(0xFFB388FF), Color(0xFF211A38)],
  );

  // ── 8. Monochrome ──
  static const monochrome = AppThemeData(
    name: 'Monochrome',
    description: 'Clean & minimal',
    background: Color(0xFF111114),
    surface: Color(0xFF1A1A1E),
    surfaceVariant: Color(0xFF222228),
    card: Color(0xFF1E1E24),
    cardHover: Color(0xFF28282F),
    primary: Color(0xFF9E9E9E),
    primaryLight: Color(0xFFBDBDBD),
    primaryDark: Color(0xFF757575),
    primarySubtle: Color(0x339E9E9E),
    textPrimary: Color(0xFFEEEEEE),
    textSecondary: Color(0xFFAAAAAA),
    textHint: Color(0x55CCCCCC),
    border: Color(0x1AFFFFFF),
    borderActive: Color(0x339E9E9E),
    sidebarBg: Color(0xFF0E0E11),
    sidebarActive: Color(0x1A9E9E9E),
    miniPlayerBg: Color(0xFF131316),
    previewColors: [Color(0xFF111114), Color(0xFF9E9E9E), Color(0xFF1E1E24)],
  );

  /// All available themes, ordered for the picker.
  static const Map<AppThemeType, AppThemeData> all = {
    AppThemeType.darkGold: darkGold,
    AppThemeType.midnightAzure: midnightAzure,
    AppThemeType.crimsonNight: crimsonNight,
    AppThemeType.arcticNord: arcticNord,
    AppThemeType.emeraldDusk: emeraldDusk,
    AppThemeType.synthwave: synthwave,
    AppThemeType.royalPurple: royalPurple,
    AppThemeType.monochrome: monochrome,
  };
}

// ─────────────────────────────────────────────────────────
//  Compatibility shim — keeps `AppColors.xxx` working
//  everywhere without touching 14+ consumer files.
// ─────────────────────────────────────────────────────────

class AppColors {
  AppColors._();
  static AppThemeData _current = AppThemes.darkGold;

  /// Called by ThemeNotifier whenever the theme changes.
  static void setCurrent(AppThemeData data) => _current = data;

  // Core backgrounds
  static Color get background => _current.background;
  static Color get surface => _current.surface;
  static Color get surfaceVariant => _current.surfaceVariant;
  static Color get card => _current.card;
  static Color get cardHover => _current.cardHover;

  // Accent palette
  static Color get primary => _current.primary;
  static Color get primaryLight => _current.primaryLight;
  static Color get primaryDark => _current.primaryDark;
  static Color get primarySubtle => _current.primarySubtle;

  // Text
  static Color get textPrimary => _current.textPrimary;
  static Color get textSecondary => _current.textSecondary;
  static Color get textHint => _current.textHint;

  // Status
  static Color get success => _current.success;
  static Color get error => _current.error;
  static Color get warning => _current.warning;

  // Borders & overlays
  static Color get border => _current.border;
  static Color get borderActive => _current.borderActive;
  static Color get overlay => _current.overlay;

  // Sidebar
  static Color get sidebarBg => _current.sidebarBg;
  static Color get sidebarActive => _current.sidebarActive;

  // Mini player
  static Color get miniPlayerBg => _current.miniPlayerBg;
}

// ─────────────────────────────────────────────────────────
//  ThemeData builder
// ─────────────────────────────────────────────────────────

class AppTheme {
  static const double borderRadius = 16.0;
  static const double borderRadiusSm = 10.0;
  static const double borderRadiusLg = 20.0;
  static const double cardElevation = 0;

  static ThemeData buildTheme(AppThemeData t) {
    return ThemeData(
      useMaterial3: true,
      brightness: Brightness.dark,
      scaffoldBackgroundColor: t.background,
      colorScheme: ColorScheme.dark(
        primary: t.primary,
        onPrimary: t.surface,
        secondary: t.primaryDark,
        onSecondary: Colors.white,
        surface: t.surface,
        onSurface: t.textPrimary,
        error: t.error,
        onError: Colors.white,
      ),
      textTheme: GoogleFonts.interTextTheme(
        ThemeData.dark().textTheme,
      ).apply(
        bodyColor: t.textPrimary,
        displayColor: t.textPrimary,
      ),
      cardTheme: CardThemeData(
        color: t.card,
        elevation: cardElevation,
        margin: EdgeInsets.zero,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(borderRadius),
          side: BorderSide(color: t.border, width: 1),
        ),
      ),
      appBarTheme: AppBarTheme(
        backgroundColor: t.background,
        elevation: 0,
        titleTextStyle: GoogleFonts.inter(
          color: t.textPrimary,
          fontSize: 18,
          fontWeight: FontWeight.w600,
        ),
        iconTheme: IconThemeData(color: t.textPrimary),
      ),
      iconTheme: IconThemeData(
        color: t.textSecondary,
        size: 22,
      ),
      sliderTheme: SliderThemeData(
        activeTrackColor: t.primary,
        inactiveTrackColor: t.border,
        thumbColor: t.primary,
        overlayColor: t.primarySubtle,
        thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 7),
        trackHeight: 3,
      ),
      tooltipTheme: TooltipThemeData(
        decoration: BoxDecoration(
          color: t.card,
          borderRadius: BorderRadius.circular(8),
          border: Border.all(color: t.border),
        ),
        textStyle: GoogleFonts.inter(
          color: t.textPrimary,
          fontSize: 12,
        ),
      ),
      inputDecorationTheme: InputDecorationTheme(
        filled: true,
        fillColor: t.surfaceVariant,
        border: OutlineInputBorder(
          borderRadius: BorderRadius.circular(borderRadiusSm),
          borderSide: BorderSide(color: t.border),
        ),
        enabledBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(borderRadiusSm),
          borderSide: BorderSide(color: t.border),
        ),
        focusedBorder: OutlineInputBorder(
          borderRadius: BorderRadius.circular(borderRadiusSm),
          borderSide: BorderSide(color: t.primary, width: 1.5),
        ),
        hintStyle: GoogleFonts.inter(
          color: t.textHint,
          fontSize: 14,
        ),
        contentPadding:
            const EdgeInsets.symmetric(horizontal: 16, vertical: 12),
      ),
      elevatedButtonTheme: ElevatedButtonThemeData(
        style: ElevatedButton.styleFrom(
          backgroundColor: t.primary,
          foregroundColor: t.background,
          elevation: 0,
          padding: const EdgeInsets.symmetric(horizontal: 24, vertical: 14),
          shape: RoundedRectangleBorder(
            borderRadius: BorderRadius.circular(borderRadiusSm),
          ),
          textStyle: GoogleFonts.inter(
            fontWeight: FontWeight.w600,
            fontSize: 14,
          ),
        ),
      ),
      textButtonTheme: TextButtonThemeData(
        style: TextButton.styleFrom(
          foregroundColor: t.primary,
          textStyle: GoogleFonts.inter(
            fontWeight: FontWeight.w600,
            fontSize: 14,
          ),
        ),
      ),
      dialogTheme: DialogThemeData(
        backgroundColor: t.surface,
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(borderRadiusLg),
          side: BorderSide(color: t.border),
        ),
        titleTextStyle: GoogleFonts.inter(
          color: t.textPrimary,
          fontSize: 20,
          fontWeight: FontWeight.w700,
        ),
      ),
      snackBarTheme: SnackBarThemeData(
        backgroundColor: t.card,
        contentTextStyle: GoogleFonts.inter(color: t.textPrimary),
        shape: RoundedRectangleBorder(
          borderRadius: BorderRadius.circular(borderRadiusSm),
        ),
        behavior: SnackBarBehavior.floating,
      ),
      scrollbarTheme: ScrollbarThemeData(
        thumbColor: WidgetStateProperty.all(t.border),
        radius: const Radius.circular(4),
      ),
    );
  }

  /// Legacy getter — builds from the current shim state.
  static ThemeData get darkTheme => buildTheme(AppThemes.darkGold);
}
