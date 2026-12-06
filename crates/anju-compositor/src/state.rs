//! Core `AnjuState` coordinating Smithay protocol states, `WindowManager`,
//! `InputRouter`, `SurfaceSync`, `FlutterEngine`, and `ServiceManager`.

use std::collections::HashMap;
use std::path::PathBuf;
use std::time::Duration;

use anju_flutter::{FlutterEngine, TextInputController};
use anju_protocol::{
    AnjuConfig, AudioState, CompositorEvent, DesktopAppEntry, NetworkState, NotificationItem,
    OutputInfo, PopupSnapshot, ShellOverlayState, WindowId,
};
use anju_services::apps::LaunchEnv;
use anju_services::{ServiceEvent, ServiceManager};
use calloop::LoopHandle;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::utils::on_commit_buffer_handler;
use smithay::desktop::utils::send_frames_surface_tree;
use smithay::desktop::PopupManager;
use smithay::input::keyboard::{KeyboardTarget, XkbConfig};
use smithay::input::{Seat, SeatHandler, SeatState};
use smithay::output::{Mode as OutputMode, Output, PhysicalProperties, Subpixel};
use smithay::reexports::wayland_server::protocol::wl_buffer::WlBuffer;
use smithay::reexports::wayland_server::protocol::wl_surface::WlSurface;
use smithay::reexports::wayland_server::{Client, DisplayHandle, Resource};
use smithay::utils::{Clock, Monotonic, SERIAL_COUNTER};
use smithay::wayland::buffer::BufferHandler;
use smithay::wayland::compositor::{
    get_parent, CompositorClientState, CompositorHandler, CompositorState,
};
use smithay::wayland::dmabuf::{DmabufGlobal, DmabufHandler, DmabufState, ImportNotifier};
use smithay::wayland::output::{OutputHandler, OutputManagerState};
use smithay::wayland::selection::data_device::{set_data_device_focus, DataDeviceState};
use smithay::wayland::selection::primary_selection::{set_primary_focus, PrimarySelectionState};
use smithay::wayland::shell::xdg::decoration::XdgDecorationState;
use smithay::wayland::shell::xdg::XdgShellState;
use smithay::wayland::shm::{ShmHandler, ShmState};
use smithay::wayland::xwayland_shell::XWaylandShellState;
use smithay::xwayland::X11Wm;
use smithay::{
    delegate_compositor, delegate_data_device, delegate_dmabuf, delegate_output,
    delegate_primary_selection, delegate_seat, delegate_shm, delegate_xdg_decoration,
    delegate_xdg_shell, delegate_xwayland_shell,
};
use tracing::{info, warn};

use crate::bridge::emitter;
use crate::input::{InputRouter, KeybindingTracker};
use crate::wayland::surface_sync::SurfaceSync;
use crate::wayland::xdg_shell::{configure_xdg_toplevel, handle_xdg_commit};
use crate::wayland::xwayland::configure_x11_window;
use crate::wayland::{ClientState, PopupBacking, TrackedPopup, WindowBacking};
use crate::wm::WindowManager;

/// Central compositor state owned by the main `calloop` event loop.
pub struct AnjuState {
    pub display_handle: DisplayHandle,
    pub loop_handle: LoopHandle<'static, Self>,
    pub clock: Clock<Monotonic>,
    pub running: bool,
    pub needs_redraw: bool,
    pub pending_vt_switch: Option<i32>,

    pub wayland_socket_name: String,
    pub x11_display: Option<String>,
    pub config_path: PathBuf,
    pub config: AnjuConfig,
    pub output_info: OutputInfo,
    pub output: Output,

    pub wm: WindowManager,
    pub window_backings: HashMap<WindowId, WindowBacking>,
    pub popups: Vec<TrackedPopup>,
    next_popup_id: u64,
    pub overlays: ShellOverlayState,

