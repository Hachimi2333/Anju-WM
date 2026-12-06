import 'package:flutter/animation.dart';

/// Restrained, crisp deceleration curves and durations for `anju-wm`.
///
/// No elastic bounce or playful overshoot — every transition settles cleanly.
abstract final class AnjuMotion {
  /// Standard micro-interaction feedback (hover borders, button fills).
  static const Duration fast = Duration(milliseconds: 120);

  /// Aero Snap preview and quick popover reveals.
  static const Duration snap = Duration(milliseconds: 150);

  /// Window open/minimize/maximize and focus state transitions.
  static const Duration standard = Duration(milliseconds: 180);

  /// Theme polarity cross-fade (Dark <-> Light).
  static const Duration themeSwitch = Duration(milliseconds: 200);

  /// Full-screen Start Screen reveal and Action Center slide-out.
  static const Duration panel = Duration(milliseconds: 220);

  /// Toast notification entrance/exit.
  static const Duration toast = Duration(milliseconds: 200);

  /// Primary architectural deceleration curve.
  static const Curve decelerate = Cubic(0.16, 1, 0.3, 1);

  /// Panel slide-out curve (Action Center, popovers).
  static const Curve panelSlide = Cubic(0.2, 0.9, 0.2, 1);

  /// Subtle exit curve for dismissing overlays.
  static const Curve exit = Cubic(0.4, 0, 1, 1);
}
