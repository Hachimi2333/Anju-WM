import 'package:flutter/foundation.dart';

/// Logical pixel dimensions for window size constraints.
@immutable
class WindowSize {
  const WindowSize({
    required this.width,
    required this.height,
  });

  factory WindowSize.fromJson(Map<String, dynamic> json) {
    return WindowSize(
      width: (json['width'] as num?)?.toInt() ?? 0,
      height: (json['height'] as num?)?.toInt() ?? 0,
    );
  }

  final int width;
  final int height;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'width': width,
        'height': height,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WindowSize && other.width == width && other.height == height;

  @override
  int get hashCode => Object.hash(width, height);
}

/// Axis-aligned rectangle in logical desktop pixels.
@immutable
class WindowRect {
  const WindowRect({
    required this.x,
    required this.y,
    required this.width,
    required this.height,
  });

  factory WindowRect.fromJson(Map<String, dynamic> json) {
    return WindowRect(
      x: (json['x'] as num?)?.toInt() ?? 0,
      y: (json['y'] as num?)?.toInt() ?? 0,
      width: (json['width'] as num?)?.toInt() ?? 0,
      height: (json['height'] as num?)?.toInt() ?? 0,
    );
  }

  final int x;
  final int y;
  final int width;
  final int height;

  bool get isEmpty => width <= 0 || height <= 0;

  WindowRect copyWith({int? x, int? y, int? width, int? height}) {
    return WindowRect(
      x: x ?? this.x,
      y: y ?? this.y,
      width: width ?? this.width,
      height: height ?? this.height,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'x': x,
        'y': y,
        'width': width,
        'height': height,
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WindowRect &&
          other.x == x &&
          other.y == y &&
          other.width == width &&
          other.height == height;

  @override
  int get hashCode => Object.hash(x, y, width, height);
}

/// Stacking lifecycle state of a managed top-level window.
enum WindowState {
  normal('normal'),
  maximized('maximized'),
  minimized('minimized'),
  fullscreen('fullscreen');

  const WindowState(this.wireValue);
  final String wireValue;

  static WindowState fromWire(String? value) {
    return WindowState.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => WindowState.normal,
    );
  }
}

/// Active decoration ownership negotiated for a window.
enum DecorationMode {
  serverSide('server_side'),
  clientSide('client_side');

  const DecorationMode(this.wireValue);
  final String wireValue;

  static DecorationMode fromWire(String? value) {
    return DecorationMode.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => DecorationMode.serverSide,
    );
  }
}

/// Aero Snap docking targets.
enum SnapZone {
  none('none'),
  leftHalf('left_half'),
  rightHalf('right_half'),
  maximize('maximize');

  const SnapZone(this.wireValue);
  final String wireValue;

  static SnapZone fromWire(String? value) {
    return SnapZone.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => SnapZone.none,
    );
  }
}

/// Directional edge or corner for interactive window resizing.
enum ResizeEdge {
  top('top'),
  bottom('bottom'),
  left('left'),
  right('right'),
  topLeft('top_left'),
  topRight('top_right'),
  bottomLeft('bottom_left'),
  bottomRight('bottom_right');

  const ResizeEdge(this.wireValue);
  final String wireValue;

  static ResizeEdge fromWire(String? value) {
    return ResizeEdge.values.firstWhere(
      (e) => e.wireValue == value,
      orElse: () => ResizeEdge.bottomRight,
    );
  }
}

/// Immutable snapshot of a managed top-level window sent from the compositor.
@immutable
class WindowSnapshot {
  const WindowSnapshot({
    required this.id,
    required this.textureId,
    required this.appId,
    required this.title,
    required this.rect,
    required this.state,
    required this.decoration,
    required this.workspace,
    required this.focused,
    this.isXwayland = false,
    this.iconPath,
    this.minSize,
    this.maxSize,
  });

  factory WindowSnapshot.fromJson(Map<String, dynamic> json) {
    final minJson = json['min_size'];
    final maxJson = json['max_size'];
    return WindowSnapshot(
      id: (json['id'] as num?)?.toInt() ?? 0,
      textureId: (json['texture_id'] as num?)?.toInt() ?? -1,
      appId: (json['app_id'] as String?) ?? '',
      title: (json['title'] as String?) ?? '',
      rect: WindowRect.fromJson(
        (json['rect'] as Map<String, dynamic>?) ?? const <String, dynamic>{},
      ),
      state: WindowState.fromWire(json['state'] as String?),
      decoration: DecorationMode.fromWire(json['decoration'] as String?),
      workspace: (json['workspace'] as num?)?.toInt() ?? 0,
      focused: (json['focused'] as bool?) ?? false,
      isXwayland: (json['is_xwayland'] as bool?) ?? false,
      iconPath: json['icon_path'] as String?,
      minSize: minJson is Map<String, dynamic> ? WindowSize.fromJson(minJson) : null,
      maxSize: maxJson is Map<String, dynamic> ? WindowSize.fromJson(maxJson) : null,
    );
  }