    pub apps: Vec<DesktopAppEntry>,
    pub audio: AudioState,
    pub network: NetworkState,
    pub notifications: Vec<NotificationItem>,
    pub clipboard_text: Option<String>,
    pub cursor_shape: String,

    pub surface_sync: SurfaceSync,
    pub input_router: InputRouter,
    pub keybindings: KeybindingTracker,
    pub text_input: TextInputController,

    pub flutter: Option<FlutterEngine>,
    pub services: Option<ServiceManager>,

    // Smithay protocol states
    pub compositor_state: CompositorState,
    pub xdg_shell_state: XdgShellState,
    pub _xdg_decoration_state: XdgDecorationState,
    pub shm_state: ShmState,
    pub dmabuf_state: DmabufState,
    pub dmabuf_global: Option<DmabufGlobal>,
    pub _output_manager_state: OutputManagerState,
    pub seat_state: SeatState<Self>,
    pub seat: Seat<Self>,
    pub data_device_state: DataDeviceState,
    pub primary_selection_state: PrimarySelectionState,
    pub xwayland_shell_state: XWaylandShellState,
    pub x11_wm: Option<X11Wm>,
    pub popup_manager: PopupManager,
}

impl AnjuState {
    /// Initializes all Smithay Wayland protocol globals and pure WM state.
    pub fn new(
        display_handle: DisplayHandle,
        loop_handle: LoopHandle<'static, Self>,
        wayland_socket_name: String,
        config_path: PathBuf,
        config: AnjuConfig,
        output_info: OutputInfo,
    ) -> Self {
        let compositor_state = CompositorState::new::<Self>(&display_handle);
        let xdg_shell_state = XdgShellState::new::<Self>(&display_handle);
        let xdg_decoration_state = XdgDecorationState::new::<Self>(&display_handle);
        let shm_state = ShmState::new::<Self>(&display_handle, vec![]);
        let dmabuf_state = DmabufState::new();
        let output_manager_state = OutputManagerState::new_with_xdg_output::<Self>(&display_handle);
        let data_device_state = DataDeviceState::new::<Self>(&display_handle);
        let primary_selection_state = PrimarySelectionState::new::<Self>(&display_handle);
        let xwayland_shell_state = XWaylandShellState::new::<Self>(&display_handle);

        let mut seat_state = SeatState::new();
        let mut seat = seat_state.new_wl_seat(&display_handle, "seat-0");
        if let Err(err) = seat.add_keyboard(XkbConfig::default(), 250, 30) {
            warn!(error = ?err, "failed to initialize seat XKB keyboard");
        }
        seat.add_pointer();

        let output = Output::new(
            output_info.name.clone(),
            PhysicalProperties {
                size: (0, 0).into(),
                subpixel: Subpixel::Unknown,
                make: "Anju".to_string(),
                model: "Virtual".to_string(),
            },
        );
        let phys_w = ((f64::from(output_info.width) * output_info.scale).round() as i32).max(1);
        let phys_h = ((f64::from(output_info.height) * output_info.scale).round() as i32).max(1);
        let mode = OutputMode {
            size: (phys_w, phys_h).into(),
            refresh: output_info.refresh_mhz,
        };
        output.change_current_state(
            Some(mode),
            Some(smithay::utils::Transform::Normal),
            Some(smithay::output::Scale::Fractional(output_info.scale)),
            Some((0, 0).into()),
        );
        output.set_preferred(mode);
        output.create_global::<Self>(&display_handle);

        let wm = WindowManager::new(
            output_info.width,
            output_info.height,
            config.workspace_count,
        );
        let input_router = InputRouter::new(output_info.width, output_info.height);

        Self {
            display_handle,
            loop_handle,
            clock: Clock::new(),
            running: true,
            needs_redraw: true,
            pending_vt_switch: None,
            wayland_socket_name,
            x11_display: None,
            config_path,
            config,
            output_info,
            output,
            wm,
            window_backings: HashMap::new(),
            popups: Vec::new(),
            next_popup_id: 1,
            overlays: ShellOverlayState::default(),
            apps: Vec::new(),
            audio: AudioState::default(),
            network: NetworkState::default(),
            notifications: Vec::new(),
            clipboard_text: None,
            cursor_shape: "basic".to_string(),
            surface_sync: SurfaceSync::new(),
            input_router,
            keybindings: KeybindingTracker::new(),
            text_input: TextInputController::new(),
            flutter: None,
            services: None,
            compositor_state,
            xdg_shell_state,
            _xdg_decoration_state: xdg_decoration_state,
            shm_state,
            dmabuf_state,
            dmabuf_global: None,
            _output_manager_state: output_manager_state,
            seat_state,
            seat,
            data_device_state,
            primary_selection_state,
            xwayland_shell_state,
            x11_wm: None,
            popup_manager: PopupManager::default(),
        }
    }

