import 'dart:async';
import 'dart:convert';

import 'package:anju_shell/bridge/compositor_bridge.dart';
import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter/services.dart';

/// Production [CompositorBridge] backed by Flutter `BasicMessageChannel<String>`
/// using [StringCodec] with UTF-8 JSON payloads matching `crates/anju-protocol`.
class ChannelCompositorBridge implements CompositorBridge {
  ChannelCompositorBridge({BinaryMessenger? binaryMessenger})
      : _channels = <String, BasicMessageChannel<String>>{
          for (final name in AnjuChannels.all)
            name: BasicMessageChannel<String>(
              name,
              const StringCodec(),
              binaryMessenger: binaryMessenger,
            ),
        };

  final Map<String, BasicMessageChannel<String>> _channels;
  final StreamController<CompositorEvent> _controller =
      StreamController<CompositorEvent>.broadcast();

  bool _started = false;
  bool _disposed = false;

  @override
  Stream<CompositorEvent> get events => _controller.stream;

  @override
  void start() {
    if (_started || _disposed) {
      return;
    }
    _started = true;
    for (final entry in _channels.entries) {
      entry.value.setMessageHandler((String? message) async {
        _handleIncomingMessage(entry.key, message);
        return '';
      });
    }
    unawaited(requestInitialState());
  }

  void _handleIncomingMessage(String channelName, String? rawMessage) {
    if (_disposed || rawMessage == null || rawMessage.isEmpty) {
      return;
    }
    try {
      final decoded = jsonDecode(rawMessage);
      if (decoded is! Map<String, dynamic>) {
        debugPrint('anju-shell: ignoring non-object JSON on $channelName');
        return;
      }
      final event = CompositorEvent.fromJson(decoded);
      if (event != null && !_controller.isClosed) {
        _controller.add(event);
      } else {
        debugPrint('anju-shell: unknown event on $channelName: ${decoded['type']}');
      }
    } on FormatException catch (err) {
      debugPrint('anju-shell: malformed JSON on $channelName: $err');
    }
  }

  Future<void> _send(String channelName, Map<String, dynamic> payload) async {
    if (_disposed) {
      return;
    }
    final channel = _channels[channelName];
    if (channel == null) {
      return;
    }
    try {
      await channel.send(jsonEncode(payload));
    } on MissingPluginException {
      // Safe when running outside the embedded Rust engine during preview/dev.
    } on PlatformException catch (err) {
      debugPrint('anju-shell: channel $channelName error: $err');
    }
  }

  @override
  void dispose() {
    if (_disposed) {
      return;
    }
    _disposed = true;
    for (final channel in _channels.values) {
      channel.setMessageHandler(null);
    }
    unawaited(_controller.close());
  }

  @override
  Future<void> focusWindow(int windowId) => _send(
        AnjuChannels.windows,
        <String, dynamic>{'type': 'focus_window', 'window_id': windowId},
      );

  @override
  Future<void> closeWindow(int windowId) => _send(
        AnjuChannels.windows,
        <String, dynamic>{'type': 'close_window', 'window_id': windowId},
      );

  @override
  Future<void> minimizeWindow(int windowId) => _send(
        AnjuChannels.windows,
        <String, dynamic>{'type': 'minimize_window', 'window_id': windowId},
      );

  @override
  Future<void> maximizeWindow(int windowId) => _send(
        AnjuChannels.windows,
        <String, dynamic>{'type': 'maximize_window', 'window_id': windowId},
      );

  @override
  Future<void> restoreWindow(int windowId) => _send(
        AnjuChannels.windows,
        <String, dynamic>{'type': 'restore_window', 'window_id': windowId},
      );

  @override
  Future<void> snapWindow(int windowId, SnapZone zone) => _send(
        AnjuChannels.windows,
        <String, dynamic>{
          'type': 'snap_window',
          'window_id': windowId,
          'zone': zone.wireValue,
        },
      );

  @override
  Future<void> setWindowRect(int windowId, WindowRect rect) => _send(
        AnjuChannels.windows,
        <String, dynamic>{
          'type': 'set_window_rect',
          'window_id': windowId,
          'rect': rect.toJson(),
        },
      );

  @override
  Future<void> moveWindowToWorkspace(int windowId, int workspace) => _send(
        AnjuChannels.windows,
        <String, dynamic>{
          'type': 'move_window_to_workspace',
          'window_id': windowId,
          'workspace': workspace,
        },
      );

  @override
  Future<void> beginMove(int windowId, double pointerX, double pointerY) => _send(
        AnjuChannels.input,
        <String, dynamic>{
          'type': 'begin_move',
          'window_id': windowId,
          'pointer_x': pointerX,
          'pointer_y': pointerY,
        },
      );

