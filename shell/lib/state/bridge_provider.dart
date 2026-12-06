import 'package:anju_shell/bridge/channel_compositor_bridge.dart';
import 'package:anju_shell/bridge/compositor_bridge.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Root provider for the active [CompositorBridge].
///
/// Started by `AnjuShellApp` after all state notifiers subscribe to [CompositorBridge.events].
/// Overridden in widget tests and standalone preview mode with `FakeCompositorBridge`.
final Provider<CompositorBridge> compositorBridgeProvider = Provider<CompositorBridge>((ref) {
  final bridge = ChannelCompositorBridge();
  ref.onDispose(bridge.dispose);
  return bridge;
});
