import 'package:flutter/foundation.dart';

/// Installed freedesktop `.desktop` application entry discovered by `anju-services`.
@immutable
class DesktopAppEntry {
  const DesktopAppEntry({
    required this.id,
    required this.name,
    required this.exec,
    this.genericName,
    this.comment,
    this.iconPath,
    this.iconName,
    this.categories = const <String>[],
    this.terminal = false,
  });

  factory DesktopAppEntry.fromJson(Map<String, dynamic> json) {
    final rawCategories = (json['categories'] as List<dynamic>?) ?? const <dynamic>[];
    return DesktopAppEntry(
      id: (json['id'] as String?) ?? '',
      name: (json['name'] as String?) ?? '',
      genericName: json['generic_name'] as String?,
      comment: json['comment'] as String?,
      iconPath: json['icon_path'] as String?,
      iconName: json['icon_name'] as String?,
      exec: (json['exec'] as String?) ?? '',
      categories: rawCategories.whereType<String>().toList(growable: false),
      terminal: (json['terminal'] as bool?) ?? false,
    );
  }

  final String id;
  final String name;
  final String? genericName;
  final String? comment;
  final String? iconPath;
  final String? iconName;
  final String exec;
  final List<String> categories;
  final bool terminal;

  bool matchesQuery(String query) {
    final q = query.trim().toLowerCase();
    if (q.isEmpty) {
      return true;
    }
    return name.toLowerCase().contains(q) ||
        id.toLowerCase().contains(q) ||
        (genericName?.toLowerCase().contains(q) ?? false) ||
        (comment?.toLowerCase().contains(q) ?? false);
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'id': id,
        'name': name,
        if (genericName != null) 'generic_name': genericName,
        if (comment != null) 'comment': comment,
        if (iconPath != null) 'icon_path': iconPath,
        if (iconName != null) 'icon_name': iconName,
        'exec': exec,
        'categories': categories,
        'terminal': terminal,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is DesktopAppEntry &&
          other.id == id &&
          other.name == name &&
          other.genericName == genericName &&
          other.comment == comment &&
          other.iconPath == iconPath &&
          other.iconName == iconName &&
          other.exec == exec &&
          listEquals(other.categories, categories) &&
          other.terminal == terminal;

  @override
  int get hashCode => Object.hash(
        id,
        name,
        genericName,
        comment,
        iconPath,
        iconName,
        exec,
        Object.hashAll(categories),
        terminal,
      );
}

/// Grid span of a Start Screen tile.
enum TileSize {
  small('small'),
  medium('medium'),
  wide('wide');

  const TileSize(this.wireValue);
  final String wireValue;

  static TileSize fromWire(String? value) {
    return TileSize.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => TileSize.medium,
    );
  }
}

/// Single pinned tile inside a Start Screen group.
@immutable
class StartTileItem {
  const StartTileItem({
    required this.appId,
    this.size = TileSize.medium,
    this.customLabel,
  });

  factory StartTileItem.fromJson(Map<String, dynamic> json) {
    return StartTileItem(
      appId: (json['app_id'] as String?) ?? '',
      size: TileSize.fromWire(json['size'] as String?),
      customLabel: json['custom_label'] as String?,
    );
  }

  final String appId;
  final TileSize size;
  final String? customLabel;

  StartTileItem copyWith({
    String? appId,
    TileSize? size,
    String? customLabel,
  }) {
    return StartTileItem(
      appId: appId ?? this.appId,
      size: size ?? this.size,
      customLabel: customLabel ?? this.customLabel,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'app_id': appId,
        'size': size.wireValue,
        if (customLabel != null) 'custom_label': customLabel,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is StartTileItem &&
          other.appId == appId &&
          other.size == size &&
          other.customLabel == customLabel;

  @override
  int get hashCode => Object.hash(appId, size, customLabel);
}

/// Named group of tiles on the Full-Screen Start Screen.
@immutable
class StartTileGroup {
  const StartTileGroup({
    required this.title,
    required this.items,
  });

  factory StartTileGroup.fromJson(Map<String, dynamic> json) {
    final raw = (json['items'] as List<dynamic>?) ?? const <dynamic>[];
    return StartTileGroup(
      title: (json['title'] as String?) ?? 'Pinned',
      items:
          raw.whereType<Map<String, dynamic>>().map(StartTileItem.fromJson).toList(growable: false),
    );
  }

  final String title;
  final List<StartTileItem> items;

  StartTileGroup copyWith({
    String? title,
    List<StartTileItem>? items,
  }) {
    return StartTileGroup(
      title: title ?? this.title,
      items: items ?? this.items,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'title': title,
        'items': items.map((e) => e.toJson()).toList(growable: false),
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is StartTileGroup && other.title == title && listEquals(other.items, items);

  @override
  int get hashCode => Object.hash(title, Object.hashAll(items));
}
