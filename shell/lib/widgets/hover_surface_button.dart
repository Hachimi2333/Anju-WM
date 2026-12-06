import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:material_ui/material_ui.dart';

/// Reusable desktop interactive surface with crisp hover/press transitions
/// and zero Material splash noise.
class HoverSurfaceButton extends StatefulWidget {
  const HoverSurfaceButton({
    required this.child,
    this.onTap,
    this.onSecondaryTapDown,
    this.padding = EdgeInsets.zero,
    this.borderRadius = const BorderRadius.all(Radius.circular(4)),
    this.normalColor = Colors.transparent,
    this.hoverColor,
    this.pressedColor,
    this.activeColor,
    this.borderColor,
    this.hoverBorderColor,
    this.isActive = false,
    this.tooltip,
    this.width,
    this.height,
    this.alignment = Alignment.center,
    this.semanticLabel,
    super.key,
  });

  final Widget child;
  final VoidCallback? onTap;
  final GestureTapDownCallback? onSecondaryTapDown;
  final EdgeInsetsGeometry padding;
  final BorderRadius borderRadius;
  final Color normalColor;
  final Color? hoverColor;
  final Color? pressedColor;
  final Color? activeColor;
  final Color? borderColor;
  final Color? hoverBorderColor;
  final bool isActive;
  final String? tooltip;
  final double? width;
  final double? height;
  final AlignmentGeometry alignment;
  final String? semanticLabel;

  @override
  State<HoverSurfaceButton> createState() => _HoverSurfaceButtonState();
}

class _HoverSurfaceButtonState extends State<HoverSurfaceButton> {
  bool _hovered = false;
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final enabled = widget.onTap != null || widget.onSecondaryTapDown != null;

    final effectiveHover = widget.hoverColor ?? tokens.surfaceHover;
    final effectivePressed = widget.pressedColor ?? tokens.surfacePressed;
    final effectiveActive = widget.activeColor ?? tokens.accentSubtle;

    var bg = widget.normalColor;
    if (_pressed && enabled) {
      bg = effectivePressed;
    } else if (_hovered && enabled) {
      bg = widget.isActive
          ? Color.alphaBlend(effectiveHover.withValues(alpha: 0.4), effectiveActive)
          : effectiveHover;
    } else if (widget.isActive) {
      bg = effectiveActive;
    }

    final border = (_hovered && enabled)
        ? (widget.hoverBorderColor ?? widget.borderColor)
        : widget.borderColor;

    Widget content = MouseRegion(
      cursor: enabled ? SystemMouseCursors.click : MouseCursor.defer,
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() {
        _hovered = false;
        _pressed = false;
      }),
      child: GestureDetector(
        behavior: HitTestBehavior.opaque,
        onTapDown: enabled ? (_) => setState(() => _pressed = true) : null,
        onTapUp: enabled ? (_) => setState(() => _pressed = false) : null,
        onTapCancel: enabled ? () => setState(() => _pressed = false) : null,
        onTap: widget.onTap,
        onSecondaryTapDown: widget.onSecondaryTapDown,
        child: AnimatedContainer(
          duration: AnjuMotion.fast,
          curve: AnjuMotion.decelerate,
          width: widget.width,
          height: widget.height,
          padding: widget.padding,
          alignment: widget.alignment,
          decoration: BoxDecoration(
            color: bg,
            borderRadius: widget.borderRadius,
            border: border != null ? Border.all(color: border) : null,
          ),
          child: widget.child,
        ),
      ),
    );

    if (widget.semanticLabel != null) {
      content = Semantics(
        button: true,
        label: widget.semanticLabel,
        child: content,
      );
    }

    if (widget.tooltip != null && widget.tooltip!.isNotEmpty) {
      content = Tooltip(
        message: widget.tooltip,
        waitDuration: const Duration(milliseconds: 500),
        decoration: BoxDecoration(
          color: tokens.panelSurface,
          borderRadius: BorderRadius.circular(4),
          border: Border.all(color: tokens.borderHairline),
          boxShadow: tokens.popoverShadow,
        ),
        textStyle: Theme.of(context).textTheme.bodySmall?.copyWith(color: tokens.textPrimary),
        child: content,
      );
    }

    return content;
  }
}
