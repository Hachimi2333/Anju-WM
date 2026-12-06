//! Outbound `CompositorEvent` emitters pushing compositor and service snapshots to Flutter.

use anju_flutter::FlutterEngine;
use anju_protocol::{CompositorEvent, SnapPreviewState};
use tracing::warn;

use crate::state::AnjuState;

/// Emits a single [`CompositorEvent`] onto its canonical `anju/*` Platform Channel.
pub fn emit_event(engine: Option<&FlutterEngine>, event: &CompositorEvent) {
    let Some(engine) = engine else {
        return;
    };
    if let Err(err) = engine.send_compositor_event(event) {
        warn!(channel = event.channel(), error = %err, "failed to emit compositor event to Flutter");
    }
}

/// Emits the complete window list snapshot (`WindowsChanged`).
pub fn emit_windows(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::WindowsChanged {
            windows: state.wm.window_snapshots(),
        },
    );
}

/// Emits active client popup overlays (`PopupsChanged`).
pub fn emit_popups(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::PopupsChanged {
            popups: state.popup_snapshots(),
        },
    );
}

/// Emits the current Aero Snap preview overlay (`SnapPreviewChanged`).
pub fn emit_snap_preview(state: &AnjuState, preview: SnapPreviewState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::SnapPreviewChanged { preview },
    );
}

/// Emits virtual desktop summaries (`WorkspacesChanged`).
pub fn emit_workspaces(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::WorkspacesChanged {
            snapshot: state.wm.workspace_snapshot(),
        },
    );
}

/// Emits current shell overlay visibility flags (`ShellOverlayChanged`).
pub fn emit_overlay_state(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::ShellOverlayChanged {
            state: state.overlays,
        },
    );
}

/// Emits live Alt+Tab switcher state (`AltTabStateChanged`).
pub fn emit_alt_tab(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::AltTabStateChanged {
            state: state.wm.alt_tab_state().clone(),
        },
    );
}

/// Emits active display output metrics (`OutputChanged`).
pub fn emit_output(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::OutputChanged {
            output: state.output_info.clone(),
        },
    );
}

/// Emits discovered `.desktop` applications (`AppsChanged`).
pub fn emit_apps(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::AppsChanged {
            apps: state.apps.clone(),
        },
    );
}

/// Emits PipeWire audio state (`AudioChanged`).
pub fn emit_audio(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::AudioChanged {
            audio: state.audio.clone(),
        },
    );
}

/// Emits NetworkManager state (`NetworkChanged`).
pub fn emit_network(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::NetworkChanged {
            network: state.network.clone(),
        },
    );
}

/// Emits persisted `AnjuConfig` (`ConfigChanged`).
pub fn emit_config(state: &AnjuState) {
    emit_event(
        state.flutter.as_ref(),
        &CompositorEvent::ConfigChanged {
            config: state.config.clone(),
        },
    );
}

/// Hydrates Flutter with every initial state snapshot per `docs/protocol.md`.
pub fn emit_initial_state(state: &AnjuState) {
    emit_output(state);
    emit_config(state);
    emit_workspaces(state);
    emit_windows(state);
    emit_popups(state);
    emit_overlay_state(state);
    emit_apps(state);
    emit_audio(state);
    emit_network(state);
}
