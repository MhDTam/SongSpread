import 'package:flutter/material.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import '../theme/app_theme.dart';
import '../models/sound_clip.dart';
import '../providers/soundboard_providers.dart';

class EditSoundDialog extends ConsumerStatefulWidget {
  final SoundClip clip;

  const EditSoundDialog({super.key, required this.clip});

  @override
  ConsumerState<EditSoundDialog> createState() => _EditSoundDialogState();
}

class _EditSoundDialogState extends ConsumerState<EditSoundDialog> {
  late TextEditingController _nameController;
  late TextEditingController _descController;
  late TextEditingController _emojiController;
  late String _category;
  late Color _color;
  late double _volumeDb;

  static const List<Color> _colorPresets = [
    Color(0xFF1E2A47),
    Color(0xFF2E1E47),
    Color(0xFF471E2A),
    Color(0xFF1E4735),
    Color(0xFF47381E),
    Color(0xFF1E3847),
    Color(0xFF3D1E47),
    Color(0xFF47441E),
    Color(0xFF1E4747),
    Color(0xFF472A1E),
    Color(0xFF2A471E),
    Color(0xFF471E47),
  ];

  static const List<String> _defaultCategories = [
    'All Sounds',
    'Sound Effects',
    'Game Memes',
    'Voice Clips',
    'Music',
    'Alerts',
    'Notifications',
  ];

  @override
  void initState() {
    super.initState();
    _nameController = TextEditingController(text: widget.clip.name);
    _descController =
        TextEditingController(text: widget.clip.description ?? '');
    _emojiController = TextEditingController(text: widget.clip.emoji ?? '');
    _category = widget.clip.category;
    _color = widget.clip.color;
    _volumeDb = widget.clip.volumeDb;
  }

