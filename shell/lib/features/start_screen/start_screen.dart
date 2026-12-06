import 'dart:async';

import 'package:anju_shell/features/start_screen/all_apps_list.dart';
import 'package:anju_shell/features/start_screen/left_nav_rail.dart';
import 'package:anju_shell/features/start_screen/start_search_bar.dart';
import 'package:anju_shell/features/start_screen/tile_grid.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:flutter/services.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Full-Screen Windows 10 Tile-Grid Start Screen overlay sitting flush above the taskbar.
class StartScreen extends ConsumerStatefulWidget {
  const StartScreen({super.key});

  @override
  ConsumerState<StartScreen> createState() => _StartScreenState();
}

class _StartScreenState extends ConsumerState<StartScreen> with SingleTickerProviderStateMixin {
  late final AnimationController _controller;
  late final Animation<double> _fade;
  late final Animation<double> _scale;

  @override
  void initState() {
    super.initState();
    _controller = AnimationController(
      vsync: this,
      duration: AnjuMotion.panel,
      reverseDuration: AnjuMotion.standard,
    );
    _fade = CurvedAnimation(
      parent: _controller,
      curve: AnjuMotion.decelerate,
      reverseCurve: AnjuMotion.exit,
    );
    _scale = Tween<double>(begin: 0.98, end: 1).animate(_fade);

    if (ref.read(shellUiStateProvider).overlay.startScreenOpen) {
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
      shellUiStateProvider.select((s) => s.overlay.startScreenOpen),
      (_, isOpen) {
        if (isOpen) {
          unawaited(_controller.forward());
        } else {
          unawaited(_controller.reverse());
        }
      },
    );

    final isOpen = ref.watch(shellUiStateProvider.select((s) => s.overlay.startScreenOpen));
    final tokens = context.anju;
    final uiState = ref.watch(shellUiStateProvider);
    final allApps = ref.watch(appsStateProvider);
    final query = uiState.startSearchQuery.trim();
    final filteredApps = query.isEmpty
        ? allApps
        : allApps.where((app) => app.matchesQuery(query)).toList(growable: false);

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
                  ref.read(shellUiStateProvider.notifier).closeStartScreen();
                },
              },
              child: FadeTransition(
                opacity: _fade,
                child: ColoredBox(
                  key: const ValueKey<String>('anju-start-screen'),
                  color: tokens.scrim,
                  child: ScaleTransition(
                    scale: _scale,
                    child: child,
                  ),
                ),
              ),
            ),
          ),
        );
      },
      child: Row(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          const LeftNavRail(),
          Expanded(
            child: GestureDetector(
              behavior: HitTestBehavior.translucent,
              onTap: () => ref.read(shellUiStateProvider.notifier).closeStartScreen(),
              child: Padding(
                padding: const EdgeInsets.fromLTRB(48, 32, 48, 0),
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.stretch,
                  children: <Widget>[
                    StartSearchBar(
                      onSubmit: () {
                        if (filteredApps.isNotEmpty) {
                          ref.read(appsStateProvider.notifier).launchApp(filteredApps.first.id);
                        }
                      },
                    ),
                    Expanded(
                      child: query.isNotEmpty
                          ? AllAppsList(
                              appsOverride: filteredApps,
                              emptyMessage: 'No matches for "$query"',
                            )
                          : (uiState.startNavTab == StartNavTab.pinned
                              ? const TileGrid()
                              : const AllAppsList()),
                    ),
                  ],
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
