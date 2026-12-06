import 'package:flutter/foundation.dart';

/// Summary metadata for a single virtual desktop.
@immutable
class WorkspaceInfo {
  const WorkspaceInfo({
    required this.index,
    required this.name,
    required this.windowCount,
    required this.active,
  });

  factory WorkspaceInfo.fromJson(Map<String, dynamic> json) {
    return WorkspaceInfo(
      index: (json['index'] as num?)?.toInt() ?? 0,
      name: (json['name'] as String?) ?? 'Desktop 1',
      windowCount: (json['window_count'] as num?)?.toInt() ?? 0,
      active: (json['active'] as bool?) ?? false,
    );
  }

  final int index;
  final String name;
  final int windowCount;
  final bool active;

  WorkspaceInfo copyWith({
    int? index,
    String? name,
    int? windowCount,
    bool? active,
  }) {
    return WorkspaceInfo(
      index: index ?? this.index,
      name: name ?? this.name,
      windowCount: windowCount ?? this.windowCount,
      active: active ?? this.active,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'index': index,
        'name': name,
        'window_count': windowCount,
        'active': active,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WorkspaceInfo &&
          other.index == index &&
          other.name == name &&
          other.windowCount == windowCount &&
          other.active == active;

  @override
  int get hashCode => Object.hash(index, name, windowCount, active);
}

/// Complete workspace list and active workspace selection.
@immutable
class WorkspaceSnapshot {
  const WorkspaceSnapshot({
    required this.activeIndex,
    required this.workspaces,
  });

  factory WorkspaceSnapshot.initial({int count = 4}) {
    final safeCount = count < 1 ? 1 : count;
    return WorkspaceSnapshot(
      activeIndex: 0,
      workspaces: List<WorkspaceInfo>.generate(
        safeCount,
        (i) => WorkspaceInfo(
          index: i,
          name: 'Desktop ${i + 1}',
          windowCount: 0,
          active: i == 0,
        ),
      ),
    );
  }

  factory WorkspaceSnapshot.fromJson(Map<String, dynamic> json) {
    final raw = (json['workspaces'] as List<dynamic>?) ?? const <dynamic>[];
    final parsed =
        raw.whereType<Map<String, dynamic>>().map(WorkspaceInfo.fromJson).toList(growable: false);
    if (parsed.isEmpty) {
      return WorkspaceSnapshot.initial();
    }
    return WorkspaceSnapshot(
      activeIndex: (json['active_index'] as num?)?.toInt() ?? 0,
      workspaces: parsed,
    );
  }

  final int activeIndex;
  final List<WorkspaceInfo> workspaces;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'active_index': activeIndex,
        'workspaces': workspaces.map((w) => w.toJson()).toList(growable: false),
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WorkspaceSnapshot &&
          other.activeIndex == activeIndex &&
          listEquals(other.workspaces, workspaces);

  @override
  int get hashCode => Object.hash(activeIndex, Object.hashAll(workspaces));
}
