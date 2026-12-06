import 'dart:async';

import 'package:anju_shell/features/action_center/quick_controls_grid.dart';
import 'package:anju_shell/features/notifications/notification_card.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Right-edge slide-out Action & Notification Center (`360px` wide flush above taskbar).
class ActionCenter extends ConsumerStatefulWidget {
  const ActionCenter({super.key});

  @override
  ConsumerState<ActionCenter> createState() => _ActionCenterState();
}

class _ActionCenterState extends ConsumerState<ActionCenter> with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<Offset> _slide;
  late final Animation<double> _fade;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: AnjuMotion.panel,
      reverseDuration: AnjuMotion.standard,
    );
    final curved = CurvedAnimation(
      parent: _controller,
      curve: AnjuMotion.panelSlide,
      reverseCurve: AnjuMotion.exit,
    );
    _slide = Tween<Offset>(begin: const Offset(1, 0), end: Offset.zero).animate(curved);
    _fade = curved;

    if (ref.read(shellUiStateProvider).overlay.actionCenterOpen) {
      _controller.value = 1.0;
    }
  }

  @override
  void dispose() {
    _controller.dispose();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    ref.listen<bool>(
      shellUiStateProvider.select((s) => s.overlay.actionCenterOpen),
      (_, isOpen) {
        if (isOpen) {
          unawaited(_controller.forward());
        } else {
          unawaited(_controller.reverse());
        }
      },
    );

    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.actionCenterOpen));
    final tokens = context.anju;
    final notifications = ref.watch(systemStateProvider.select((s) => s.notifications));

    return AnimatedBuilder(
      animation: _controller,
      builder: (context, child) {
        if (_controller.isDismissed && !isOpen) {
          return const SizedBox.shrink();
        }
        return Positioned(
          top: 0,
          left: 0,
          right: 0,
          bottom: AnjuChromeMetrics.taskbarHeight,
          child: IgnorePointer(
            ignoring: !isOpen,
            child: CallbackShortcuts(
              bindings: <ShortcutActivator, VoidCallback>{
                const SingleActivator(LogicalKeyboardKey.escape): () {
                  ref.read(shellUiStateProvider.notifier).closeActionCenter();
                },
              },
              child: Stack(
                children: <Widget>[
                  // Translucent dismiss backdrop
                  Positioned.fill(
                    child: GestureDetector(
                      behavior: HitTestBehavior.translucent,
                      onTap: () => ref.read(shellUiStateProvider.notifier).closeActionCenter(),
                    ),
                  ),
                  Align(
                    alignment: Alignment.centerRight,
                    child: FadeTransition(
                      opacity: _fade,
                      child: SlideTransition(
                        position: _slide,
                        child: Container(
                          key: const ValueKey<String>('anju-action-center'),
                          width: AnjuChromeMetrics.actionCenterWidth,
                          height: double.infinity,
                          decoration: BoxDecoration(
                            color: tokens.panelSurface,
                            border: Border(left: BorderSide(color: tokens.borderHairline)),
                            boxShadow: tokens.popoverShadow,
                          ),
                          child: Column(
                            crossAxisAlignment: CrossAxisAlignment.stretch,
                            children: <Widget>[
                              // Header
                              Padding(
                                padding: const EdgeInsets.fromLTRB(16, 16, 12, 12),
                                child: Row(
                                  children: <Widget>[
                                    Text(
                                      'Action Center',
                                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                                            color: tokens.textPrimary,
                                          ),
                                    ),
                                    if (notifications.isNotEmpty) ...<Widget>[
                                      const SizedBox(width: 8),
                                      Container(
                                        padding: const EdgeInsets.symmetric(
                                          horizontal: 6,
                                          vertical: 2,
                                        ),
                                        decoration: BoxDecoration(
                                          color: tokens.accentSubtle,
                                          borderRadius: BorderRadius.circular(4),
                                        ),
                                        child: Text(
                                          '${notifications.length}',
                                          style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                                color: tokens.textPrimary,
                                                fontSize: 10.5,
                                              ),
                                        ),
                                      ),
                                    ],
                                    const Spacer(),
                                    if (notifications.isNotEmpty)
                                      HoverSurfaceButton(
                                        key: const ValueKey<String>('action-center-clear-all'),
                                        padding: const EdgeInsets.symmetric(
                                          horizontal: 8,
                                          vertical: 4,
                                        ),
                                        borderRadius: BorderRadius.circular(4),
                                        onTap: () => ref
                                            .read(systemStateProvider.notifier)
                                            .clearNotifications(),
                                        child: Text(
                                          'Clear all',
                                          style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                                color: tokens.accent,
                                              ),
                                        ),
                                      ),
                                  ],
                                ),
                              ),
                              Divider(height: 1, thickness: 1, color: tokens.borderHairline),
                              // Scrollable notifications list
                              Expanded(
                                child: notifications.isEmpty
                                    ? Center(
                                        child: Column(
                                          mainAxisSize: MainAxisSize.min,
                                          children: <Widget>[
                                            Icon(
                                              Icons.notifications_none_rounded,
                                              size: 26,
                                              color: tokens.textMuted.withValues(alpha: 0.7),
                                            ),
                                            const SizedBox(height: 10),
                                            Text(
                                              'No new notifications',
                                              style:
                                                  Theme.of(context).textTheme.bodySmall?.copyWith(
                                                        color: tokens.textMuted,
                                                      ),
                                            ),
                                          ],
                                        ),
                                      )
                                    : ListView.separated(
                                        padding: const EdgeInsets.all(14),
                                        itemCount: notifications.length,
                                        separatorBuilder: (_, __) => const SizedBox(height: 8),
                                        itemBuilder: (context, index) {
                                          final item = notifications[index];
                                          return NotificationCard(
                                            item: item,
                                            onDismiss: () => ref
                                                .read(systemStateProvider.notifier)
                                                .dismissNotification(item.id),
                                          );
                                        },
                                      ),
                              ),
                              // Docked Quick Controls + Volume
                              const QuickControlsSection(),
                            ],
                          ),
                        ),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ),
        );
      },
    );
  }
}
