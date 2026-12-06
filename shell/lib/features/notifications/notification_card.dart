import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/theme/anju_motion.dart';
import 'package:anju_shell/theme/anju_theme.dart';
import 'package:anju_shell/theme/anju_typography.dart';
import 'package:anju_shell/widgets/app_icon_view.dart';
import 'package:material_ui/material_ui.dart';

/// Restrained architectural notification card shared by Action Center and live toasts.
class NotificationCard extends StatefulWidget {
  const NotificationCard({
    required this.item,
    required this.onDismiss,
    this.elevated = false,
    super.key,
  });

  final NotificationItem item;
  final VoidCallback onDismiss;
  final bool elevated;

  @override
  State<NotificationCard> createState() => _NotificationCardState();
}

class _NotificationCardState extends State<NotificationCard> {
  bool _hovered = false;

  @override
  Widget build(BuildContext context) {
    final tokens = context.anju;
    final isCritical = widget.item.urgency == NotificationUrgency.critical;
    final accentBarColor = isCritical ? tokens.danger : tokens.accent.withValues(alpha: 0.72);
    final timeLabel = _formatTime(widget.item.timestampMs);

    return MouseRegion(
      onEnter: (_) => setState(() => _hovered = true),
      onExit: (_) => setState(() => _hovered = false),
      child: AnimatedContainer(
        duration: AnjuMotion.fast,
        curve: AnjuMotion.decelerate,
        decoration: BoxDecoration(
          color: widget.elevated ? tokens.panelSurface : tokens.surfaceElevated,
          borderRadius: BorderRadius.circular(6),
          border: Border.all(
            color: _hovered ? tokens.borderStrong : tokens.borderHairline,
          ),
          boxShadow: widget.elevated ? tokens.popoverShadow : const <BoxShadow>[],
        ),
        clipBehavior: Clip.antiAlias,
        child: IntrinsicHeight(
          child: Row(
            crossAxisAlignment: CrossAxisAlignment.stretch,
            children: <Widget>[
              Container(width: 2.5, color: accentBarColor),
              Expanded(
                child: Padding(
                  padding: const EdgeInsets.fromLTRB(12, 10, 10, 11),
                  child: Column(
                    crossAxisAlignment: CrossAxisAlignment.start,
                    mainAxisSize: MainAxisSize.min,
                    children: <Widget>[
                      Row(
                        children: <Widget>[
                          AppIconView(
                            appId: widget.item.appName,
                            label: widget.item.appName,
                            iconPath: widget.item.appIcon,
                            size: 15,
                            borderRadius: 3,
                          ),
                          const SizedBox(width: 6),
                          Expanded(
                            child: Text(
                              widget.item.appName,
                              maxLines: 1,
                              overflow: TextOverflow.ellipsis,
                              style: Theme.of(context).textTheme.labelSmall?.copyWith(
                                    color: tokens.textSecondary,
                                  ),
                            ),
                          ),
                          if (timeLabel.isNotEmpty) ...<Widget>[
                            Text(
                              timeLabel,
                              style: AnjuTypography.mono(
                                size: 10,
                                color: tokens.textMuted,
                                weight: FontWeight.w400,
                              ),
                            ),
                            const SizedBox(width: 6),
                          ],
                          Semantics(
                            button: true,
                            label: 'Dismiss notification',
                            child: GestureDetector(
                              key: ValueKey<String>('notification-dismiss-${widget.item.id}'),
                              behavior: HitTestBehavior.opaque,
                              onTap: widget.onDismiss,
                              child: MouseRegion(
                                cursor: SystemMouseCursors.click,
                                child: Padding(
                                  padding: const EdgeInsets.all(2),
                                  child: Icon(
                                    Icons.close_rounded,
                                    size: 14,
                                    color: _hovered ? tokens.textPrimary : tokens.textMuted,
                                  ),
                                ),
                              ),
                            ),
                          ),
                        ],
                      ),
                      if (widget.item.summary.isNotEmpty) ...<Widget>[
                        const SizedBox(height: 5),
                        Text(
                          widget.item.summary,
                          maxLines: 2,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.labelLarge?.copyWith(
                                color: tokens.textPrimary,
                                fontWeight: FontWeight.w500,
                              ),
                        ),
                      ],
                      if (widget.item.body.isNotEmpty) ...<Widget>[
                        const SizedBox(height: 3),
                        Text(
                          widget.item.body,
                          maxLines: 3,
                          overflow: TextOverflow.ellipsis,
                          style: Theme.of(context).textTheme.bodySmall?.copyWith(
                                color: tokens.textSecondary,
                                height: 1.4,
                              ),
                        ),
                      ],
                    ],
                  ),
                ),
              ),
            ],
          ),
        ),
      ),
    );
  }

  static String _formatTime(int timestampMs) {
    if (timestampMs <= 0) {
      return '';
    }
    final dt = DateTime.fromMillisecondsSinceEpoch(timestampMs);
    final hh = dt.hour.toString().padLeft(2, '0');
    final mm = dt.minute.toString().padLeft(2, '0');
    return '$hh:$mm';
  }
}
