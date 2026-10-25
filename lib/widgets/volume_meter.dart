import 'package:flutter/material.dart';
import '../theme/app_theme.dart';

class VolumeMeter extends StatelessWidget {
  final double value; // 0.0 to 1.0
  final double height;
  final String label;

  const VolumeMeter({
    super.key,
    required this.value,
    this.height = 4,
    this.label = '',
  });

  @override
  Widget build(BuildContext context) {
    return Column(
      crossAxisAlignment: CrossAxisAlignment.start,
      children: [
        if (label.isNotEmpty) ...[
          Text(
            label,
            style: TextStyle(
              color: AppColors.textHint,
              fontSize: 10,
              fontWeight: FontWeight.w600,
              letterSpacing: 0.5,
            ),
          ),
          const SizedBox(height: 6),
        ],
        Container(
          width: double.infinity,
          height: height,
          decoration: BoxDecoration(
            color: AppColors.surfaceVariant,
            borderRadius: BorderRadius.circular(height / 2),
            boxShadow: [
              BoxShadow(
                color: Colors.black.withValues(alpha: 0.1),
                blurRadius: 2,
                offset: const Offset(0, 1),
              ),
            ],
          ),
          child: Stack(
            children: [
              // Background segments (static)
              Row(
                children: List.generate(40, (index) => Expanded(
                  child: Container(
                    margin: const EdgeInsets.symmetric(horizontal: 0.5),
                    decoration: BoxDecoration(
                      color: index < 30 
                        ? Colors.white.withValues(alpha: 0.03) 
                        : AppColors.error.withValues(alpha: 0.05),
                      borderRadius: BorderRadius.circular(1),
                    ),
                  ),
                )),
              ),
              // Active level
              FractionallySizedBox(
                widthFactor: value.clamp(0.0, 1.0),
                child: Container(
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(height / 2),
                    gradient: LinearGradient(
                      colors: [
                        AppColors.primary,
                        AppColors.primary.withValues(alpha: 0.8),
                        if (value > 0.8) AppColors.error,
                      ],
                      stops: [
                        0.0,
                        0.7,
                        if (value > 0.8) 1.0,
                      ],
                    ),
                    boxShadow: [
                      BoxShadow(
                        color: (value > 0.8 ? AppColors.error : AppColors.primary).withValues(alpha: 0.4),
                        blurRadius: 8,
                        spreadRadius: -2,
                      ),
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ],
    );
  }
}