  @override
  void dispose() {
    _nameController.dispose();
    _descController.dispose();
    _emojiController.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    // Build category list from existing clips + defaults
    final clips = ref.read(clipsProvider);
    final categories = <String>{..._defaultCategories};
    for (final c in clips) {
      categories.add(c.category);
    }
    final categoryList = categories.toList()..sort();

    return Dialog(
      backgroundColor: AppColors.surface,
      shape: RoundedRectangleBorder(
        borderRadius: BorderRadius.circular(20),
        side: BorderSide(color: AppColors.border),
      ),
      child: Container(
        width: 480,
        padding: const EdgeInsets.all(28),
        child: SingleChildScrollView(
          child: Column(
            mainAxisSize: MainAxisSize.min,
            crossAxisAlignment: CrossAxisAlignment.start,
            children: [
              // Header
              Row(
                children: [
                  Icon(Icons.edit_rounded, color: AppColors.primary, size: 24),
                  const SizedBox(width: 12),
                  Text(
                    'Edit Sound',
                    style: TextStyle(
                      color: AppColors.textPrimary,
                      fontSize: 22,
                      fontWeight: FontWeight.w700,
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 24),

              // Name
              _label('Name'),
              const SizedBox(height: 6),
              TextField(
                controller: _nameController,
                decoration: const InputDecoration(
                  hintText: 'Sound name...',
                ),
              ),
              const SizedBox(height: 18),

              // Description
              _label('Description'),
              const SizedBox(height: 6),
              TextField(
                controller: _descController,
                maxLines: 2,
                decoration: const InputDecoration(
                  hintText: 'Optional description...',
                ),
              ),
              const SizedBox(height: 18),

              // Category
              _label('Category'),
              const SizedBox(height: 6),
              DropdownButtonFormField<String>(
                initialValue: categoryList.contains(_category) ? _category : 'All Sounds',
                items: categoryList
                    .map((c) => DropdownMenuItem(value: c, child: Text(c)))
                    .toList(),
                onChanged: (v) {
                  if (v != null) setState(() => _category = v);
                },
                decoration: const InputDecoration(),
                dropdownColor: AppColors.surface,
                style: TextStyle(color: AppColors.textPrimary, fontSize: 14),
              ),
              const SizedBox(height: 18),

              // Emoji
              Row(
                children: [
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: [
                        _label('Emoji (optional)'),
                        const SizedBox(height: 6),
                        TextField(
                          controller: _emojiController,
                          decoration: const InputDecoration(
                            hintText: '🎵',
                          ),
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 16),
                  // Preview
                  Container(
                    width: 56,
                    height: 56,
                    margin: const EdgeInsets.only(top: 20),
                    decoration: BoxDecoration(
                      color: _color.withValues(alpha: 0.5),
                      borderRadius: BorderRadius.circular(12),
                      border: Border.all(color: AppColors.border),
                    ),
                    child: Center(
                      child: _emojiController.text.isNotEmpty
                          ? Text(_emojiController.text,
                              style: const TextStyle(fontSize: 28))
                          : Icon(Icons.music_note_rounded,
                              color: AppColors.textHint, size: 24),
                    ),
                  ),
                ],
              ),
              const SizedBox(height: 18),

              // Color picker
              _label('Color'),
              const SizedBox(height: 8),
              Wrap(
                spacing: 8,
                runSpacing: 8,
                children: _colorPresets.map((c) {
                  final isSelected = c.toARGB32() == _color.toARGB32();
                  return GestureDetector(
                    onTap: () => setState(() => _color = c),
                    child: Container(
                      width: 32,
                      height: 32,
                      decoration: BoxDecoration(
                        color: c,
                        shape: BoxShape.circle,
                        border: Border.all(
                          color: isSelected
                              ? AppColors.primary
                              : AppColors.border,
                          width: isSelected ? 2.5 : 1,
                        ),
                        boxShadow: isSelected
                            ? [
                                BoxShadow(
                                    color: AppColors.primary.withValues(alpha: 0.5),
                                    blurRadius: 8)
                              ]
                            : null,
                      ),
                    ),
                  );
                }).toList(),
              ),
              const SizedBox(height: 18),

              // Volume
              _label(
                  'Volume Offset: ${_volumeDb >= 0 ? '+' : ''}${_volumeDb.toStringAsFixed(1)} dB'),
              const SizedBox(height: 4),
              Row(
                children: [
                  Text('-12',
                      style:
                          TextStyle(color: AppColors.textHint, fontSize: 11)),
                  Expanded(
                    child: Slider(
                      value: _volumeDb,
                      min: -12.0,
                      max: 12.0,
                      divisions: 48,
                      onChanged: (v) => setState(() => _volumeDb = v),
                    ),
                  ),
                  Text('+12',
                      style:
                          TextStyle(color: AppColors.textHint, fontSize: 11)),
                ],
              ),
              const SizedBox(height: 24),

              // Actions
              Row(
                mainAxisAlignment: MainAxisAlignment.end,
                children: [
                  TextButton(
                    onPressed: () => Navigator.pop(context),
                    child: const Text('Cancel'),
                  ),
                  const SizedBox(width: 12),
                  ElevatedButton.icon(
                    onPressed: _save,
                    icon: const Icon(Icons.check_rounded, size: 18),
                    label: const Text('Save'),
                  ),
                ],
              ),
            ],
          ),
        ),
      ),
    );
  }

  Widget _label(String text) => Text(
        text,
        style: TextStyle(
          color: AppColors.textSecondary,
          fontSize: 12,
          fontWeight: FontWeight.w600,
          letterSpacing: 0.5,
        ),
      );

  void _save() {
    final updated = widget.clip.copyWith(
      name: _nameController.text.trim().isNotEmpty
          ? _nameController.text.trim()
          : widget.clip.name,
      description:
          _descController.text.trim().isNotEmpty ? _descController.text.trim() : null,
      emoji: _emojiController.text.trim().isNotEmpty
          ? _emojiController.text.trim()
          : null,
      category: _category,
      color: _color,
      volumeDb: _volumeDb,
    );
    ref.read(clipsProvider.notifier).updateClip(updated);
    Navigator.pop(context);
  }
}
