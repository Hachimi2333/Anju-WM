import 'package:anju_shell/features/windows/popup_overlay_layer.dart';
import 'package:anju_shell/features/windows/snap_preview_overlay.dart';
import 'package:anju_shell/features/windows/window_frame.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Composes active-workspace windows in compositor Z-order, Aero Snap previews,
/// and transient client popup textures.
class WindowLayer extends ConsumerWidget {
  const WindowLayer({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final windows = ref.watch(visibleWorkspaceWindowsProvider);

    return Stack(
      clipBehavior: Clip.none,
      children: <Widget>[
        for (final window in windows)
          WindowFrame(
            key: ValueKey<int>(window.id),
            window: window,
          ),
        const SnapPreviewOverlay(),
        const PopupOverlayLayer(),
      ],
    );
  }
}
