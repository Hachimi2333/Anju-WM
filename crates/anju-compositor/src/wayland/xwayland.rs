//! XWayland lifecycle and X11 Window Manager (`X11Wm` / `XwmHandler`) integration.
//!
//! Normal X11 windows enter the exact same stacking WM and Flutter external texture
//! pipeline as native Wayland `xdg_toplevel` windows; override-redirect X11 windows
//! (tooltips, menus, popups) are mapped as overlay `PopupSnapshot` textures.

use std::os::unix::net::UnixStream;
use std::process::Stdio;

use anju_protocol::{DecorationMode, ResizeEdge, WindowId, WindowRect, WindowSize};
use anju_services::apps::find_icon_for_app_id;
use calloop::LoopHandle;
use smithay::reexports::wayland_server::{Client, DisplayHandle};
use smithay::utils::{Logical, Rectangle};
use smithay::wayland::selection::SelectionTarget;
use smithay::wayland::xwayland_shell::XWaylandShellHandler;
use smithay::xwayland::xwm::{Reorder, ResizeEdge as X11ResizeEdge, XwmId};
use smithay::xwayland::{X11Surface, X11Wm, XWayland, XWaylandEvent, XwmHandler};
use tracing::{debug, info, warn};

use crate::bridge::emitter;
use crate::input::PopupEntry;
use crate::state::AnjuState;
use crate::wayland::{new_client_data, PopupBacking, TrackedPopup, WindowBacking};
use crate::wm::stack::NewWindowSpec;

/// Spawns `Xwayland` asynchronously and registers its readiness handler onto `calloop`.
pub fn spawn_xwayland(loop_handle: &LoopHandle<'static, AnjuState>, dh: &DisplayHandle) {
    let spawned = XWayland::spawn(
        dh,
        None,
        std::iter::empty::<(&str, &str)>(),
        true,
        Stdio::null(),
        Stdio::null(),
        |_| {},
    );

    let (xwayland, client) = match spawned {
        Ok(pair) => pair,
        Err(err) => {
            warn!(error = %err, "failed to spawn Xwayland; X11 apps will be unavailable");
            return;
        }
    };

    let handle_clone = loop_handle.clone();
    let res = loop_handle.insert_source(xwayland, move |event, _, state| match event {
        XWaylandEvent::Ready {
            x11_socket,
            display_number,
        } => {
            let display_str = format!(":{display_number}");
            info!(display = %display_str, "Xwayland server ready");
            state.x11_display = Some(display_str.clone());
            // Export DISPLAY for child apps and D-Bus/systemd-activated session services.
            std::env::set_var("DISPLAY", &display_str);
            crate::backend::update_dbus_activation_env(&["DISPLAY"]);
            start_x11_wm(&handle_clone, state, x11_socket, client.clone());
        }
        XWaylandEvent::Error => {
            warn!("Xwayland process terminated unexpectedly");
            state.x11_wm = None;
        }
    });

    if let Err(err) = res {
        warn!(error = %err, "failed to insert Xwayland source into calloop");
    }
}

fn start_x11_wm(
    loop_handle: &LoopHandle<'static, AnjuState>,
    state: &mut AnjuState,
    x11_socket: UnixStream,
    client: Client,
) {
    match X11Wm::start_wm(loop_handle.clone(), x11_socket, client) {
        Ok(wm) => {
            state.x11_wm = Some(wm);
            info!("X11Wm started and attached to event loop");
        }
        Err(err) => {
            warn!(error = %err, "failed to start Smithay X11Wm");
        }
    }
}

/// Ensures newly spawned Wayland client connections for XWayland carry `ClientState`.
#[allow(dead_code)]
pub fn default_xwayland_client_data() -> std::sync::Arc<crate::wayland::ClientState> {
    new_client_data()
}

impl XWaylandShellHandler for AnjuState {
    fn xwayland_shell_state(
        &mut self,
    ) -> &mut smithay::wayland::xwayland_shell::XWaylandShellState {
        &mut self.xwayland_shell_state
    }
}

impl XwmHandler for AnjuState {
    fn xwm_state(&mut self, _xwm: XwmId) -> &mut X11Wm {
        // Smithay only invokes XwmHandler callbacks while `self.x11_wm` is live in the loop.
        self.x11_wm
            .as_mut()
            .expect("XwmHandler invoked without active X11Wm")
    }

    fn new_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn new_override_redirect_window(&mut self, _xwm: XwmId, _window: X11Surface) {}

    fn map_window_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Err(err) = window.set_mapped(true) {
            warn!(error = ?err, "failed to map requested X11 window");
            return;
        }

