import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/bridge/dto/workspace_dto.dart';
import 'package:flutter/foundation.dart';

/// Canonical Platform Channel names shared with `crates/anju-protocol`.
abstract final class AnjuChannels {
  static const String windows = 'anju/windows';
  static const String input = 'anju/input';
  static const String shell = 'anju/shell';
  static const String apps = 'anju/apps';
  static const String system = 'anju/system';
  static const String config = 'anju/config';

  static const List<String> all = <String>[
    windows,
    input,
    shell,
    apps,
    system,
    config,
  ];
}

/// Sealed event hierarchy pushed from the Rust Wayland compositor to Flutter.
@immutable
sealed class CompositorEvent {
  const CompositorEvent();

  static CompositorEvent? fromJson(Map<String, dynamic> json) {
    final type = json['type'] as String?;
    switch (type) {
      case 'windows_changed':
        final raw = (json['windows'] as List<dynamic>?) ?? const <dynamic>[];
        return WindowsChangedEvent(
          raw
              .whereType<Map<String, dynamic>>()
              .map(WindowSnapshot.fromJson)
              .toList(growable: false),
        );
      case 'popups_changed':
        final raw = (json['popups'] as List<dynamic>?) ?? const <dynamic>[];
        return PopupsChangedEvent(
          raw.whereType<Map<String, dynamic>>().map(PopupSnapshot.fromJson).toList(growable: false),
        );
      case 'snap_preview_changed':
        final raw = (json['preview'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return SnapPreviewChangedEvent(SnapPreviewState.fromJson(raw));
      case 'workspaces_changed':
        final raw = (json['snapshot'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return WorkspacesChangedEvent(WorkspaceSnapshot.fromJson(raw));
      case 'shell_overlay_changed':
        final raw = (json['state'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return ShellOverlayChangedEvent(ShellOverlayState.fromJson(raw));
      case 'alt_tab_state_changed':
        final raw = (json['state'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return AltTabStateChangedEvent(AltTabState.fromJson(raw));
      case 'output_changed':
        final raw = (json['output'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return OutputChangedEvent(OutputInfo.fromJson(raw));
      case 'apps_changed':
        final raw = (json['apps'] as List<dynamic>?) ?? const <dynamic>[];
        return AppsChangedEvent(
          raw
              .whereType<Map<String, dynamic>>()
              .map(DesktopAppEntry.fromJson)
              .toList(growable: false),
        );
      case 'audio_changed':
        final raw = (json['audio'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return AudioChangedEvent(AudioState.fromJson(raw));
      case 'network_changed':
        final raw = (json['network'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return NetworkChangedEvent(NetworkState.fromJson(raw));
      case 'notification_added':
        final raw = (json['notification'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return NotificationAddedEvent(NotificationItem.fromJson(raw));
      case 'notification_closed':
        return NotificationClosedEvent((json['id'] as num?)?.toInt() ?? 0);
      case 'config_changed':
        final raw = (json['config'] as Map<String, dynamic>?) ?? const <String, dynamic>{};
        return ConfigChangedEvent(AnjuConfig.fromJson(raw));
      default:
        return null;
    }
  }
}

final class WindowsChangedEvent extends CompositorEvent {
  const WindowsChangedEvent(this.windows);
  final List<WindowSnapshot> windows;
}

final class PopupsChangedEvent extends CompositorEvent {
  const PopupsChangedEvent(this.popups);
  final List<PopupSnapshot> popups;
}

final class SnapPreviewChangedEvent extends CompositorEvent {
  const SnapPreviewChangedEvent(this.preview);
  final SnapPreviewState preview;
}

final class WorkspacesChangedEvent extends CompositorEvent {
  const WorkspacesChangedEvent(this.snapshot);
  final WorkspaceSnapshot snapshot;
}

final class ShellOverlayChangedEvent extends CompositorEvent {
  const ShellOverlayChangedEvent(this.state);
  final ShellOverlayState state;
}

final class AltTabStateChangedEvent extends CompositorEvent {
  const AltTabStateChangedEvent(this.state);
  final AltTabState state;
}

final class OutputChangedEvent extends CompositorEvent {
  const OutputChangedEvent(this.output);
  final OutputInfo output;
}

final class AppsChangedEvent extends CompositorEvent {
  const AppsChangedEvent(this.apps);
  final List<DesktopAppEntry> apps;
}

final class AudioChangedEvent extends CompositorEvent {
  const AudioChangedEvent(this.audio);
  final AudioState audio;
}

final class NetworkChangedEvent extends CompositorEvent {
  const NetworkChangedEvent(this.network);
  final NetworkState network;
}

final class NotificationAddedEvent extends CompositorEvent {
  const NotificationAddedEvent(this.notification);
  final NotificationItem notification;
}

final class NotificationClosedEvent extends CompositorEvent {
  const NotificationClosedEvent(this.id);
  final int id;
}

final class ConfigChangedEvent extends CompositorEvent {
  const ConfigChangedEvent(this.config);
  final AnjuConfig config;
}
