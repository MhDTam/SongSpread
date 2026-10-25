// ignore_for_file: avoid_print
import 'package:hotkey_manager/hotkey_manager.dart';
import 'package:flutter/services.dart';

void main() {
  final hk1 = HotKey(key: LogicalKeyboardKey.keyA);
  print(hk1.toJson());

  final hk2 = HotKey(key: LogicalKeyboardKey.keyA, modifiers: null);
  print(hk2.toJson());
}
