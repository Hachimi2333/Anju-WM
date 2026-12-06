import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Classic Windows 10 far-right Show Desktop sliver with crisp left hairline.
class ShowDesktopSliver extends ConsumerWidget {
  const ShowDesktopSliver({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;

    return Container(
      decoration: BoxDecoration(
        border: Border(left: BorderSide(color: tokens.borderHairline)),
      ),
      child: HoverSurfaceButton(
        key: const ValueKey<String>('taskbar-show-desktop'),
        width: 8,
        height: AnjuChromeMetrics.taskbarHeight,
        borderRadius: BorderRadius.zero,
        tooltip: 'Show Desktop (Super+D)',
        semanticLabel: 'Show Desktop',
        onTap: () => ref.read(shellUiStateProvider.notifier).showDesktop(),
        child: const SizedBox.expand(),
      ),
    );
  }
}
