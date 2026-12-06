import 'package:anju_shell/bridge/dto/apps_dto.dart';
import 'package:anju_shell/features/start_screen/anju_signature_tile.dart';
import 'package:anju_shell/features/start_screen/app_tile.dart';
import 'package:anju_shell/features/start_screen/tile_group_section.dart';
import 'package:anju_shell/state/apps_state.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Multi-group Windows 10 tile grid canvas for the Full-Screen Start Screen.
class TileGrid extends ConsumerWidget {
  const TileGrid({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final groups = ref.watch(configStateProvider.select((c) => c.startTileGroups));
    final apps = ref.watch(appsStateProvider);
    final tokens = context.anju;
    final appsById = <String, DesktopAppEntry>{
      for (final app in apps) app.id.toLowerCase(): app,
    };

    return SingleChildScrollView(
      key: const ValueKey<String>('start-tile-grid'),
      padding: const EdgeInsets.only(top: 28, bottom: 32),
      child: Center(
        child: ConstrainedBox(
          constraints: const BoxConstraints(maxWidth: 1020),
          child: Wrap(
            spacing: 40,
            runSpacing: 32,
            children: <Widget>[
              // Signature workspace overview column
              SizedBox(
                width: StartTileMetrics.groupWidth,
                child: Column(
                  crossAxisAlignment: CrossAxisAlignment.start,
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    Padding(
                      padding: const EdgeInsets.only(left: 2, bottom: 12),
                      child: Text(
                        'Workspace',
                        style: Theme.of(context).textTheme.titleMedium?.copyWith(
                              color: tokens.textPrimary,
                              fontWeight: FontWeight.w500,
                              letterSpacing: 0.1,
                            ),
                      ),
                    ),
                    const AnjuSignatureTile(),
                  ],
                ),
              ),
              for (final group in groups)
                TileGroupSection(
                  group: group,
                  appsById: appsById,
                ),
            ],
          ),
        ),
      ),
    );
  }
}
