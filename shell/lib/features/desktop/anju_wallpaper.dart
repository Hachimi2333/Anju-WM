import 'dart:io';

import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_palette.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:material_ui/material_ui.dart';

/// Bespoke minimalist desktop wallpaper for `anju-wm`.
///
/// Renders either a user-configured image file or a calm procedural Nabari Anju
/// plum-slate architectural composition tailored for both Dark and Light modes.
class AnjuWallpaper extends StatelessWidget {
  const AnjuWallpaper({
    this.customImagePath,
    super.key,
  });

  final String? customImagePath;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final path = customImagePath;
    if (path != null && path.isNotEmpty) {
      final file = File(path);
      if (file.existsSync()) {
        return SizedBox.expand(
          child: Image.file(
            file,
            fit: BoxFit.cover,
            errorBuilder: (_, __, ___) => _ProceduralWallpaper(isDark: tokens.isDark),
          ),
        );
      }
    }
    return _ProceduralWallpaper(isDark: tokens.isDark);
  }
}

class _ProceduralWallpaper extends StatelessWidget {
  const _ProceduralWallpaper({required this.isDark});

  final bool isDark;

  @override
  Widget build(BuildContext context) {
    return AnimatedSwitcher(
      duration: AnjuMotion.themeSwitch,
      child: RepaintBoundary(
        key: ValueKey<bool>(isDark),
        child: CustomPaint(
          painter: _AnjuWallpaperPainter(isDark: isDark),
          size: Size.infinite,
        ),
      ),
    );
  }
}

class _AnjuWallpaperPainter extends CustomPainter {
  const _AnjuWallpaperPainter({required this.isDark});

  final bool isDark;

  @override
  void paint(Canvas canvas, Size size) {
    final rect = Offset.zero & size;
    if (isDark) {
      _paintDark(canvas, size, rect);
    } else {
      _paintLight(canvas, size, rect);
    }
  }

  void _paintDark(Canvas canvas, Size size, Rect rect) {
    // 1. Calm obsidian-plum tonal ground
    final basePaint = Paint()
      ..shader = const LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: <Color>[
          Color(0xFF15121A),
          Color(0xFF1A1621),
          Color(0xFF131117),
        ],
        stops: <double>[0, 0.55, 1],
      ).createShader(rect);
    canvas.drawRect(rect, basePaint);

    // 2. Soft restrained plum atmospheric depth (no neon glow)
    final atmospherePaint = Paint()
      ..shader = RadialGradient(
        center: const Alignment(0.42, -0.28),
        radius: 1.05,
        colors: <Color>[
          AnjuPalette.hairBase.withValues(alpha: 0.24),
          AnjuPalette.hairShadow.withValues(alpha: 0.12),
          Colors.transparent,
        ],
        stops: const <double>[0, 0.45, 1],
      ).createShader(rect);
    canvas.drawRect(rect, atmospherePaint);

