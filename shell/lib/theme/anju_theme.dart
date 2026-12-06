import 'package:anju_shell/theme/anju_palette.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:material_ui/material_ui.dart';

/// Semantic design tokens attached to [ThemeData] via [ThemeExtension].
///
/// Supports smooth interpolation during [AnimatedTheme] Dark/Light transitions.
@immutable
class AnjuThemeTokens extends ThemeExtension<AnjuThemeTokens> {
  const AnjuThemeTokens({
    required this.brightness,
    required this.canvas,
    required this.surfaceElevated,
    required this.surfaceSubtle,
    required this.surfaceHover,
    required this.surfacePressed,
    required this.taskbarSurface,
    required this.panelSurface,
    required this.scrim,
    required this.borderHairline,
    required this.borderStrong,
    required this.borderFocused,
    required this.textPrimary,
    required this.textSecondary,
    required this.textMuted,
    required this.accent,
    required this.accentHover,
    required this.accentSubtle,
    required this.accentForeground,
    required this.success,
    required this.danger,
    required this.dangerForeground,
    required this.windowShadowFocused,
    required this.windowShadowUnfocused,
    required this.popoverShadow,
  });

  final Brightness brightness;
  final Color canvas;
  final Color surfaceElevated;
  final Color surfaceSubtle;
  final Color surfaceHover;
  final Color surfacePressed;
  final Color taskbarSurface;
  final Color panelSurface;
  final Color scrim;
  final Color borderHairline;
  final Color borderStrong;
  final Color borderFocused;
  final Color textPrimary;
  final Color textSecondary;
  final Color textMuted;
  final Color accent;
  final Color accentHover;
  final Color accentSubtle;
  final Color accentForeground;
  final Color success;
  final Color danger;
  final Color dangerForeground;
  final List<BoxShadow> windowShadowFocused;
  final List<BoxShadow> windowShadowUnfocused;
  final List<BoxShadow> popoverShadow;

  bool get isDark => brightness == Brightness.dark;

  static const AnjuThemeTokens dark = AnjuThemeTokens(
    brightness: Brightness.dark,
    canvas: AnjuPalette.darkCanvas,
    surfaceElevated: AnjuPalette.darkElevated,
    surfaceSubtle: AnjuPalette.darkSubtle,
    surfaceHover: AnjuPalette.darkHover,
    surfacePressed: AnjuPalette.darkPressed,
    taskbarSurface: AnjuPalette.darkTaskbar,
    panelSurface: AnjuPalette.darkPanel,
    scrim: AnjuPalette.darkScrim,
    borderHairline: AnjuPalette.darkBorderHairline,
    borderStrong: AnjuPalette.darkBorderStrong,
    borderFocused: AnjuPalette.darkBorderFocused,
    textPrimary: AnjuPalette.darkTextPrimary,
    textSecondary: AnjuPalette.darkTextSecondary,
    textMuted: AnjuPalette.darkTextMuted,
    accent: AnjuPalette.darkAccent,
    accentHover: AnjuPalette.darkAccentHover,
    accentSubtle: AnjuPalette.darkAccentSubtle,
    accentForeground: AnjuPalette.darkAccentForeground,
    success: AnjuPalette.darkSuccess,
    danger: AnjuPalette.darkDanger,
    dangerForeground: AnjuPalette.darkDangerForeground,
    windowShadowFocused: <BoxShadow>[
      BoxShadow(
        color: Color(0x660B090F),
        blurRadius: 28,
        offset: Offset(0, 12),
      ),
      BoxShadow(
        color: Color(0x3D0B090F),
        blurRadius: 8,
        offset: Offset(0, 2),
      ),
    ],
    windowShadowUnfocused: <BoxShadow>[
      BoxShadow(
        color: Color(0x420B090F),
        blurRadius: 16,
        offset: Offset(0, 6),
      ),
    ],
    popoverShadow: <BoxShadow>[
      BoxShadow(
        color: Color(0x5C0B090F),
        blurRadius: 24,
        offset: Offset(0, 10),
      ),
      BoxShadow(
        color: Color(0x330B090F),
        blurRadius: 6,
        offset: Offset(0, 2),
      ),
    ],
  );

