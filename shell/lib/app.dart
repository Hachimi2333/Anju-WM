import 'dart:async';

import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/features/action_center/action_center.dart';
import 'package:anju_shell/features/desktop/desktop_canvas.dart';
import 'package:anju_shell/features/notifications/notification_toasts.dart';
import 'package:anju_shell/features/start_screen/start_screen.dart';
import 'package:anju_shell/features/switcher/alt_tab_switcher.dart';
import 'package:anju_shell/features/taskbar/task_view_button.dart';
import 'package:anju_shell/features/taskbar/taskbar.dart';
import 'package:anju_shell/features/windows/window_layer.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/state/workspace_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Root Flutter widget for the `anju-wm` desktop shell.
class AnjuShellApp extends ConsumerStatefulWidget {
  const AnjuShellApp({super.key});

  @override
  ConsumerState<AnjuShellApp> createState() => _AnjuShellAppState();
}

class _AnjuShellAppState extends ConsumerState<AnjuShellApp> {
  @override
  void initState() {
    super.initState();
    // Subscribe all state notifiers before initiating the compositor state handshake.
    ref
      ..read(configStateProvider)
      ..read(windowStateProvider)
      ..read(workspaceStateProvider)
      ..read(shellUiStateProvider)
      ..read(appsStateProvider)
      ..read(systemStateProvider);
    unawaited(
      Future<void>.microtask(() {
        if (mounted) {
          ref.read(compositorBridgeProvider).start();
        }
      }),
    );
  }

  @override
  Widget build(BuildContext context) {
    final themeMode = ref.watch(configStateProvider.select((c) => c.themeMode));

    return MaterialApp(
      title: 'Anju Desktop',
      debugShowCheckedModeBanner: false,
      theme: AnjuTheme.light(),
      darkTheme: AnjuTheme.dark(),
      themeMode: themeMode == AnjuThemeMode.dark ? ThemeMode.dark : ThemeMode.light,
      themeAnimationCurve: Curves.easeInOutCubic,
      home: const _AnjuDesktopStage(),
    );
  }
}

class _AnjuDesktopStage extends ConsumerWidget {
  const _AnjuDesktopStage();

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final visibleWindows = ref.watch(visibleWorkspaceWindowsProvider);
    final overlay = ref.watch(shellUiStateProvider.select((s) => s.overlay));
    final contextMenu = ref.watch(shellUiStateProvider.select((s) => s.contextMenu));

    final hasFullscreenWindow =
        visibleWindows.any((w) => w.isFullscreen) && !overlay.hasAnyModalOpen;

    return Scaffold(
      backgroundColor: Colors.transparent,
      body: Stack(
        fit: StackFit.expand,
        children: <Widget>[
          const Positioned.fill(child: DesktopCanvas()),
          const Positioned.fill(child: WindowLayer()),
          const NotificationToasts(),
          const StartScreen(),
          const ActionCenter(),
          const TaskViewPopover(),
          const AltTabSwitcher(),
          if (!hasFullscreenWindow)
            const Positioned(
              left: 0,
              right: 0,
              bottom: 0,
              child: Taskbar(),
            ),
          if (contextMenu != null)
            AnjuContextMenuOverlay(
              request: contextMenu,
              onDismiss: () => ref.read(shellUiStateProvider.notifier).dismissContextMenu(),
            ),
        ],
      ),
    );
  }
}
