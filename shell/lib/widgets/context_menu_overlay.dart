import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:material_ui/material_ui.dart';

/// A single entry inside an [AnjuContextMenuOverlay].
@immutable
class AnjuMenuItem {
  const AnjuMenuItem({
    required this.label,
    required this.onSelected,
    this.icon,
    this.shortcut,
    this.isDanger = false,
    this.isDividerBefore = false,
  });

  final String label;
  final VoidCallback onSelected;
  final IconData? icon;
  final String? shortcut;
  final bool isDanger;
  final bool isDividerBefore;
}

/// Specification for an active floating desktop context menu.
@immutable
class AnjuContextMenuRequest {
  const AnjuContextMenuRequest({
    required this.position,
    required this.items,
  });

  final Offset position;
  final List<AnjuMenuItem> items;
}

/// Crisp architectural floating context menu clamped cleanly inside viewport bounds.
class AnjuContextMenuOverlay extends StatelessWidget {
  const AnjuContextMenuOverlay({
    required this.request,
    required this.onDismiss,
    super.key,
  });

  final AnjuContextMenuRequest request;
  final VoidCallback onDismiss;

  static const double _menuWidth = 224;
  static const double _itemHeight = 32;
  static const double _verticalPadding = 12;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final screen = MediaQuery.sizeOf(context);
    final dividerCount = request.items.where((i) => i.isDividerBefore).length;
    final estimatedHeight =
        request.items.length * _itemHeight + dividerCount * 9 + _verticalPadding;

    final left =
        request.position.dx.clamp(8.0, (screen.width - _menuWidth - 8.0).clamp(8.0, screen.width));
    final top = request.position.dy
        .clamp(8.0, (screen.height - estimatedHeight - 52.0).clamp(8.0, screen.height));

    return Stack(
      children: <Widget>[
        Positioned.fill(
          child: GestureDetector(
            behavior: HitTestBehavior.translucent,
            onTap: onDismiss,
            onSecondaryTap: onDismiss,
          ),
        ),
        Positioned(
          left: left,
          top: top,
          width: _menuWidth,
          child: TweenAnimationBuilder<double>(
            tween: Tween<double>(begin: 0, end: 1),
            duration: AnjuMotion.fast,
            curve: AnjuMotion.decelerate,
            builder: (context, value, child) {
              return Opacity(
                opacity: value,
                child: Transform.translate(
                  offset: Offset(0, (1 - value) * 4),
                  child: child,
                ),
              );
            },
            child: Container(
              padding: const EdgeInsets.symmetric(vertical: 6),
              decoration: BoxDecoration(
                color: tokens.panelSurface,
                borderRadius: BorderRadius.circular(6),
                border: Border.all(color: tokens.borderHairline),
                boxShadow: tokens.popoverShadow,
              ),
              child: Column(
                mainAxisSize: MainAxisSize.min,
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  for (final item in request.items) ...<Widget>[
                    if (item.isDividerBefore)
                      Padding(
                        padding: const EdgeInsets.symmetric(vertical: 4),
                        child: Divider(height: 1, thickness: 1, color: tokens.borderHairline),
                      ),
                    Padding(
                      padding: const EdgeInsets.symmetric(horizontal: 6),
                      child: HoverSurfaceButton(
                        height: _itemHeight,
                        padding: const EdgeInsets.symmetric(horizontal: 8),
                        borderRadius: BorderRadius.circular(4),
                        hoverColor: item.isDanger
                            ? tokens.danger.withValues(alpha: 0.16)
                            : tokens.surfaceHover,
                        onTap: () {
                          onDismiss();
                          item.onSelected();
                        },
                        child: Row(
                          children: <Widget>[
                            if (item.icon != null) ...<Widget>[
                              Icon(
                                item.icon,
                                size: 15,
                                color: item.isDanger ? tokens.danger : tokens.textSecondary,
                              ),
                              const SizedBox(width: 10),
                            ],
                            Expanded(
                              child: Text(
                                item.label,
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                                      color: item.isDanger ? tokens.danger : tokens.textPrimary,
                                      fontSize: 12.5,
                                    ),
                              ),
                            ),
                            if (item.shortcut != null)
                              Text(
                                item.shortcut!,
                                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                      color: tokens.textMuted,
                                    ),
                              ),
                          ],
                        ),
                      ),
                    ),
                  ],
                ],
              ),
            ),
          ),
        ),
      ],
    );
  }
}
