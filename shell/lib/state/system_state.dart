import 'dart:async';

import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/state/bridge_provider.dart';
import 'package:anju_shell/state/shell_ui_state.dart';
import 'package:flutter/foundation.dart';
import 'package:flutter_riverpod/flutter_riverpod.dart';

/// Audio, network, notification history, and transient toast queue state.
@immutable
class SystemState {
  const SystemState({
    this.audio = const AudioState(),
    this.network = const NetworkState(),
    this.notifications = const <NotificationItem>[],
    this.activeToasts = const <NotificationItem>[],
    this.hasUnreadNotifications = false,
  });

  final AudioState audio;
  final NetworkState network;
  final List<NotificationItem> notifications;
  final List<NotificationItem> activeToasts;
  final bool hasUnreadNotifications;

  SystemState copyWith({
    AudioState? audio,
    NetworkState? network,
    List<NotificationItem>? notifications,
    List<NotificationItem>? activeToasts,
    bool? hasUnreadNotifications,
  }) {
    return SystemState(
      audio: audio ?? this.audio,
      network: network ?? this.network,
      notifications: notifications ?? this.notifications,
      activeToasts: activeToasts ?? this.activeToasts,
      hasUnreadNotifications: hasUnreadNotifications ?? this.hasUnreadNotifications,
    );
  }
}

class SystemNotifier extends Notifier<SystemState> {
  static const int _maxHistory = 50;
  static const int _maxVisibleToasts = 3;

  @override
  SystemState build() {
    final bridge = ref.watch(compositorBridgeProvider);
    final sub = bridge.events.listen(_onEvent);
    ref.onDispose(sub.cancel);
    return const SystemState();
  }

  void _onEvent(CompositorEvent event) {
    switch (event) {
      case AudioChangedEvent(:final audio):
        state = state.copyWith(audio: audio);
      case NetworkChangedEvent(:final network):
        state = state.copyWith(network: network);
      case NotificationAddedEvent(:final notification):
        _addNotification(notification);
      case NotificationClosedEvent(:final id):
        _removeNotification(id);
      default:
        break;
    }
  }

  void _addNotification(NotificationItem item) {
    final updatedHistory = <NotificationItem>[
      item,
      ...state.notifications.where((n) => n.id != item.id),
    ];
    if (updatedHistory.length > _maxHistory) {
      updatedHistory.removeRange(_maxHistory, updatedHistory.length);
    }

    final overlay = ref.read(shellUiStateProvider).overlay;
    final showToast = !overlay.doNotDisturb && !overlay.actionCenterOpen;
    final updatedToasts = showToast
        ? <NotificationItem>[
            item,
            ...state.activeToasts.where((n) => n.id != item.id),
          ].take(_maxVisibleToasts).toList(growable: false)
        : state.activeToasts;

    state = state.copyWith(
      notifications: List<NotificationItem>.unmodifiable(updatedHistory),
      activeToasts: updatedToasts,
      hasUnreadNotifications: !overlay.actionCenterOpen,
    );
  }

  void _removeNotification(int id) {
    final updatedHistory = state.notifications.where((n) => n.id != id).toList(growable: false);
    final updatedToasts = state.activeToasts.where((n) => n.id != id).toList(growable: false);
    state = state.copyWith(
      notifications: updatedHistory,
      activeToasts: updatedToasts,
      hasUnreadNotifications: updatedHistory.isNotEmpty && state.hasUnreadNotifications,
    );
  }

  void setVolume(double volume) {
    final clamped = volume.clamp(0.0, 1.5);
    state = state.copyWith(audio: state.audio.copyWith(volume: clamped, muted: false));
    unawaited(ref.read(compositorBridgeProvider).setVolume(clamped));
  }

  void toggleMute() {
    state = state.copyWith(audio: state.audio.copyWith(muted: !state.audio.muted));
    unawaited(ref.read(compositorBridgeProvider).toggleMute());
  }

  void toggleNetwork() {
    final nextEnabled = !state.network.enabled;
    state = state.copyWith(network: state.network.copyWith(enabled: nextEnabled));
    unawaited(ref.read(compositorBridgeProvider).toggleNetwork(enabled: nextEnabled));
  }

  void dismissToast(int id) {
    state = state.copyWith(
      activeToasts: state.activeToasts.where((n) => n.id != id).toList(growable: false),
    );
  }

  void dismissNotification(int id) {
    _removeNotification(id);
    unawaited(ref.read(compositorBridgeProvider).dismissNotification(id));
  }

  void clearNotifications() {
    state = state.copyWith(
      notifications: const <NotificationItem>[],
      activeToasts: const <NotificationItem>[],
      hasUnreadNotifications: false,
    );
    unawaited(ref.read(compositorBridgeProvider).clearNotifications());
  }

  void markNotificationsRead() {
    if (!state.hasUnreadNotifications) {
      return;
    }
    state = state.copyWith(hasUnreadNotifications: false);
  }

  void powerAction(PowerAction action) {
    ref.read(shellUiStateProvider.notifier).closeAllOverlays();
    unawaited(ref.read(compositorBridgeProvider).powerAction(action));
  }
}

final NotifierProvider<SystemNotifier, SystemState> systemStateProvider =
    NotifierProvider<SystemNotifier, SystemState>(SystemNotifier.new);
