class Soundboard {
  final String id;
  String name;
  List<String> clipIds;
  bool isDefault;
  DateTime createdAt;

  Soundboard({
    required this.id,
    required this.name,
    this.clipIds = const [],
    this.isDefault = false,
    DateTime? createdAt,
  }) : createdAt = createdAt ?? DateTime.now();

  Map<String, dynamic> toJson() => {
        'id': id,
        'name': name,
        'clipIds': clipIds,
        'isDefault': isDefault,
        'createdAt': createdAt.toIso8601String(),
      };

  factory Soundboard.fromJson(Map<String, dynamic> json) => Soundboard(
        id: json['id'] as String,
        name: json['name'] as String,
        clipIds:
            (json['clipIds'] as List<dynamic>).map((e) => e as String).toList(),
        isDefault: json['isDefault'] as bool? ?? false,
        createdAt: json['createdAt'] != null
            ? DateTime.parse(json['createdAt'] as String)
            : null,
      );

  Soundboard copyWith({
    String? name,
    List<String>? clipIds,
    bool? isDefault,
  }) {
    return Soundboard(
      id: id,
      name: name ?? this.name,
      clipIds: clipIds ?? this.clipIds,
      isDefault: isDefault ?? this.isDefault,
      createdAt: createdAt,
    );
  }
}
