//! Inbound `ShellCommand` and Flutter system-channel dispatcher.

use anju_flutter::{PlatformEvent, SystemChannelEvent};
use anju_protocol::{ShellCommand, SnapPreviewState, SnapZone};
use anju_services::config::save_config;
use tracing::{debug, warn};

use crate::bridge::emitter;
use crate::state::AnjuState;

/// Handles any incoming message delivered from `libflutter_engine.so`.
pub fn dispatch_platform_event(state: &mut AnjuState, event: PlatformEvent) {
    match event {
        PlatformEvent::Custom(msg) => {
            if !msg.is_anju_channel() {
                debug!(channel = %msg.channel, "ignoring non-anju custom channel message");
                return;
            }
            match msg.decode_shell_command() {
                Ok(cmd) => dispatch_shell_command(state, cmd),
                Err(err) => {
                    warn!(
                        channel = %msg.channel,
                        error = %err,
                        "failed to decode ShellCommand JSON from Flutter"
                    );
                }
            }
        }
        PlatformEvent::System(sys_evt) => dispatch_system_event(state, sys_evt),
    }
}

fn dispatch_system_event(state: &mut AnjuState, event: SystemChannelEvent) {
    match &event {
        SystemChannelEvent::TextInputSetClient { .. }
        | SystemChannelEvent::TextInputShow
        | SystemChannelEvent::TextInputHide
        | SystemChannelEvent::TextInputClearClient
        | SystemChannelEvent::TextInputSetEditingState(_) => {
            state.text_input.handle_system_event(&event);
        }
        SystemChannelEvent::SetMouseCursor { kind, .. } => {
            state.set_cursor_shape(kind);
        }
        SystemChannelEvent::ClipboardSet(text) => {
            state.set_clipboard_text(text.clone());
        }
        SystemChannelEvent::ClipboardGetRequest { .. } => {
            if let SystemChannelEvent::ClipboardGetRequest { responder } = event {
                responder.respond(state.clipboard_text.as_deref());
            }
        }
    }
}

