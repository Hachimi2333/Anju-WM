//! `xdg-shell` and `xdg-decoration-unstable-v1` protocol handlers.
//!
//! Smart SSD vs CSD policy:
//! - Clients that bind `zxdg_toplevel_decoration_v1` are offered `ServerSide` by default,
//!   but any explicit client request for `ClientSide` is honored so GTK/CSD apps never
//!   receive double titlebars.
//! - Wayland clients that never bind `xdg-decoration` draw their own CSD per the
//!   `xdg-shell` specification and are tracked as `DecorationMode::ClientSide`.

use anju_protocol::{DecorationMode, ResizeEdge, WindowId, WindowRect, WindowSize, WindowState};
use anju_services::apps::find_icon_for_app_id;
use smithay::desktop::PopupKind;
use smithay::reexports::wayland_protocols::xdg::decoration::zv1::server::zxdg_toplevel_decoration_v1::Mode as XdgDecoMode;
use smithay::reexports::wayland_protocols::xdg::shell::server::xdg_toplevel;
use smithay::reexports::wayland_server::protocol::wl_output::WlOutput;
use smithay::reexports::wayland_server::protocol::wl_seat::WlSeat;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::utils::{Logical, Rectangle, Serial, Size};
use smithay::wayland::compositor::with_states;
use smithay::wayland::shell::xdg::decoration::XdgDecorationHandler;
use smithay::wayland::shell::xdg::{
    PopupSurface, PositionerState, SurfaceCachedState, ToplevelSurface, XdgPopupSurfaceData,
    XdgShellHandler, XdgShellState, XdgToplevelSurfaceData,
};
use tracing::{debug, info, warn};

use crate::bridge::emitter;
use crate::input::PopupEntry;
use crate::state::AnjuState;
use crate::wayland::{find_window_by_surface, PopupBacking, TrackedPopup, WindowBacking};
use crate::wm::stack::NewWindowSpec;

impl XdgShellHandler for AnjuState {
    fn xdg_shell_state(&mut self) -> &mut XdgShellState {
        &mut self.xdg_shell_state
    }

    fn new_toplevel(&mut self, surface: ToplevelSurface) {
        let (title, app_id) = with_states(surface.wl_surface(), |states| {
            let guard = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|d| d.lock().ok());
            match guard {
                Some(attrs) => (
                    attrs.title.clone().unwrap_or_default(),
                    attrs.app_id.clone().unwrap_or_default(),
                ),
                None => (String::new(), String::new()),
            }
        });

        let icon_path = find_icon_for_app_id(&app_id, &self.apps);

        // Start as ClientSide until the client negotiates ServerSide via `xdg-decoration`.
        let (id, texture_id) = self.wm.add_window(NewWindowSpec {
            app_id: app_id.clone(),
            title: if title.is_empty() {
                app_id.clone()
            } else {
                title
            },
            decoration: DecorationMode::ClientSide,
            is_xwayland: false,
            icon_path,
            initial_size: None,
            min_size: None,
            max_size: None,
        });

