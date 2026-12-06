import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/features/desktop/anju_wallpaper.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Full-viewport desktop background canvas supporting wallpaper rendering
/// and a restrained right-click desktop context menu.
class DesktopCanvas extends ConsumerWidget {
  const DesktopCanvas({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final config = ref.watch(configStateProvider);

    return GestureDetector(
      key: const ValueKey<String>('desktop-canvas'),
      behavior: HitTestBehavior.opaque,
      onTap: () {
        ref.read(shellUiStateProvider.notifier).closeAllOverlays();
      },
      onSecondaryTapDown: (details) {
        final isDark = config.themeMode == AnjuThemeMode.dark;
        final isCompact = config.taskbarItemStyle == TaskbarItemStyle.compact;
        ref.read(shellUiStateProvider.notifier).showContextMenu(
              AnjuContextMenuRequest(
                position: details.globalPosition,
                items: <AnjuMenuItem>[
                  AnjuMenuItem(
                    label: 'Open Terminal',
                    icon: Icons.terminal_rounded,
                    shortcut: 'Super+Enter',
                    onSelected: () =>
                        ref.read(appsStateProvider.notifier).launchCommand(config.terminalCommand),
                  ),
                  AnjuMenuItem(
                    label: isDark ? 'Switch to Light Mode' : 'Switch to Dark Mode',
                    icon: isDark ? Icons.light_mode_outlined : Icons.dark_mode_outlined,
                    onSelected: () => ref.read(configStateProvider.notifier).toggleThemeMode(),
                  ),
                  AnjuMenuItem(
                    label: 'Task View',
                    icon: Icons.view_carousel_outlined,
                    onSelected: () => ref.read(shellUiStateProvider.notifier).toggleTaskView(),
                  ),
                  AnjuMenuItem(
                    label: isCompact ? 'Taskbar: Show Labels' : 'Taskbar: Compact Icons',
                    icon: Icons.view_week_outlined,
                    onSelected: () =>
                        ref.read(configStateProvider.notifier).toggleTaskbarItemStyle(),
                  ),
                  AnjuMenuItem(
                    label: 'Refresh Applications',
                    icon: Icons.refresh_rounded,
                    isDividerBefore: true,
                    onSelected: () => ref.read(appsStateProvider.notifier).refresh(),
                  ),
                ],
              ),
            );
      },
      child: AnjuWallpaper(customImagePath: config.activeWallpaperPath()),
    );
  }
}
