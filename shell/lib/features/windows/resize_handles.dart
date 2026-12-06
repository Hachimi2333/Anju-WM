import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Invisible 8-edge interactive resize border handles with accurate system
/// resize cursors forwarding resize drags to the compositor.
class ResizeHandles extends ConsumerWidget {
  const ResizeHandles({
    required this.windowId,
    super.key,
  });

  final int windowId;

  static const double _edgeThickness = 6;
  static const double _cornerSize = 10;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    return Stack(
      children: <Widget>[
        // Top edge
        Positioned(
          top: 0,
          left: _cornerSize,
          right: _cornerSize,
          height: _edgeThickness,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.top,
            cursor: SystemMouseCursors.resizeUpDown,
          ),
        ),
        // Bottom edge
        Positioned(
          bottom: 0,
          left: _cornerSize,
          right: _cornerSize,
          height: _edgeThickness,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.bottom,
            cursor: SystemMouseCursors.resizeUpDown,
          ),
        ),
        // Left edge
        Positioned(
          left: 0,
          top: _cornerSize,
          bottom: _cornerSize,
          width: _edgeThickness,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.left,
            cursor: SystemMouseCursors.resizeLeftRight,
          ),
        ),
        // Right edge
        Positioned(
          right: 0,
          top: _cornerSize,
          bottom: _cornerSize,
          width: _edgeThickness,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.right,
            cursor: SystemMouseCursors.resizeLeftRight,
          ),
        ),
        // Top-Left corner
        Positioned(
          top: 0,
          left: 0,
          width: _cornerSize,
          height: _cornerSize,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.topLeft,
            cursor: SystemMouseCursors.resizeUpLeftDownRight,
          ),
        ),
        // Top-Right corner
        Positioned(
          top: 0,
          right: 0,
          width: _cornerSize,
          height: _cornerSize,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.topRight,
            cursor: SystemMouseCursors.resizeUpRightDownLeft,
          ),
        ),
        // Bottom-Left corner
        Positioned(
          bottom: 0,
          left: 0,
          width: _cornerSize,
          height: _cornerSize,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.bottomLeft,
            cursor: SystemMouseCursors.resizeUpRightDownLeft,
          ),
        ),
        // Bottom-Right corner
        Positioned(
          bottom: 0,
          right: 0,
          width: _cornerSize,
          height: _cornerSize,
          child: _ResizeStrip(
            windowId: windowId,
            edge: ResizeEdge.bottomRight,
            cursor: SystemMouseCursors.resizeUpLeftDownRight,
          ),
        ),
      ],
    );
  }
}

class _ResizeStrip extends ConsumerWidget {
  const _ResizeStrip({
    required this.windowId,
    required this.edge,
    required this.cursor,
  });

  final int windowId;
  final ResizeEdge edge;
  final MouseCursor cursor;

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final notifier = ref.read(windowStateProvider.notifier);

    return MouseRegion(
      cursor: cursor,
      child: GestureDetector(
        behavior: HitTestBehavior.translucent,
        onPanStart: (details) {
          notifier
            ..focus(windowId)
            ..beginResize(windowId, edge, details.globalPosition.dx, details.globalPosition.dy);
        },
        onPanUpdate: (details) {
          notifier.updateResize(windowId, details.globalPosition.dx, details.globalPosition.dy);
        },
        onPanEnd: (_) => notifier.endResize(windowId),
        onPanCancel: () => notifier.endResize(windowId),
      ),
    );
  }
}
