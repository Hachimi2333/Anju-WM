import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/features/windows/window_titlebar.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/widgets/hover_surface_button.dart';
import 'package:flutter/gestures.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Right-hand system tray indicators (Network + Audio volume with scroll control).
class SystemTray extends ConsumerWidget {
  const SystemTray({super.key});

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final audio = ref.watch(systemStateProvider.select((s) => s.audio));
    final network = ref.watch(systemStateProvider.select((s) => s.network));

    final IconData netIcon;
    if (!network.enabled || !network.connected) {
      netIcon = Icons.wifi_off_rounded;
    } else if (network.kind == NetworkKind.ethernet) {
      netIcon = Icons.lan_outlined;
    } else {
      netIcon = Icons.wifi_rounded;
    }

    final IconData volIcon;
    if (audio.muted || audio.volume <= 0.001) {
      volIcon = Icons.volume_off_rounded;
    } else if (audio.volume < 0.35) {
      volIcon = Icons.volume_mute_rounded;
    } else if (audio.volume < 0.7) {
      volIcon = Icons.volume_down_rounded;
    } else {
      volIcon = Icons.volume_up_rounded;
    }

    return Row(
      mainAxisSize: MainAxisSize.min,
      children: <Widget>[
        HoverSurfaceButton(
          key: const ValueKey<String>('tray-network-button'),
          width: 34,
          height: AnjuChromeMetrics.taskbarHeight,
          borderRadius: BorderRadius.zero,
          tooltip: 'Network: ${network.displayLabel}',
          semanticLabel: 'Network status',
          onTap: () => ref.read(shellUiStateProvider.notifier).toggleActionCenter(),
          child: Stack(
            clipBehavior: Clip.none,
            children: <Widget>[
              Icon(
                netIcon,
                size: 16,
                color: network.connected ? tokens.textPrimary : tokens.textMuted,
              ),
              if (network.connected)
                Positioned(
                  right: -2,
                  bottom: -1,
                  child: Container(
                    width: 5,
                    height: 5,
                    decoration: BoxDecoration(
                      color: tokens.success,
                      shape: BoxShape.circle,
                    ),
                  ),
                ),
            ],
          ),
        ),
        Listener(
          onPointerSignal: (event) {
            if (event is PointerScrollEvent) {
              final delta = event.scrollDelta.dy < 0 ? 0.05 : -0.05;
              final next = (audio.volume + delta).clamp(0.0, 1.0);
              ref.read(systemStateProvider.notifier).setVolume(next);
            }
          },
          child: HoverSurfaceButton(
            key: const ValueKey<String>('tray-volume-button'),
            width: 34,
            height: AnjuChromeMetrics.taskbarHeight,
            borderRadius: BorderRadius.zero,
            tooltip: audio.muted ? 'Audio: Muted' : 'Volume: ${audio.percentage}%',
            semanticLabel: 'Audio volume',
            onTap: () => ref.read(shellUiStateProvider.notifier).toggleActionCenter(),
            onSecondaryTapDown: (_) => ref.read(systemStateProvider.notifier).toggleMute(),
            child: Icon(
              volIcon,
              size: 16,
              color: audio.muted ? tokens.textMuted : tokens.textPrimary,
            ),
          ),
        ),
      ],
    );
  }
}
