import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/state/config_state.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Docked bottom Windows 10-style Quick Controls Grid & PipeWire volume slider
/// inside the right-edge Action Center.
class QuickControlsSection extends ConsumerWidget {
  const QuickControlsSection({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final themeMode = ref.watch(configStateProvider.select((c) => c.themeMode));
    final network = ref.watch(systemStateProvider.select((s) => s.network));
    final audio = ref.watch(systemStateProvider.select((s) => s.audio));
    final dnd = ref.watch(shellUiStateProvider.select((s) => s.overlay.doNotDisturb));

    final isDark = themeMode == AnjuThemeMode.dark;
    final netIcon = !network.enabled || !network.connected
        ? Icons.wifi_off_rounded
        : (network.kind == NetworkKind.ethernet ? Icons.lan_outlined : Icons.wifi_rounded);

    return Container(
      padding: const EdgeInsets.fromLTRB(16, 14, 16, 16),
      decoration: BoxDecoration(
        color: tokens.surfaceElevated.withValues(alpha: 0.65),
        border: Border(top: BorderSide(color: tokens.borderHairline)),
      ),
      child: Column(
        mainAxisSize: MainAxisSize.min,
        crossAxisAlignment: CrossAxisAlignment.stretch,
        children: <Widget>[
          // 2x2 Quick Controls Grid
          Row(
            children: <Widget>[
              Expanded(
                child: _QuickControlTile(
                  key: const ValueKey<String>('quick-control-theme'),
                  icon: isDark ? Icons.dark_mode_outlined : Icons.light_mode_outlined,
                  title: isDark ? 'Dark Mode' : 'Light Mode',
                  subtitle: 'Appearance',
                  active: !isDark,
                  onTap: () => ref.read(configStateProvider.notifier).toggleThemeMode(),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _QuickControlTile(
                  key: const ValueKey<String>('quick-control-network'),
                  icon: netIcon,
                  title: 'Network',
                  subtitle: network.displayLabel,
                  active: network.connected,
                  showSuccessDot: network.connected,
                  onTap: () => ref.read(systemStateProvider.notifier).toggleNetwork(),
                ),
              ),
            ],
          ),
          const SizedBox(height: 8),
          Row(
            children: <Widget>[
              Expanded(
                child: _QuickControlTile(
                  key: const ValueKey<String>('quick-control-mute'),
                  icon: audio.muted ? Icons.volume_off_rounded : Icons.volume_up_rounded,
                  title: audio.muted ? 'Muted' : 'Audio',
                  subtitle: audio.muted ? 'Tap to unmute' : '${audio.percentage}% output',
                  active: !audio.muted,
                  onTap: () => ref.read(systemStateProvider.notifier).toggleMute(),
                ),
              ),
              const SizedBox(width: 8),
              Expanded(
                child: _QuickControlTile(
                  key: const ValueKey<String>('quick-control-dnd'),
                  icon: dnd ? Icons.do_not_disturb_on_outlined : Icons.notifications_none_rounded,
                  title: 'Do Not Disturb',
                  subtitle: dnd ? 'Toasts silenced' : 'Off',
                  active: dnd,
                  onTap: () => ref.read(shellUiStateProvider.notifier).toggleDoNotDisturb(),
                ),
              ),
            ],
          ),
          const SizedBox(height: 12),
          // PipeWire Volume Slider Card
          Container(
            padding: const EdgeInsets.fromLTRB(12, 10, 12, 8),
            decoration: BoxDecoration(
              color: tokens.surfaceSubtle,
              borderRadius: BorderRadius.circular(4),
              border: Border.all(color: tokens.borderHairline),
            ),
            child: Column(
              crossAxisAlignment: CrossAxisAlignment.start,
              children: <Widget>[
                Row(
                  children: <Widget>[
                    Icon(
                      audio.muted ? Icons.volume_off_rounded : Icons.volume_up_rounded,
                      size: 15,
                      color: audio.muted ? tokens.textMuted : tokens.textSecondary,
                    ),
                    const SizedBox(width: 8),
                    Expanded(
                      child: Text(
                        audio.sinkName ?? 'Output Volume',
                        maxLines: 1,
                        overflow: TextOverflow.ellipsis,
                        style: Theme.of(context).textTheme.labelSmall?.copyWith(
                              color: tokens.textSecondary,
                            ),
                      ),
                    ),
                    Text(
                      audio.muted ? 'MUTE' : '${audio.percentage}%',
                      style: AnjuTypography.mono(
                        size: 11,
                        color: audio.muted ? tokens.textMuted : tokens.textPrimary,
                      ),
                    ),
                  ],
                ),
                SliderTheme(
                  data: Theme.of(context).sliderTheme.copyWith(
                        trackHeight: 3,
                        thumbShape: const RoundSliderThumbShape(enabledThumbRadius: 5.5),
                      ),
                  child: Slider(
                    key: const ValueKey<String>('action-center-volume-slider'),
                    value: audio.volume.clamp(0.0, 1.0),
                    onChanged: (value) => ref.read(systemStateProvider.notifier).setVolume(value),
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

class _QuickControlTile extends StatelessWidget {
  const _QuickControlTile({
    required this.icon,
    required this.title,
    required this.subtitle,
    required this.active,
    required this.onTap,
    this.showSuccessDot = false,
    super.key,
  });

  final IconData icon;
  final String title;
  final String subtitle;
  final bool active;
  final VoidCallback onTap;
  final bool showSuccessDot;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;

    return HoverSurfaceButton(
      height: 64,
      padding: const EdgeInsets.fromLTRB(11, 9, 11, 9),
      alignment: Alignment.topLeft,
      borderRadius: BorderRadius.circular(4),
      normalColor: active ? tokens.accentSubtle : tokens.surfaceSubtle,
      borderColor: active ? tokens.borderFocused : tokens.borderHairline,
      hoverBorderColor: tokens.borderFocused,
      onTap: onTap,
      child: Column(
        crossAxisAlignment: CrossAxisAlignment.start,
        mainAxisAlignment: MainAxisAlignment.spaceBetween,
        children: <Widget>[
          Row(
            children: <Widget>[
              Icon(
                icon,
                size: 16,
                color: active ? tokens.textPrimary : tokens.textSecondary,
              ),
              const Spacer(),
              if (showSuccessDot)
                Container(
                  width: 6,
                  height: 6,
                  decoration: BoxDecoration(
                    color: tokens.success,
                    shape: BoxShape.circle,
                  ),
                ),
            ],
          ),
          Column(
            crossAxisAlignment: CrossAxisAlignment.start,
            children: <Widget>[
              Text(
                title,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.labelMedium?.copyWith(
                      color: tokens.textPrimary,
                      fontWeight: FontWeight.w500,
                    ),
              ),
              Text(
                subtitle,
                maxLines: 1,
                overflow: TextOverflow.ellipsis,
                style: Theme.of(context).textTheme.labelSmall?.copyWith(
                      color: tokens.textSecondary,
                      fontSize: 10.5,
                    ),
              ),
            ],
          ),
        ],
      ),
    );
  }
}