        let title = window.title();
        let class = window.class();
        let instance = window.instance();
        let app_id = if !class.is_empty() {
            class
        } else if !instance.is_empty() {
            instance
        } else {
            title.clone()
        };
        let geo = window.geometry();
        // In Smithay 0.7, `X11Surface::is_decorated()` returns `true` when the client
        // specifies Motif decorations=0 (i.e. client draws its own CSD). Normal X11 windows
        // return `false` and therefore require compositor Server-Side Decorations (SSD).
        let decoration = if window.is_decorated() {
            DecorationMode::ClientSide
        } else {
            DecorationMode::ServerSide
        };

        let initial_size =
            (geo.size.w > 0 && geo.size.h > 0).then(|| WindowSize::new(geo.size.w, geo.size.h));
        let min_size = window.min_size().map(|s| WindowSize::new(s.w, s.h));
        let max_size = window.max_size().map(|s| WindowSize::new(s.w, s.h));
        let icon_path = find_icon_for_app_id(&app_id, &self.apps);

        let (id, texture_id) = self.wm.add_window(NewWindowSpec {
            app_id: app_id.clone(),
            title: if title.is_empty() {
                app_id.clone()
            } else {
                title
            },
            decoration,
            is_xwayland: true,
            icon_path,
            initial_size,
            min_size,
            max_size,
        });

        self.window_backings
            .insert(id, WindowBacking::X11(window.clone()));
        self.register_flutter_texture(texture_id);
        self.close_shell_overlays();
        self.configure_window(id);
        self.sync_keyboard_focus_to_wm();

        if let Some(surface) = window.wl_surface() {
            self.surface_sync.mark_dirty(surface);
        }

        emitter::emit_windows(self);
        emitter::emit_workspaces(self);
        info!(window_id = %id, texture_id, app_id = %app_id, "mapped XWayland window");
    }

    fn mapped_override_redirect_window(&mut self, _xwm: XwmId, window: X11Surface) {
        let geo = window.geometry();
        let parent_id = self.wm.focused_window().unwrap_or(WindowId(0));
        let popup_id = self.allocate_popup_id();
        let texture_id = self.wm.allocate_texture_id();

        self.register_flutter_texture(texture_id);
        self.popups.push(TrackedPopup {
            entry: PopupEntry {
                id: popup_id,
                parent_id,
                texture_id,
                rect: WindowRect::new(geo.loc.x, geo.loc.y, geo.size.w.max(1), geo.size.h.max(1)),
            },
            backing: PopupBacking::X11(window.clone()),
        });

        if let Some(surface) = window.wl_surface() {
            self.surface_sync.mark_dirty(surface);
        }
        emitter::emit_popups(self);
        debug!(popup_id, ?geo, "mapped X11 override-redirect overlay");
    }

    fn unmapped_window(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            self.remove_managed_window(id);
            return;
        }
        self.remove_x11_popup(&window);
    }

    fn destroyed_window(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            self.remove_managed_window(id);
            return;
        }
        self.remove_x11_popup(&window);
    }

    fn configure_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        x: Option<i32>,
        y: Option<i32>,
        w: Option<u32>,
        h: Option<u32>,
        _reorder: Option<Reorder>,
    ) {
        let mut geo = window.geometry();
        if let Some(nx) = x {
            geo.loc.x = nx;
        }
        if let Some(ny) = y {
            geo.loc.y = ny;
        }
        if let Some(nw) = w {
            geo.size.w = nw as i32;
        }
        if let Some(nh) = h {
            geo.size.h = nh as i32;
        }

        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if let Some(win) = self.wm.window(id) {
                let content = win.content_rect();
                let target = Rectangle::<i32, Logical>::new(
                    (content.x, content.y).into(),
                    (content.width, content.height).into(),
                );
                let _ = window.configure(target);
                return;
            }
        }
        let _ = window.configure(geo);
    }

    fn configure_notify(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        geometry: Rectangle<i32, Logical>,
        _above: Option<u32>,
    ) {
        if let Some(popup) = self.popups.iter_mut().find(
            |p| matches!(&p.backing, PopupBacking::X11(x) if x.window_id() == window.window_id()),
        ) {
            popup.entry.rect = WindowRect::new(
                geometry.loc.x,
                geometry.loc.y,
                geometry.size.w.max(1),
                geometry.size.h.max(1),
            );
            emitter::emit_popups(self);
        }
    }

    fn resize_request(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        _button: u32,
        resize_edge: X11ResizeEdge,
    ) {
        let Some(id) = find_x11_window_id(&self.window_backings, &window) else {
            return;
        };
        let edge = map_x11_resize_edge(resize_edge);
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

    fn move_request(&mut self, _xwm: XwmId, window: X11Surface, _button: u32) {
        let Some(id) = find_x11_window_id(&self.window_backings, &window) else {
            return;
        };
        let px = self.input_router.pointer_x;
        let py = self.input_router.pointer_y;
        if self.input_router.begin_move(&mut self.wm, id, px, py) {
            self.sync_keyboard_focus_to_wm();
            emitter::emit_windows(self);
        }
    }

    fn maximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if self.wm.maximize_window(id) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn unmaximize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if self.wm.restore_window(id) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn fullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if self.wm.set_fullscreen(id, true) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn unfullscreen_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if self.wm.set_fullscreen(id, false) {
                self.configure_window(id);
                emitter::emit_windows(self);
            }
        }
    }

    fn minimize_request(&mut self, _xwm: XwmId, window: X11Surface) {
        if let Some(id) = find_x11_window_id(&self.window_backings, &window) {
            if self.wm.minimize_window(id) {
                self.sync_keyboard_focus_to_wm();
                emitter::emit_windows(self);
            }
        }
    }

    fn property_notify(
        &mut self,
        _xwm: XwmId,
        window: X11Surface,
        _property: smithay::xwayland::xwm::WmWindowProperty,
    ) {
        let Some(id) = find_x11_window_id(&self.window_backings, &window) else {
            return;
        };
        let title = window.title();
        let class = window.class();
        let instance = window.instance();
        let app_id = if !class.is_empty() {
            class
        } else if !instance.is_empty() {
            instance
        } else {
            title.clone()
        };
        let icon = find_icon_for_app_id(&app_id, &self.apps);

        let mut changed = false;
        if let Some(win) = self.wm.window_mut(id) {
            if !title.is_empty() && win.title != title {
                win.title = title;
                changed = true;
            }
            if !app_id.is_empty() && win.app_id != app_id {
                win.app_id = app_id;
                if win.icon_path.is_none() {
                    win.icon_path = icon;
                }
                changed = true;
            }
        }
        if changed {
            emitter::emit_windows(self);
        }
    }

    fn allow_selection_access(&mut self, _xwm: XwmId, _selection: SelectionTarget) -> bool {
        true
    }

    fn send_selection(
        &mut self,
        _xwm: XwmId,
        selection: SelectionTarget,
        mime_type: String,
        fd: std::os::unix::io::OwnedFd,
    ) {
        let seat = self.seat.clone();
        match selection {
            SelectionTarget::Clipboard => {
                if let Err(err) =
                    smithay::wayland::selection::data_device::request_data_device_client_selection(
                        &seat, mime_type, fd,
                    )
                {
                    debug!(error = ?err, "failed to bridge Wayland clipboard to X11");
                }
            }
            SelectionTarget::Primary => {
                if let Err(err) =
                    smithay::wayland::selection::primary_selection::request_primary_client_selection(
                        &seat, mime_type, fd,
                    )
                {
                    debug!(error = ?err, "failed to bridge Wayland primary selection to X11");
                }
            }
        }
    }
}

