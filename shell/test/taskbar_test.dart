import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_harness.dart';

void main() {
  group('Classic Win10 left-aligned taskbar', () {
    testWidgets('anchors Start, Task View, and app icons on the left with active indicator',
        (tester) async {
      final bridge = FakeCompositorBridge(
        initialWindows: const <WindowSnapshot>[
          WindowSnapshot(
            id: 10,
            textureId: -1,
            appId: 'org.gnome.Terminal',
            title: 'Terminal',
            rect: WindowRect(x: 80, y: 60, width: 720, height: 480),
            state: WindowState.normal,
            decoration: DecorationMode.serverSide,
            workspace: 0,
            focused: true,
          ),
        ],
      );

      await pumpAnjuShell(tester, bridge: bridge);

      final taskbarRect = tester.getRect(find.byKey(const ValueKey<String>('anju-taskbar')));
      final startRect = tester.getRect(find.byKey(const ValueKey<String>('taskbar-start-button')));
      final taskViewRect =
          tester.getRect(find.byKey(const ValueKey<String>('taskbar-task-view-button')));
      final showDesktopRect =
          tester.getRect(find.byKey(const ValueKey<String>('taskbar-show-desktop')));
      final terminalIndicatorRect = tester.getRect(
        find.byKey(const ValueKey<String>('taskbar-indicator-org.gnome.Terminal')),
      );
      final firefoxIndicatorRect = tester.getRect(
        find.byKey(const ValueKey<String>('taskbar-indicator-firefox-esr')),
      );

      // Full-width 44px bottom bar.
      expect(taskbarRect.height, 44);
      expect(taskbarRect.bottom, 900);
      // Strictly left-aligned Win10 geometry.
      expect(startRect.left, 0);
      expect(taskViewRect.left, startRect.right);
      expect(terminalIndicatorRect.left, lessThan(400));
      // Focused running app has wider orchid underline than unlaunched pinned app.
      expect(terminalIndicatorRect.width, greaterThan(firefoxIndicatorRect.width));
      expect(firefoxIndicatorRect.width, 0);
      // Far-right Show Desktop sliver.
      expect(showDesktopRect.right, 1440);
    });

    testWidgets('renders wide classic taskbar labels when configured', (tester) async {
      final bridge = FakeCompositorBridge(
        initialConfig: const AnjuConfig(taskbarItemStyle: TaskbarItemStyle.wide),
        initialWindows: const <WindowSnapshot>[
          WindowSnapshot(
            id: 11,
            textureId: -1,
            appId: 'firefox-esr',
            title: 'Anju Docs - Firefox',
            rect: WindowRect(x: 100, y: 100, width: 800, height: 500),
            state: WindowState.normal,
            decoration: DecorationMode.clientSide,
            workspace: 0,
            focused: true,
          ),
        ],
      );

      await pumpAnjuShell(tester, bridge: bridge);

      expect(
        find.descendant(
          of: find.byKey(const ValueKey<String>('anju-taskbar')),
          matching: find.text('Anju Docs - Firefox'),
        ),
        findsOneWidget,
      );

      // Clicking Show Desktop sliver minimizes windows and sends show_desktop.
      await tester.tap(find.byKey(const ValueKey<String>('taskbar-show-desktop')));
      await tester.pumpAndSettle();
      expect(bridge.sentCommands.any((c) => c['type'] == 'show_desktop'), isTrue);
    });

    testWidgets('Task View popover switches virtual desktops', (tester) async {
      final bridge = FakeCompositorBridge();
      await pumpAnjuShell(tester, bridge: bridge);

      await tester.tap(find.byKey(const ValueKey<String>('taskbar-task-view-button')));
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('task-view-popover')), findsOneWidget);
      await tester.tap(find.byKey(const ValueKey<String>('workspace-card-2')));
      await tester.pumpAndSettle();

      expect(
        bridge.sentCommands.any((c) => c['type'] == 'switch_workspace' && c['index'] == 2),
        isTrue,
      );
    });
  });
}
