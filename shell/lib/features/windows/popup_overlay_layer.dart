import 'package:anju_shell/state/window_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Renders active client popups (`xdg_popup` and X11 override-redirect menus)
/// via live compositor external textures above top-level windows.
class PopupOverlayLayer extends ConsumerWidget {
  const PopupOverlayLayer({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final popups = ref.watch(windowStateProvider.select((s) => s.popups));
    if (popups.isEmpty) {
      return const SizedBox.shrink();
    }

    return Stack(
      children: <Widget>[
        for (final popup in popups)
          if (!popup.rect.isEmpty && popup.textureId >= 0)
            Positioned(
              key: ValueKey<String>('popup-${popup.id}'),
              left: popup.rect.x.toDouble(),
              top: popup.rect.y.toDouble(),
              width: popup.rect.width.toDouble(),
              height: popup.rect.height.toDouble(),
              child: Texture(
                textureId: popup.textureId,
              ),
            ),
      ],
    );
  }
}
