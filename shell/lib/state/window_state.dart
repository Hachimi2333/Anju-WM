import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:anju_shell/state/workspace_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Consolidated windowing state pushed from the Wayland compositor.
@immutable
class WindowLayerState {
  const WindowLayerState({
    this.windows = const <WindowSnapshot>[],
    this.popups = const <PopupSnapshot>[],
    this.snapPreview = const SnapPreviewState(),
  });

  final List<WindowSnapshot> windows;
  final List<PopupSnapshot> popups;
  final SnapPreviewState snapPreview;

  WindowLayerState copyWith({
    List<WindowSnapshot>? windows,
    List<PopupSnapshot>? popups,
    SnapPreviewState? snapPreview,
  }) {
    return WindowLayerState(
      windows: windows ?? this.windows,
      popups: popups ?? this.popups,
      snapPreview: snapPreview ?? this.snapPreview,
    );
  }

  WindowSnapshot? findById(int id) {
    for (final w in windows) {
      if (w.id == id) {
        return w;
      }
    }
    return null;
  }
}

class WindowStateNotifier extends Notifier<WindowLayerState> {
  @override
  WindowLayerState build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return const WindowLayerState();
  }

  void _onEvent(CompositorEvent event) {
    switch (event) {
      case WindowsChangedEvent(:final windows):
        state = state.copyWith(windows: windows);
      case PopupsChangedEvent(:final popups):
        state = state.copyWith(popups: popups);
      case SnapPreviewChangedEvent(:final preview):
        state = state.copyWith(snapPreview: preview);
      default:
        break;
    }
  }

  void focus(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).focusWindow(windowId));
  }

  void close(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).closeWindow(windowId));
  }

  void minimize(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).minimizeWindow(windowId));
  }

  void maximize(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).maximizeWindow(windowId));
  }

  void restore(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).restoreWindow(windowId));
  }

  void toggleMaximize(WindowSnapshot window) {
    if (window.isMaximized) {
      restore(window.id);
    } else {
      maximize(window.id);
    }
  }

  void snap(int windowId, SnapZone zone) {
    unawaited(ref.read(compositorBridgeProvider).snapWindow(windowId, zone));
  }

  void moveToWorkspace(int windowId, int workspace) {
    unawaited(ref.read(compositorBridgeProvider).moveWindowToWorkspace(windowId, workspace));
  }

  void beginMove(int windowId, double x, double y) {
    unawaited(ref.read(compositorBridgeProvider).beginMove(windowId, x, y));
  }

  void updateMove(int windowId, double x, double y) {
    unawaited(ref.read(compositorBridgeProvider).updateMove(windowId, x, y));
  }

  void endMove(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).endMove(windowId));
  }

  void beginResize(int windowId, ResizeEdge edge, double x, double y) {
    unawaited(ref.read(compositorBridgeProvider).beginResize(windowId, edge, x, y));
  }

  void updateResize(int windowId, double x, double y) {
    unawaited(ref.read(compositorBridgeProvider).updateResize(windowId, x, y));
  }

  void endResize(int windowId) {
    unawaited(ref.read(compositorBridgeProvider).endResize(windowId));
  }
}

final NotifierProvider<WindowStateNotifier, WindowLayerState> windowStateProvider =
    NotifierProvider<WindowStateNotifier, WindowLayerState>(WindowStateNotifier.new);

/// Windows belonging to the active virtual desktop, preserving compositor Z-order.
final Provider<List<WindowSnapshot>> activeWorkspaceWindowsProvider =
    Provider<List<WindowSnapshot>>((ref) {
  final activeWorkspace = ref.watch(workspaceStateProvider.select((s) => s.activeIndex));
  final windows = ref.watch(windowStateProvider.select((s) => s.windows));
  return windows.where((w) => w.workspace == activeWorkspace).toList(growable: false);
});

/// Non-minimized windows on the active virtual desktop ready to render in Z-order.
final Provider<List<WindowSnapshot>> visibleWorkspaceWindowsProvider =
    Provider<List<WindowSnapshot>>((ref) {
  final windows = ref.watch(activeWorkspaceWindowsProvider);
  return windows.where((w) => !w.isMinimized).toList(growable: false);
});
