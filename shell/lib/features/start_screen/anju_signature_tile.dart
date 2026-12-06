import 'package:anju_shell/state/system_state.dart';
import 'package:anju_shell/state/workspace_state.dart';
import 'package:anju_shell/theme/anju_palette.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';
import 'package:material_ui/material_ui.dart';

/// Restrained editorial signature wide tile displaying date, active desktop,
/// and subtle Nabari Anju visual identity without decorative clutter.
class AnjuSignatureTile extends ConsumerWidget {
  const AnjuSignatureTile({
    this.nowProvider,
    super.key,
  });

  final DateTime Function()? nowProvider;

  static const List<String> _weekdays = <String>[
    'Monday',
    'Tuesday',
    'Wednesday',
    'Thursday',
    'Friday',
    'Saturday',
    'Sunday',
  ];

  static const List<String> _months = <String>[
    'January',
    'February',
    'March',
    'April',
    'May',
    'June',
    'July',
    'August',
    'September',
    'October',
    'November',
    'December',
  ];

  @override
  Widget build(BuildContext context, WidgetRef ref) {
    final tokens = context.anju;
    final workspaces = ref.watch(workspaceStateProvider);
    final network = ref.watch(systemStateProvider.select((s) => s.network));
    final audio = ref.watch(systemStateProvider.select((s) => s.audio));

    final now = (nowProvider ?? DateTime.now)();
    final weekday = _weekdays[now.weekday - 1];
    final month = _months[now.month - 1];
    final day = now.day.toString().padLeft(2, '0');
    final activeDesktop = workspaces.workspaces.isNotEmpty
        ? workspaces
            .workspaces[workspaces.activeIndex.clamp(0, workspaces.workspaces.length - 1)].name
        : 'Desktop 1';

    return GestureDetector(
      behavior: HitTestBehavior.opaque,
      onTap: () {},
      child: Container(
        key: const ValueKey<String>('anju-signature-tile'),
        width: 296,
        height: 144,
        decoration: BoxDecoration(
          color: tokens.surfaceElevated,
          borderRadius: BorderRadius.circular(4),
          border: Border.all(color: tokens.borderHairline),
        ),
        child: Stack(
          children: <Widget>[
            // Subtle plum architectural left accent bar
            Positioned(
              left: 0,
              top: 0,
              bottom: 0,
              child: Container(
                width: 3,
                decoration: BoxDecoration(
                  color: tokens.accent,
                  borderRadius: const BorderRadius.horizontal(left: Radius.circular(3)),
                ),
              ),
            ),
            // Whisper-subtle diagonal plum tonal band on right edge
            Positioned(
              right: 0,
              top: 0,
              bottom: 0,
              width: 84,
              child: DecoratedBox(
                decoration: BoxDecoration(
                  color: (tokens.isDark ? AnjuPalette.hairShadow : tokens.surfaceSubtle)
                      .withValues(alpha: tokens.isDark ? 0.42 : 0.65),
                  borderRadius: const BorderRadius.horizontal(right: Radius.circular(3)),
                ),
              ),
            ),
            Padding(
              padding: const EdgeInsets.fromLTRB(18, 14, 14, 14),
              child: Row(
                crossAxisAlignment: CrossAxisAlignment.stretch,
                children: <Widget>[
                  Expanded(
                    child: Column(
                      crossAxisAlignment: CrossAxisAlignment.start,
                      children: <Widget>[
                        Text(
                          'ANJU WORKSPACE',
                          style: AnjuTypography.mono(
                            size: 10,
                            color: tokens.accent,
                            weight: FontWeight.w600,
                            letterSpacing: 1,
                          ),
                        ),
                        const SizedBox(height: 8),
                        Text(
                          '$month $day',
                          style: Theme.of(context).textTheme.headlineMedium?.copyWith(
                                fontSize: 22,
                                fontWeight: FontWeight.w500,
                                color: tokens.textPrimary,
                              ),
                        ),
                        const SizedBox(height: 2),
                        Text(
                          weekday,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: tokens.textSecondary,
                              ),
                        ),
                        const Spacer(),
                        Row(
                          children: <Widget>[
                            Container(
                              width: 6,
                              height: 6,
                              decoration: BoxDecoration(
                                color: network.connected ? tokens.success : tokens.textMuted,
                                shape: BoxShape.circle,
                              ),
                            ),
                            const SizedBox(width: 6),
                            Flexible(
                              child: Text(
                                '$activeDesktop · ${audio.muted ? 'Muted' : '${audio.percentage}%'}',
                                maxLines: 1,
                                overflow: TextOverflow.ellipsis,
                                style: AnjuTypography.mono(
                                  size: 10.5,
                                  color: tokens.textSecondary,
                                  weight: FontWeight.w400,
                                ),
                              ),
                            ),
                          ],
                        ),
                      ],
                    ),
                  ),
                  const SizedBox(width: 12),
                  Align(
                    alignment: Alignment.centerRight,
                    child: Container(
                      width: 56,
                      height: 56,
                      decoration: BoxDecoration(
                        shape: BoxShape.circle,
                        color: tokens.canvas,
                        border: Border.all(color: tokens.borderFocused),
                      ),
                      clipBehavior: Clip.antiAlias,
                      child: Image.asset(
                        'assets/images/anju.png',
                        fit: BoxFit.cover,
                        errorBuilder: (_, __, ___) => const SizedBox.shrink(),
                      ),
                    ),
                  ),
                ],
              ),
            ),
          ],
        ),
      ),
    );
  }
}
