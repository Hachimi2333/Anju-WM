import 'dart:convert';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/bridge/dto/workspace_dto.dart';
import 'package:flutter_test/flutter_test.dart';

void main() {
  group('Protocol DTO & CompositorEvent wire compatibility', () {
    test('parses windows_changed JSON matching crates/anju-protocol', () {
      const raw = '''
      {
        "type": "windows_changed",
        "windows": [
          {
            "id": 42,
            "texture_id": 1001,
            "app_id": "org.gnome.Terminal",
            "title": "Terminal",
            "rect": { "x": 120, "y": 80, "width": 960, "height": 640 },
            "state": "normal",
            "decoration": "server_side",
            "workspace": 0,
            "focused": true,
            "is_xwayland": false,
            "icon_path": null,
            "min_size": { "width": 320, "height": 200 },
            "max_size": null
          }
        ]
      }
      ''';

      final event = CompositorEvent.fromJson(jsonDecode(raw) as Map<String, dynamic>);
      expect(event, isA<WindowsChangedEvent>());
      final windows = (event! as WindowsChangedEvent).windows;
      expect(windows, hasLength(1));
      expect(windows.first.id, 42);
      expect(windows.first.textureId, 1001);
      expect(windows.first.decoration, DecorationMode.serverSide);
      expect(windows.first.minSize, const WindowSize(width: 320, height: 200));
    });

    test('parses system, config, workspace, and alt_tab events cleanly', () {
      final configEvent = CompositorEvent.fromJson(<String, dynamic>{
        'type': 'config_changed',
        'config': const AnjuConfig(
          themeMode: AnjuThemeMode.light,
          taskbarItemStyle: TaskbarItemStyle.wide,
        ).toJson(),
      });
      expect(configEvent, isA<ConfigChangedEvent>());
      final cfg = (configEvent! as ConfigChangedEvent).config;
      expect(cfg.themeMode, AnjuThemeMode.light);
      expect(cfg.taskbarItemStyle, TaskbarItemStyle.wide);

      final wsEvent = CompositorEvent.fromJson(<String, dynamic>{
        'type': 'workspaces_changed',
        'snapshot': WorkspaceSnapshot.initial().toJson(),
      });
      expect(wsEvent, isA<WorkspacesChangedEvent>());
      expect((wsEvent! as WorkspacesChangedEvent).snapshot.workspaces, hasLength(4));

      final altTabEvent = CompositorEvent.fromJson(<String, dynamic>{
        'type': 'alt_tab_state_changed',
        'state': const AltTabState(
          active: true,
          windowIds: <int>[10, 20],
          selectedIndex: 1,
        ).toJson(),
      });
      expect(altTabEvent, isA<AltTabStateChangedEvent>());
      expect((altTabEvent! as AltTabStateChangedEvent).state.selectedIndex, 1);

      const app = DesktopAppEntry(
        id: 'firefox',
        name: 'Firefox',
        exec: 'firefox',
        categories: <String>['Network'],
      );
      expect(DesktopAppEntry.fromJson(app.toJson()), app);
    });
  });
}
