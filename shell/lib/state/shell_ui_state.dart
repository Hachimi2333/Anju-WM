import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Active navigation pane in the Full-Screen Start Screen left rail.
enum StartNavTab {
  pinned,
  allApps,
}

/// Interactive shell overlay, Alt+Tab, Start Screen navigation, and context menu state.
@immutable
class ShellUiState {
  const ShellUiState({
    this.overlay = const ShellOverlayState(),
    this.altTab = const AltTabState(),
    this.output = const OutputInfo(),
    this.startNavTab = StartNavTab.pinned,
    this.startSearchQuery = '',
    this.contextMenu,
  });

  final ShellOverlayState overlay;
  final AltTabState altTab;
  final OutputInfo output;
  final StartNavTab startNavTab;
  final String startSearchQuery;
  final AnjuContextMenuRequest? contextMenu;

  ShellUiState copyWith({
    ShellOverlayState? overlay,
    AltTabState? altTab,
    OutputInfo? output,
    StartNavTab? startNavTab,
    String? startSearchQuery,
    AnjuContextMenuRequest? contextMenu,
    bool clearContextMenu = false,
  }) {
    return ShellUiState(
      overlay: overlay ?? this.overlay,
      altTab: altTab ?? this.altTab,
      output: output ?? this.output,
      startNavTab: startNavTab ?? this.startNavTab,
      startSearchQuery: startSearchQuery ?? this.startSearchQuery,
      contextMenu: clearContextMenu ? null : (contextMenu ?? this.contextMenu),
    );
  }
}

class ShellUiNotifier extends Notifier<ShellUiState> {
  @override
  ShellUiState build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return const ShellUiState();
  }

  void _onEvent(CompositorEvent event) {
    switch (event) {
      case ShellOverlayChangedEvent(:final state):
        final closedStart = this.state.overlay.startScreenOpen && !state.startScreenOpen;
        this.state = this.state.copyWith(
              overlay: state,
              startSearchQuery: closedStart ? '' : this.state.startSearchQuery,
              clearContextMenu: true,
            );
      case AltTabStateChangedEvent(:final state):
        this.state = this.state.copyWith(altTab: state, clearContextMenu: true);
      case OutputChangedEvent(:final output):
        state = state.copyWith(output: output);
      default:
        break;
    }
  }

  void _pushOverlay(ShellOverlayState next, {bool resetSearch = false}) {
    state = state.copyWith(
      overlay: next,
      startSearchQuery: resetSearch ? '' : state.startSearchQuery,
      clearContextMenu: true,
    );
    unawaited(ref.read(compositorBridgeProvider).setOverlayState(next));
  }

  void toggleStartScreen() {
    final open = !state.overlay.startScreenOpen;
    _pushOverlay(
      state.overlay.copyWith(
        startScreenOpen: open,
        actionCenterOpen: !open && state.overlay.actionCenterOpen,
        taskViewOpen: !open && state.overlay.taskViewOpen,
      ),
      resetSearch: !open,
    );
  }

  void closeStartScreen() {
    if (!state.overlay.startScreenOpen) {
      return;
    }
    _pushOverlay(
      state.overlay.copyWith(startScreenOpen: false),
      resetSearch: true,
    );
  }

  void toggleActionCenter() {
    final open = !state.overlay.actionCenterOpen;
    _pushOverlay(
      state.overlay.copyWith(
        actionCenterOpen: open,
        startScreenOpen: !open && state.overlay.startScreenOpen,
        taskViewOpen: !open && state.overlay.taskViewOpen,
      ),
      resetSearch: open,
    );
  }

  void closeActionCenter() {
    if (!state.overlay.actionCenterOpen) {
      return;
    }
    _pushOverlay(state.overlay.copyWith(actionCenterOpen: false));
  }

  void toggleTaskView() {
    final open = !state.overlay.taskViewOpen;
    _pushOverlay(
      state.overlay.copyWith(
        taskViewOpen: open,
        startScreenOpen: !open && state.overlay.startScreenOpen,
        actionCenterOpen: !open && state.overlay.actionCenterOpen,
      ),
      resetSearch: open,
    );
  }

  void closeAllOverlays() {
    if (!state.overlay.hasAnyModalOpen && state.contextMenu == null) {
      return;
    }
    _pushOverlay(
      state.overlay.copyWith(
        startScreenOpen: false,
        actionCenterOpen: false,
        taskViewOpen: false,
      ),
      resetSearch: true,
    );
  }

  void toggleDoNotDisturb() {
    _pushOverlay(
      state.overlay.copyWith(doNotDisturb: !state.overlay.doNotDisturb),
    );
  }

  void showDesktop() {
    closeAllOverlays();
    unawaited(ref.read(compositorBridgeProvider).showDesktop());
  }

  void selectAltTabWindow(int windowId) {
    state = state.copyWith(altTab: const AltTabState());
    unawaited(ref.read(compositorBridgeProvider).selectAltTabWindow(windowId));
  }

  void setStartNavTab(StartNavTab tab) {
    if (state.startNavTab == tab) {
      return;
    }
    state = state.copyWith(startNavTab: tab);
  }

  void setStartSearchQuery(String query) {
    if (state.startSearchQuery == query) {
      return;
    }
    state = state.copyWith(startSearchQuery: query);
  }

  void showContextMenu(AnjuContextMenuRequest request) {
    state = state.copyWith(contextMenu: request);
  }

  void dismissContextMenu() {
    if (state.contextMenu == null) {
      return;
    }
    state = state.copyWith(clearContextMenu: true);
  }
}

final NotifierProvider<ShellUiNotifier, ShellUiState> shellUiStateProvider =
    NotifierProvider<ShellUiNotifier, ShellUiState>(ShellUiNotifier.new);