    /// Allocates a unique popup identifier.
    pub fn allocate_popup_id(&mut self) -> u64 {
        let id = self.next_popup_id;
        self.next_popup_id += 1;
        id
    }

    /// Returns snapshots of all active transient popups for Flutter.
    #[must_use]
    pub fn popup_snapshots(&self) -> Vec<PopupSnapshot> {
        self.popups.iter().map(TrackedPopup::to_snapshot).collect()
    }

    /// Registers a newly allocated external GL texture slot with `FlutterEngine`.
    pub fn register_flutter_texture(&self, texture_id: i64) {
        if let Some(engine) = &self.flutter {
            if let Err(err) = engine.register_external_texture(texture_id) {
                warn!(texture_id, error = %err, "failed to register external texture with Flutter");
            }
        }
    }

    /// Unregisters and frees a Flutter external texture slot.
    pub fn unregister_flutter_texture(&mut self, texture_id: i64) {
        self.surface_sync.release_texture(texture_id);
        if let Some(engine) = &self.flutter {
            if let Err(err) = engine.unregister_external_texture(texture_id) {
                warn!(texture_id, error = %err, "failed to unregister external texture");
            }
        }
    }

    /// Imports all dirty Wayland/XWayland surfaces into `renderer` and updates Flutter textures.
    pub fn sync_dirty_surfaces(&mut self, renderer: &mut GlesRenderer) {
        if !self.surface_sync.has_dirty() {
            return;
        }
        let wm = &self.wm;
        let backings = &self.window_backings;
        let popups = &self.popups;
        let flutter = self.flutter.as_ref();

        let synced =
            self.surface_sync
                .sync_dirty(renderer, flutter, self.output_info.scale, |surface| {
                    if let Some(win_id) = crate::wayland::find_window_by_surface(backings, surface)
                    {
                        return wm.window(win_id).map(|w| w.texture_id);
                    }
                    popups
                        .iter()
                        .find(|p| p.backing.wl_surface().as_ref() == Some(surface))
                        .map(|p| p.entry.texture_id)
                });

        if synced > 0 {
            self.needs_redraw = true;
        }
    }

    /// Sends Wayland frame callbacks (`wl_surface::frame`) to all mapped surfaces so clients animate smoothly.
    pub fn send_frame_callbacks(&self) {
        let now: Duration = self.clock.now().into();
        for backing in self.window_backings.values() {
            if let Some(surface) = backing.wl_surface() {
                send_frames_surface_tree(
                    &surface,
                    &self.output,
                    now,
                    Some(Duration::ZERO),
                    |_, _| Some(self.output.clone()),
                );
            }
        }
        for popup in &self.popups {
            if let Some(surface) = popup.backing.wl_surface() {
                send_frames_surface_tree(
                    &surface,
                    &self.output,
                    now,
                    Some(Duration::ZERO),
                    |_, _| Some(self.output.clone()),
                );
            }
        }
    }

