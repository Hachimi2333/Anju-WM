import 'dart:io';

import 'package:anju_shell/theme/anju_palette.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:flutter_svg/flutter_svg.dart';
import 'package:material_ui/material_ui.dart';

/// Renders an application icon from a resolved filesystem path (SVG or raster)
/// with a refined geometric or monogram fallback when no icon asset is present.
class AppIconView extends StatelessWidget {
  const AppIconView({
    required this.appId,
    required this.label,
    this.iconPath,
    this.size = 22,
    this.borderRadius = 5,
    super.key,
  });

  final String appId;
  final String label;
  final String? iconPath;
  final double size;
  final double borderRadius;

  @override
  Widget build(BuildContext context) {
    final path = iconPath;
    if (path != null && path.isNotEmpty) {
      final file = File(path);
      if (file.existsSync()) {
        final lower = path.toLowerCase();
        if (lower.endsWith('.svg') || lower.endsWith('.svgz')) {
          return ClipRRect(
            borderRadius: BorderRadius.circular(borderRadius),
            child: SvgPicture.file(
              file,
              width: size,
              height: size,
              placeholderBuilder: (_) => _FallbackAppIcon(
                appId: appId,
                label: label,
                size: size,
                borderRadius: borderRadius,
              ),
            ),
          );
        }
        return ClipRRect(
          borderRadius: BorderRadius.circular(borderRadius),
          child: Image.file(
            file,
            width: size,
            height: size,
            fit: BoxFit.contain,
            errorBuilder: (_, __, ___) => _FallbackAppIcon(
              appId: appId,
              label: label,
              size: size,
              borderRadius: borderRadius,
            ),
          ),
        );
      }
    }

    return _FallbackAppIcon(
      appId: appId,
      label: label,
      size: size,
      borderRadius: borderRadius,
    );
  }
}

class _FallbackAppIcon extends StatelessWidget {
  const _FallbackAppIcon({
    required this.appId,
    required this.label,
    required this.size,
    required this.borderRadius,
  });

  final String appId;
  final String label;
  final double size;
  final double borderRadius;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final lower = appId.toLowerCase();
    final glyph = _knownIconFor(lower);

    final bgColor = tokens.isDark ? AnjuPalette.hairShadow : tokens.surfaceSubtle;
    final borderColor = tokens.isDark ? tokens.borderStrong : tokens.borderHairline;
    final fgColor = _tintFor(lower, tokens);

    return Container(
      width: size,
      height: size,
      decoration: BoxDecoration(
        color: bgColor,
        borderRadius: BorderRadius.circular(borderRadius),
        border: Border.all(color: borderColor),
      ),
      alignment: Alignment.center,
      child: glyph != null
          ? Icon(glyph, size: size * 0.58, color: fgColor)
          : Text(
              _initial(label.isNotEmpty ? label : appId),
              style: AnjuTypography.ui(
                size: size * 0.48,
                color: fgColor,
                weight: FontWeight.w600,
                height: 1,
              ),
            ),
    );
  }

  static IconData? _knownIconFor(String lower) {
    if (lower.contains('terminal') ||
        lower.contains('alacritty') ||
        lower.contains('kitty') ||
        lower.contains('foot') ||
        lower.contains('konsole')) {
      return Icons.terminal_rounded;
    }
    if (lower.contains('firefox') ||
        lower.contains('chromium') ||
        lower.contains('chrome') ||
        lower.contains('browser')) {
      return Icons.public_rounded;
    }
    if (lower.contains('nautilus') ||
        lower.contains('files') ||
        lower.contains('thunar') ||
        lower.contains('dolphin')) {
      return Icons.folder_outlined;
    }
    if (lower.contains('code') || lower.contains('editor') || lower.contains('gedit')) {
      return Icons.code_rounded;
    }
    if (lower.contains('settings') || lower.contains('control-center')) {
      return Icons.tune_rounded;
    }
    if (lower.contains('music') || lower.contains('audio') || lower.contains('rhythmbox')) {
      return Icons.graphic_eq_rounded;
    }
    if (lower.contains('calc')) {
      return Icons.calculate_outlined;
    }
    if (lower.contains('image') || lower.contains('eog') || lower.contains('loupe')) {
      return Icons.image_outlined;
    }
    return null;
  }

  static Color _tintFor(String lower, AnjuThemeTokens tokens) {
    if (lower.contains('terminal')) {
      return tokens.isDark ? AnjuPalette.hairOrchidLight : AnjuPalette.hairPlumDeep;
    }
    if (lower.contains('firefox') || lower.contains('browser')) {
      return tokens.accent;
    }
    if (lower.contains('nautilus') || lower.contains('files')) {
      return tokens.textPrimary;
    }
    return tokens.accent;
  }

  static String _initial(String source) {
    final trimmed = source.trim();
    if (trimmed.isEmpty) {
      return 'A';
    }
    return trimmed.substring(0, 1).toUpperCase();
  }
}
