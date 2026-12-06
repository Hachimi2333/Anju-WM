import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_harness.dart';

void main() {
  group('Full-Screen Win10 Tile Start Screen', () {
    testWidgets('displays tile groups, signature tile, and switches to All Apps A-Z',
        (tester) async {
      final bridge = FakeCompositorBridge();
      await pumpAnjuShell(tester, bridge: bridge);

      await tester.tap(find.byKey(const ValueKey<String>('taskbar-start-button')));
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('anju-start-screen')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('start-tile-grid')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('anju-signature-tile')), findsOneWidget);
      expect(find.text('Essentials'), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('start-tile-org.gnome.Terminal')), findsOneWidget);

      // Switch to All Apps A-Z via LeftNavRail.
      await tester.tap(find.byKey(const ValueKey<String>('start-nav-all-apps')));
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('start-all-apps-list')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('all-apps-row-firefox-esr')), findsOneWidget);
      expect(
        find.byKey(const ValueKey<String>('all-apps-row-org.gnome.Calculator')),
        findsOneWidget,
      );

      // Open Power popover from bottom of rail.
      await tester.tap(find.byKey(const ValueKey<String>('start-rail-power-button')));
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey<String>('start-power-popover')), findsOneWidget);
      expect(find.text('Log Out'), findsOneWidget);
      expect(find.text('Shut Down'), findsOneWidget);
    });

    testWidgets('filters applications live via search and launches top match on submit',
        (tester) async {
      final bridge = FakeCompositorBridge();
      await pumpAnjuShell(tester, bridge: bridge);

      await tester.tap(find.byKey(const ValueKey<String>('taskbar-start-button')));
      await tester.pumpAndSettle();

      final searchField = find.byKey(const ValueKey<String>('start-search-input'));
      await tester.enterText(searchField, 'fire');
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('all-apps-row-firefox-esr')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('all-apps-row-org.gnome.Terminal')), findsNothing);

      await tester.testTextInput.receiveAction(TextInputAction.done);
      await tester.pumpAndSettle();

      expect(
        bridge.sentCommands.any((c) => c['type'] == 'launch_app' && c['app_id'] == 'firefox-esr'),
        isTrue,
      );
      expect(find.byKey(const ValueKey<String>('anju-start-screen')), findsNothing);
    });
  });
}
