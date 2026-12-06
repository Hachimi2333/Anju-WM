import 'package:anju_shell/features/taskbar/action_center_button.dart';
import 'package:anju_shell/features/taskbar/clock_button.dart';
import 'package:anju_shell/features/taskbar/show_desktop_sliver.dart';
import 'package:anju_shell/features/taskbar/start_button.dart';
import 'package:anju_shell/features/taskbar/system_tray.dart';
import 'package:anju_shell/features/taskbar/task_view_button.dart';
import 'package:anju_shell/features/taskbar/taskbar_app_item.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:material_ui/material_ui.dart';

/// Full-width bottom-anchored classic Windows 10 left-aligned taskbar (`44px`).
class Taskbar extends StatelessWidget {
  const Taskbar({super.key});

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    return Container(
      key: const ValueKey<String>('anju-taskbar'),
      height: AnjuChromeMetrics.taskbarHeight,
      width: double.infinity,
      decoration: BoxDecoration(
        color: tokens.taskbarSurface,
        border: Border(
          top: BorderSide(color: tokens.borderHairline),
        ),
      ),
      child: Row(
        children: <Widget>[
          const StartButton(),
          const TaskViewButton(),
          Container(
            width: 1,
            height: 20,
            margin: const EdgeInsets.symmetric(horizontal: 4),
            color: tokens.borderHairline,
          ),
          const Expanded(child: TaskbarAppStrip()),
          const SystemTray(),
          const ClockButton(),
          const ActionCenterButton(),
          const ShowDesktopSliver(),
        ],
      ),
    );
  }
}