    /// Removes a managed window, its backing handle, popups, and external texture.
    pub fn remove_managed_window(&mut self, id: WindowId) {
        self.window_backings.remove(&id);
        let owned_popups: Vec<i64> = self
            .popups
            .iter()
            .filter(|p| p.entry.parent_id == id)
            .map(|p| p.entry.texture_id)
            .collect();
        self.popups.retain(|p| p.entry.parent_id != id);
        for tex_id in owned_popups {
            self.unregister_flutter_texture(tex_id);
        }

        if let Some(removed) = self.wm.remove_window(id) {
            self.unregister_flutter_texture(removed.texture_id);
            if self.input_router.pointer_captured_by_client == Some(id) {
                self.input_router.pointer_captured_by_client = None;
            }
            self.sync_keyboard_focus_to_wm();
            emitter::emit_windows(self);
            emitter::emit_popups(self);
            emitter::emit_workspaces(self);
            info!(window_id = %id, "removed closed window");
        }
    }

    /// Removes a tracked Wayland popup by its `WlSurface`.
    pub fn remove_popup_by_surface(&mut self, surface: &WlSurface) {
        if let Some(pos) = self
            .popups
            .iter()
            .position(|p| p.backing.wl_surface().as_ref() == Some(surface))
        {
            let removed = self.popups.remove(pos);
            self.unregister_flutter_texture(removed.entry.texture_id);
            emitter::emit_popups(self);
        }
    }

    /// Removes a tracked X11 override-redirect popup.
    pub fn remove_x11_popup(&mut self, window: &smithay::xwayland::X11Surface) {
        if let Some(pos) = self.popups.iter().position(
            |p| matches!(&p.backing, PopupBacking::X11(x) if x.window_id() == window.window_id()),
        ) {
            let removed = self.popups.remove(pos);
            self.unregister_flutter_texture(removed.entry.texture_id);
            emitter::emit_popups(self);
        }
    }

    /// Sends current logical geometry and state configure to a managed window.
    pub fn configure_window(&self, id: WindowId) {
        let Some(win) = self.wm.window(id) else {
            return;
        };
        let Some(backing) = self.window_backings.get(&id) else {
            return;
        };
        let focused = self.wm.focused_window() == Some(id);
        let content = win.content_rect();
        match backing {
            WindowBacking::Wayland(toplevel) => {
                configure_xdg_toplevel(toplevel, content, win.state, focused, win.decoration);
            }
            WindowBacking::X11(x11) => {
                configure_x11_window(x11, content, win.state, focused);
            }
        }
    }

    /// Refreshes activation/geometry configure across all managed windows.
    pub fn configure_all_toplevels(&self) {
        for &id in self.window_backings.keys() {
            self.configure_window(id);
        }
    }

    /// Sends a polite close request to a managed Wayland or X11 window.
    pub fn send_close_to_window(&self, id: WindowId) {
        let Some(backing) = self.window_backings.get(&id) else {
            return;
        };
        match backing {
            WindowBacking::Wayland(toplevel) => toplevel.send_close(),
            WindowBacking::X11(x11) => {
                if let Err(err) = x11.close() {
                    warn!(window_id = %id, error = ?err, "failed to send X11 WM_DELETE_WINDOW");
                }
            }
        }
    }

    /// Updates output geometry after DRM hotplug / VMware resize or Winit resize.
    pub fn handle_output_resize(&mut self, width: i32, height: i32, scale: f64, refresh_mhz: i32) {
        let width = width.max(320);
        let height = height.max(240);
        let scale = if scale.is_finite() && scale > 0.0 {
            scale
        } else {
            1.0
        };

        self.output_info.width = width;
        self.output_info.height = height;
        self.output_info.scale = scale;
        self.output_info.refresh_mhz = refresh_mhz;

        let phys_w = ((f64::from(width) * scale).round() as usize).max(1);
        let phys_h = ((f64::from(height) * scale).round() as usize).max(1);
        let mode = OutputMode {
            size: (phys_w as i32, phys_h as i32).into(),
            refresh: refresh_mhz,
        };
        self.output.change_current_state(
            Some(mode),
            None,
            Some(smithay::output::Scale::Fractional(scale)),
            None,
        );
        self.output.set_preferred(mode);

        if let Some(engine) = &self.flutter {
            let _ = engine.notify_display_update(
                phys_w,
                phys_h,
                scale,
                f64::from(refresh_mhz) / 1000.0,
            );
            if let Err(err) = engine.send_window_metrics(phys_w, phys_h, scale) {
                warn!(error = %err, "failed to push resized window metrics to Flutter");
            }
        }

        if self.wm.set_output_size(width, height) {
            self.configure_all_toplevels();
            emitter::emit_windows(self);
        }
        emitter::emit_output(self);
        self.needs_redraw = true;
    }

