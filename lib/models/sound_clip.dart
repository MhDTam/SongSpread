import 'package:flutter/material.dart';

class SoundClip {
  final String id;
  String name;
  String filePath;
  String? description;
  Color color;
  String? emoji;
  String? gifUrl;
  String? hotkeyLabel;
  List<int>? hotkeyKeys; // key codes for the hotkey
  int trimStartMs;
  int trimEndMs;
  double volumeDb;
  bool isNormalized;
  String category;
  int? durationMs;
  DateTime createdAt;

  SoundClip({
    required this.id,
    required this.name,
    required this.filePath,
    this.description,
    this.color = const Color(0xFF1E2A47),
    this.emoji,
    this.gifUrl,
    this.hotkeyLabel,
    this.hotkeyKeys,
    this.trimStartMs = 0,
    this.trimEndMs = 0,
    this.volumeDb = 0.0,
    this.isNormalized = false,
    this.category = 'All Sounds',
    this.durationMs,
    DateTime? createdAt,
  }) : createdAt = createdAt ?? DateTime.now();

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'filePath': filePath,
        'description': description,
        'color': color.toARGB32(),
        'emoji': emoji,
        'gifUrl': gifUrl,
        'hotkeyLabel': hotkeyLabel,
        'hotkeyKeys': hotkeyKeys,
        'trimStartMs': trimStartMs,
        'trimEndMs': trimEndMs,
        'volumeDb': volumeDb,
        'isNormalized': isNormalized,
        'category': category,
        'durationMs': durationMs,
        'createdAt': createdAt.toIso8601String(),
      };

  factory SoundClip.fromJson(Map<String, dynamic> json) => SoundClip(
        id: json['id'] as String,
        name: json['name'] as String,
        filePath: json['filePath'] as String,
        description: json['description'] as String?,
        color: Color(json['color'] as int? ?? 0xFF1E2A47),
        emoji: json['emoji'] as String?,
        gifUrl: json['gifUrl'] as String?,
        hotkeyLabel: json['hotkeyLabel'] as String?,
        hotkeyKeys: (json['hotkeyKeys'] as List<dynamic>?)
            ?.map((e) => e as int)
            .toList(),
        trimStartMs: json['trimStartMs'] as int? ?? 0,
        trimEndMs: json['trimEndMs'] as int? ?? 0,
        volumeDb: (json['volumeDb'] as num?)?.toDouble() ?? 0.0,
        isNormalized: json['isNormalized'] as bool? ?? false,
        category: json['category'] as String? ?? 'All Sounds',
        durationMs: json['durationMs'] as int?,
        createdAt: json['createdAt'] != null
            ? DateTime.parse(json['createdAt'] as String)
            : null,
      );

  SoundClip copyWith({
    String? name,
    String? filePath,
    String? description,
    Color? color,
    String? emoji,
    String? gifUrl,
    String? hotkeyLabel,
    List<int>? hotkeyKeys,
    int? trimStartMs,
    int? trimEndMs,
    double? volumeDb,
    bool? isNormalized,
    String? category,
    int? durationMs,
  }) {
    return SoundClip(
      id: id,
      name: name ?? this.name,
      filePath: filePath ?? this.filePath,
      description: description ?? this.description,
      color: color ?? this.color,
      emoji: emoji ?? this.emoji,
      gifUrl: gifUrl ?? this.gifUrl,
      hotkeyLabel: hotkeyLabel ?? this.hotkeyLabel,
      hotkeyKeys: hotkeyKeys ?? this.hotkeyKeys,
      trimStartMs: trimStartMs ?? this.trimStartMs,
      trimEndMs: trimEndMs ?? this.trimEndMs,
      volumeDb: volumeDb ?? this.volumeDb,
      isNormalized: isNormalized ?? this.isNormalized,
      category: category ?? this.category,
      durationMs: durationMs ?? this.durationMs,
      createdAt: createdAt,
    );
  }

  String get formattedDuration {
    if (durationMs == null) return '--:--';
    final effectiveDuration = (trimEndMs > 0 ? trimEndMs : durationMs!) - trimStartMs;
    final seconds = (effectiveDuration / 1000).round();
    final m = seconds ~/ 60;
    final s = seconds % 60;
    return '${m.toString().padLeft(2, '0')}:${s.toString().padLeft(2, '0')}';
  }
}
