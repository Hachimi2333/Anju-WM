import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/workspace_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

class WorkspaceNotifier extends Notifier<WorkspaceSnapshot> {
  @override
  WorkspaceSnapshot build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return WorkspaceSnapshot.initial();
  }

  void _onEvent(CompositorEvent event) {
    if (event is WorkspacesChangedEvent) {
      state = event.snapshot;
    }
  }

  void switchWorkspace(int index) {
    if (index == state.activeIndex) {
      return;
    }
    unawaited(ref.read(compositorBridgeProvider).switchWorkspace(index));
  }
}

final NotifierProvider<WorkspaceNotifier, WorkspaceSnapshot> workspaceStateProvider =
    NotifierProvider<WorkspaceNotifier, WorkspaceSnapshot>(WorkspaceNotifier.new);
