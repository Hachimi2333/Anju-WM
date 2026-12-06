import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

class ConfigNotifier extends Notifier<AnjuConfig> {
  @override
  AnjuConfig build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return const AnjuConfig();
  }

  void _onEvent(CompositorEvent event) {
    if (event is ConfigChangedEvent) {
      state = event.config;
    }
  }

  void setThemeMode(AnjuThemeMode mode) {
    if (state.themeMode == mode) {
      return;
    }
    state = state.copyWith(themeMode: mode);
    unawaited(ref.read(compositorBridgeProvider).setThemeMode(mode));
  }

  void toggleThemeMode() {
    setThemeMode(state.themeMode.toggled);
  }

  void toggleTaskbarItemStyle() {
    final next = state.taskbarItemStyle == TaskbarItemStyle.compact
        ? TaskbarItemStyle.wide
        : TaskbarItemStyle.compact;
    _commit(state.copyWith(taskbarItemStyle: next));
  }

  bool isPinnedToTaskbar(String appId) => state.pinnedApps.contains(appId);

  void pinToTaskbar(String appId) {
    if (state.pinnedApps.contains(appId)) {
      return;
    }
    _commit(state.copyWith(pinnedApps: <String>[...state.pinnedApps, appId]));
  }

  void unpinFromTaskbar(String appId) {
    if (!state.pinnedApps.contains(appId)) {
      return;
    }
    _commit(
      state.copyWith(
        pinnedApps: state.pinnedApps.where((id) => id != appId).toList(growable: false),
      ),
    );
  }

  bool isPinnedToStart(String appId) {
    return state.startTileGroups.any((g) => g.items.any((i) => i.appId == appId));
  }

  void pinToStart(String appId, {TileSize size = TileSize.medium, String? customLabel}) {
    if (isPinnedToStart(appId)) {
      return;
    }
    final newItem = StartTileItem(appId: appId, size: size, customLabel: customLabel);
    if (state.startTileGroups.isEmpty) {
      _commit(
        state.copyWith(
          startTileGroups: <StartTileGroup>[
            StartTileGroup(title: 'Pinned', items: <StartTileItem>[newItem]),
          ],
        ),
      );
      return;
    }

    final updated = List<StartTileGroup>.of(state.startTileGroups);
    final target = updated.last;
    updated[updated.length - 1] = target.copyWith(
      items: <StartTileItem>[...target.items, newItem],
    );
    _commit(state.copyWith(startTileGroups: updated));
  }

  void unpinFromStart(String appId) {
    final updated = <StartTileGroup>[];
    for (final group in state.startTileGroups) {
      final filtered = group.items.where((i) => i.appId != appId).toList(growable: false);
      if (filtered.isNotEmpty) {
        updated.add(group.copyWith(items: filtered));
      }
    }
    _commit(state.copyWith(startTileGroups: updated));
  }

  void resizeStartTile(String appId, TileSize size) {
    final updated = state.startTileGroups
        .map(
          (group) => group.copyWith(
            items: group.items
                .map((item) => item.appId == appId ? item.copyWith(size: size) : item)
                .toList(growable: false),
          ),
        )
        .toList(growable: false);
    _commit(state.copyWith(startTileGroups: updated));
  }

  void _commit(AnjuConfig next) {
    state = next;
    unawaited(ref.read(compositorBridgeProvider).updateConfig(next));
  }
}

final NotifierProvider<ConfigNotifier, AnjuConfig> configStateProvider =
    NotifierProvider<ConfigNotifier, AnjuConfig>(ConfigNotifier.new);
