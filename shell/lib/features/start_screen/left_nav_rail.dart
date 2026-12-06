import 'dart:io';

import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Authentic Windows 10 Full-Screen Start left navigation rail.
///
/// Top: Pinned Tiles / All Apps A-Z switcher.
/// Bottom: Circular `anju.png` avatar, instant Dark/Light toggle, and Power menu.
class LeftNavRail extends ConsumerStatefulWidget {
  const LeftNavRail({super.key});

  @override
  ConsumerState<LeftNavRail> createState() => _LeftNavRailState();
}

class _LeftNavRailState extends ConsumerState<LeftNavRail> {
  bool _powerMenuOpen = false;

  String get _username {
    final envUser = Platform.environment['USER'] ?? Platform.environment['USERNAME'];
    if (envUser != null && envUser.trim().isNotEmpty) {
      return envUser.trim();
    }
    return 'Anju';
  }

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final activeTab = ref.watch(shellUiStateProvider.select((s) => s.startNavTab));
    final themeMode = ref.watch(configStateProvider.select((c) => c.themeMode));
    final isDark = themeMode == AnjuThemeMode.dark;

    return Stack(
      clipBehavior: Clip.none,
      children: <Widget>[
        Container(
          key: const ValueKey<String>('start-left-nav-rail'),
          width: 58,
          decoration: BoxDecoration(
            color: tokens.panelSurface.withValues(alpha: 0.72),
            border: Border(right: BorderSide(color: tokens.borderHairline)),
          ),
          padding: const EdgeInsets.symmetric(vertical: 16),
          child: Column(
            children: <Widget>[
              _RailNavButton(
                key: const ValueKey<String>('start-nav-pinned'),
                icon: Icons.grid_view_rounded,
                tooltip: 'Pinned Tiles',
                active: activeTab == StartNavTab.pinned,
                onTap: () {
                  setState(() => _powerMenuOpen = false);
                  ref.read(shellUiStateProvider.notifier)
                    ..setStartSearchQuery('')
                    ..setStartNavTab(StartNavTab.pinned);
                },
              ),
              const SizedBox(height: 6),
              _RailNavButton(
                key: const ValueKey<String>('start-nav-all-apps'),
                icon: Icons.format_list_bulleted_rounded,
                tooltip: 'All Apps (A-Z)',
                active: activeTab == StartNavTab.allApps,
                onTap: () {
                  setState(() => _powerMenuOpen = false);
                  ref.read(shellUiStateProvider.notifier)
                    ..setStartSearchQuery('')
                    ..setStartNavTab(StartNavTab.allApps);
                },
              ),
              const Spacer(),
              // Nabari Anju user avatar
              Tooltip(
                message: _username,
                child: Container(
                  width: 34,
                  height: 34,
                  decoration: BoxDecoration(
                    shape: BoxShape.circle,
                    color: tokens.surfaceElevated,
                    border: Border.all(color: tokens.borderFocused, width: 1.25),
                  ),
                  clipBehavior: Clip.antiAlias,
                  child: Image.asset(
                    'assets/images/anju.png',
                    fit: BoxFit.cover,
                    errorBuilder: (_, __, ___) => Center(
                      child: Text(
                        _username.substring(0, 1).toUpperCase(),
                        style: Theme.of(context).textTheme.labelMedium,
                      ),
                    ),
                  ),
                ),
              ),
              const SizedBox(height: 12),
              _RailNavButton(
                key: const ValueKey<String>('start-rail-theme-toggle'),
                icon: isDark ? Icons.light_mode_outlined : Icons.dark_mode_outlined,
                tooltip: isDark ? 'Switch to Light Mode' : 'Switch to Dark Mode',
                active: false,
                onTap: () {
                  setState(() => _powerMenuOpen = false);
                  ref.read(configStateProvider.notifier).toggleThemeMode();
                },
              ),
              const SizedBox(height: 6),
              _RailNavButton(
                key: const ValueKey<String>('start-rail-power-button'),
                icon: Icons.power_settings_new_rounded,
                tooltip: 'Power',
                active: _powerMenuOpen,
                onTap: () => setState(() => _powerMenuOpen = !_powerMenuOpen),
              ),
            ],
          ),
        ),
        if (_powerMenuOpen)
          Positioned(
            left: 66,
            bottom: 16,
            child: _PowerPopover(
              username: _username,
              onSelect: (action) {
                setState(() => _powerMenuOpen = false);
                ref.read(systemStateProvider.notifier).powerAction(action);
              },
            ),
          ),
      ],
    );
  }
}