  static const AnjuThemeTokens light = AnjuThemeTokens(
    brightness: Brightness.light,
    canvas: AnjuPalette.lightCanvas,
    surfaceElevated: AnjuPalette.lightElevated,
    surfaceSubtle: AnjuPalette.lightSubtle,
    surfaceHover: AnjuPalette.lightHover,
    surfacePressed: AnjuPalette.lightPressed,
    taskbarSurface: AnjuPalette.lightTaskbar,
    panelSurface: AnjuPalette.lightPanel,
    scrim: AnjuPalette.lightScrim,
    borderHairline: AnjuPalette.lightBorderHairline,
    borderStrong: AnjuPalette.lightBorderStrong,
    borderFocused: AnjuPalette.lightBorderFocused,
    textPrimary: AnjuPalette.lightTextPrimary,
    textSecondary: AnjuPalette.lightTextSecondary,
    textMuted: AnjuPalette.lightTextMuted,
    accent: AnjuPalette.lightAccent,
    accentHover: AnjuPalette.lightAccentHover,
    accentSubtle: AnjuPalette.lightAccentSubtle,
    accentForeground: AnjuPalette.lightAccentForeground,
    success: AnjuPalette.lightSuccess,
    danger: AnjuPalette.lightDanger,
    dangerForeground: AnjuPalette.lightDangerForeground,
    windowShadowFocused: <BoxShadow>[
      BoxShadow(
        color: Color(0x26241C2C),
        blurRadius: 28,
        offset: Offset(0, 12),
      ),
      BoxShadow(
        color: Color(0x14241C2C),
        blurRadius: 8,
        offset: Offset(0, 2),
      ),
    ],
    windowShadowUnfocused: <BoxShadow>[
      BoxShadow(
        color: Color(0x17241C2C),
        blurRadius: 14,
        offset: Offset(0, 5),
      ),
    ],
    popoverShadow: <BoxShadow>[
      BoxShadow(
        color: Color(0x24241C2C),
        blurRadius: 22,
        offset: Offset(0, 8),
      ),
      BoxShadow(
        color: Color(0x12241C2C),
        blurRadius: 6,
        offset: Offset(0, 2),
      ),
    ],
  );

  @override
  AnjuThemeTokens copyWith({
    Brightness? brightness,
    Color? canvas,
    Color? surfaceElevated,
    Color? surfaceSubtle,
    Color? surfaceHover,
    Color? surfacePressed,
    Color? taskbarSurface,
    Color? panelSurface,
    Color? scrim,
    Color? borderHairline,
    Color? borderStrong,
    Color? borderFocused,
    Color? textPrimary,
    Color? textSecondary,
    Color? textMuted,
    Color? accent,
    Color? accentHover,
    Color? accentSubtle,
    Color? accentForeground,
    Color? success,
    Color? danger,
    Color? dangerForeground,
    List<BoxShadow>? windowShadowFocused,
    List<BoxShadow>? windowShadowUnfocused,
    List<BoxShadow>? popoverShadow,
  }) {
    return AnjuThemeTokens(
      brightness: brightness ?? this.brightness,
      canvas: canvas ?? this.canvas,
      surfaceElevated: surfaceElevated ?? this.surfaceElevated,
      surfaceSubtle: surfaceSubtle ?? this.surfaceSubtle,
      surfaceHover: surfaceHover ?? this.surfaceHover,
      surfacePressed: surfacePressed ?? this.surfacePressed,
      taskbarSurface: taskbarSurface ?? this.taskbarSurface,
      panelSurface: panelSurface ?? this.panelSurface,
      scrim: scrim ?? this.scrim,
      borderHairline: borderHairline ?? this.borderHairline,
      borderStrong: borderStrong ?? this.borderStrong,
      borderFocused: borderFocused ?? this.borderFocused,
      textPrimary: textPrimary ?? this.textPrimary,
      textSecondary: textSecondary ?? this.textSecondary,
      textMuted: textMuted ?? this.textMuted,
      accent: accent ?? this.accent,
      accentHover: accentHover ?? this.accentHover,
      accentSubtle: accentSubtle ?? this.accentSubtle,
      accentForeground: accentForeground ?? this.accentForeground,
      success: success ?? this.success,
      danger: danger ?? this.danger,
      dangerForeground: dangerForeground ?? this.dangerForeground,
      windowShadowFocused: windowShadowFocused ?? this.windowShadowFocused,
      windowShadowUnfocused: windowShadowUnfocused ?? this.windowShadowUnfocused,
      popoverShadow: popoverShadow ?? this.popoverShadow,
    );
  }