  @override
  Future<void> updateMove(int windowId, double pointerX, double pointerY) => _send(
        AnjuChannels.input,
        <String, dynamic>{
          'type': 'update_move',
          'window_id': windowId,
          'pointer_x': pointerX,
          'pointer_y': pointerY,
        },
      );

  @override
  Future<void> endMove(int windowId) => _send(
        AnjuChannels.input,
        <String, dynamic>{'type': 'end_move', 'window_id': windowId},
      );

  @override
  Future<void> beginResize(int windowId, ResizeEdge edge, double pointerX, double pointerY) =>
      _send(
        AnjuChannels.input,
        <String, dynamic>{
          'type': 'begin_resize',
          'window_id': windowId,
          'edge': edge.wireValue,
          'pointer_x': pointerX,
          'pointer_y': pointerY,
        },
      );

  @override
  Future<void> updateResize(int windowId, double pointerX, double pointerY) => _send(
        AnjuChannels.input,
        <String, dynamic>{
          'type': 'update_resize',
          'window_id': windowId,
          'pointer_x': pointerX,
          'pointer_y': pointerY,
        },
      );

  @override
  Future<void> endResize(int windowId) => _send(
        AnjuChannels.input,
        <String, dynamic>{'type': 'end_resize', 'window_id': windowId},
      );

  @override
  Future<void> switchWorkspace(int index) => _send(
        AnjuChannels.shell,
        <String, dynamic>{'type': 'switch_workspace', 'index': index},
      );

  @override
  Future<void> toggleStartScreen() => _send(
        AnjuChannels.shell,
        const <String, dynamic>{'type': 'toggle_start_screen'},
      );

  @override
  Future<void> toggleActionCenter() => _send(
        AnjuChannels.shell,
        const <String, dynamic>{'type': 'toggle_action_center'},
      );

  @override
  Future<void> toggleTaskView() => _send(
        AnjuChannels.shell,
        const <String, dynamic>{'type': 'toggle_task_view'},
      );

  @override
  Future<void> showDesktop() => _send(
        AnjuChannels.shell,
        const <String, dynamic>{'type': 'show_desktop'},
      );

  @override
  Future<void> setOverlayState(ShellOverlayState state) => _send(
        AnjuChannels.shell,
        <String, dynamic>{'type': 'set_overlay_state', 'state': state.toJson()},
      );

  @override
  Future<void> selectAltTabWindow(int windowId) => _send(
        AnjuChannels.shell,
        <String, dynamic>{'type': 'select_alt_tab_window', 'window_id': windowId},
      );

  @override
  Future<void> requestInitialState() => _send(
        AnjuChannels.shell,
        const <String, dynamic>{'type': 'request_initial_state'},
      );

  @override
  Future<void> launchApp(String appId) => _send(
        AnjuChannels.apps,
        <String, dynamic>{'type': 'launch_app', 'app_id': appId},
      );

  @override
  Future<void> launchCommand(String command) => _send(
        AnjuChannels.apps,
        <String, dynamic>{'type': 'launch_command', 'command': command},
      );

  @override
  Future<void> refreshApps() => _send(
        AnjuChannels.apps,
        const <String, dynamic>{'type': 'refresh_apps'},
      );

  @override
  Future<void> setVolume(double volume) => _send(
        AnjuChannels.system,
        <String, dynamic>{'type': 'set_volume', 'volume': volume},
      );

  @override
  Future<void> toggleMute() => _send(
        AnjuChannels.system,
        const <String, dynamic>{'type': 'toggle_mute'},
      );

  @override
  Future<void> toggleNetwork({required bool enabled}) => _send(
        AnjuChannels.system,
        <String, dynamic>{'type': 'toggle_network', 'enabled': enabled},
      );

  @override
  Future<void> dismissNotification(int id) => _send(
        AnjuChannels.system,
        <String, dynamic>{'type': 'dismiss_notification', 'id': id},
      );

  @override
  Future<void> clearNotifications() => _send(
        AnjuChannels.system,
        const <String, dynamic>{'type': 'clear_notifications'},
      );

  @override
  Future<void> powerAction(PowerAction action) => _send(
        AnjuChannels.system,
        <String, dynamic>{'type': 'power_action', 'action': action.wireValue},
      );

  @override
  Future<void> setThemeMode(AnjuThemeMode mode) => _send(
        AnjuChannels.config,
        <String, dynamic>{'type': 'set_theme_mode', 'mode': mode.wireValue},
      );

  @override
  Future<void> updateConfig(AnjuConfig config) => _send(
        AnjuChannels.config,
        <String, dynamic>{'type': 'update_config', 'config': config.toJson()},
      );
}
