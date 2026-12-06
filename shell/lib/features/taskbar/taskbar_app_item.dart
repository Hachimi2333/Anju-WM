import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Left-aligned Win10-style taskbar strip combining pinned applications and running windows.
class TaskbarAppStrip extends ConsumerWidget {
  const TaskbarAppStrip({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final config = ref.watch(configStateProvider);
    final activeWindows = ref.watch(activeWorkspaceWindowsProvider);
    final apps = ref.watch(appsStateProvider);
    final appsById = <String, DesktopAppEntry>{
      for (final app in apps) app.id.toLowerCase(): app,
    };

    final entries = <_TaskbarEntry>[];
    final seenPinnedKeys = <String>{};

    // 1. Pinned apps first, preserving user order.
    for (final pinnedId in config.pinnedApps) {
      final key = pinnedId.toLowerCase();
      seenPinnedKeys.add(key);
      final matched = activeWindows.where((w) => _matchesApp(w.appId, pinnedId)).toList();
      final appEntry = appsById[key];
      entries.add(
        _TaskbarEntry(
          appId: pinnedId,
          label: matched.isNotEmpty && matched.last.title.isNotEmpty
              ? matched.last.title
              : (appEntry?.name ?? _humanizeAppId(pinnedId)),
          iconPath: matched.isNotEmpty && matched.last.iconPath != null
              ? matched.last.iconPath
              : appEntry?.iconPath,
          windows: matched,
          pinned: true,
        ),
      );
    }

    // 2. Running apps not in pinned list, strictly left-to-right.
    if (config.taskbarItemStyle == TaskbarItemStyle.wide) {
      for (final window in activeWindows) {
        final matchedPinned = config.pinnedApps.any((p) => _matchesApp(window.appId, p));
        if (matchedPinned) {
          continue;
        }
        final appEntry = appsById[window.appId.toLowerCase()];
        entries.add(
          _TaskbarEntry(
            appId: window.appId,
            label: window.title.isNotEmpty
                ? window.title
                : (appEntry?.name ?? _humanizeAppId(window.appId)),
            iconPath: window.iconPath ?? appEntry?.iconPath,
            windows: <WindowSnapshot>[window],
            pinned: false,
          ),
        );
      }
    } else {
      final unpinnedGroups = <String, List<WindowSnapshot>>{};
      for (final window in activeWindows) {
        final matchedPinned = config.pinnedApps.any((p) => _matchesApp(window.appId, p));
        if (matchedPinned) {
          continue;
        }
        final key = window.appId.toLowerCase();
        if (seenPinnedKeys.contains(key)) {
          continue;
        }
        unpinnedGroups.putIfAbsent(key, () => <WindowSnapshot>[]).add(window);
      }
      for (final group in unpinnedGroups.values) {
        final latest = group.last;
        final appEntry = appsById[latest.appId.toLowerCase()];
        entries.add(
          _TaskbarEntry(
            appId: latest.appId,
            label: latest.title.isNotEmpty
                ? latest.title
                : (appEntry?.name ?? _humanizeAppId(latest.appId)),
            iconPath: latest.iconPath ?? appEntry?.iconPath,
            windows: group,
            pinned: false,
          ),
        );
      }
    }

    return Align(
      alignment: Alignment.centerLeft,
      child: SingleChildScrollView(
        scrollDirection: Axis.horizontal,
        child: Row(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            for (final entry in entries)
              TaskbarAppItem(
                key: ValueKey<String>(
                  'taskbar-app-${entry.appId}-${entry.windows.isEmpty ? 'pinned' : entry.windows.first.id}',
                ),
                appId: entry.appId,
                label: entry.label,
                iconPath: entry.iconPath,
                windows: entry.windows,
                pinned: entry.pinned,
                style: config.taskbarItemStyle,
              ),
          ],
        ),
      ),
    );
  }

  static bool _matchesApp(String windowAppId, String pinnedId) {
    final a = windowAppId.toLowerCase();
    final b = pinnedId.toLowerCase();
    return a == b || a.endsWith('.$b') || b.endsWith('.$a');
  }

  static String _humanizeAppId(String appId) {
    final parts = appId.split('.');
    final tail = parts.isNotEmpty ? parts.last : appId;
    if (tail.isEmpty) {
      return appId;
    }
    return tail[0].toUpperCase() + tail.substring(1);
  }
}

class _TaskbarEntry {
  const _TaskbarEntry({
    required this.appId,
    required this.label,
    required this.iconPath,
    required this.windows,
    required this.pinned,
  });

  final String appId;
  final String label;
  final String? iconPath;
  final List<WindowSnapshot> windows;
  final bool pinned;
}

/// Single taskbar item supporting both compact icon and classic Win10 wide label modes,
/// with an Anju hair-colored active bottom underline indicator.
class TaskbarAppItem extends ConsumerWidget {
  const TaskbarAppItem({
    required this.appId,
    required this.label,
    required this.windows,
    required this.pinned,
    required this.style,
    this.iconPath,
    super.key,
  });

  final String appId;
  final String label;
  final String? iconPath;
  final List<WindowSnapshot> windows;
  final bool pinned;
  final TaskbarItemStyle style;