  final int id;
  final int textureId;
  final String appId;
  final String title;
  final WindowRect rect;
  final WindowState state;
  final DecorationMode decoration;
  final int workspace;
  final bool focused;
  final bool isXwayland;
  final String? iconPath;
  final WindowSize? minSize;
  final WindowSize? maxSize;

  bool get isServerSideDecorated => decoration == DecorationMode.serverSide;
  bool get isMaximized => state == WindowState.maximized;
  bool get isMinimized => state == WindowState.minimized;
  bool get isFullscreen => state == WindowState.fullscreen;

  WindowSnapshot copyWith({
    int? id,
    int? textureId,
    String? appId,
    String? title,
    WindowRect? rect,
    WindowState? state,
    DecorationMode? decoration,
    int? workspace,
    bool? focused,
    bool? isXwayland,
    String? iconPath,
    WindowSize? minSize,
    WindowSize? maxSize,
  }) {
    return WindowSnapshot(
      id: id ?? this.id,
      textureId: textureId ?? this.textureId,
      appId: appId ?? this.appId,
      title: title ?? this.title,
      rect: rect ?? this.rect,
      state: state ?? this.state,
      decoration: decoration ?? this.decoration,
      workspace: workspace ?? this.workspace,
      focused: focused ?? this.focused,
      isXwayland: isXwayland ?? this.isXwayland,
      iconPath: iconPath ?? this.iconPath,
      minSize: minSize ?? this.minSize,
      maxSize: maxSize ?? this.maxSize,
    );
  }

  Map<String, dynamic> toJson() => <String, dynamic>{
        'id': id,
        'texture_id': textureId,
        'app_id': appId,
        'title': title,
        'rect': rect.toJson(),
        'state': state.wireValue,
        'decoration': decoration.wireValue,
        'workspace': workspace,
        'focused': focused,
        'is_xwayland': isXwayland,
        if (iconPath != null) 'icon_path': iconPath,
        if (minSize != null) 'min_size': minSize!.toJson(),
        if (maxSize != null) 'max_size': maxSize!.toJson(),
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is WindowSnapshot &&
          other.id == id &&
          other.textureId == textureId &&
          other.appId == appId &&
          other.title == title &&
          other.rect == rect &&
          other.state == state &&
          other.decoration == decoration &&
          other.workspace == workspace &&
          other.focused == focused &&
          other.isXwayland == isXwayland &&
          other.iconPath == iconPath &&
          other.minSize == minSize &&
          other.maxSize == maxSize;

  @override
  int get hashCode => Object.hash(
        id,
        textureId,
        appId,
        title,
        rect,
        state,
        decoration,
        workspace,
        focused,
        isXwayland,
        iconPath,
        minSize,
        maxSize,
      );
}

/// Immutable snapshot of a transient client popup (`xdg_popup` or X11 override-redirect).
@immutable
class PopupSnapshot {
  const PopupSnapshot({
    required this.id,
    required this.parentId,
    required this.textureId,
    required this.rect,
  });

  factory PopupSnapshot.fromJson(Map<String, dynamic> json) {
    return PopupSnapshot(
      id: (json['id'] as num?)?.toInt() ?? 0,
      parentId: (json['parent_id'] as num?)?.toInt() ?? 0,
      textureId: (json['texture_id'] as num?)?.toInt() ?? -1,
      rect: WindowRect.fromJson(
        (json['rect'] as Map<String, dynamic>?) ?? const <String, dynamic>{},
      ),
    );
  }

  final int id;
  final int parentId;
  final int textureId;
  final WindowRect rect;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'id': id,
        'parent_id': parentId,
        'texture_id': textureId,
        'rect': rect.toJson(),
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is PopupSnapshot &&
          other.id == id &&
          other.parentId == parentId &&
          other.textureId == textureId &&
          other.rect == rect;

  @override
  int get hashCode => Object.hash(id, parentId, textureId, rect);
}

/// Active Aero Snap target preview geometry pushed during interactive drags.
@immutable
class SnapPreviewState {
  const SnapPreviewState({
    this.zone = SnapZone.none,
    this.rect,
  });

  factory SnapPreviewState.fromJson(Map<String, dynamic> json) {
    final rectJson = json['rect'];
    return SnapPreviewState(
      zone: SnapZone.fromWire(json['zone'] as String?),
      rect: rectJson is Map<String, dynamic> ? WindowRect.fromJson(rectJson) : null,
    );
  }

  final SnapZone zone;
  final WindowRect? rect;

  bool get isVisible => zone != SnapZone.none && rect != null && !rect!.isEmpty;

  Map<String, dynamic> toJson() => <String, dynamic>{
        'zone': zone.wireValue,
        if (rect != null) 'rect': rect!.toJson(),
      };

  @override
  bool operator ==(Object other) =>
      identical(this, other) ||
      other is SnapPreviewState && other.zone == zone && other.rect == rect;

  @override
  int get hashCode => Object.hash(zone, rect);
}
