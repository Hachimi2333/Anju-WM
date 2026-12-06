import 'package:anju_shell/app.dart';
import 'package:anju_shell/bridge/fake_compositor_bridge.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

const bool _previewMode = bool.fromEnvironment('ANJU_PREVIEW');

void main() {
  WidgetsFlutterBinding.ensureInitialized();

  runApp(
    ProviderScope(
      overrides: <Override>[
        if (_previewMode)
          compositorBridgeProvider.overrideWith((ref) {
            final fake = FakeCompositorBridge();
            ref.onDispose(fake.dispose);
            return fake;
          }),
      ],
      child: const AnjuShellApp(),
    ),
  );
}