class _RailNavButton extends StatelessWidget {
  const _RailNavButton({
    required this.icon,
    required this.tooltip,
    required this.active,
    required this.onTap,
    super.key,
  });

  final IconData icon;
  final String tooltip;
  final bool active;
  final VoidCallback onTap;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    return SizedBox(
      width: 58,
      height: 42,
      child: Stack(
        alignment: Alignment.center,
        children: <Widget>[
          HoverSurfaceButton(
            width: 42,
            height: 38,
            borderRadius: BorderRadius.circular(5),
            isActive: active,
            activeColor: tokens.accentSubtle,
            tooltip: tooltip,
            semanticLabel: tooltip,
            onTap: onTap,
            child: Icon(
              icon,
              size: 19,
              color: active ? tokens.textPrimary : tokens.textSecondary,
            ),
          ),
          if (active)
            Positioned(
              left: 0,
              child: Container(
                width: 2.5,
                height: 20,
                decoration: BoxDecoration(
                  color: tokens.accent,
                  borderRadius: const BorderRadius.horizontal(right: Radius.circular(2)),
                ),
              ),
            ),
        ],
      ),
    );
  }
}

class _PowerPopover extends StatelessWidget {
  const _PowerPopover({
    required this.username,
    required this.onSelect,
  });

  final String username;
  final ValueChanged<PowerAction> onSelect;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    return TweenAnimationBuilder<double>(
      key: const ValueKey<String>('start-power-popover'),
      tween: Tween<double>(begin: 0, end: 1),
      duration: AnjuMotion.fast,
      curve: AnjuMotion.decelerate,
      builder: (context, progress, child) {
        return Opacity(
          opacity: progress,
          child: Transform.translate(
            offset: Offset((1 - progress) * -6, 0),
            child: child,
          ),
        );
      },
      child: Container(
        width: 200,
        padding: const EdgeInsets.symmetric(vertical: 8),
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
            Padding(
              padding: const EdgeInsets.fromLTRB(12, 2, 12, 8),
              child: Text(
                username,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: tokens.textSecondary,
                    ),
              ),
            ),
            Divider(height: 1, thickness: 1, color: tokens.borderHairline),
            const SizedBox(height: 4),
            _PowerRow(
              label: 'Log Out',
              icon: Icons.logout_rounded,
              onTap: () => onSelect(PowerAction.logout),
            ),
            _PowerRow(
              label: 'Suspend',
              icon: Icons.bedtime_outlined,
              onTap: () => onSelect(PowerAction.suspend),
            ),
            _PowerRow(
              label: 'Reboot',
              icon: Icons.restart_alt_rounded,
              onTap: () => onSelect(PowerAction.reboot),
            ),
            _PowerRow(
              label: 'Shut Down',
              icon: Icons.power_settings_new_rounded,
              isDanger: true,
              onTap: () => onSelect(PowerAction.shutdown),
            ),
          ],
        ),
      ),
    );
  }
}

class _PowerRow extends StatelessWidget {
  const _PowerRow({
    required this.label,
    required this.icon,
    required this.onTap,
    this.isDanger = false,
  });

  final String label;
  final IconData icon;
  final VoidCallback onTap;
  final bool isDanger;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    return Padding(
      padding: const EdgeInsets.symmetric(horizontal: 6),
      child: HoverSurfaceButton(
        height: 34,
        padding: const EdgeInsets.symmetric(horizontal: 8),
        borderRadius: BorderRadius.circular(4),
        hoverColor: isDanger ? tokens.danger.withValues(alpha: 0.16) : tokens.surfaceHover,
        onTap: onTap,
        child: Row(
          children: <Widget>[
            Icon(
              icon,
              size: 16,
              color: isDanger ? tokens.danger : tokens.textSecondary,
            ),
            const SizedBox(width: 10),
            Text(
              label,
              style: Theme.of(context).textTheme.bodyMedium?.copyWith(
                    color: isDanger ? tokens.danger : tokens.textPrimary,
                  ),
            ),
          ],
        ),
      ),
    );
  }
}
