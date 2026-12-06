import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/workspace_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Taskbar workspace indicator button opening the virtual desktop switcher popover.
class TaskViewButton extends ConsumerWidget {
  const TaskViewButton({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final activeIndex = ref.watch(workspaceStateProvider.select((s) => s.activeIndex));
    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.taskViewOpen));

    return HoverSurfaceButton(
      key: const ValueKey<String>('taskbar-task-view-button'),
      width: 42,
      height: AnjuChromeMetrics.taskbarHeight,
      borderRadius: BorderRadius.zero,
      isActive: isOpen,
      tooltip: 'Workspaces (Desktop ${activeIndex + 1})',
      semanticLabel: 'Task View',
      onTap: () => ref.read(shellUiStateProvider.notifier).toggleTaskView(),
      child: Container(
        width: 22,
        height: 18,
        alignment: Alignment.center,
        decoration: BoxDecoration(
          borderRadius: BorderRadius.circular(3),
          border: Border.all(
            color: isOpen ? tokens.accent : tokens.textSecondary.withValues(alpha: 0.7),
            width: 1.2,
          ),
        ),
        child: Text(
          '${activeIndex + 1}',
          style: AnjuTypography.mono(
            size: 10.5,
            color: isOpen ? tokens.accent : tokens.textPrimary,
            weight: FontWeight.w600,
            height: 1,
          ),
        ),
      ),
    );
  }
}

/// Floating workspace switcher popover anchored cleanly above the left taskbar.
class TaskViewPopover extends ConsumerWidget {
  const TaskViewPopover({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.taskViewOpen));
    if (!isOpen) {
      return const SizedBox.shrink();
    }

    final snapshot = ref.watch(workspaceStateProvider);
    final tokens = context.anju;

    return Stack(
      children: <Widget>[
        Positioned.fill(
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onTap: () => ref.read(shellUiStateProvider.notifier).closeAllOverlays(),
          ),
        ),
        Positioned(
          left: 12,
          bottom: AnjuChromeMetrics.taskbarHeight + 10,
          child: TweenAnimationBuilder<double>(
            key: const ValueKey<String>('task-view-popover'),
            tween: Tween<double>(begin: 0, end: 1),
            duration: AnjuMotion.snap,
            curve: AnjuMotion.decelerate,
            builder: (context, progress, child) {
              return Opacity(
                opacity: progress,
                child: Transform.translate(
                  offset: Offset(0, (1 - progress) * 8),
                  child: child,
                ),
              );
            },
            child: Container(
              padding: const EdgeInsets.all(12),
              decoration: BoxDecoration(
                color: tokens.panelSurface,
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: tokens.borderHairline),
                boxShadow: tokens.popoverShadow,
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.start,
                children: <Widget>[
                  Padding(
                    padding: const EdgeInsets.only(left: 2, bottom: 10),
                    child: Text(
                      'WORKSPACES',
                      style: Theme.of(context).textTheme.labelSmall?.copyWith(
                            color: tokens.textSecondary,
                            letterSpacing: 0.9,
                          ),
                    ),
                  ),
                  Row(
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      for (var i = 0; i < snapshot.workspaces.length; i++) ...<Widget>[
                        if (i > 0) const SizedBox(width: 8),
                        _WorkspaceCard(
                          name: snapshot.workspaces[i].name,
                          index: snapshot.workspaces[i].index,
                          windowCount: snapshot.workspaces[i].windowCount,
                          active: snapshot.workspaces[i].index == snapshot.activeIndex,
                          onTap: () {
                            ref
                                .read(workspaceStateProvider.notifier)
                                .switchWorkspace(snapshot.workspaces[i].index);
                            ref.read(shellUiStateProvider.notifier).closeAllOverlays();
                          },
                        ),
                      ],
                    ],
                  ),
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}

class _WorkspaceCard extends StatelessWidget {
  const _WorkspaceCard({
    required this.name,
    required this.index,
    required this.windowCount,
    required this.active,
    required this.onTap,
  });

  final String name;
  final int index;
  final int windowCount;
  final bool active;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final countLabel = windowCount == 1 ? '1 window' : '$windowCount windows';

    return HoverSurfaceButton(
      key: ValueKey<String>('workspace-card-$index'),
      width: 120,
      height: 70,
      padding: const EdgeInsets.all(10),
      alignment: Alignment.topLeft,
      borderRadius: BorderRadius.circular(6),
      normalColor: active ? tokens.accentSubtle : tokens.surfaceSubtle,
      borderColor: active ? tokens.borderFocused : tokens.borderHairline,
      hoverBorderColor: tokens.borderFocused,
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: <Widget>[
          Row(
            children: <Widget>[
              Text(
                '0${index + 1}',
                style: AnjuTypography.mono(
                  size: 11,
                  color: active ? tokens.accent : tokens.textMuted,
                  weight: FontWeight.w600,
                ),
              ),
              const Spacer(),
              if (active)
                Container(
                  width: 6,
                  height: 6,
                  decoration: BoxDecoration(
                    color: tokens.accent,
                    shape: BoxShape.circle,
                  ),
                ),
            ],
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(
                name,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.labelMedium?.copyWith(
                      color: tokens.textPrimary,
                    ),
              ),
              const SizedBox(height: 2),
              Text(
                countLabel,
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: tokens.textSecondary,
                      fontSize: 10.5,
                    ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
