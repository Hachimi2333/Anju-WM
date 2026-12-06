import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/features/windows/resize_handles.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Renders a single managed Wayland/XWayland window frame.
///
/// Respects smart SSD vs CSD decoration negotiation:
/// - `DecorationMode.serverSide`: draws crisp `1px` hairline border, soft
///   elevation shadow, `8px` floating radius (`0px` maximized), and `34px` [WindowTitlebar].
/// - `DecorationMode.clientSide`: renders the live client `Texture` cleanly without
///   adding duplicate titlebars or solid backgrounds behind client alpha shadows.
class WindowFrame extends ConsumerWidget {
  const WindowFrame({
    required this.window,
    super.key,
  });

  final WindowSnapshot window;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final viewport = MediaQuery.sizeOf(context);
    final workHeight = (viewport.height - AnjuChromeMetrics.taskbarHeight).round();
    final isEdgeSnapped = window.state == WindowState.normal &&
        window.rect.y <= 0 &&
        window.rect.height >= workHeight - 1 &&
        (window.rect.x <= 0 || window.rect.x + window.rect.width >= viewport.width.round() - 1);
    final showSsd = window.isServerSideDecorated && !window.isFullscreen;
    final isSquare = window.isMaximized || window.isFullscreen || isEdgeSnapped;
    final radius = isSquare ? 0.0 : AnjuChromeMetrics.windowRadius;

    final surfaceContent = window.textureId >= 0
        ? Texture(
            textureId: window.textureId,
          )
        : _PendingSurfacePlaceholder(window: window);

    Widget frameBody;
    if (showSsd) {
      frameBody = AnimatedContainer(
        duration: AnjuMotion.standard,
        curve: AnjuMotion.decelerate,
        decoration: BoxDecoration(
          color: tokens.surfaceElevated,
          borderRadius: BorderRadius.circular(radius),
          boxShadow: isSquare
              ? const <BoxShadow>[]
              : (window.focused ? tokens.windowShadowFocused : tokens.windowShadowUnfocused),
        ),
        child: ClipRRect(
          borderRadius: BorderRadius.circular(radius),
          child: Stack(
            fit: StackFit.expand,
            children: <Widget>[
              Column(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  WindowTitlebar(window: window),
                  Expanded(child: surfaceContent),
                ],
              ),
              // Crisp 1px perimeter hairline drawn cleanly above content
              IgnorePointer(
                child: AnimatedContainer(
                  duration: AnjuMotion.fast,
                  curve: AnjuMotion.decelerate,
                  decoration: BoxDecoration(
                    borderRadius: BorderRadius.circular(radius),
                    border: Border.all(
                      color: window.focused ? tokens.borderFocused : tokens.borderHairline,
                    ),
                  ),
                ),
              ),
            ],
          ),
        ),
      );
    } else {
      // Client-Side Decorated (GTK4/CSD) or Fullscreen window — zero double chrome.
      frameBody = ClipRRect(
        borderRadius: BorderRadius.circular(isSquare ? 0 : 2),
        child: surfaceContent,
      );
    }

    return Positioned(
      key: ValueKey<String>('window-frame-${window.id}'),
      left: window.rect.x.toDouble(),
      top: window.rect.y.toDouble(),
      width: window.rect.width.toDouble().clamp(1.0, double.infinity),
      height: window.rect.height.toDouble().clamp(1.0, double.infinity),
      child: TweenAnimationBuilder<double>(
        tween: Tween<double>(begin: 0, end: 1),
        duration: AnjuMotion.standard,
        curve: AnjuMotion.decelerate,
        builder: (context, progress, child) {
          final scale = 0.975 + 0.025 * progress;
          return Opacity(
            opacity: progress,
            child: Transform.scale(
              scale: scale,
              child: child,
            ),
          );
        },
        child: Stack(
          fit: StackFit.expand,
          children: <Widget>[
            Listener(
              behavior: HitTestBehavior.translucent,
              onPointerDown: (_) {
                if (!window.focused) {
                  ref.read(windowStateProvider.notifier).focus(window.id);
                }
              },
              child: frameBody,
            ),
            if (!window.isMaximized && !window.isFullscreen) ResizeHandles(windowId: window.id),
          ],
        ),
      ),
    );
  }
}

class _PendingSurfacePlaceholder extends StatelessWidget {
  const _PendingSurfacePlaceholder({required this.window});

  final WindowSnapshot window;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final label = window.title.isNotEmpty ? window.title : window.appId;

    return ColoredBox(
      color: tokens.canvas,
      child: Center(
        child: Column(
          mainAxisSize: MainAxisSize.min,
          children: <Widget>[
            AppIconView(
              appId: window.appId,
              label: label,
              iconPath: window.iconPath,
              size: 36,
              borderRadius: 8,
            ),
            const SizedBox(height: 10),
            Text(
              label,
              style: Theme.of(context).textTheme.bodySmall?.copyWith(color: tokens.textMuted),
            ),
          ],
        ),
      ),
    );
  }
}
