import 'package:anju_shell/bridge/dto/window_dto.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/window_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Centered minimalist Alt+Tab window switcher rendering live external `Texture`
/// thumbnails of open windows in the active workspace.
class AltTabSwitcher extends ConsumerWidget {
  const AltTabSwitcher({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final altTab = ref.watch(shellUiStateProvider.select((s) => s.altTab));
    if (!altTab.active || altTab.windowIds.isEmpty) {
      return const SizedBox.shrink();
    }

    final windowState = ref.watch(windowStateProvider);
    final tokens = context.anju;
    final items = <WindowSnapshot>[
      for (final id in altTab.windowIds)
        if (windowState.findById(id) != null) windowState.findById(id)!,
    ];

    if (items.isEmpty) {
      return const SizedBox.shrink();
    }

    final safeSelected = altTab.selectedIndex.clamp(0, items.length - 1);

    return Positioned.fill(
      child: Center(
        child: TweenAnimationBuilder<double>(
          key: const ValueKey<String>('anju-alt-tab-switcher'),
          tween: Tween<double>(begin: 0, end: 1),
          duration: const Duration(milliseconds: 140),
          curve: AnjuMotion.decelerate,
          builder: (context, progress, child) {
            return Opacity(
              opacity: progress,
              child: Transform.scale(
                scale: 0.98 + 0.02 * progress,
                child: child,
              ),
            );
          },
          child: ConstrainedBox(
            constraints: BoxConstraints(
              maxWidth: MediaQuery.sizeOf(context).width - 96,
            ),
            child: Container(
              padding: const EdgeInsets.all(14),
              decoration: BoxDecoration(
                color: tokens.panelSurface,
                borderRadius: BorderRadius.circular(8),
                border: Border.all(color: tokens.borderHairline),
                boxShadow: tokens.popoverShadow,
              ),
              child: SingleChildScrollView(
                scrollDirection: Axis.horizontal,
                child: Row(
                  mainAxisSize: MainAxisSize.min,
                  children: <Widget>[
                    for (var i = 0; i < items.length; i++) ...<Widget>[
                      if (i > 0) const SizedBox(width: 10),
                      _AltTabCard(
                        window: items[i],
                        selected: i == safeSelected,
                        onTap: () =>
                            ref.read(shellUiStateProvider.notifier).selectAltTabWindow(items[i].id),
                      ),
                    ],
                  ],
                ),
              ),
            ),
          ),
        ),
      ),
    );
  }
}

class _AltTabCard extends StatelessWidget {
  const _AltTabCard({
    required this.window,
    required this.selected,
    required this.onTap,
  });

  final WindowSnapshot window;
  final bool selected;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final label = window.title.isNotEmpty ? window.title : window.appId;
    final aspect = window.rect.width > 0 && window.rect.height > 0
        ? (window.rect.width / window.rect.height).clamp(0.8, 2.2)
        : 16 / 10;

    return HoverSurfaceButton(
      key: ValueKey<String>('alt-tab-card-${window.id}'),
      width: 212,
      height: 158,
      padding: const EdgeInsets.all(8),
      borderRadius: BorderRadius.circular(6),
      normalColor: selected ? tokens.accentSubtle : tokens.surfaceElevated,
      borderColor: selected ? tokens.borderFocused : tokens.borderHairline,
      hoverBorderColor: tokens.borderFocused,
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          Row(
            children: <Widget>[
              AppIconView(
                appId: window.appId,
                label: label,
                iconPath: window.iconPath,
                size: 16,
                borderRadius: 3,
              ),
              const SizedBox(width: 7),
              Expanded(
                child: Text(
                  label,
                  maxLines: 1,
                  overflow: TextOverflow.ellipsis,
                  style: Theme.of(context).textTheme.labelMedium?.copyWith(
                        color: tokens.textPrimary,
                        fontWeight: selected ? FontWeight.w600 : FontWeight.w400,
                      ),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Expanded(
            child: Container(
              decoration: BoxDecoration(
                color: tokens.canvas,
                borderRadius: BorderRadius.circular(4),
                border: Border.all(color: tokens.borderHairline),
              ),
              clipBehavior: Clip.antiAlias,
              alignment: Alignment.center,
              child: window.textureId >= 0
                  ? AspectRatio(
                      aspectRatio: aspect,
                      child: Texture(
                        textureId: window.textureId,
                      ),
                    )
                  : AppIconView(
                      appId: window.appId,
                      label: label,
                      iconPath: window.iconPath,
                      size: 32,
                      borderRadius: 6,
                    ),
            ),
          ),
        ],
      ),
    );
  }
}
