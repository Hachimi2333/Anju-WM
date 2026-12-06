import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/state/workspace_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Shared geometry constants for window chrome and exclusive shell zones.
abstract final class AnjuChromeMetrics {
  static const double taskbarHeight = 44;
  static const double titlebarHeight = 34;
  static const double windowRadius = 8;
  static const double actionCenterWidth = 360;
}

/// Minimalist Server-Side Decoration (SSD) titlebar rendered exclusively when
/// `window.decoration == DecorationMode.serverSide`.
class WindowTitlebar extends ConsumerWidget {
  const WindowTitlebar({
    required this.window,
    super.key,
  });

  final WindowSnapshot window;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final windowsNotifier = ref.read(windowStateProvider.notifier);

    final bgColor = window.focused
        ? tokens.surfaceElevated
        : Color.alphaBlend(
            tokens.surfaceSubtle.withValues(alpha: 0.45),
            tokens.surfaceElevated,
          );

    final titleColor = window.focused ? tokens.textPrimary : tokens.textSecondary;
    final displayTitle = window.title.isNotEmpty ? window.title : window.appId;

    return AnimatedContainer(
      key: ValueKey<String>('window-titlebar-${window.id}'),
      duration: AnjuMotion.fast,
      curve: AnjuMotion.decelerate,
      height: AnjuChromeMetrics.titlebarHeight,
      decoration: BoxDecoration(
        color: bgColor,
        border: Border(
          bottom: BorderSide(color: tokens.borderHairline),
        ),
      ),
      child: Row(
        children: <Widget>[
          Expanded(
            child: GestureDetector(
              behavior: HitTestBehavior.opaque,
              onTapDown: (_) => windowsNotifier.focus(window.id),
              onDoubleTap: () => windowsNotifier.toggleMaximize(window),
              onPanStart: (details) {
                windowsNotifier
                  ..focus(window.id)
                  ..beginMove(window.id, details.globalPosition.dx, details.globalPosition.dy);
              },
              onPanUpdate: (details) {
                windowsNotifier.updateMove(
                  window.id,
                  details.globalPosition.dx,
                  details.globalPosition.dy,
                );
              },
              onPanEnd: (_) => windowsNotifier.endMove(window.id),
              onPanCancel: () => windowsNotifier.endMove(window.id),
              onSecondaryTapDown: (details) => _showWindowMenu(ref, details.globalPosition),
              child: Row(
                children: <Widget>[
                  const SizedBox(width: 10),
                  AppIconView(
                    appId: window.appId,
                    label: displayTitle,
                    iconPath: window.iconPath,
                    size: 16,
                    borderRadius: 3,
                  ),
                  const SizedBox(width: 8),
                  Expanded(
                    child: Text(
                      displayTitle,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.labelLarge?.copyWith(
                            color: titleColor,
                            fontSize: 12.5,
                            fontWeight: window.focused ? FontWeight.w500 : FontWeight.w400,
                          ),
                    ),
                  ),
                  const SizedBox(width: 8),
                ],
              ),
            ),
          ),
          _TitlebarControlButton(
            key: ValueKey<String>('window-minimize-${window.id}'),
            semanticLabel: 'Minimize',
            glyph: _TitlebarGlyph.minimize,
            focused: window.focused,
            onTap: () => windowsNotifier.minimize(window.id),
          ),
          _TitlebarControlButton(
            key: ValueKey<String>('window-maximize-${window.id}'),
            semanticLabel: window.isMaximized ? 'Restore' : 'Maximize',
            glyph: window.isMaximized ? _TitlebarGlyph.restore : _TitlebarGlyph.maximize,
            focused: window.focused,
            onTap: () => windowsNotifier.toggleMaximize(window),
          ),
          _TitlebarControlButton(
            key: ValueKey<String>('window-close-${window.id}'),
            semanticLabel: 'Close',
            glyph: _TitlebarGlyph.close,
            focused: window.focused,
            isClose: true,
            onTap: () => windowsNotifier.close(window.id),
          ),
        ],
      ),
    );
  }

  void _showWindowMenu(WidgetRef ref, Offset position) {
    final windowsNotifier = ref.read(windowStateProvider.notifier);
    final workspaces = ref.read(workspaceStateProvider).workspaces;

    final items = <AnjuMenuItem>[
      AnjuMenuItem(
        label: window.isMaximized ? 'Restore' : 'Maximize',
        icon: window.isMaximized ? Icons.filter_none_rounded : Icons.crop_square_rounded,
        onSelected: () => windowsNotifier.toggleMaximize(window),
      ),
      AnjuMenuItem(
        label: 'Minimize',
        icon: Icons.minimize_rounded,
        onSelected: () => windowsNotifier.minimize(window.id),
      ),
      AnjuMenuItem(
        label: 'Snap Left',
        icon: Icons.align_horizontal_left_rounded,
        shortcut: 'Super+Left',
        isDividerBefore: true,
        onSelected: () => windowsNotifier.snap(window.id, SnapZone.leftHalf),
      ),
      AnjuMenuItem(
        label: 'Snap Right',
        icon: Icons.align_horizontal_right_rounded,
        shortcut: 'Super+Right',
        onSelected: () => windowsNotifier.snap(window.id, SnapZone.rightHalf),
      ),
      for (final ws in workspaces)
        if (ws.index != window.workspace)
          AnjuMenuItem(
            label: 'Move to ${ws.name}',
            icon: Icons.drive_file_move_outlined,
            isDividerBefore: ws == workspaces.firstWhere((w) => w.index != window.workspace),
            onSelected: () => windowsNotifier.moveToWorkspace(window.id, ws.index),
          ),
      AnjuMenuItem(
        label: 'Close',
        icon: Icons.close_rounded,
        shortcut: 'Alt+F4',
        isDanger: true,
        isDividerBefore: true,
        onSelected: () => windowsNotifier.close(window.id),
      ),
    ];

    ref.read(shellUiStateProvider.notifier).showContextMenu(
          AnjuContextMenuRequest(position: position, items: items),
        );
  }
}

