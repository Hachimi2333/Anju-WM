import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_harness.dart';

void main() {
  group('Right-edge Action & Notification Center', () {
    testWidgets(
        'renders quick controls, dispatches audio/network/DND commands, and manages notifications',
        (tester) async {
      final bridge = FakeCompositorBridge(
        initialAudio: const AudioState(volume: 0.6, sinkName: 'Built-in Audio'),
        initialNetwork: const NetworkState(
          connected: true,
          kind: NetworkKind.wifi,
          ssid: 'Anju-Studio',
        ),
      );
      await pumpAnjuShell(tester, bridge: bridge);

      // Emit a live notification while Action Center is closed -> unread dot + toast appear.
      bridge.emit(
        const NotificationAddedEvent(
          NotificationItem(
            id: 77,
            appName: 'notify-send',
            summary: 'Build Complete',
            body: 'anju-wm release bundle is ready.',
            timestampMs: 1765000000000,
          ),
        ),
      );
      await tester.pump();
      await tester.pump(const Duration(milliseconds: 250));

      expect(find.byKey(const ValueKey<String>('action-center-unread-dot')), findsOneWidget);
      expect(find.text('Build Complete'), findsOneWidget);

      // Open Action Center.
      await tester.tap(find.byKey(const ValueKey<String>('taskbar-action-center-button')));
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('anju-action-center')), findsOneWidget);
      expect(find.text('Anju-Studio'), findsOneWidget);
      expect(find.text('60%'), findsOneWidget);

      // Toggle Mute, Network, and Do Not Disturb.
      await tester.tap(find.byKey(const ValueKey<String>('quick-control-mute')));
      await tester.pumpAndSettle();
      expect(bridge.sentCommands.any((c) => c['type'] == 'toggle_mute'), isTrue);

      await tester.tap(find.byKey(const ValueKey<String>('quick-control-network')));
      await tester.pumpAndSettle();
      expect(
        bridge.sentCommands.any((c) => c['type'] == 'toggle_network' && c['enabled'] == false),
        isTrue,
      );

      await tester.tap(find.byKey(const ValueKey<String>('quick-control-dnd')));
      await tester.pumpAndSettle();
      expect(
        bridge.sentCommands.any((c) {
          final state = c['state'] as Map<String, dynamic>?;
          return c['type'] == 'set_overlay_state' && state?['do_not_disturb'] == true;
        }),
        isTrue,
      );

      // Clear all notifications.
      await tester.tap(find.byKey(const ValueKey<String>('action-center-clear-all')));
      await tester.pumpAndSettle();
      expect(bridge.sentCommands.any((c) => c['type'] == 'clear_notifications'), isTrue);
      expect(find.text('No new notifications'), findsOneWidget);

      // Advance past toast auto-dismiss timer so no pending timers remain.
      await tester.pump(const Duration(seconds: 6));
    });
  });
}
