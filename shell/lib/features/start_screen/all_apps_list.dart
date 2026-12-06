import 'dart:collection';

import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Alphabetically grouped A-Z application catalog for the Full-Screen Start Screen.
class AllAppsList extends ConsumerWidget {
  const AllAppsList({
    this.appsOverride,
    this.emptyMessage = 'No applications found.',
    super.key,
  });

  final List<DesktopAppEntry>? appsOverride;
  final String emptyMessage;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final watched = ref.watch(appsStateProvider);
    final apps = appsOverride ?? watched;

    if (apps.isEmpty) {
      return Center(
        child: Text(
          emptyMessage,
          style: Theme.of(context).textTheme.bodyMedium?.copyWith(color: tokens.textMuted),
        ),
      );
    }

    final grouped = SplayTreeMap<String, List<DesktopAppEntry>>();
    for (final app in apps) {
      final key = _sectionKey(app.name);
      grouped.putIfAbsent(key, () => <DesktopAppEntry>[]).add(app);
    }

    return SingleChildScrollView(
      key: const ValueKey<String>('start-all-apps-list'),
      padding: const EdgeInsets.only(top: 24, bottom: 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 680),
          child: Column(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              for (final entry in grouped.entries) ...<Widget>[
                Padding(
                  padding: const EdgeInsets.fromLTRB(10, 14, 10, 6),
                  child: Row(
                    children: <Widget>[
                      Text(
                        entry.key,
                        style: AnjuTypography.mono(
                          size: 12,
                          color: tokens.accent,
                          weight: FontWeight.w600,
                        ),
                      ),
                      const SizedBox(width: 10),
                      Expanded(
                        child: Divider(height: 1, thickness: 1, color: tokens.borderHairline),
                      ),
                    ],
                  ),
                ),
                for (final app in entry.value) _AppListRow(app: app),
              ],
            ],
          ),
        ),
      ),
    );
  }

  static String _sectionKey(String name) {
    final trimmed = name.trim();
    if (trimmed.isEmpty) {
      return '#';
    }
    final first = trimmed[0].toUpperCase();
    final isAsciiAlpha = first.codeUnitAt(0) >= 65 && first.codeUnitAt(0) <= 90;
    return isAsciiAlpha ? first : '#';
  }
}

class _AppListRow extends ConsumerWidget {
  const _AppListRow({required this.app});

  final DesktopAppEntry app;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final subtitle = app.genericName ?? app.comment;

    return HoverSurfaceButton(
      key: ValueKey<String>('all-apps-row-${app.id}'),
      height: 44,
      padding: const EdgeInsets.symmetric(horizontal: 10),
      borderRadius: BorderRadius.circular(5),
      onTap: () => ref.read(appsStateProvider.notifier).launchApp(app.id),
      onSecondaryTapDown: (details) => _showAppMenu(ref, details.globalPosition),
      child: Row(
        children: <Widget>[
          AppIconView(
            appId: app.id,
            label: app.name,
            iconPath: app.iconPath,
            size: 24,
            borderRadius: 5,
          ),
          const SizedBox(width: 12),
          Expanded(
            child: Column(
              mainAxisAlignment: MainAxisAlignment.center,
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Text(
                  app.name,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                        color: tokens.textPrimary,
                        fontWeight: FontWeight.w500,
                      ),
                ),
                if (subtitle != null && subtitle.isNotEmpty)
                  Text(
                    subtitle,
                    maxLines: 1,
                    overflow: TextOverflow.ellipsis,
                    style: Theme.of(context).textTheme.labelSmall?.copyWith(
                          color: tokens.textMuted,
                        ),
                  ),
              ],
            ),
          ),
        ],
      ),
    );
  }

  void _showAppMenu(WidgetRef ref, Offset position) {
    final configNotifier = ref.read(configStateProvider.notifier);
    final pinnedStart = configNotifier.isPinnedToStart(app.id);
    final pinnedTaskbar = configNotifier.isPinnedToTaskbar(app.id);

    ref.read(shellUiStateProvider.notifier).showContextMenu(
          AnjuContextMenuRequest(
            position: position,
            items: <AnjuMenuItem>[
              AnjuMenuItem(
                label: 'Open ${app.name}',
                icon: Icons.open_in_new_rounded,
                onSelected: () => ref.read(appsStateProvider.notifier).launchApp(app.id),
              ),
              AnjuMenuItem(
                label: pinnedStart ? 'Unpin from Start' : 'Pin to Start',
                icon: Icons.grid_view_rounded,
                onSelected: () {
                  if (pinnedStart) {
                    configNotifier.unpinFromStart(app.id);
                  } else {
                    configNotifier.pinToStart(app.id, customLabel: app.name);
                  }
                },
              ),
              AnjuMenuItem(
                label: pinnedTaskbar ? 'Unpin from Taskbar' : 'Pin to Taskbar',
                icon: Icons.push_pin_outlined,
                onSelected: () {
                  if (pinnedTaskbar) {
                    configNotifier.unpinFromTaskbar(app.id);
                  } else {
                    configNotifier.pinToTaskbar(app.id);
                  }
                },
              ),
            ],
          ),
        );
  }
}
