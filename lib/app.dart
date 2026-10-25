import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'theme/app_theme.dart';
import 'screens/home_screen.dart';
import 'providers/theme_provider.dart';

class SongSpreadApp extends ConsumerWidget {
  const SongSpreadApp({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final themeType = ref.watch(themeProvider);
    final themeData = AppThemes.all[themeType] ?? AppThemes.darkGold;

    return MaterialApp(
      title: 'SongSpread',
      debugShowCheckedModeBanner: false,
      theme: AppTheme.buildTheme(themeData),
      home: HomeScreen(key: ValueKey(themeType)),
    );
  }
}
