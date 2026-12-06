import 'package:material_ui/material_ui.dart';

/// Typography scale for the `anju-wm` shell.
///
/// Uses `Inter` with `Noto Sans CJK SC` fallback for crisp Latin + CJK UI copy,
/// and `JetBrains Mono` with tabular numerals for clocks and system telemetry.
abstract final class AnjuTypography {
  static const String uiFontFamily = 'Inter';
  static const List<String> uiFontFallback = <String>[
    'Noto Sans CJK SC',
    'Noto Sans CJK',
    'Noto Sans',
    'DejaVu Sans',
  ];

  static const String monoFontFamily = 'JetBrains Mono';
  static const List<String> monoFontFallback = <String>[
    'DejaVu Sans Mono',
    'monospace',
  ];

  static TextStyle ui({
    required double size,
    required Color color,
    FontWeight weight = FontWeight.w400,
    double? height,
    double? letterSpacing,
  }) {
    return TextStyle(
      fontFamily: uiFontFamily,
      fontFamilyFallback: uiFontFallback,
      fontSize: size,
      fontWeight: weight,
      color: color,
      height: height,
      letterSpacing: letterSpacing,
    );
  }

  static TextStyle mono({
    required double size,
    required Color color,
    FontWeight weight = FontWeight.w500,
    double? height,
    double? letterSpacing,
  }) {
    return TextStyle(
      fontFamily: monoFontFamily,
      fontFamilyFallback: monoFontFallback,
      fontSize: size,
      fontWeight: weight,
      color: color,
      height: height,
      letterSpacing: letterSpacing,
      fontFeatures: const <FontFeature>[FontFeature.tabularFigures()],
    );
  }

  static TextTheme buildTextTheme({
    required Color primary,
    required Color secondary,
    required Color muted,
  }) {
    return TextTheme(
      headlineMedium: ui(
        size: 24,
        color: primary,
        weight: FontWeight.w500,
        height: 1.2,
        letterSpacing: -0.4,
      ),
      titleLarge: ui(
        size: 18,
        color: primary,
        weight: FontWeight.w500,
        height: 1.25,
        letterSpacing: -0.2,
      ),
      titleMedium: ui(
        size: 14,
        color: primary,
        weight: FontWeight.w600,
        height: 1.3,
        letterSpacing: -0.1,
      ),
      titleSmall: ui(
        size: 12,
        color: secondary,
        weight: FontWeight.w600,
        height: 1.3,
        letterSpacing: 0.4,
      ),
      bodyMedium: ui(
        size: 13,
        color: primary,
        height: 1.4,
      ),
      bodySmall: ui(
        size: 12,
        color: secondary,
        height: 1.35,
      ),
      labelLarge: ui(
        size: 13,
        color: primary,
        weight: FontWeight.w500,
        height: 1.2,
      ),
      labelMedium: ui(
        size: 12,
        color: primary,
        weight: FontWeight.w500,
        height: 1.2,
      ),
      labelSmall: ui(
        size: 11,
        color: muted,
        weight: FontWeight.w500,
        height: 1.2,
        letterSpacing: 0.2,
      ),
    );
  }
}
