import 'dart:async';

import 'package:anju_shell/bridge/compositor_bridge.dart';
import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/bridge/dto/workspace_dto.dart';

/// In-memory stateful [CompositorBridge] used by widget tests and standalone preview mode.
class FakeCompositorBridge implements CompositorBridge {
  FakeCompositorBridge({
    this.autoSimulate = true,
    AnjuConfig? initialConfig,
    List<WindowSnapshot>? initialWindows,
    List<DesktopAppEntry>? initialApps,
    AudioState? initialAudio,
    NetworkState? initialNetwork,
    List<NotificationItem>? initialNotifications,
    WorkspaceSnapshot? initialWorkspaces,
    ShellOverlayState? initialOverlay,
    AltTabState? initialAltTab,
  })  : _config = initialConfig ?? const AnjuConfig(),
        _windows = List<WindowSnapshot>.of(initialWindows ?? const <WindowSnapshot>[]),
        _apps = List<DesktopAppEntry>.of(initialApps ?? defaultDemoApps),
        _audio = initialAudio ?? const AudioState(),
        _network = initialNetwork ??
            const NetworkState(
              connected: true,
              kind: NetworkKind.ethernet,
              deviceName: 'ens33',
            ),
        _notifications =
            List<NotificationItem>.of(initialNotifications ?? const <NotificationItem>[]),
        _workspaces = initialWorkspaces ?? WorkspaceSnapshot.initial(),
        _overlay = initialOverlay ?? const ShellOverlayState(),
        _altTab = initialAltTab ?? const AltTabState();

  static const List<DesktopAppEntry> defaultDemoApps = <DesktopAppEntry>[
    DesktopAppEntry(
      id: 'org.gnome.Terminal',
      name: 'Terminal',
      genericName: 'Command Line',
      comment: 'Use the command line',
      exec: 'gnome-terminal',
      categories: <String>['System', 'TerminalEmulator'],
    ),
    DesktopAppEntry(
      id: 'firefox-esr',
      name: 'Firefox',
      genericName: 'Web Browser',
      comment: 'Browse the World Wide Web',
      exec: 'firefox-esr',
      categories: <String>['Network', 'WebBrowser'],
    ),
    DesktopAppEntry(
      id: 'org.gnome.Nautilus',
      name: 'Files',
      genericName: 'File Manager',
      comment: 'Access and organize files',
      exec: 'nautilus',
      categories: <String>['System', 'FileManager'],
    ),
    DesktopAppEntry(
      id: 'org.gnome.TextEditor',
      name: 'Text Editor',
      genericName: 'Editor',
      comment: 'Edit text files',
      exec: 'gnome-text-editor',
      categories: <String>['Utility', 'TextEditor'],
    ),
    DesktopAppEntry(
      id: 'org.gnome.Calculator',
      name: 'Calculator',
      genericName: 'Calculator',
      comment: 'Perform arithmetic or scientific calculations',
      exec: 'gnome-calculator',
      categories: <String>['Utility'],
    ),
  ];

  final bool autoSimulate;
  final List<Map<String, dynamic>> sentCommands = <Map<String, dynamic>>[];

  final StreamController<CompositorEvent> _controller =
      StreamController<CompositorEvent>.broadcast();

  AnjuConfig _config;
  List<WindowSnapshot> _windows;
  final List<DesktopAppEntry> _apps;
  AudioState _audio;
  NetworkState _network;
  final List<NotificationItem> _notifications;
  WorkspaceSnapshot _workspaces;
  ShellOverlayState _overlay;
  AltTabState _altTab;
  bool _started = false;
  bool _disposed = false;

  @override
  Stream<CompositorEvent> get events => _controller.stream;

  void emit(CompositorEvent event) {
    if (!_disposed && !_controller.isClosed) {
      _controller.add(event);
    }
  }

  void _record(String channel, Map<String, dynamic> payload) {
    sentCommands.add(<String, dynamic>{'channel': channel, ...payload});
  }

