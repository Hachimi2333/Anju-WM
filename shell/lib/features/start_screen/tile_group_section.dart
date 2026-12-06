import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/features/start_screen/app_tile.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:material_ui/material_ui.dart';

/// A single titled Windows 10 tile group rendered inside the Start Screen grid.
class TileGroupSection extends StatelessWidget {
  const TileGroupSection({
    required this.group,
    required this.appsById,
    this.leadingWidgets = const <Widget>[],
    super.key,
  });

  final StartTileGroup group;
  final Map<String, DesktopAppEntry> appsById;
  final List<Widget> leadingWidgets;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    return SizedBox(
      width: StartTileMetrics.groupWidth,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisSize: MainAxisSize.min,
        children: <Widget>[
          Padding(
            padding: const EdgeInsets.only(left: 2, bottom: 12),
            child: Text(
              group.title,
              style: Theme.of(context).textTheme.titleMedium?.copyWith(
                    color: tokens.textPrimary,
                    fontWeight: FontWeight.w500,
                    letterSpacing: 0.1,
                  ),
            ),
          ),
          Wrap(
            spacing: StartTileMetrics.gap,
            runSpacing: StartTileMetrics.gap,
            children: <Widget>[
              ...leadingWidgets,
              for (final item in group.items)
                AppTile(
                  item: item,
                  app: appsById[item.appId.toLowerCase()],
                ),
            ],
          ),
        ],
      ),
    );
  }
}