        self.window_backings
            .insert(id, WindowBacking::Wayland(surface));
        self.register_flutter_texture(texture_id);
        self.close_shell_overlays();
        self.configure_window(id);
        self.sync_keyboard_focus_to_wm();
        emitter::emit_windows(self);
        emitter::emit_workspaces(self);
        info!(window_id = %id, texture_id, app_id = %app_id, "created xdg_toplevel window");
    }

    fn new_popup(&mut self, surface: PopupSurface, _positioner: PositionerState) {
        let Some(parent_surface) = surface.get_parent_surface() else {
            warn!("ignoring xdg_popup without parent surface");
            return;
        };

        let parent_id = find_window_by_surface(&self.window_backings, &parent_surface)
            .or_else(|| {
                self.popups
                    .iter()
                    .find(|p| p.backing.wl_surface().as_ref() == Some(&parent_surface))
                    .map(|p| p.entry.parent_id)
            })
            .or_else(|| self.wm.focused_window());

        let Some(parent_id) = parent_id else {
            warn!("could not resolve parent WindowId for xdg_popup");
            return;
        };

        if let Err(err) = self
            .popup_manager
            .track_popup(PopupKind::Xdg(surface.clone()))
        {
            warn!(error = ?err, "PopupManager failed to track xdg_popup");
        }

        let popup_rect = compute_xdg_popup_rect(self, parent_id, &surface);
        let popup_id = self.allocate_popup_id();
        let texture_id = self.wm.allocate_texture_id();

        self.register_flutter_texture(texture_id);
        self.popups.push(TrackedPopup {
            entry: PopupEntry {
                id: popup_id,
                parent_id,
                texture_id,
                rect: popup_rect,
            },
            backing: PopupBacking::Wayland(surface.clone()),
        });

        if let Err(err) = surface.send_configure() {
            warn!(popup_id, error = ?err, "failed to send initial xdg_popup configure");
        }

        emitter::emit_popups(self);
        debug!(popup_id, parent = %parent_id, ?popup_rect, "created xdg_popup");
    }

    fn reposition_request(
        &mut self,
        surface: PopupSurface,
        positioner: PositionerState,
        token: u32,
    ) {
        surface.with_pending_state(|state| {
            let geometry = positioner.get_geometry();
            state.geometry = geometry;
            state.positioner = positioner;
        });
        surface.send_repositioned(token);

        if let Some(idx) = self
            .popups
            .iter()
            .position(|p| p.backing.wl_surface().as_ref() == Some(surface.wl_surface()))
        {
            let parent_id = self.popups[idx].entry.parent_id;
            let new_rect = compute_xdg_popup_rect(self, parent_id, &surface);
            self.popups[idx].entry.rect = new_rect;
            emitter::emit_popups(self);
        }
    }

    fn move_request(&mut self, surface: ToplevelSurface, _seat: WlSeat, _serial: Serial) {
        let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) else {
            return;
        };
        let px = self.input_router.pointer_x;
        let py = self.input_router.pointer_y;
        if self.input_router.begin_move(&mut self.wm, id, px, py) {
            self.sync_keyboard_focus_to_wm();
            emitter::emit_windows(self);
        }
    }

    fn resize_request(
        &mut self,
        surface: ToplevelSurface,
        _seat: WlSeat,
        _serial: Serial,
        edges: xdg_toplevel::ResizeEdge,
    ) {
        let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) else {
            return;
        };
        let Some(edge) = map_xdg_resize_edge(edges) else {
            return;
        };
        let px = self.input_router.pointer_x;
        let py = self.input_router.pointer_y;
        if self
            .input_router
            .begin_resize(&mut self.wm, id, edge, px, py)
        {
            self.sync_keyboard_focus_to_wm();
            emitter::emit_windows(self);
        }
    }

    fn maximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            if self.wm.maximize_window(id) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn unmaximize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            if self.wm.restore_window(id) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn fullscreen_request(&mut self, surface: ToplevelSurface, _output: Option<WlOutput>) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            if self.wm.set_fullscreen(id, true) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn unfullscreen_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            if self.wm.set_fullscreen(id, false) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn minimize_request(&mut self, surface: ToplevelSurface) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            if self.wm.minimize_window(id) {
                self.sync_keyboard_focus_to_wm();
                emitter::emit_windows(self);
            }
        }
    }

    fn grab(&mut self, _surface: PopupSurface, _seat: WlSeat, _serial: Serial) {
        // Popups receive pointer/keyboard input through InputRouter's layered hit-testing.
    }

    fn toplevel_destroyed(&mut self, surface: ToplevelSurface) {
        if let Some(id) = find_window_by_surface(&self.window_backings, surface.wl_surface()) {
            self.remove_managed_window(id);
        }
    }

    fn popup_destroyed(&mut self, surface: PopupSurface) {
        self.remove_popup_by_surface(surface.wl_surface());
    }
}