    // 3. Layered architectural hair-ribbon planes
    final planeOne = Path()
      ..moveTo(size.width * 0.56, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height)
      ..lineTo(size.width * 0.34, size.height)
      ..close();
    canvas.drawPath(
      planeOne,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topRight,
          end: Alignment.bottomLeft,
          colors: <Color>[
            AnjuPalette.hairShadow.withValues(alpha: 0.44),
            AnjuPalette.hairDeep.withValues(alpha: 0.24),
          ],
        ).createShader(rect),
    );

    final planeTwo = Path()
      ..moveTo(size.width * 0.72, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height * 0.84)
      ..lineTo(size.width * 0.54, size.height)
      ..lineTo(size.width * 0.46, size.height)
      ..close();
    canvas.drawPath(
      planeTwo,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topCenter,
          end: Alignment.bottomRight,
          colors: <Color>[
            AnjuPalette.hairBase.withValues(alpha: 0.22),
            AnjuPalette.hairDeep.withValues(alpha: 0.10),
          ],
        ).createShader(rect),
    );

    // 4. Ultra-subtle woven tartan structural grid (homage to Anju's plaid motif)
    _paintSubtleTartanWeave(
      canvas,
      size,
      primaryBand: AnjuPalette.hairBase.withValues(alpha: 0.045),
      accentLine: AnjuPalette.hairOrchidLight.withValues(alpha: 0.04),
    );

    // 5. Crisp 1px architectural diagonal ridge hairlines
    final ridgeHairline = Paint()
      ..color = AnjuPalette.hairOrchidLight.withValues(alpha: 0.13)
      ..strokeWidth = 1.0
      ..style = PaintingStyle.stroke;
    canvas.drawLine(
      Offset(size.width * 0.56, 0),
      Offset(size.width * 0.34, size.height),
      ridgeHairline,
    );

    final secondaryHairline = Paint()
      ..color = Colors.white.withValues(alpha: 0.045)
      ..strokeWidth = 1.0
      ..style = PaintingStyle.stroke;
    canvas.drawLine(
      Offset(size.width * 0.72, 0),
      Offset(size.width * 0.46, size.height),
      secondaryHairline,
    );
  }

  void _paintLight(Canvas canvas, Size size, Rect rect) {
    // 1. Gallery alabaster-lavender paper ground
    final basePaint = Paint()
      ..shader = const LinearGradient(
        begin: Alignment.topLeft,
        end: Alignment.bottomRight,
        colors: <Color>[
          Color(0xFFF8F7FA),
          Color(0xFFF3F0F7),
          Color(0xFFEEEAF4),
        ],
        stops: <double>[0, 0.52, 1],
      ).createShader(rect);
    canvas.drawRect(rect, basePaint);

    // 2. Soft pearlescent orchid wash
    final atmospherePaint = Paint()
      ..shader = RadialGradient(
        center: const Alignment(0.42, -0.28),
        radius: 1.05,
        colors: <Color>[
          AnjuPalette.hairOrchidLight.withValues(alpha: 0.13),
          AnjuPalette.lightSubtle.withValues(alpha: 0.22),
          Colors.transparent,
        ],
        stops: const <double>[0, 0.5, 1],
      ).createShader(rect);
    canvas.drawRect(rect, atmospherePaint);

    // 3. Clean architectural tonal planes
    final planeOne = Path()
      ..moveTo(size.width * 0.56, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height)
      ..lineTo(size.width * 0.34, size.height)
      ..close();
    canvas.drawPath(
      planeOne,
      Paint()
        ..shader = LinearGradient(
          begin: Alignment.topRight,
          end: Alignment.bottomLeft,
          colors: <Color>[
            Colors.white.withValues(alpha: 0.55),
            const Color(0xFFE7E1F0).withValues(alpha: 0.48),
          ],
        ).createShader(rect),
    );

    final planeTwo = Path()
      ..moveTo(size.width * 0.72, 0)
      ..lineTo(size.width, 0)
      ..lineTo(size.width, size.height * 0.84)
      ..lineTo(size.width * 0.54, size.height)
      ..lineTo(size.width * 0.46, size.height)
      ..close();
    canvas.drawPath(
      planeTwo,
      Paint()..color = AnjuPalette.hairOrchidLight.withValues(alpha: 0.08),
    );

    // 4. Whisper-thin tartan weave
    _paintSubtleTartanWeave(
      canvas,
      size,
      primaryBand: AnjuPalette.hairBase.withValues(alpha: 0.032),
      accentLine: AnjuPalette.hairPlumDeep.withValues(alpha: 0.05),
    );

    // 5. Crisp 1px architectural diagonal ridge hairlines
    final ridgeHairline = Paint()
      ..color = AnjuPalette.hairPlumDeep.withValues(alpha: 0.16)
      ..strokeWidth = 1.0
      ..style = PaintingStyle.stroke;
    canvas.drawLine(
      Offset(size.width * 0.56, 0),
      Offset(size.width * 0.34, size.height),
      ridgeHairline,
    );

    final secondaryHairline = Paint()
      ..color = AnjuPalette.hairDeep.withValues(alpha: 0.05)
      ..strokeWidth = 1.0
      ..style = PaintingStyle.stroke;
    canvas.drawLine(
      Offset(size.width * 0.72, 0),
      Offset(size.width * 0.46, size.height),
      secondaryHairline,
    );
  }

  void _paintSubtleTartanWeave(
    Canvas canvas,
    Size size, {
    required Color primaryBand,
    required Color accentLine,
  }) {
    final bandPaint = Paint()..color = primaryBand;
    final linePaint = Paint()
      ..color = accentLine
      ..strokeWidth = 1.0;

    // Restrained vertical architectural bands on the right third
    final vx1 = size.width * 0.78;
    final vx2 = size.width * 0.84;
    canvas
      ..drawRect(Rect.fromLTWH(vx1, 0, 28, size.height), bandPaint)
      ..drawRect(Rect.fromLTWH(vx2, 0, 10, size.height), bandPaint)
      ..drawLine(Offset(vx1 + 14, 0), Offset(vx1 + 14, size.height), linePaint);

    // Intersecting horizontal subtle band in lower quadrant
    final hy1 = size.height * 0.68;
    final hy2 = size.height * 0.74;
    canvas
      ..drawRect(Rect.fromLTWH(0, hy1, size.width, 24), bandPaint)
      ..drawRect(Rect.fromLTWH(0, hy2, size.width, 8), bandPaint)
      ..drawLine(Offset(0, hy1 + 12), Offset(size.width, hy1 + 12), linePaint);
  }

  @override
  bool shouldRepaint(covariant _AnjuWallpaperPainter oldDelegate) {
    return oldDelegate.isDark != isDark;
  }
}