  @override
  void start() {
    if (_started || _disposed) {
      return;
    }
    _started = true;
    unawaited(requestInitialState());
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    unawaited(_controller.close());
  }

  @override
  Future<void> requestInitialState() async {
    _record(AnjuChannels.shell, const <String, dynamic>{'type': 'request_initial_state'});
    if (!autoSimulate) {
      return;
    }
    emit(ConfigChangedEvent(_config));
    emit(WorkspacesChangedEvent(_workspaces));
    emit(AppsChangedEvent(List<DesktopAppEntry>.unmodifiable(_apps)));
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
    emit(AudioChangedEvent(_audio));
    emit(NetworkChangedEvent(_network));
    emit(ShellOverlayChangedEvent(_overlay));
    emit(AltTabStateChangedEvent(_altTab));
    for (final item in _notifications) {
      emit(NotificationAddedEvent(item));
    }
  }

  @override
  Future<void> focusWindow(int windowId) async {
    _record(AnjuChannels.windows, <String, dynamic>{'type': 'focus_window', 'window_id': windowId});
    if (!autoSimulate) {
      return;
    }
    final targetIndex = _windows.indexWhere((w) => w.id == windowId);
    if (targetIndex == -1) {
      return;
    }
    final updated = <WindowSnapshot>[];
    WindowSnapshot? promoted;
    for (final w in _windows) {
      if (w.id == windowId) {
        promoted = w.copyWith(
          focused: true,
          state: w.state == WindowState.minimized ? WindowState.normal : w.state,
        );
      } else {
        updated.add(w.copyWith(focused: false));
      }
    }
    if (promoted != null) {
      updated.add(promoted);
    }
    _windows = updated;
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> closeWindow(int windowId) async {
    _record(AnjuChannels.windows, <String, dynamic>{'type': 'close_window', 'window_id': windowId});
    if (!autoSimulate) {
      return;
    }
    _windows = _windows.where((w) => w.id != windowId).toList();
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> minimizeWindow(int windowId) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{'type': 'minimize_window', 'window_id': windowId},
    );
    if (!autoSimulate) {
      return;
    }
    _windows = _windows
        .map(
          (w) => w.id == windowId ? w.copyWith(state: WindowState.minimized, focused: false) : w,
        )
        .toList();
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> maximizeWindow(int windowId) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{'type': 'maximize_window', 'window_id': windowId},
    );
    if (!autoSimulate) {
      return;
    }
    _windows = _windows
        .map((w) => w.id == windowId ? w.copyWith(state: WindowState.maximized) : w)
        .toList();
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> restoreWindow(int windowId) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{'type': 'restore_window', 'window_id': windowId},
    );
    if (!autoSimulate) {
      return;
    }
    _windows = _windows
        .map((w) => w.id == windowId ? w.copyWith(state: WindowState.normal, focused: true) : w)
        .toList();
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> snapWindow(int windowId, SnapZone zone) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{'type': 'snap_window', 'window_id': windowId, 'zone': zone.wireValue},
    );
  }

  @override
  Future<void> setWindowRect(int windowId, WindowRect rect) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{'type': 'set_window_rect', 'window_id': windowId, 'rect': rect.toJson()},
    );
  }

  @override
  Future<void> moveWindowToWorkspace(int windowId, int workspace) async {
    _record(
      AnjuChannels.windows,
      <String, dynamic>{
        'type': 'move_window_to_workspace',
        'window_id': windowId,
        'workspace': workspace,
      },
    );
  }

  @override
  Future<void> beginMove(int windowId, double pointerX, double pointerY) async {
    _record(AnjuChannels.input, <String, dynamic>{
      'type': 'begin_move',
      'window_id': windowId,
      'pointer_x': pointerX,
      'pointer_y': pointerY,
    });
  }

  @override
  Future<void> updateMove(int windowId, double pointerX, double pointerY) async {
    _record(AnjuChannels.input, <String, dynamic>{
      'type': 'update_move',
      'window_id': windowId,
      'pointer_x': pointerX,
      'pointer_y': pointerY,
    });
  }

  @override
  Future<void> endMove(int windowId) async {
    _record(AnjuChannels.input, <String, dynamic>{'type': 'end_move', 'window_id': windowId});
  }

  @override
  Future<void> beginResize(int windowId, ResizeEdge edge, double pointerX, double pointerY) async {
    _record(AnjuChannels.input, <String, dynamic>{
      'type': 'begin_resize',
      'window_id': windowId,
      'edge': edge.wireValue,
      'pointer_x': pointerX,
      'pointer_y': pointerY,
    });
  }

  @override
  Future<void> updateResize(int windowId, double pointerX, double pointerY) async {
    _record(AnjuChannels.input, <String, dynamic>{
      'type': 'update_resize',
      'window_id': windowId,
      'pointer_x': pointerX,
      'pointer_y': pointerY,
    });
  }

  @override
  Future<void> endResize(int windowId) async {
    _record(AnjuChannels.input, <String, dynamic>{'type': 'end_resize', 'window_id': windowId});
  }

  @override
  Future<void> switchWorkspace(int index) async {
    _record(AnjuChannels.shell, <String, dynamic>{'type': 'switch_workspace', 'index': index});
    if (!autoSimulate) {
      return;
    }
    _workspaces = WorkspaceSnapshot(
      activeIndex: index,
      workspaces: _workspaces.workspaces
          .map((w) => w.copyWith(active: w.index == index))
          .toList(growable: false),
    );
    emit(WorkspacesChangedEvent(_workspaces));
  }

  @override
  Future<void> toggleStartScreen() async {
    _record(AnjuChannels.shell, const <String, dynamic>{'type': 'toggle_start_screen'});
    if (!autoSimulate) {
      return;
    }
    final nextOpen = !_overlay.startScreenOpen;
    _overlay = _overlay.copyWith(
      startScreenOpen: nextOpen,
      actionCenterOpen: !nextOpen && _overlay.actionCenterOpen,
      taskViewOpen: !nextOpen && _overlay.taskViewOpen,
    );
    emit(ShellOverlayChangedEvent(_overlay));
  }

  @override
  Future<void> toggleActionCenter() async {
    _record(AnjuChannels.shell, const <String, dynamic>{'type': 'toggle_action_center'});
    if (!autoSimulate) {
      return;
    }
    final nextOpen = !_overlay.actionCenterOpen;
    _overlay = _overlay.copyWith(
      actionCenterOpen: nextOpen,
      startScreenOpen: !nextOpen && _overlay.startScreenOpen,
      taskViewOpen: !nextOpen && _overlay.taskViewOpen,
    );
    emit(ShellOverlayChangedEvent(_overlay));
  }

  @override
  Future<void> toggleTaskView() async {
    _record(AnjuChannels.shell, const <String, dynamic>{'type': 'toggle_task_view'});
    if (!autoSimulate) {
      return;
    }
    final nextOpen = !_overlay.taskViewOpen;
    _overlay = _overlay.copyWith(
      taskViewOpen: nextOpen,
      startScreenOpen: !nextOpen && _overlay.startScreenOpen,
      actionCenterOpen: !nextOpen && _overlay.actionCenterOpen,
    );
    emit(ShellOverlayChangedEvent(_overlay));
  }

  @override
  Future<void> showDesktop() async {
    _record(AnjuChannels.shell, const <String, dynamic>{'type': 'show_desktop'});
    if (!autoSimulate) {
      return;
    }
    _overlay = _overlay.copyWith(
      startScreenOpen: false,
      actionCenterOpen: false,
      taskViewOpen: false,
    );
    emit(ShellOverlayChangedEvent(_overlay));
    _windows =
        _windows.map((w) => w.copyWith(state: WindowState.minimized, focused: false)).toList();
    emit(WindowsChangedEvent(List<WindowSnapshot>.unmodifiable(_windows)));
  }

  @override
  Future<void> setOverlayState(ShellOverlayState state) async {
    _record(
      AnjuChannels.shell,
      <String, dynamic>{'type': 'set_overlay_state', 'state': state.toJson()},
    );
    if (!autoSimulate) {
      return;
    }
    _overlay = state;
    emit(ShellOverlayChangedEvent(_overlay));
  }

  @override
  Future<void> selectAltTabWindow(int windowId) async {
    _record(
      AnjuChannels.shell,
      <String, dynamic>{'type': 'select_alt_tab_window', 'window_id': windowId},
    );
    if (!autoSimulate) {
      return;
    }
    _altTab = const AltTabState();
    emit(AltTabStateChangedEvent(_altTab));
    await focusWindow(windowId);
  }

  @override
  Future<void> launchApp(String appId) async {
    _record(AnjuChannels.apps, <String, dynamic>{'type': 'launch_app', 'app_id': appId});
  }

  @override
  Future<void> launchCommand(String command) async {
    _record(AnjuChannels.apps, <String, dynamic>{'type': 'launch_command', 'command': command});
  }

  @override
  Future<void> refreshApps() async {
    _record(AnjuChannels.apps, const <String, dynamic>{'type': 'refresh_apps'});
  }

  @override
  Future<void> setVolume(double volume) async {
    _record(AnjuChannels.system, <String, dynamic>{'type': 'set_volume', 'volume': volume});
    if (!autoSimulate) {
      return;
    }
    _audio = _audio.copyWith(volume: volume.clamp(0.0, 1.5), muted: false);
    emit(AudioChangedEvent(_audio));
  }

  @override
  Future<void> toggleMute() async {
    _record(AnjuChannels.system, const <String, dynamic>{'type': 'toggle_mute'});
    if (!autoSimulate) {
      return;
    }
    _audio = _audio.copyWith(muted: !_audio.muted);
    emit(AudioChangedEvent(_audio));
  }

  @override
  Future<void> toggleNetwork({required bool enabled}) async {
    _record(AnjuChannels.system, <String, dynamic>{'type': 'toggle_network', 'enabled': enabled});
    if (!autoSimulate) {
      return;
    }
    _network = _network.copyWith(
      enabled: enabled,
      connected: enabled,
      kind: enabled ? NetworkKind.ethernet : NetworkKind.disconnected,
    );
    emit(NetworkChangedEvent(_network));
  }

  @override
  Future<void> dismissNotification(int id) async {
    _record(AnjuChannels.system, <String, dynamic>{'type': 'dismiss_notification', 'id': id});
    if (!autoSimulate) {
      return;
    }
    _notifications.removeWhere((n) => n.id == id);
    emit(NotificationClosedEvent(id));
  }

  @override
  Future<void> clearNotifications() async {
    _record(AnjuChannels.system, const <String, dynamic>{'type': 'clear_notifications'});
    if (!autoSimulate) {
      return;
    }
    final ids = _notifications.map((n) => n.id).toList();
    _notifications.clear();
    for (final id in ids) {
      emit(NotificationClosedEvent(id));
    }
  }

  @override
  Future<void> powerAction(PowerAction action) async {
    _record(
      AnjuChannels.system,
      <String, dynamic>{'type': 'power_action', 'action': action.wireValue},
    );
  }

  @override
  Future<void> setThemeMode(AnjuThemeMode mode) async {
    _record(
      AnjuChannels.config,
      <String, dynamic>{'type': 'set_theme_mode', 'mode': mode.wireValue},
    );
    if (!autoSimulate) {
      return;
    }
    _config = _config.copyWith(themeMode: mode);
    emit(ConfigChangedEvent(_config));
  }

  @override
  Future<void> updateConfig(AnjuConfig config) async {
    _record(
      AnjuChannels.config,
      <String, dynamic>{'type': 'update_config', 'config': config.toJson()},
    );
    if (!autoSimulate) {
      return;
    }
    _config = config;
    emit(ConfigChangedEvent(_config));
  }
}