impl XdgDecorationHandler for AnjuState {
    fn new_decoration(&mut self, toplevel: ToplevelSurface) {
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(XdgDecoMode::ServerSide);
        });
        if let Some(id) = find_window_by_surface(&self.window_backings, toplevel.wl_surface()) {
            if let Some(win) = self.wm.window_mut(id) {
                win.decoration = DecorationMode::ServerSide;
            }
            self.configure_window(id);
            emitter::emit_windows(self);
        } else {
            toplevel.send_configure();
        }
    }

    fn request_mode(&mut self, toplevel: ToplevelSurface, mode: XdgDecoMode) {
        let chosen = match mode {
            XdgDecoMode::ClientSide => (XdgDecoMode::ClientSide, DecorationMode::ClientSide),
            _ => (XdgDecoMode::ServerSide, DecorationMode::ServerSide),
        };
        toplevel.with_pending_state(|state| {
            state.decoration_mode = Some(chosen.0);
        });
        if let Some(id) = find_window_by_surface(&self.window_backings, toplevel.wl_surface()) {
            if let Some(win) = self.wm.window_mut(id) {
                win.decoration = chosen.1;
            }
            self.configure_window(id);
            emitter::emit_windows(self);
        } else {
            toplevel.send_configure();
        }
    }

    fn unset_mode(&mut self, toplevel: ToplevelSurface) {
        self.request_mode(toplevel, XdgDecoMode::ServerSide);
    }
}

/// Synchronizes `xdg_toplevel` and `xdg_popup` metadata and initial configure on `wl_surface::commit`.
pub fn handle_xdg_commit(state: &mut AnjuState, surface: &WlSurface) {
    if let Some(id) = find_window_by_surface(&state.window_backings, surface) {
        let initial_configure_sent = with_states(surface, |states| {
            states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|d| d.lock().ok())
                .is_some_and(|d| d.initial_configure_sent)
        });

        if !initial_configure_sent {
            state.configure_window(id);
        }

        let (title, app_id, min_size, max_size, committed_deco) = with_states(surface, |states| {
            let (min_size, max_size) = {
                let mut cached = states.cached_state.get::<SurfaceCachedState>();
                let current = cached.current();
                let min = (current.min_size.w > 0 || current.min_size.h > 0)
                    .then(|| WindowSize::new(current.min_size.w, current.min_size.h));
                let max = (current.max_size.w > 0 || current.max_size.h > 0)
                    .then(|| WindowSize::new(current.max_size.w, current.max_size.h));
                (min, max)
            };

            let guard = states
                .data_map
                .get::<XdgToplevelSurfaceData>()
                .and_then(|d| d.lock().ok());
            match guard {
                Some(attrs) => {
                    let deco = attrs.current.decoration_mode.map(|m| match m {
                        XdgDecoMode::ClientSide => DecorationMode::ClientSide,
                        _ => DecorationMode::ServerSide,
                    });
                    (
                        attrs.title.clone(),
                        attrs.app_id.clone(),
                        min_size,
                        max_size,
                        deco,
                    )
                }
                None => (None, None, min_size, max_size, None),
            }
        });

        let mut changed = false;
        let resolved_icon = app_id
            .as_deref()
            .and_then(|aid| find_icon_for_app_id(aid, &state.apps));

        if let Some(win) = state.wm.window_mut(id) {
            if let Some(new_title) = title {
                if !new_title.is_empty() && win.title != new_title {
                    win.title = new_title;
                    changed = true;
                }
            }
            if let Some(new_app_id) = app_id {
                if !new_app_id.is_empty() && win.app_id != new_app_id {
                    win.app_id = new_app_id;
                    if win.icon_path.is_none() {
                        win.icon_path = resolved_icon;
                    }
                    changed = true;
                }
            }
            if win.min_size != min_size {
                win.min_size = min_size;
                changed = true;
            }
            if win.max_size != max_size {
                win.max_size = max_size;
                changed = true;
            }
            if let Some(deco) = committed_deco {
                if win.decoration != deco {
                    win.decoration = deco;
                    changed = true;
                }
            }
        }

        if changed {
            emitter::emit_windows(state);
        }
        return;
    }

    // Handle initial configure for `xdg_popup` surfaces.
    if let Some(popup) = state
        .popups
        .iter()
        .find(|p| p.backing.wl_surface().as_ref() == Some(surface))
        .cloned()
    {
        if let PopupBacking::Wayland(ref xdg_popup) = popup.backing {
            let sent = with_states(surface, |states| {
                states
                    .data_map
                    .get::<XdgPopupSurfaceData>()
                    .and_then(|d| d.lock().ok())
                    .is_some_and(|d| d.initial_configure_sent)
            });
            if !sent {
                let _ = xdg_popup.send_configure();
            }
        }
    }
}

