import 'package:anju_shell/bridge/compositor_event.dart';
import 'package:anju_shell/bridge/dto/config_dto.dart';
import 'package:anju_shell/bridge/dto/system_dto.dart';
import 'package:anju_shell/bridge/dto/window_dto.dart';

/// Bidirectional contract between the Flutter shell and the Rust Wayland compositor.
abstract class CompositorBridge {
  Stream<CompositorEvent> get events;

  void start();
  void dispose();

  // --- anju/windows ---
  Future<void> focusWindow(int windowId);
  Future<void> closeWindow(int windowId);
  Future<void> minimizeWindow(int windowId);
  Future<void> maximizeWindow(int windowId);
  Future<void> restoreWindow(int windowId);
  Future<void> snapWindow(int windowId, SnapZone zone);
  Future<void> setWindowRect(int windowId, WindowRect rect);
  Future<void> moveWindowToWorkspace(int windowId, int workspace);

  // --- anju/input ---
  Future<void> beginMove(int windowId, double pointerX, double pointerY);
  Future<void> updateMove(int windowId, double pointerX, double pointerY);
  Future<void> endMove(int windowId);
  Future<void> beginResize(int windowId, ResizeEdge edge, double pointerX, double pointerY);
  Future<void> updateResize(int windowId, double pointerX, double pointerY);
  Future<void> endResize(int windowId);

  // --- anju/shell ---
  Future<void> switchWorkspace(int index);
  Future<void> toggleStartScreen();
  Future<void> toggleActionCenter();
  Future<void> toggleTaskView();
  Future<void> showDesktop();
  Future<void> setOverlayState(ShellOverlayState state);
  Future<void> selectAltTabWindow(int windowId);
  Future<void> requestInitialState();

  // --- anju/apps ---
  Future<void> launchApp(String appId);
  Future<void> launchCommand(String command);
  Future<void> refreshApps();

  // --- anju/system ---
  Future<void> setVolume(double volume);
  Future<void> toggleMute();
  Future<void> toggleNetwork({required bool enabled});
  Future<void> dismissNotification(int id);
  Future<void> clearNotifications();
  Future<void> powerAction(PowerAction action);

  // --- anju/config ---
  Future<void> setThemeMode(AnjuThemeMode mode);
  Future<void> updateConfig(AnjuConfig config);
}