    /// Applies an event arriving from `anju-services` on `calloop`.
    pub fn handle_service_event(&mut self, event: ServiceEvent) {
        match event {
            ServiceEvent::AppsUpdated(apps) => {
                self.apps = apps;
                emitter::emit_apps(self);
            }
            ServiceEvent::AudioUpdated(audio) => {
                self.audio = audio;
                emitter::emit_audio(self);
            }
            ServiceEvent::NetworkUpdated(network) => {
                self.network = network;
                emitter::emit_network(self);
            }
            ServiceEvent::NotificationReceived(item) => {
                self.notifications.retain(|n| n.id != item.id);
                self.notifications.push(item.clone());
                emitter::emit_event(
                    self.flutter.as_ref(),
                    &CompositorEvent::NotificationAdded { notification: item },
                );
            }
            ServiceEvent::NotificationDismissed(id) => {
                self.notifications.retain(|n| n.id != id);
                emitter::emit_event(
                    self.flutter.as_ref(),
                    &CompositorEvent::NotificationClosed { id },
                );
            }
            ServiceEvent::LogoutRequested => {
                info!("graceful logout signaled; stopping compositor loop");
                self.running = false;
            }
        }
    }

    /// Builds a [`LaunchEnv`] snapshot for spawning applications inside this session.
    #[must_use]
    pub fn launch_env(&self) -> LaunchEnv {
        LaunchEnv {
            wayland_display: self.wayland_socket_name.clone(),
            x11_display: self.x11_display.clone(),
            terminal_command: self.config.terminal_command.clone(),
        }
    }

    /// Launches a `.desktop` application by desktop ID (falling back to raw command).
    pub fn launch_app_by_id(&self, app_id: &str) {
        let Some(services) = &self.services else {
            return;
        };
        let env = self.launch_env();
        if let Some(entry) = self
            .apps
            .iter()
            .find(|a| a.id.eq_ignore_ascii_case(app_id))
            .cloned()
        {
            services.launch_desktop_app(entry, env);
        } else {
            services.launch_command(app_id.to_string(), env);
        }
    }

    /// Launches a raw shell command detached in this session.
    pub fn launch_raw_command(&self, command: &str) {
        if let Some(services) = &self.services {
            services.launch_command(command.to_string(), self.launch_env());
        }
    }

    /// Dismisses a single notification and emits D-Bus `NotificationClosed`.
    pub fn dismiss_notification(&mut self, id: u32) {
        self.notifications.retain(|n| n.id != id);
        if let Some(services) = &self.services {
            services.notify_dismissed(id);
        }
        emitter::emit_event(
            self.flutter.as_ref(),
            &CompositorEvent::NotificationClosed { id },
        );
    }

    /// Clears all stored notifications and notifies D-Bus clients.
    pub fn clear_notifications(&mut self) {
        let ids: Vec<u32> = self.notifications.drain(..).map(|n| n.id).collect();
        for id in ids {
            if let Some(services) = &self.services {
                services.notify_dismissed(id);
            }
            emitter::emit_event(
                self.flutter.as_ref(),
                &CompositorEvent::NotificationClosed { id },
            );
        }
    }