enum _TitlebarGlyph { minimize, maximize, restore, close }

class _TitlebarControlButton extends StatefulWidget {
  const _TitlebarControlButton({
    required this.semanticLabel,
    required this.glyph,
    required this.focused,
    required this.onTap,
    this.isClose = false,
    super.key,
  });

  final String semanticLabel;
  final _TitlebarGlyph glyph;
  final bool focused;
  final VoidCallback onTap;
  final bool isClose;

  @override
  State<_TitlebarControlButton> createState() => _TitlebarControlButtonState();
}

class _TitlebarControlButtonState extends State<_TitlebarControlButton> {
  bool _hovered = false;
  bool _pressed = false;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    var bg = Colors.transparent;
    if (_pressed) {
      bg = widget.isClose ? tokens.danger.withValues(alpha: 0.85) : tokens.surfacePressed;
    } else if (_hovered) {
      bg = widget.isClose ? tokens.danger : tokens.surfaceHover;
    }

    final fg = (_hovered || _pressed) && widget.isClose
        ? tokens.dangerForeground
        : (widget.focused ? tokens.textSecondary : tokens.textMuted);

    return Semantics(
      button: true,
      label: widget.semanticLabel,
      child: MouseRegion(
        cursor: SystemMouseCursors.click,
        onEnter: (_) => setState(() => _hovered = true),
        onExit: (_) => setState(() {
          _hovered = false;
          _pressed = false;
        }),
        child: GestureDetector(
          behavior: HitTestBehavior.opaque,
          onTapDown: (_) => setState(() => _pressed = true),
          onTapUp: (_) => setState(() => _pressed = false),
          onTapCancel: () => setState(() => _pressed = false),
          onTap: widget.onTap,
          child: AnimatedContainer(
            duration: AnjuMotion.fast,
            curve: AnjuMotion.decelerate,
            width: 38,
            height: AnjuChromeMetrics.titlebarHeight,
            color: bg,
            alignment: Alignment.center,
            child: CustomPaint(
              size: const Size(10, 10),
              painter: _WindowControlGlyphPainter(
                glyph: widget.glyph,
                color: fg,
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _WindowControlGlyphPainter extends CustomPainter {
  const _WindowControlGlyphPainter({
    required this.glyph,
    required this.color,
  });

  final _TitlebarGlyph glyph;
  final Color color;

  @override
  void paint(Canvas canvas, Size size) {
    final paint = Paint()
      ..color = color
      ..strokeWidth = 1.25
      ..strokeCap = StrokeCap.square
      ..style = PaintingStyle.stroke;

    switch (glyph) {
      case _TitlebarGlyph.minimize:
        canvas.drawLine(
          Offset(0.5, size.height * 0.55),
          Offset(size.width - 0.5, size.height * 0.55),
          paint,
        );
      case _TitlebarGlyph.maximize:
        canvas.drawRect(
          Rect.fromLTWH(0.75, 0.75, size.width - 1.5, size.height - 1.5),
          paint,
        );
      case _TitlebarGlyph.restore:
        final front = Rect.fromLTWH(0.75, 2.5, size.width - 3.25, size.height - 3.25);
        canvas.drawRect(front, paint);
        final backPath = Path()
          ..moveTo(2.75, 2.5)
          ..lineTo(2.75, 0.75)
          ..lineTo(size.width - 0.75, 0.75)
          ..lineTo(size.width - 0.75, size.height - 2.75)
          ..lineTo(size.width - 2.5, size.height - 2.75);
        canvas.drawPath(backPath, paint);
      case _TitlebarGlyph.close:
        canvas
          ..drawLine(
            const Offset(0.75, 0.75),
            Offset(size.width - 0.75, size.height - 0.75),
            paint,
          )
          ..drawLine(
            Offset(size.width - 0.75, 0.75),
            Offset(0.75, size.height - 0.75),
            paint,
          );
    }
  }

  @override
  bool shouldRepaint(covariant _WindowControlGlyphPainter oldDelegate) {
    return oldDelegate.glyph != glyph || oldDelegate.color != color;
  }
}
