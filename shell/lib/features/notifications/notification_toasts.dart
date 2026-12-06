import 'dart:async';

import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/features/notifications/notification_card.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Bottom-right transient notification toast stack above the taskbar
/// with automatic dismissal and hover-pause support.
class NotificationToasts extends ConsumerWidget {
  const NotificationToasts({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final toasts = ref.watch(systemStateProvider.select((s) => s.activeToasts));
    if (toasts.isEmpty) {
      return const SizedBox.shrink();
    }

    return Positioned(
      right: 16,
      bottom: AnjuChromeMetrics.taskbarHeight + 14,
      width: 340,
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          for (var i = 0; i < toasts.length; i++) ...<Widget>[
            if (i > 0) const SizedBox(height: 8),
            _ToastEntry(
              key: ValueKey<int>(toasts[i].id),
              item: toasts[i],
              onAutoDismiss: () =>
                  ref.read(systemStateProvider.notifier).dismissToast(toasts[i].id),
              onManualDismiss: () =>
                  ref.read(systemStateProvider.notifier).dismissNotification(toasts[i].id),
            ),
          ],
        ],
      ),
    );
  }
}

class _ToastEntry extends StatefulWidget {
  const _ToastEntry({
    required this.item,
    required this.onAutoDismiss,
    required this.onManualDismiss,
    super.key,
  });

  final NotificationItem item;
  final VoidCallback onAutoDismiss;
  final VoidCallback onManualDismiss;

  @override
  State<_ToastEntry> createState() => _ToastEntryState();
}

class _ToastEntryState extends State<_ToastEntry> {
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _armTimer(const Duration(seconds: 5));
  }

  void _armTimer(Duration duration) {
    _timer?.cancel();
    _timer = Timer(duration, () {
      if (mounted) {
        widget.onAutoDismiss();
      }
    });
  }

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    return MouseRegion(
      onEnter: (_) => _timer?.cancel(),
      onExit: (_) => _armTimer(const Duration(milliseconds: 2500)),
      child: TweenAnimationBuilder<double>(
        tween: Tween<double>(begin: 0, end: 1),
        duration: AnjuMotion.toast,
        curve: AnjuMotion.panelSlide,
        builder: (context, progress, child) {
          return Opacity(
            opacity: progress,
            child: Transform.translate(
              offset: Offset((1 - progress) * 20, 0),
              child: child,
            ),
          );
        },
        child: NotificationCard(
          item: widget.item,
          elevated: true,
          onDismiss: widget.onManualDismiss,
        ),
      ),
    );
  }
}