  bool get _isRunning => windows.isNotEmpty;
  bool get _isFocused => windows.any((w) => w.focused && !w.isMinimized);

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final isWide = style == TaskbarItemStyle.wide;
    final itemWidth = isWide ? 156.0 : 46.0;

    final double indicatorWidth;
    if (!_isRunning) {
      indicatorWidth = 0;
    } else if (_isFocused) {
      indicatorWidth = isWide ? 140 : 28;
    } else {
      indicatorWidth = isWide ? 40 : 16;
    }

    final Color itemBg;
    if (_isFocused) {
      itemBg = tokens.surfaceSubtle.withValues(alpha: 0.72);
    } else if (_isRunning) {
      itemBg = tokens.surfaceSubtle.withValues(alpha: 0.32);
    } else {
      itemBg = Colors.transparent;
    }

    return HoverSurfaceButton(
      width: itemWidth,
      height: AnjuChromeMetrics.taskbarHeight,
      borderRadius: BorderRadius.zero,
      normalColor: itemBg,
      tooltip: label,
      semanticLabel: label,
      onTap: () => _handlePrimaryClick(ref),
      onSecondaryTapDown: (details) => _showContextMenu(ref, details.globalPosition),
      child: Stack(
        alignment: Alignment.center,
        children: <Widget>[
          if (isWide)
            Padding(
              padding: const EdgeInsets.symmetric(horizontal: 10),
              child: Row(
                children: <Widget>[
                  AppIconView(
                    appId: appId,
                    label: label,
                    iconPath: iconPath,
                    size: 18,
                    borderRadius: 4,
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.labelMedium?.copyWith(
                            color: _isFocused ? tokens.textPrimary : tokens.textSecondary,
                            fontWeight: _isFocused ? FontWeight.w500 : FontWeight.w400,
                          ),
                    ),
                  ),
                ],
              ),
            )
          else
            AppIconView(
              appId: appId,
              label: label,
              iconPath: iconPath,
              size: 22,
              borderRadius: 5,
            ),
          // Crisp Anju hair-colored active bottom underline bar
          Positioned(
            bottom: 0,
            child: AnimatedContainer(
              key: ValueKey<String>('taskbar-indicator-$appId'),
              duration: AnjuMotion.standard,
              curve: AnjuMotion.decelerate,
              height: 3,
              width: indicatorWidth,
              decoration: BoxDecoration(
                color: _isFocused ? tokens.accent : tokens.accent.withValues(alpha: 0.85),
                borderRadius: const BorderRadius.vertical(top: Radius.circular(2)),
              ),
            ),
          ),
        ],
      ),
    );
  }

  void _handlePrimaryClick(WidgetRef ref) {
    ref.read(shellUiStateProvider.notifier).closeAllOverlays();
    if (!_isRunning) {
      ref.read(appsStateProvider.notifier).launchApp(appId);
      return;
    }

    final winNotifier = ref.read(windowStateProvider.notifier);
    final focusedWindow = windows.cast<WindowSnapshot?>().firstWhere(
          (w) => w != null && w.focused && !w.isMinimized,
          orElse: () => null,
        );
    if (focusedWindow != null && windows.length == 1) {
      winNotifier.minimize(focusedWindow.id);
    } else {
      // Focus topmost (or cycle to next window if focused)
      final target = focusedWindow != null ? windows.first : windows.last;
      winNotifier.focus(target.id);
    }
  }

  void _showContextMenu(WidgetRef ref, Offset position) {
    final configNotifier = ref.read(configStateProvider.notifier);
    final winNotifier = ref.read(windowStateProvider.notifier);
    final isPinned = configNotifier.isPinnedToTaskbar(appId);

    final items = <AnjuMenuItem>[
      AnjuMenuItem(
        label: _isRunning ? 'Open New Window' : 'Open $label',
        icon: Icons.open_in_new_rounded,
        onSelected: () => ref.read(appsStateProvider.notifier).launchApp(appId),
      ),
      AnjuMenuItem(
        label: isPinned ? 'Unpin from Taskbar' : 'Pin to Taskbar',
        icon: isPinned ? Icons.push_pin_outlined : Icons.push_pin_rounded,
        onSelected: () {
          if (isPinned) {
            configNotifier.unpinFromTaskbar(appId);
          } else {
            configNotifier.pinToTaskbar(appId);
          }
        },
      ),
      if (_isRunning) ...<AnjuMenuItem>[
        AnjuMenuItem(
          label: windows.last.isMinimized ? 'Restore' : 'Minimize',
          icon: Icons.minimize_rounded,
          isDividerBefore: true,
          onSelected: () {
            final target = windows.last;
            if (target.isMinimized) {
              winNotifier.restore(target.id);
            } else {
              winNotifier.minimize(target.id);
            }
          },
        ),
        AnjuMenuItem(
          label: windows.length > 1 ? 'Close All Windows' : 'Close Window',
          icon: Icons.close_rounded,
          isDanger: true,
          onSelected: () {
            for (final w in windows) {
              winNotifier.close(w.id);
            }
          },
        ),
      ],
    ];

    ref.read(shellUiStateProvider.notifier).showContextMenu(
          AnjuContextMenuRequest(position: position, items: items),
        );
  }
}
