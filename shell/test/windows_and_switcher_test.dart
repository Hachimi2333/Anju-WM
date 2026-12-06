import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

import 'test_harness.dart';

void main() {
  group('Windows SSD/CSD rendering, Aero Snap preview, and Alt+Tab switcher', () {
    testWidgets('renders titlebar only for SSD windows and omits it for CSD windows',
        (tester) async {
      final bridge = FakeCompositorBridge(
        initialWindows: const <WindowSnapshot>[
          WindowSnapshot(
            id: 1,
            textureId: -1,
            appId: 'org.gnome.Terminal',
            title: 'Terminal (SSD)',
            rect: WindowRect(x: 60, y: 60, width: 640, height: 420),
            state: WindowState.normal,
            decoration: DecorationMode.serverSide,
            workspace: 0,
            focused: true,
          ),
          WindowSnapshot(
            id: 2,
            textureId: -1,
            appId: 'org.gnome.Nautilus',
            title: 'Files (CSD)',
            rect: WindowRect(x: 740, y: 80, width: 620, height: 440),
            state: WindowState.normal,
            decoration: DecorationMode.clientSide,
            workspace: 0,
            focused: false,
          ),
        ],
      );

      await pumpAnjuShell(tester, bridge: bridge);

      // SSD window gets our crisp 34px titlebar + controls.
      expect(find.byKey(const ValueKey<String>('window-titlebar-1')), findsOneWidget);
      expect(
        tester.getSize(find.byKey(const ValueKey<String>('window-titlebar-1'))).height,
        34,
      );
      // CSD window gets ZERO server titlebar (no double chrome).
      expect(find.byKey(const ValueKey<String>('window-titlebar-2')), findsNothing);
      expect(find.byKey(const ValueKey<String>('window-frame-2')), findsOneWidget);

      // Minimize & Close controls send exact protocol commands.
      await tester.tap(find.byKey(const ValueKey<String>('window-maximize-1')));
      await tester.pumpAndSettle();
      expect(
        bridge.sentCommands.any((c) => c['type'] == 'maximize_window' && c['window_id'] == 1),
        isTrue,
      );

      await tester.tap(find.byKey(const ValueKey<String>('window-close-1')));
      await tester.pumpAndSettle();
      expect(
        bridge.sentCommands.any((c) => c['type'] == 'close_window' && c['window_id'] == 1),
        isTrue,
      );
    });

    testWidgets('shows Aero Snap preview and Alt+Tab switcher cleanly', (tester) async {
      final bridge = FakeCompositorBridge(
        initialWindows: const <WindowSnapshot>[
          WindowSnapshot(
            id: 10,
            textureId: -1,
            appId: 'org.gnome.Terminal',
            title: 'Shell',
            rect: WindowRect(x: 60, y: 60, width: 640, height: 420),
            state: WindowState.normal,
            decoration: DecorationMode.serverSide,
            workspace: 0,
            focused: true,
          ),
          WindowSnapshot(
            id: 20,
            textureId: -1,
            appId: 'firefox',
            title: 'Browser',
            rect: WindowRect(x: 120, y: 120, width: 760, height: 500),
            state: WindowState.normal,
            decoration: DecorationMode.clientSide,
            workspace: 0,
            focused: false,
          ),
        ],
      );

      await pumpAnjuShell(tester, bridge: bridge);

      // Push Aero Snap preview (rendered above windows).
      bridge.emit(
        const SnapPreviewChangedEvent(
          SnapPreviewState(
            zone: SnapZone.leftHalf,
            rect: WindowRect(x: 0, y: 0, width: 720, height: 856),
          ),
        ),
      );
      await tester.pumpAndSettle();
      expect(find.byKey(const ValueKey<String>('snap-preview-overlay')), findsOneWidget);

      // Verify snapped left-half SSD window renders flush 0px corners.
      bridge.emit(
        const WindowsChangedEvent(<WindowSnapshot>[
          WindowSnapshot(
            id: 10,
            textureId: -1,
            appId: 'org.gnome.Terminal',
            title: 'Shell',
            rect: WindowRect(x: 0, y: 0, width: 720, height: 856),
            state: WindowState.normal,
            decoration: DecorationMode.serverSide,
            workspace: 0,
            focused: true,
          ),
          WindowSnapshot(
            id: 20,
            textureId: -1,
            appId: 'firefox',
            title: 'Browser',
            rect: WindowRect(x: 120, y: 120, width: 760, height: 500),
            state: WindowState.normal,
            decoration: DecorationMode.clientSide,
            workspace: 0,
            focused: false,
          ),
        ]),
      );
      await tester.pumpAndSettle();
      final snappedClip = tester.widget<ClipRRect>(
        find
            .descendant(
              of: find.byKey(const ValueKey<String>('window-frame-10')),
              matching: find.byType(ClipRRect),
            )
            .first,
      );
      expect(snappedClip.borderRadius, BorderRadius.zero);

      // Activate Alt+Tab switcher.
      bridge.emit(
        const AltTabStateChangedEvent(
          AltTabState(
            active: true,
            windowIds: <int>[10, 20],
            selectedIndex: 1,
          ),
        ),
      );
      await tester.pumpAndSettle();

      expect(find.byKey(const ValueKey<String>('anju-alt-tab-switcher')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('alt-tab-card-10')), findsOneWidget);
      expect(find.byKey(const ValueKey<String>('alt-tab-card-20')), findsOneWidget);

      await tester.tap(find.byKey(const ValueKey<String>('alt-tab-card-20')));
      await tester.pumpAndSettle();
      expect(
        bridge.sentCommands
            .any((c) => c['type'] == 'select_alt_tab_window' && c['window_id'] == 20),
        isTrue,
      );
    });
  });
}