/// Applies the current [`crate::wm::ManagedWindow`] geometry and state to a Wayland `ToplevelSurface`.
pub fn configure_xdg_toplevel(
    toplevel: &ToplevelSurface,
    content_rect: WindowRect,
    win_state: WindowState,
    focused: bool,
    decoration: DecorationMode,
) {
    toplevel.with_pending_state(|state| {
        state.size = Some(Size::<i32, Logical>::from((
            content_rect.width.max(1),
            content_rect.height.max(1),
        )));
        state.states.set(xdg_toplevel::State::Activated);
        if !focused {
            state.states.unset(xdg_toplevel::State::Activated);
        }
        if win_state == WindowState::Maximized {
            state.states.set(xdg_toplevel::State::Maximized);
        } else {
            state.states.unset(xdg_toplevel::State::Maximized);
        }
        if win_state == WindowState::Fullscreen {
            state.states.set(xdg_toplevel::State::Fullscreen);
        } else {
            state.states.unset(xdg_toplevel::State::Fullscreen);
        }
        if state.decoration_mode.is_some() {
            state.decoration_mode = Some(match decoration {
                DecorationMode::ServerSide => XdgDecoMode::ServerSide,
                DecorationMode::ClientSide => XdgDecoMode::ClientSide,
            });
        }
    });
    toplevel.send_configure();
}

fn compute_xdg_popup_rect(
    state: &AnjuState,
    parent_id: WindowId,
    surface: &PopupSurface,
) -> WindowRect {
    let parent_content = state
        .wm
        .window(parent_id)
        .map(|w| w.content_rect())
        .unwrap_or_else(|| WindowRect::new(0, 0, 800, 600));

    let (out_w, out_h) = state.wm.output_size();
    let geo: Rectangle<i32, Logical> = surface.with_pending_state(|s| s.geometry);

    let w = geo.size.w.max(1);
    let h = geo.size.h.max(1);
    let x = (parent_content.x + geo.loc.x).clamp(0, (out_w - w).max(0));
    let y = (parent_content.y + geo.loc.y).clamp(0, (out_h - h).max(0));
    WindowRect::new(x, y, w, h)
}

fn map_xdg_resize_edge(edge: xdg_toplevel::ResizeEdge) -> Option<ResizeEdge> {
    match edge {
        xdg_toplevel::ResizeEdge::Top => Some(ResizeEdge::Top),
        xdg_toplevel::ResizeEdge::Bottom => Some(ResizeEdge::Bottom),
        xdg_toplevel::ResizeEdge::Left => Some(ResizeEdge::Left),
        xdg_toplevel::ResizeEdge::Right => Some(ResizeEdge::Right),
        xdg_toplevel::ResizeEdge::TopLeft => Some(ResizeEdge::TopLeft),
        xdg_toplevel::ResizeEdge::TopRight => Some(ResizeEdge::TopRight),
        xdg_toplevel::ResizeEdge::BottomLeft => Some(ResizeEdge::BottomLeft),
        xdg_toplevel::ResizeEdge::BottomRight => Some(ResizeEdge::BottomRight),
        _ => None,
    }
}