fn dispatch_shell_command(state: &mut AnjuState, command: ShellCommand) {
    debug!(?command, "dispatching ShellCommand from Flutter");
    match command {
        // --- anju/windows ---
        ShellCommand::FocusWindow { window_id } => {
            state.close_shell_overlays();
            if state.wm.focus_window(window_id) {
                state.sync_keyboard_focus_to_wm();
                state.configure_all_toplevels();
                emitter::emit_windows(state);
                emitter::emit_workspaces(state);
            }
        }
        ShellCommand::CloseWindow { window_id } => {
            state.send_close_to_window(window_id);
        }
        ShellCommand::MinimizeWindow { window_id } => {
            if state.wm.minimize_window(window_id) {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::MaximizeWindow { window_id } => {
            if state.wm.maximize_window(window_id) {
                state.configure_window(window_id);
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::RestoreWindow { window_id } => {
            if state.wm.restore_window(window_id) {
                state.configure_window(window_id);
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::SnapWindow { window_id, zone } => {
            if state.wm.snap_window(window_id, zone) {
                state.configure_window(window_id);
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::SetWindowRect { window_id, rect } => {
            if state.wm.set_window_rect(window_id, rect) {
                state.configure_window(window_id);
                emitter::emit_windows(state);
            }
        }
        ShellCommand::MoveWindowToWorkspace {
            window_id,
            workspace,
        } => {
            if state.wm.move_window_to_workspace(window_id, workspace) {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
                emitter::emit_workspaces(state);
            }
        }

        // --- anju/input ---
        ShellCommand::BeginMove {
            window_id,
            pointer_x,
            pointer_y,
        } => {
            if state
                .input_router
                .begin_move(&mut state.wm, window_id, pointer_x, pointer_y)
            {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::UpdateMove {
            window_id: _,
            pointer_x,
            pointer_y,
        } => {
            state.advance_interactive_grab(pointer_x, pointer_y);
        }
        ShellCommand::EndMove { window_id: _ } => {
            state.finish_interactive_grab();
        }
        ShellCommand::BeginResize {
            window_id,
            edge,
            pointer_x,
            pointer_y,
        } => {
            if state
                .input_router
                .begin_resize(&mut state.wm, window_id, edge, pointer_x, pointer_y)
            {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::UpdateResize {
            window_id: _,
            pointer_x,
            pointer_y,
        } => {
            state.advance_interactive_grab(pointer_x, pointer_y);
        }
        ShellCommand::EndResize { window_id: _ } => {
            state.finish_interactive_grab();
        }

        // --- anju/shell ---
        ShellCommand::SwitchWorkspace { index } => {
            state.close_shell_overlays();
            if state.wm.switch_workspace(index) {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_workspaces(state);
                emitter::emit_windows(state);
            }
        }
        ShellCommand::ToggleStartScreen => {
            state.toggle_start_screen();
        }
        ShellCommand::ToggleActionCenter => {
            state.toggle_action_center();
        }
        ShellCommand::ToggleTaskView => {
            state.toggle_task_view();
        }
        ShellCommand::ShowDesktop => {
            state.close_shell_overlays();
            if state.wm.toggle_show_desktop() {
                state.sync_keyboard_focus_to_wm();
                emitter::emit_windows(state);
            }
        }
        ShellCommand::SetOverlayState { state: next } => {
            state.overlays = next;
            if next.start_screen_open || next.action_center_open || next.task_view_open {
                state.clear_client_keyboard_focus();
            } else {
                state.sync_keyboard_focus_to_wm();
            }
            emitter::emit_overlay_state(state);
        }
        ShellCommand::SelectAltTabWindow { window_id } => {
            state.wm.cancel_alt_tab();
            state.keybindings.set_alt_tab_active(false);
            state.wm.focus_window(window_id);
            state.sync_keyboard_focus_to_wm();
            emitter::emit_alt_tab(state);
            emitter::emit_windows(state);
        }
        ShellCommand::RequestInitialState => {
            emitter::emit_initial_state(state);
            // Re-clear any stale snap preview on fresh shell attach.
            emitter::emit_snap_preview(
                state,
                SnapPreviewState {
                    zone: SnapZone::None,
                    rect: None,
                },
            );
        }

        // --- anju/apps ---
        ShellCommand::LaunchApp { app_id } => {
            state.close_shell_overlays();
            state.launch_app_by_id(&app_id);
        }
        ShellCommand::LaunchCommand { command } => {
            state.close_shell_overlays();
            state.launch_raw_command(&command);
        }
        ShellCommand::RefreshApps => {
            if let Some(services) = &state.services {
                services.refresh_applications();
            }
        }

        // --- anju/system ---
        ShellCommand::SetVolume { volume } => {
            if let Some(services) = &state.services {
                services.set_volume(volume);
            }
        }
        ShellCommand::ToggleMute => {
            if let Some(services) = &state.services {
                services.toggle_mute();
            }
        }
        ShellCommand::ToggleNetwork { enabled } => {
            if let Some(services) = &state.services {
                services.set_network_enabled(enabled);
            }
        }
        ShellCommand::DismissNotification { id } => {
            state.dismiss_notification(id);
        }
        ShellCommand::ClearNotifications => {
            state.clear_notifications();
        }
        ShellCommand::PowerAction { action } => {
            if let Some(services) = &state.services {
                services.execute_power_action(action);
            } else if matches!(action, anju_protocol::PowerAction::Logout) {
                state.running = false;
            }
        }

        // --- anju/config ---
        ShellCommand::SetThemeMode { mode } => {
            state.config.theme_mode = mode;
            if let Err(err) = save_config(&state.config_path, &state.config) {
                warn!(error = %err, "failed to save theme mode to config.toml");
            }
            emitter::emit_config(state);
        }
        ShellCommand::UpdateConfig { config } => {
            let ws_count = config.workspace_count;
            state.config = config;
            state.wm.set_workspace_count(ws_count);
            if let Err(err) = save_config(&state.config_path, &state.config) {
                warn!(error = %err, "failed to persist updated config.toml");
            }
            emitter::emit_config(state);
            emitter::emit_workspaces(state);
        }
    }
}