    /// Updates cursor shape requested by Flutter (`flutter/mousecursor`).
    pub fn set_cursor_shape(&mut self, kind: &str) {
        if self.cursor_shape != kind {
            self.cursor_shape = kind.to_string();
            self.needs_redraw = true;
        }
    }

    /// Stores clipboard UTF-8 text copied from Flutter and announces it to Wayland/X11 clients.
    pub fn set_clipboard_text(&mut self, text: String) {
        self.clipboard_text = Some(text);
        smithay::wayland::selection::data_device::set_data_device_selection(
            &self.display_handle,
            &self.seat,
            vec![
                "text/plain;charset=utf-8".to_string(),
                "UTF8_STRING".to_string(),
            ],
            (),
        );
    }

    /// Toggles the Full-Screen Start Screen overlay.
    pub fn toggle_start_screen(&mut self) {
        let opening = !self.overlays.start_screen_open;
        self.overlays.start_screen_open = opening;
        if opening {
            self.overlays.action_center_open = false;
            self.overlays.task_view_open = false;
            self.clear_client_keyboard_focus();
        } else {
            self.sync_keyboard_focus_to_wm();
        }
        emitter::emit_overlay_state(self);
    }

    /// Toggles the right-edge Action & Notification Center.
    pub fn toggle_action_center(&mut self) {
        let opening = !self.overlays.action_center_open;
        self.overlays.action_center_open = opening;
        if opening {
            self.overlays.start_screen_open = false;
            self.overlays.task_view_open = false;
            self.clear_client_keyboard_focus();
        } else {
            self.sync_keyboard_focus_to_wm();
        }
        emitter::emit_overlay_state(self);
    }

    /// Toggles the Task View workspace switcher overlay.
    pub fn toggle_task_view(&mut self) {
        let opening = !self.overlays.task_view_open;
        self.overlays.task_view_open = opening;
        if opening {
            self.overlays.start_screen_open = false;
            self.overlays.action_center_open = false;
            self.clear_client_keyboard_focus();
        } else {
            self.sync_keyboard_focus_to_wm();
        }
        emitter::emit_overlay_state(self);
    }

    /// Closes Start Screen, Action Center, and Task View overlays if any are open.
    pub fn close_shell_overlays(&mut self) {
        if self.overlays.start_screen_open
            || self.overlays.action_center_open
            || self.overlays.task_view_open
        {
            self.overlays.start_screen_open = false;
            self.overlays.action_center_open = false;
            self.overlays.task_view_open = false;
            emitter::emit_overlay_state(self);
        }
    }

    /// Returns `true` when the embedded Flutter shell owns keyboard input (Start Screen,
    /// Action Center, Task View, Alt+Tab, active text input field, or no focused client).
    #[must_use]
    pub fn flutter_has_keyboard_focus(&self) -> bool {
        self.overlays.start_screen_open
            || self.overlays.action_center_open
            || self.overlays.task_view_open
            || self.wm.alt_tab_state().active
            || self.text_input.is_active()
            || self.wm.focused_window().is_none()
    }

    /// Clears keyboard focus from Wayland clients (for example when Start Screen opens).
    pub fn clear_client_keyboard_focus(&mut self) {
        let serial = SERIAL_COUNTER.next_serial();
        if let Some(kb) = self.seat.get_keyboard() {
            kb.set_focus(self, None, serial);
        }
    }

