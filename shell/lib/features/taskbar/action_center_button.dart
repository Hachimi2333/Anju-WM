import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Taskbar toggle for the right-edge Action & Notification Center with unread indicator.
class ActionCenterButton extends ConsumerWidget {
  const ActionCenterButton({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.actionCenterOpen));
    final dnd = ref.watch(shellUiStateProvider.select((s) => s.overlay.doNotDisturb));
    final hasUnread = ref.watch(systemStateProvider.select((s) => s.hasUnreadNotifications));

    return HoverSurfaceButton(
      key: const ValueKey<String>('taskbar-action-center-button'),
      width: 40,
      height: AnjuChromeMetrics.taskbarHeight,
      borderRadius: BorderRadius.zero,
      isActive: isOpen,
      tooltip: 'Action Center (Super+A)',
      semanticLabel: 'Action Center',
      onTap: () {
        final uiNotifier = ref.read(shellUiStateProvider.notifier);
        if (!isOpen) {
          ref.read(systemStateProvider.notifier).markNotificationsRead();
        }
        uiNotifier.toggleActionCenter();
      },
      child: Stack(
        clipBehavior: Clip.none,
        children: <Widget>[
          Icon(
            dnd
                ? Icons.notifications_off_outlined
                : (isOpen ? Icons.notifications_rounded : Icons.notifications_none_rounded),
            size: 17,
            color: isOpen ? tokens.accent : tokens.textPrimary,
          ),
          if (hasUnread && !isOpen)
            Positioned(
              right: -2,
              top: -2,
              child: Container(
                key: const ValueKey<String>('action-center-unread-dot'),
                width: 6,
                height: 6,
                decoration: BoxDecoration(
                  color: tokens.accent,
                  shape: BoxShape.circle,
                ),
              ),
            ),
        ],
      ),
    );
  }
}
