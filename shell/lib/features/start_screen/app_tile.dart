import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:anju_shell/widgets/context_menu_overlay.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Tile dimensions calibrated to a strict 4-column `296px` Win10 group grid:
/// - Small (1x1): `68 x 68`
/// - Medium (2x2): `144 x 144` (`68 * 2 + 8`)
/// - Wide (4x2): `296 x 144` (`144 * 2 + 8`)
abstract final class StartTileMetrics {
  static const double gap = 8;
  static const double smallSize = 68;
  static const double mediumSize = 144;
  static const double wideWidth = 296;
  static const double groupWidth = 296;
}

/// Editorial Windows 10 application tile with `4px` radius and `1px` hairline border.
class AppTile extends ConsumerWidget {
  const AppTile({
    required this.item,
    this.app,
    super.key,
  });

  final StartTileItem item;
  final DesktopAppEntry? app;

  String get _label {
    if (item.customLabel != null && item.customLabel!.isNotEmpty) {
      return item.customLabel!;
    }
    if (app != null && app!.name.isNotEmpty) {
      return app!.name;
    }
    final parts = item.appId.split('.');
    return parts.isNotEmpty ? parts.last : item.appId;
  }

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final double width;
    final double height;
    switch (item.size) {
      case TileSize.small:
        width = StartTileMetrics.smallSize;
        height = StartTileMetrics.smallSize;
      case TileSize.medium:
        width = StartTileMetrics.mediumSize;
        height = StartTileMetrics.mediumSize;
      case TileSize.wide:
        width = StartTileMetrics.wideWidth;
        height = StartTileMetrics.mediumSize;
    }

    return HoverSurfaceButton(
      key: ValueKey<String>('start-tile-${item.appId}'),
      width: width,
      height: height,
      borderRadius: BorderRadius.circular(4),
      normalColor: tokens.surfaceElevated,
      hoverColor: tokens.surfaceHover,
      pressedColor: tokens.surfacePressed,
      borderColor: tokens.borderHairline,
      hoverBorderColor: tokens.borderFocused,
      tooltip: item.size == TileSize.small ? _label : null,
      semanticLabel: _label,
      onTap: () => ref.read(appsStateProvider.notifier).launchApp(item.appId),
      onSecondaryTapDown: (details) => _showTileMenu(ref, details.globalPosition),
      child: _buildTileContent(context, tokens),
    );
  }

  Widget _buildTileContent(BuildContext context, AnjuThemeTokens tokens) {
    switch (item.size) {
      case TileSize.small:
        return Center(
          child: AppIconView(
            appId: item.appId,
            label: _label,
            iconPath: app?.iconPath,
            size: 26,
            borderRadius: 5,
          ),
        );
      case TileSize.medium:
        return Padding(
          padding: const EdgeInsets.all(12),
          child: Stack(
            children: <Widget>[
              Center(
                child: Padding(
                  padding: const EdgeInsets.only(bottom: 14),
                  child: AppIconView(
                    appId: item.appId,
                    label: _label,
                    iconPath: app?.iconPath,
                    size: 36,
                    borderRadius: 7,
                  ),
                ),
              ),
              Align(
                alignment: Alignment.bottomLeft,
                child: Text(
                  _label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: tokens.textPrimary,
                      ),
                ),
              ),
            ],
          ),
        );
      case TileSize.wide:
        final subtitle = app?.genericName ?? app?.comment ?? 'Application';
        return Padding(
          padding: const EdgeInsets.all(16),
          child: Row(
            children: <Widget>[
              AppIconView(
                appId: item.appId,
                label: _label,
                iconPath: app?.iconPath,
                size: 40,
                borderRadius: 8,
              ),
              const SizedBox(width: 14),
              Expanded(
                child: Column(
                  mainAxisAlignment: MainAxisAlignment.center,
                  crossAxisAlignment: CrossAxisAlignment.start,
                  children: <Widget>[
                    Text(
                      _label,
                      maxLines: 1,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.titleMedium?.copyWith(
                            color: tokens.textPrimary,
                          ),
                    ),
                    const SizedBox(height: 3),
                    Text(
                      subtitle,
                      maxLines: 2,
                      overflow: TextOverflow.ellipsis,
                      style: Theme.of(context).textTheme.bodySmall?.copyWith(
                            color: tokens.textSecondary,
                          ),
                    ),
                  ],
                ),
              ),
            ],
          ),
        );
    }
  }

  void _showTileMenu(WidgetRef ref, Offset position) {
    final configNotifier = ref.read(configStateProvider.notifier);
    final pinnedTaskbar = configNotifier.isPinnedToTaskbar(item.appId);

    ref.read(shellUiStateProvider.notifier).showContextMenu(
          AnjuContextMenuRequest(
            position: position,
            items: <AnjuMenuItem>[
              AnjuMenuItem(
                label: 'Open $_label',
                icon: Icons.open_in_new_rounded,
                onSelected: () => ref.read(appsStateProvider.notifier).launchApp(item.appId),
              ),
              AnjuMenuItem(
                label: pinnedTaskbar ? 'Unpin from Taskbar' : 'Pin to Taskbar',
                icon: Icons.push_pin_outlined,
                onSelected: () {
                  if (pinnedTaskbar) {
                    configNotifier.unpinFromTaskbar(item.appId);
                  } else {
                    configNotifier.pinToTaskbar(item.appId);
                  }
                },
              ),
              AnjuMenuItem(
                label: 'Resize: Small',
                icon: Icons.crop_square_rounded,
                isDividerBefore: true,
                onSelected: () => configNotifier.resizeStartTile(item.appId, TileSize.small),
              ),
              AnjuMenuItem(
                label: 'Resize: Medium',
                icon: Icons.grid_view_rounded,
                onSelected: () => configNotifier.resizeStartTile(item.appId, TileSize.medium),
              ),
              AnjuMenuItem(
                label: 'Resize: Wide',
                icon: Icons.view_agenda_outlined,
                onSelected: () => configNotifier.resizeStartTile(item.appId, TileSize.wide),
              ),
              AnjuMenuItem(
                label: 'Unpin from Start',
                icon: Icons.delete_outline_rounded,
                isDanger: true,
                isDividerBefore: true,
                onSelected: () => configNotifier.unpinFromStart(item.appId),
              ),
            ],
          ),
        );
  }
}
