import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/anju_mark_painter.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Far-left Windows 10-style Start button featuring the minimalist Nabari Anju emblem.
class StartButton extends ConsumerWidget {
  const StartButton({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.startScreenOpen));

    return HoverSurfaceButton(
      key: const ValueKey<String>('taskbar-start-button'),
      width: 48,
      height: AnjuChromeMetrics.taskbarHeight,
      borderRadius: BorderRadius.zero,
      isActive: isOpen,
      activeColor: tokens.accentSubtle,
      tooltip: 'Start (Super)',
      semanticLabel: 'Start',
      onTap: () => ref.read(shellUiStateProvider.notifier).toggleStartScreen(),
      child: CustomPaint(
        size: const Size(16, 16),
        painter: AnjuMarkPainter(
          primaryColor: isOpen ? tokens.textPrimary : tokens.textSecondary,
          accentColor: tokens.accent,
        ),
      ),
    );
  }
}
