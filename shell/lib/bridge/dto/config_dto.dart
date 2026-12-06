import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:flutter/foundation.dart';

/// Presentation density for taskbar application items.
enum TaskbarItemStyle {
  compact('compact'),
  wide('wide');

  const TaskbarItemStyle(this.wireValue);
  final String wireValue;

  static TaskbarItemStyle fromWire(String? value) {
    return TaskbarItemStyle.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => TaskbarItemStyle.compact,
    );
  }
}

/// Complete persisted configuration for `anju-wm`.
@immutable
class AnjuConfig {
  const AnjuConfig({
    this.themeMode = AnjuThemeMode.dark,
    this.wallpaperDark,
    this.wallpaperLight,
    this.taskbarItemStyle = TaskbarItemStyle.compact,
    this.pinnedApps = defaultPinnedApps,
    this.startTileGroups = defaultStartTileGroups,
    this.terminalCommand = 'gnome-terminal',
    this.outputScale = 1.0,
    this.workspaceCount = 4,
  });

  factory AnjuConfig.fromJson(Map<String, dynamic> json) {
    final rawPinned = json['pinned_apps'];
    final pinned = rawPinned is List<dynamic>
        ? rawPinned.whereType<String>().toList(growable: false)
        : defaultPinnedApps;

    final rawGroups = json['start_tile_groups'];
    final groups = rawGroups is List<dynamic>
        ? rawGroups
            .whereType<Map<String, dynamic>>()
            .map(StartTileGroup.fromJson)
            .toList(growable: false)
        : defaultStartTileGroups;

    return AnjuConfig(
      themeMode: AnjuThemeMode.fromWire(json['theme_mode'] as String?),
      wallpaperDark: json['wallpaper_dark'] as String?,
      wallpaperLight: json['wallpaper_light'] as String?,
      taskbarItemStyle: TaskbarItemStyle.fromWire(json['taskbar_item_style'] as String?),
      pinnedApps: pinned,
      startTileGroups: groups,
      terminalCommand: (json['terminal_command'] as String?) ?? 'gnome-terminal',
      outputScale: (json['output_scale'] as num?)?.toDouble() ?? 1.0,
      workspaceCount: (json['workspace_count'] as num?)?.toInt() ?? 4,
    );
  }

  static const List<String> defaultPinnedApps = <String>[
    'org.gnome.Terminal',
    'firefox-esr',
    'org.gnome.Nautilus',
  ];

  static const List<StartTileGroup> defaultStartTileGroups = <StartTileGroup>[
    StartTileGroup(
      title: 'Essentials',
      items: <StartTileItem>[
        StartTileItem(
          appId: 'org.gnome.Terminal',
          size: TileSize.wide,
          customLabel: 'Terminal',
        ),
        StartTileItem(
          appId: 'firefox-esr',
          customLabel: 'Firefox',
        ),
        StartTileItem(
          appId: 'org.gnome.Nautilus',
          customLabel: 'Files',
        ),
      ],
    ),
  ];

  final AnjuThemeMode themeMode;
  final String? wallpaperDark;
  final String? wallpaperLight;
  final TaskbarItemStyle taskbarItemStyle;
  final List<String> pinnedApps;
  final List<StartTileGroup> startTileGroups;
  final String terminalCommand;
  final double outputScale;
  final int workspaceCount;

  String? activeWallpaperPath() {
    return themeMode == AnjuThemeMode.dark ? wallpaperDark : wallpaperLight;
  }

  AnjuConfig copyWith({
    AnjuThemeMode? themeMode,
    String? wallpaperDark,
    String? wallpaperLight,
    TaskbarItemStyle? taskbarItemStyle,
    List<String>? pinnedApps,
    List<StartTileGroup>? startTileGroups,
    String? terminalCommand,
    double? outputScale,
    int? workspaceCount,
  }) {
    return AnjuConfig(
      themeMode: themeMode ?? this.themeMode,
      wallpaperDark: wallpaperDark ?? this.wallpaperDark,
      wallpaperLight: wallpaperLight ?? this.wallpaperLight,
      taskbarItemStyle: taskbarItemStyle ?? this.taskbarItemStyle,
      pinnedApps: pinnedApps ?? this.pinnedApps,
      startTileGroups: startTileGroups ?? this.startTileGroups,
      terminalCommand: terminalCommand ?? this.terminalCommand,
      outputScale: outputScale ?? this.outputScale,
      workspaceCount: workspaceCount ?? this.workspaceCount,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'theme_mode': themeMode.wireValue,
        'wallpaper_dark': wallpaperDark,
        'wallpaper_light': wallpaperLight,
        'taskbar_item_style': taskbarItemStyle.wireValue,
        'pinned_apps': pinnedApps,
        'start_tile_groups': startTileGroups.map((g) => g.toJson()).toList(growable: false),
        'terminal_command': terminalCommand,
        'output_scale': outputScale,
        'workspace_count': workspaceCount,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is AnjuConfig &&
          other.themeMode == themeMode &&
          other.wallpaperDark == wallpaperDark &&
          other.wallpaperLight == wallpaperLight &&
          other.taskbarItemStyle == taskbarItemStyle &&
          listEquals(other.pinnedApps, pinnedApps) &&
          listEquals(other.startTileGroups, startTileGroups) &&
          other.terminalCommand == terminalCommand &&
          other.outputScale == outputScale &&
          other.workspaceCount == workspaceCount;

  @override
  int get hashCode => Object.hash(
        themeMode,
        wallpaperDark,
        wallpaperLight,
        taskbarItemStyle,
        Object.hashAll(pinnedApps),
        Object.hashAll(startTileGroups),
        terminalCommand,
        outputScale,
        workspaceCount,
      );
}
