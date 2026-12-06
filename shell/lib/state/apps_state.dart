import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

class AppsNotifier extends Notifier<List<DesktopAppEntry>> {
  @override
  List<DesktopAppEntry> build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return const <DesktopAppEntry>[];
  }

  void _onEvent(CompositorEvent event) {
    if (event is AppsChangedEvent) {
      final sorted = List<DesktopAppEntry>.of(event.apps)
        ..sort((a, b) => a.name.toLowerCase().compareTo(b.name.toLowerCase()));
      state = List<DesktopAppEntry>.unmodifiable(sorted);
    }
  }

  DesktopAppEntry? findById(String appId) {
    final lower = appId.toLowerCase();
    for (final app in state) {
      if (app.id == appId || app.id.toLowerCase() == lower) {
        return app;
      }
    }
    return null;
  }

  void launchApp(String appId) {
    ref.read(shellUiStateProvider.notifier).closeAllOverlays();
    unawaited(ref.read(compositorBridgeProvider).launchApp(appId));
  }

  void launchCommand(String command) {
    ref.read(shellUiStateProvider.notifier).closeAllOverlays();
    unawaited(ref.read(compositorBridgeProvider).launchCommand(command));
  }

  void refresh() {
    unawaited(ref.read(compositorBridgeProvider).refreshApps());
  }
}

final NotifierProvider<AppsNotifier, List<DesktopAppEntry>> appsStateProvider =
    NotifierProvider<AppsNotifier, List<DesktopAppEntry>>(AppsNotifier.new);
