import 'dart:async';

import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Taskbar clock displaying tabular `JetBrains Mono` `HH:mm` and `YYYY/MM/DD`.
class ClockButton extends ConsumerStatefulWidget {
  const ClockButton({
    this.nowProvider,
    super.key,
  });

  final DateTime Function()? nowProvider;

  @override
  ConsumerState<ClockButton> createState() => _ClockButtonState();
}

class _ClockButtonState extends ConsumerState<ClockButton> {
  late DateTime _now;
  Timer? _timer;

  @override
  void initState() {
    super.initState();
    _now = _currentTime();
    _timer = Timer.periodic(const Duration(seconds: 15), (_) {
      if (!mounted) {
        return;
      }
      final next = _currentTime();
      if (next.minute != _now.minute || next.day != _now.day) {
        setState(() => _now = next);
      }
    });
  }

  DateTime _currentTime() => (widget.nowProvider ?? DateTime.now)();

  @override
  void dispose() {
    _timer?.cancel();
    super.dispose();
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final hh = _now.hour.toString().padLeft(2, '0');
    final mm = _now.minute.toString().padLeft(2, '0');
    final yyyy = _now.year.toString().padLeft(4, '0');
    final mo = _now.month.toString().padLeft(2, '0');
    final dd = _now.day.toString().padLeft(2, '0');

    return HoverSurfaceButton(
      key: const ValueKey<String>('taskbar-clock-button'),
      height: AnjuChromeMetrics.taskbarHeight,
      padding: const EdgeInsets.symmetric(horizontal: 10),
      borderRadius: BorderRadius.zero,
      tooltip: '$yyyy/$mo/$dd $hh:$mm',
      semanticLabel: 'Clock $hh:$mm',
      onTap: () => ref.read(shellUiStateProvider.notifier).toggleActionCenter(),
      child: Column(
        mainAxisAlignment: MainAxisAlignment.center,
        crossAxisAlignment: CrossAxisAlignment.end,
        children: <Widget>[
          Text(
            '$hh:$mm',
            style: AnjuTypography.mono(
              size: 12,
              color: tokens.textPrimary,
              height: 1.15,
            ),
          ),
          const SizedBox(height: 1),
          Text(
            '$yyyy/$mo/$dd',
            style: AnjuTypography.mono(
              size: 10,
              color: tokens.textSecondary,
              weight: FontWeight.w400,
              height: 1.1,
            ),
          ),
        ],
      ),
    );
  }
}