/// Configures an X11 window's geometry and maximized/fullscreen hints.
pub fn configure_x11_window(
    window: &X11Surface,
    content_rect: WindowRect,
    win_state: anju_protocol::WindowState,
    focused: bool,
) {
    let target = Rectangle::<i32, Logical>::new(
        (content_rect.x, content_rect.y).into(),
        (content_rect.width.max(1), content_rect.height.max(1)).into(),
    );
    let _ = window.configure(target);
    let _ = window.set_maximized(win_state == anju_protocol::WindowState::Maximized);
    let _ = window.set_fullscreen(win_state == anju_protocol::WindowState::Fullscreen);
    let _ = window.set_activated(focused);
}

fn find_x11_window_id(
    backings: &std::collections::HashMap<WindowId, WindowBacking>,
    target: &X11Surface,
) -> Option<WindowId> {
    backings.iter().find_map(|(&id, backing)| match backing {
        WindowBacking::X11(x) if x.window_id() == target.window_id() => Some(id),
        _ => None,
    })
}

const fn map_x11_resize_edge(edge: X11ResizeEdge) -> ResizeEdge {
    match edge {
        X11ResizeEdge::Top => ResizeEdge::Top,
        X11ResizeEdge::Bottom => ResizeEdge::Bottom,
        X11ResizeEdge::Left => ResizeEdge::Left,
        X11ResizeEdge::Right => ResizeEdge::Right,
        X11ResizeEdge::TopLeft => ResizeEdge::TopLeft,
        X11ResizeEdge::TopRight => ResizeEdge::TopRight,
        X11ResizeEdge::BottomLeft => ResizeEdge::BottomLeft,
        X11ResizeEdge::BottomRight => ResizeEdge::BottomRight,
    }
}
