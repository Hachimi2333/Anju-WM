import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Translucent plum-bordered Aero Snap target preview shown during interactive
/// window drags near screen edges.
class SnapPreviewOverlay extends ConsumerWidget {
  const SnapPreviewOverlay({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final preview = ref.watch(windowStateProvider.select((s) => s.snapPreview));
    final tokens = context.anju;
    final rect = preview.rect;

    if (!preview.isVisible || rect == null) {
      return const SizedBox.shrink();
    }

    const inset = 6.0;
    final left = rect.x.toDouble() + inset;
    final top = rect.y.toDouble() + inset;
    final width = (rect.width.toDouble() - inset * 2).clamp(16.0, double.infinity);
    final height = (rect.height.toDouble() - inset * 2).clamp(16.0, double.infinity);

    return IgnorePointer(
      child: Stack(
        children: <Widget>[
          AnimatedPositioned(
            key: const ValueKey<String>('snap-preview-overlay'),
            duration: AnjuMotion.snap,
            curve: AnjuMotion.decelerate,
            left: left,
            top: top,
            width: width,
            height: height,
            child: TweenAnimationBuilder<double>(
              tween: Tween<double>(begin: 0, end: 1),
              duration: AnjuMotion.snap,
              curve: AnjuMotion.decelerate,
              builder: (context, opacity, child) => Opacity(opacity: opacity, child: child),
              child: Container(
                decoration: BoxDecoration(
                  color: tokens.accentSubtle,
                  borderRadius: BorderRadius.circular(8),
                  border: Border.all(
                    color: tokens.borderFocused,
                    width: 1.5,
                  ),
                ),
              ),
            ),
          ),
        ],
      ),
    );
  }
}
