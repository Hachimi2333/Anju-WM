import 'dart:math' as math;

import 'package:material_ui/material_ui.dart';

/// Minimalist geometric emblem for the `anju-wm` Start button.
///
/// Draws four crisp architectural panes arranged with a subtle split-ribbon
/// negative space referencing Nabari Anju's layered hair highlights and classic
/// Win10 taskbar geometry.
class AnjuMarkPainter extends CustomPainter {
  const AnjuMarkPainter({
    required this.primaryColor,
    required this.accentColor,
  });

  final Color primaryColor;
  final Color accentColor;

  @override
  void paint(Canvas canvas, Size size) {
    final side = math.min(size.width, size.height);
    final ox = (size.width - side) / 2;
    final oy = (size.height - side) / 2;
    final gap = side * 0.11;
    final cell = (side - gap) / 2;
    const r = Radius.circular(1.4);

    final primaryPaint = Paint()
      ..color = primaryColor
      ..style = PaintingStyle.fill;

    final accentPaint = Paint()
      ..color = accentColor
      ..style = PaintingStyle.fill;

    canvas
      // Top-left pane
      ..drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH(ox, oy, cell, cell), r),
        primaryPaint,
      )
      // Top-right accent highlight pane (Anju orchid highlight motif)
      ..drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH(ox + cell + gap, oy, cell, cell), r),
        accentPaint,
      )
      // Bottom-left pane
      ..drawRRect(
        RRect.fromRectAndRadius(Rect.fromLTWH(ox, oy + cell + gap, cell, cell), r),
        primaryPaint,
      )
      // Bottom-right pane
      ..drawRRect(
        RRect.fromRectAndRadius(
          Rect.fromLTWH(ox + cell + gap, oy + cell + gap, cell, cell),
          r,
        ),
        primaryPaint,
      );
  }

  @override
  bool shouldRepaint(covariant AnjuMarkPainter oldDelegate) {
    return oldDelegate.primaryColor != primaryColor || oldDelegate.accentColor != accentColor;
  }
}
