import 'package:flutter/foundation.dart';

/// Visual polarity for the Anju shell theme.
enum AnjuThemeMode {
  dark('dark'),
  light('light');

  const AnjuThemeMode(this.wireValue);
  final String wireValue;

  AnjuThemeMode get toggled =>
      this == AnjuThemeMode.dark ? AnjuThemeMode.light : AnjuThemeMode.dark;

  static AnjuThemeMode fromWire(String? value) {
    return AnjuThemeMode.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => AnjuThemeMode.dark,
    );
  }
}

/// PipeWire/WirePlumber default audio sink state.
@immutable
class AudioState {
  const AudioState({
    this.volume = 0.75,
    this.muted = false,
    this.sinkName,
  });

  factory AudioState.fromJson(Map<String, dynamic> json) {
    return AudioState(
      volume: ((json['volume'] as num?)?.toDouble() ?? 0.75).clamp(0.0, 1.5),
      muted: (json['muted'] as bool?) ?? false,
      sinkName: json['sink_name'] as String?,
    );
  }

  final double volume;
  final bool muted;
  final String? sinkName;

  int get percentage => (volume * 100).round();

  AudioState copyWith({
    double? volume,
    bool? muted,
    String? sinkName,
  }) {
    return AudioState(
      volume: volume ?? this.volume,
      muted: muted ?? this.muted,
      sinkName: sinkName ?? this.sinkName,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'volume': volume,
        'muted': muted,
        if (sinkName != null) 'sink_name': sinkName,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AudioState &&
          other.volume == volume &&
          other.muted == muted &&
          other.sinkName == sinkName;

  @override
  int get hashCode => Object.hash(volume, muted, sinkName);
}

/// Active network transport classification.
enum NetworkKind {
  disconnected('disconnected'),
  ethernet('ethernet'),
  wifi('wifi'),
  other('other');

  const NetworkKind(this.wireValue);
  final String wireValue;

  static NetworkKind fromWire(String? value) {
    return NetworkKind.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => NetworkKind.disconnected,
    );
  }
}

/// NetworkManager connectivity snapshot.
@immutable
class NetworkState {
  const NetworkState({
    this.enabled = true,
    this.connected = false,
    this.kind = NetworkKind.disconnected,
    this.ssid,
    this.deviceName,
    this.signalStrength,
  });

  factory NetworkState.fromJson(Map<String, dynamic> json) {
    return NetworkState(
      enabled: (json['enabled'] as bool?) ?? true,
      connected: (json['connected'] as bool?) ?? false,
      kind: NetworkKind.fromWire(json['kind'] as String?),
      ssid: json['ssid'] as String?,
      deviceName: json['device_name'] as String?,
      signalStrength: (json['signal_strength'] as num?)?.toInt(),
    );
  }

  final bool enabled;
  final bool connected;
  final NetworkKind kind;
  final String? ssid;
  final String? deviceName;
  final int? signalStrength;

  String get displayLabel {
    if (!enabled) {
      return 'Off';
    }
    if (!connected || kind == NetworkKind.disconnected) {
      return 'Offline';
    }
    if (kind == NetworkKind.wifi && ssid != null && ssid!.isNotEmpty) {
      return ssid!;
    }
    if (kind == NetworkKind.ethernet) {
      return deviceName != null && deviceName!.isNotEmpty ? 'Wired · $deviceName' : 'Wired';
    }
    return deviceName ?? 'Connected';
  }

  NetworkState copyWith({
    bool? enabled,
    bool? connected,
    NetworkKind? kind,
    String? ssid,
    String? deviceName,
    int? signalStrength,
  }) {
    return NetworkState(
      enabled: enabled ?? this.enabled,
      connected: connected ?? this.connected,
      kind: kind ?? this.kind,
      ssid: ssid ?? this.ssid,
      deviceName: deviceName ?? this.deviceName,
      signalStrength: signalStrength ?? this.signalStrength,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'enabled': enabled,
        'connected': connected,
        'kind': kind.wireValue,
        if (ssid != null) 'ssid': ssid,
        if (deviceName != null) 'device_name': deviceName,
        if (signalStrength != null) 'signal_strength': signalStrength,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is NetworkState &&
          other.enabled == enabled &&
          other.connected == connected &&
          other.kind == kind &&
          other.ssid == ssid &&
          other.deviceName == deviceName &&
          other.signalStrength == signalStrength;

  @override
  int get hashCode => Object.hash(enabled, connected, kind, ssid, deviceName, signalStrength);
}

/// Freedesktop notification urgency level.
enum NotificationUrgency {
  low('low'),
  normal('normal'),
  critical('critical');

  const NotificationUrgency(this.wireValue);
  final String wireValue;

  static NotificationUrgency fromWire(String? value) {
    return NotificationUrgency.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => NotificationUrgency.normal,
    );
  }
}

/// Desktop notification received via `org.freedesktop.Notifications`.
@immutable
class NotificationItem {
  const NotificationItem({
    required this.id,
    required this.appName,
    required this.summary,
    required this.body,
    required this.timestampMs,
    this.appIcon,
    this.urgency = NotificationUrgency.normal,
  });

  factory NotificationItem.fromJson(Map<String, dynamic> json) {
    return NotificationItem(
      id: (json['id'] as num?)?.toInt() ?? 0,
      appName: (json['app_name'] as String?) ?? 'System',
      appIcon: json['app_icon'] as String?,
      summary: (json['summary'] as String?) ?? '',
      body: (json['body'] as String?) ?? '',
      urgency: NotificationUrgency.fromWire(json['urgency'] as String?),
      timestampMs: (json['timestamp_ms'] as num?)?.toInt() ?? 0,
    );
  }