    /// Synchronizes Smithay's keyboard and clipboard selection focus to `wm.focused_window()`.
    pub fn sync_keyboard_focus_to_wm(&mut self) {
        if self.overlays.start_screen_open
            || self.overlays.action_center_open
            || self.overlays.task_view_open
            || self.wm.alt_tab_state().active
        {
            self.clear_client_keyboard_focus();
            return;
        }

        let target_surface = self
            .wm
            .focused_window()
            .and_then(|id| self.window_backings.get(&id))
            .and_then(WindowBacking::wl_surface);

        let serial = SERIAL_COUNTER.next_serial();
        if let Some(kb) = self.seat.get_keyboard() {
            kb.set_focus(self, target_surface.clone(), serial);
        }

        let client = target_surface
            .as_ref()
            .and_then(|s| self.display_handle.get_client(s.id()).ok());
        set_data_device_focus(&self.display_handle, &self.seat, client.clone());
        set_primary_focus(&self.display_handle, &self.seat, client);

        if let Some(xwm) = self.x11_wm.as_mut() {
            if let Some(WindowBacking::X11(x11)) = self
                .wm
                .focused_window()
                .and_then(|id| self.window_backings.get(&id))
            {
                let _ = xwm.raise_window(x11);
            }
        }
    }
}

// --- Smithay Protocol Trait Implementations ---

impl CompositorHandler for AnjuState {
    fn compositor_state(&mut self) -> &mut CompositorState {
        &mut self.compositor_state
    }

    fn client_compositor_state<'a>(&self, client: &'a Client) -> &'a CompositorClientState {
        if let Some(state) = client.get_data::<ClientState>() {
            return &state.compositor_state;
        }
        if let Some(xwayland) = client.get_data::<smithay::xwayland::XWaylandClientData>() {
            return &xwayland.compositor_state;
        }
        panic!("Wayland client missing ClientState or XWaylandClientData")
    }

    fn commit(&mut self, surface: &WlSurface) {
        on_commit_buffer_handler::<Self>(surface);
        self.popup_manager.commit(surface);
        let root = resolve_root_surface(surface);
        handle_xdg_commit(self, &root);
        self.surface_sync.mark_dirty(root);
    }
}

impl BufferHandler for AnjuState {
    fn buffer_destroyed(&mut self, _buffer: &WlBuffer) {}
}

impl ShmHandler for AnjuState {
    fn shm_state(&self) -> &ShmState {
        &self.shm_state
    }
}

impl DmabufHandler for AnjuState {
    fn dmabuf_state(&mut self) -> &mut DmabufState {
        &mut self.dmabuf_state
    }

    fn dmabuf_imported(
        &mut self,
        _global: &DmabufGlobal,
        _dmabuf: smithay::backend::allocator::dmabuf::Dmabuf,
        notifier: ImportNotifier,
    ) {
        // Defer concrete GL import to `SurfaceSync` on commit; mark successful validation here.
        let _ = notifier.successful::<Self>();
    }
}

impl OutputHandler for AnjuState {}

impl SeatHandler for AnjuState {
    type KeyboardFocus = WlSurface;
    type PointerFocus = WlSurface;
    type TouchFocus = WlSurface;

    fn seat_state(&mut self) -> &mut SeatState<Self> {
        &mut self.seat_state
    }

    fn focus_changed(&mut self, _seat: &Seat<Self>, _focused: Option<&WlSurface>) {}
    fn cursor_image(
        &mut self,
        _seat: &Seat<Self>,
        _image: smithay::input::pointer::CursorImageStatus,
    ) {
    }
}

/// Walks up `wl_subsurface` parents to find the top-level root `WlSurface`.
fn resolve_root_surface(surface: &WlSurface) -> WlSurface {
    let mut current = surface.clone();
    while let Some(parent) = get_parent(&current) {
        current = parent;
    }
    current
}

// Suppress unused import lint if `KeyboardTarget` is referenced via Smithay macros.
#[allow(dead_code)]
fn _assert_keyboard_target<T: KeyboardTarget<AnjuState>>() {}

delegate_compositor!(AnjuState);
delegate_shm!(AnjuState);
delegate_dmabuf!(AnjuState);
delegate_output!(AnjuState);
delegate_seat!(AnjuState);
delegate_data_device!(AnjuState);
delegate_primary_selection!(AnjuState);
delegate_xdg_shell!(AnjuState);
delegate_xdg_decoration!(AnjuState);
delegate_xwayland_shell!(AnjuState);
