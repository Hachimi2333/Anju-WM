import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:anju_shell/theme/anju_palette.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_harness.dart';

void main() {
  group('Dark and Light theme switching', () {
    testWidgets('defaults to Dark Mode and switches smoothly to Light Mode via Action Center',
        (tester) async {
      final bridge = FakeCompositorBridge();
      await pumpAnjuShell(tester, bridge: bridge);

      BuildContext taskbarContext() =>
          tester.element(find.byKey(const ValueKey<String>('anju-taskbar')));

      expect(taskbarContext().anju.brightness, Brightness.dark);
      expect(taskbarContext().anju.canvas, AnjuPalette.darkCanvas);
      expect(taskbarContext().anju.accent, AnjuPalette.darkAccent);

      // Open Action Center and toggle theme polarity.
      await tester.tap(find.byKey(const ValueKey<String>('taskbar-action-center-button')));
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey<String>('anju-action-center')), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey<String>('quick-control-theme')));
      await tester.pumpAndSettle();

      expect(taskbarContext().anju.brightness, Brightness.light);
      expect(taskbarContext().anju.canvas, AnjuPalette.lightCanvas);
      expect(taskbarContext().anju.accent, AnjuPalette.lightAccent);
      expect(
        bridge.sentCommands.any(
          (cmd) => cmd['type'] == 'set_theme_mode' && cmd['mode'] == 'light',
        ),
        isTrue,
      );
    });

    testWidgets('switches theme polarity from Start Screen left navigation rail', (tester) async {
      final bridge = FakeCompositorBridge();
      await pumpAnjuShell(tester, bridge: bridge);

      await tester.tap(find.byKey(const ValueKey<String>('taskbar-start-button')));
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey<String>('start-rail-theme-toggle')), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey<String>('start-rail-theme-toggle')));
      await tester.pumpAndSettle();

      final ctx = tester.element(find.byKey(const ValueKey<String>('anju-taskbar')));
      expect(ctx.anju.brightness, Brightness.light);
      expect(
        bridge.sentCommands.any(
          (cmd) => cmd['type'] == 'set_theme_mode' && cmd['mode'] == 'light',
        ),
        isTrue,
      );
    });
  });
}