  @override
  AnjuThemeTokens lerp(covariant ThemeExtension<AnjuThemeTokens>? other, double t) {
    if (other is! AnjuThemeTokens) {
      return this;
    }
    return AnjuThemeTokens(
      brightness: t < 0.5 ? brightness : other.brightness,
      canvas: Color.lerp(canvas, other.canvas, t)!,
      surfaceElevated: Color.lerp(surfaceElevated, other.surfaceElevated, t)!,
      surfaceSubtle: Color.lerp(surfaceSubtle, other.surfaceSubtle, t)!,
      surfaceHover: Color.lerp(surfaceHover, other.surfaceHover, t)!,
      surfacePressed: Color.lerp(surfacePressed, other.surfacePressed, t)!,
      taskbarSurface: Color.lerp(taskbarSurface, other.taskbarSurface, t)!,
      panelSurface: Color.lerp(panelSurface, other.panelSurface, t)!,
      scrim: Color.lerp(scrim, other.scrim, t)!,
      borderHairline: Color.lerp(borderHairline, other.borderHairline, t)!,
      borderStrong: Color.lerp(borderStrong, other.borderStrong, t)!,
      borderFocused: Color.lerp(borderFocused, other.borderFocused, t)!,
      textPrimary: Color.lerp(textPrimary, other.textPrimary, t)!,
      textSecondary: Color.lerp(textSecondary, other.textSecondary, t)!,
      textMuted: Color.lerp(textMuted, other.textMuted, t)!,
      accent: Color.lerp(accent, other.accent, t)!,
      accentHover: Color.lerp(accentHover, other.accentHover, t)!,
      accentSubtle: Color.lerp(accentSubtle, other.accentSubtle, t)!,
      accentForeground: Color.lerp(accentForeground, other.accentForeground, t)!,
      success: Color.lerp(success, other.success, t)!,
      danger: Color.lerp(danger, other.danger, t)!,
      dangerForeground: Color.lerp(dangerForeground, other.dangerForeground, t)!,
      windowShadowFocused: BoxShadow.lerpList(windowShadowFocused, other.windowShadowFocused, t) ??
          other.windowShadowFocused,
      windowShadowUnfocused:
          BoxShadow.lerpList(windowShadowUnfocused, other.windowShadowUnfocused, t) ??
              other.windowShadowUnfocused,
      popoverShadow:
          BoxShadow.lerpList(popoverShadow, other.popoverShadow, t) ?? other.popoverShadow,
    );
  }
}

/// Builds complete [ThemeData] for `anju-wm` Dark and Light modes.
abstract final class AnjuTheme {
  static ThemeData dark() => _build(AnjuThemeTokens.dark);

  static ThemeData light() => _build(AnjuThemeTokens.light);

  static ThemeData _build(AnjuThemeTokens tokens) {
    final colorScheme = ColorScheme(
      brightness: tokens.brightness,
      primary: tokens.accent,
      onPrimary: tokens.accentForeground,
      secondary: AnjuPalette.hairBase,
      onSecondary: AnjuPalette.darkTextPrimary,
      error: tokens.danger,
      onError: tokens.dangerForeground,
      surface: tokens.surfaceElevated,
      onSurface: tokens.textPrimary,
      outline: tokens.borderHairline,
    );

    return ThemeData(
      useMaterial3: true,
      brightness: tokens.brightness,
      colorScheme: colorScheme,
      scaffoldBackgroundColor: tokens.canvas,
      canvasColor: tokens.canvas,
      dividerColor: tokens.borderHairline,
      splashFactory: NoSplash.splashFactory,
      highlightColor: Colors.transparent,
      hoverColor: tokens.surfaceHover,
      focusColor: tokens.accentSubtle,
      textTheme: AnjuTypography.buildTextTheme(
        primary: tokens.textPrimary,
        secondary: tokens.textSecondary,
        muted: tokens.textMuted,
      ),
      scrollbarTheme: ScrollbarThemeData(
        thickness: WidgetStateProperty.all(4),
        radius: const Radius.circular(2),
        thumbColor: WidgetStateProperty.resolveWith((states) {
          if (states.contains(WidgetState.hovered) || states.contains(WidgetState.dragged)) {
            return tokens.textMuted;
          }
          return tokens.borderStrong;
        }),
      ),
      sliderTheme: SliderThemeData(
        trackHeight: 3,
        activeTrackColor: tokens.accent,
        inactiveTrackColor: tokens.borderStrong,
        thumbColor: tokens.accent,
        overlayColor: tokens.accentSubtle,
        thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 6),
        overlayShape: const RoundSliderOverlayShape(overlayRadius: 12),
      ),
      extensions: <ThemeExtension<dynamic>>[tokens],
    );
  }
}

/// Convenience extension for accessing [AnjuThemeTokens] from any [BuildContext].
extension AnjuThemeContext on BuildContext {
  AnjuThemeTokens get anju => Theme.of(this).extension<AnjuThemeTokens>() ?? AnjuThemeTokens.dark;
}
