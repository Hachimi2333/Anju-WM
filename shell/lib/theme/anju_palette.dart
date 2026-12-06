import 'package:material_ui/material_ui.dart';

/// Core Nabari Anju color tokens sampled directly from `anju.png`.
///
/// Palette philosophy: restrained plum-slate architecture with orchid hair
/// highlights and a sparing citrus-lime semantic success accent.
abstract final class AnjuPalette {
  // --- Sampled Nabari Anju hair & eye constants ---
  static const Color hairBase = Color(0xFF544460);
  static const Color hairShadow = Color(0xFF342C40);
  static const Color hairDeep = Color(0xFF241C2C);
  static const Color hairOrchid = Color(0xFFA868B0);
  static const Color hairOrchidLight = Color(0xFFC488C4);
  static const Color hairPlumDeep = Color(0xFF6B4C7D);

  // --- Dark Mode tokens ---
  static const Color darkCanvas = Color(0xFF16141A);
  static const Color darkElevated = Color(0xFF1F1C26);
  static const Color darkSubtle = Color(0xFF282431);
  static const Color darkHover = Color(0xFF322D3D);
  static const Color darkPressed = Color(0xFF3A3447);
  static const Color darkTaskbar = Color(0xF018151E);
  static const Color darkPanel = Color(0xF51B1822);
  static const Color darkScrim = Color(0xF014111A);

  static const Color darkBorderHairline = Color(0x14FFFFFF); // white @ 8%
  static const Color darkBorderStrong = Color(0x26FFFFFF); // white @ 15%
  static const Color darkBorderFocused = Color(0x73C488C4); // #C488C4 @ 45%

  static const Color darkTextPrimary = Color(0xFFF2EFF5);
  static const Color darkTextSecondary = Color(0xFFACA5B8);
  static const Color darkTextMuted = Color(0xFF7B7389);

  static const Color darkAccent = hairOrchid; // #A868B0
  static const Color darkAccentHover = Color(0xFFB97CC1);
  static const Color darkAccentSubtle = Color(0x6B544460); // #544460 @ 42%
  static const Color darkAccentForeground = Color(0xFFFAF7FC);

  static const Color darkSuccess = Color(0xFF98CC58);
  static const Color darkDanger = Color(0xFFD9687A);
  static const Color darkDangerForeground = Color(0xFFFFF5F7);

  // --- Light Mode tokens ---
  static const Color lightCanvas = Color(0xFFF6F5F8);
  static const Color lightElevated = Color(0xFFFFFFFF);
  static const Color lightSubtle = Color(0xFFEDEAF2);
  static const Color lightHover = Color(0xFFE3DEE9);
  static const Color lightPressed = Color(0xFFD9D3E4);
  static const Color lightTaskbar = Color(0xF2F9F8FB);
  static const Color lightPanel = Color(0xF7FCFBFE);
  static const Color lightScrim = Color(0xF2F3F0F8);

  static const Color lightBorderHairline = Color(0x1A241C2C); // #241C2C @ 10%
  static const Color lightBorderStrong = Color(0x2E241C2C); // #241C2C @ 18%
  static const Color lightBorderFocused = Color(0x8C6B4C7D); // #6B4C7D @ 55%

  static const Color lightTextPrimary = hairDeep; // #241C2C
  static const Color lightTextSecondary = Color(0xFF5F566D);
  static const Color lightTextMuted = Color(0xFF887F96);

  static const Color lightAccent = hairPlumDeep; // #6B4C7D
  static const Color lightAccentHover = hairBase; // #544460
  static const Color lightAccentSubtle = Color(0x2EC488C4); // #C488C4 @ 18%
  static const Color lightAccentForeground = Color(0xFFFFFFFF);

  static const Color lightSuccess = Color(0xFF5B8A2B);
  static const Color lightDanger = Color(0xFFC44259);
  static const Color lightDangerForeground = Color(0xFFFFFFFF);
}
