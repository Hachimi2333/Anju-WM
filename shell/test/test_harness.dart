import 'package:anju_shell/app.dart';
import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:flutter_test/flutter_test.dart';
import 'package:material_ui/material_ui.dart';

/// Pumps [AnjuShellApp] on a standard desktop logical viewport backed by [bridge].
Future<void> pumpAnjuShell(
  WidgetTester tester, {
  required FakeCompositorBridge bridge,
  Size viewport = const Size(1440, 900),
}) async {
  tester.view.physicalSize = viewport;
  tester.view.devicePixelRatio = 1.0;
  addTearDown(() {
    tester.view.resetPhysicalSize();
    tester.view.resetDevicePixelRatio();
  });

  await tester.pumpWidget(
    ProviderScope(
      overrides: <Override>[
        compositorBridgeProvider.overrideWith((ref) {
          ref.onDispose(bridge.dispose);
          return bridge;
        }),
      ],
      child: const AnjuShellApp(),
    ),
  );
  // Allow microtask bridge handshake + initial frame animations to settle.
  await tester.pump();
  await tester.pump(const Duration(milliseconds: 250));
}