  final int id;
  final String appName;
  final String? appIcon;
  final String summary;
  final String body;
  final NotificationUrgency urgency;
  final int timestampMs;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'id': id,
        'app_name': appName,
        if (appIcon != null) 'app_icon': appIcon,
        'summary': summary,
        'body': body,
        'urgency': urgency.wireValue,
        'timestamp_ms': timestampMs,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is NotificationItem &&
          other.id == id &&
          other.appName == appName &&
          other.appIcon == appIcon &&
          other.summary == summary &&
          other.body == body &&
          other.urgency == urgency &&
          other.timestampMs == timestampMs;

  @override
  int get hashCode => Object.hash(id, appName, appIcon, summary, body, urgency, timestampMs);
}

/// Session and machine power actions dispatched via `systemd-logind` or compositor exit.
enum PowerAction {
  logout('logout'),
  reboot('reboot'),
  shutdown('shutdown'),
  suspend('suspend');

  const PowerAction(this.wireValue);
  final String wireValue;
}

/// Active display output geometry and scale.
@immutable
class OutputInfo {
  const OutputInfo({
    this.name = 'Virtual-1',
    this.width = 1920,
    this.height = 1080,
    this.scale = 1.0,
    this.refreshMhz = 60000,
  });

  factory OutputInfo.fromJson(Map<String, dynamic> json) {
    return OutputInfo(
      name: (json['name'] as String?) ?? 'Virtual-1',
      width: (json['width'] as num?)?.toInt() ?? 1920,
      height: (json['height'] as num?)?.toInt() ?? 1080,
      scale: (json['scale'] as num?)?.toDouble() ?? 1.0,
      refreshMhz: (json['refresh_mhz'] as num?)?.toInt() ?? 60000,
    );
  }

  final String name;
  final int width;
  final int height;
  final double scale;
  final int refreshMhz;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'name': name,
        'width': width,
        'height': height,
        'scale': scale,
        'refresh_mhz': refreshMhz,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is OutputInfo &&
          other.name == name &&
          other.width == width &&
          other.height == height &&
          other.scale == scale &&
          other.refreshMhz == refreshMhz;

  @override
  int get hashCode => Object.hash(name, width, height, scale, refreshMhz);
}

/// Mutual visibility state of shell overlay surfaces.
@immutable
class ShellOverlayState {
  const ShellOverlayState({
    this.startScreenOpen = false,
    this.actionCenterOpen = false,
    this.taskViewOpen = false,
    this.doNotDisturb = false,
  });

  factory ShellOverlayState.fromJson(Map<String, dynamic> json) {
    return ShellOverlayState(
      startScreenOpen: (json['start_screen_open'] as bool?) ?? false,
      actionCenterOpen: (json['action_center_open'] as bool?) ?? false,
      taskViewOpen: (json['task_view_open'] as bool?) ?? false,
      doNotDisturb: (json['do_not_disturb'] as bool?) ?? false,
    );
  }

  final bool startScreenOpen;
  final bool actionCenterOpen;
  final bool taskViewOpen;
  final bool doNotDisturb;

  bool get hasAnyModalOpen => startScreenOpen || actionCenterOpen || taskViewOpen;

  ShellOverlayState copyWith({
    bool? startScreenOpen,
    bool? actionCenterOpen,
    bool? taskViewOpen,
    bool? doNotDisturb,
  }) {
    return ShellOverlayState(
      startScreenOpen: startScreenOpen ?? this.startScreenOpen,
      actionCenterOpen: actionCenterOpen ?? this.actionCenterOpen,
      taskViewOpen: taskViewOpen ?? this.taskViewOpen,
      doNotDisturb: doNotDisturb ?? this.doNotDisturb,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'start_screen_open': startScreenOpen,
        'action_center_open': actionCenterOpen,
        'task_view_open': taskViewOpen,
        'do_not_disturb': doNotDisturb,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is ShellOverlayState &&
          other.startScreenOpen == startScreenOpen &&
          other.actionCenterOpen == actionCenterOpen &&
          other.taskViewOpen == taskViewOpen &&
          other.doNotDisturb == doNotDisturb;

  @override
  int get hashCode => Object.hash(startScreenOpen, actionCenterOpen, taskViewOpen, doNotDisturb);
}

/// Live Alt+Tab window switcher state driven by compositor keyboard grabs.
@immutable
class AltTabState {
  const AltTabState({
    this.active = false,
    this.windowIds = const <int>[],
    this.selectedIndex = 0,
  });

  factory AltTabState.fromJson(Map<String, dynamic> json) {
    final raw = (json['window_ids'] as List<dynamic>?) ?? const <dynamic>[];
    return AltTabState(
      active: (json['active'] as bool?) ?? false,
      windowIds: raw.whereType<num>().map((n) => n.toInt()).toList(growable: false),
      selectedIndex: (json['selected_index'] as num?)?.toInt() ?? 0,
    );
  }

  final bool active;
  final List<int> windowIds;
  final int selectedIndex;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'active': active,
        'window_ids': windowIds,
        'selected_index': selectedIndex,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AltTabState &&
          other.active == active &&
          listEquals(other.windowIds, windowIds) &&
          other.selectedIndex == selectedIndex;

  @override
  int get hashCode => Object.hash(active, Object.hashAll(windowIds), selectedIndex);
}
