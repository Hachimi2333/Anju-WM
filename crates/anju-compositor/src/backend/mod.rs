//! Display backends (DRM/KMS for bare-metal/VMware GDM3, Winit for nested testing)
//! plus shared Wayland socket, Flutter Engine, and `anju-services` event-loop wiring.

pub mod cursor;
pub mod drm;
pub mod egl;
pub mod flutter_element;
pub mod screenshot;
pub mod winit;

use std::path::PathBuf;
use std::sync::Arc;

use anju_flutter::{register_task_runner, FlutterEngine, FlutterEngineConfig};
use anju_protocol::AnjuConfig;
use anju_services::ServiceManager;
use anyhow::{Context, Result};
use calloop::channel::Event as ChannelEvent;
use calloop::generic::Generic;
use calloop::{EventLoop, Interest, Mode as CalloopMode, PostAction};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::ImportDma;
use smithay::reexports::wayland_server::Display;
use smithay::wayland::socket::ListeningSocketSource;
use tracing::{info, warn};

use crate::backend::egl::SharedEglCallbacks;
pub use crate::backend::flutter_element::FlutterFrameElement;
use crate::bridge::dispatch_platform_event;
use crate::state::AnjuState;
use crate::wayland::new_client_data;
use crate::wayland::xwayland::spawn_xwayland;

/// CLI-selectable compositor display backend.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BackendChoice {
    Auto,
    Drm,
    Winit,
}

/// Resolved Flutter bundle paths (`flutter_assets`, `icudtl.dat`, optional `libapp.so`).
#[derive(Debug, Clone)]
pub struct BundlePaths {
    pub assets_path: PathBuf,
    pub icu_data_path: PathBuf,
    pub aot_elf_path: Option<PathBuf>,
}

/// Runtime options passed from `main.rs` into the chosen display backend.
#[derive(Debug, Clone)]
pub struct BackendOptions {
    pub bundle: BundlePaths,
    pub config_path: PathBuf,
    pub config: AnjuConfig,
    pub screenshot: Option<PathBuf>,
    pub screenshot_delay_ms: u64,
    pub initial_width: i32,
    pub initial_height: i32,
}

/// Initial physical viewport metrics passed to `FlutterEngine`.
#[derive(Debug, Clone, Copy)]
pub struct SurfaceMetrics {
    pub phys_width: usize,
    pub phys_height: usize,
    pub scale: f64,
    pub refresh_hz: f64,
}

/// Registers the Wayland listening socket, Display dispatch source, XWayland,
/// `ServiceManager`, and embedded `FlutterEngine` on `event_loop`.
pub fn attach_core_subsystems(
    event_loop: &mut EventLoop<'static, AnjuState>,
    display: Display<AnjuState>,
    state: &mut AnjuState,
    renderer: &GlesRenderer,
    bundle: &BundlePaths,
    metrics: SurfaceMetrics,
) -> Result<()> {
    let loop_handle = event_loop.handle();

    // 1. Wayland client listening socket.
    let socket_source =
        ListeningSocketSource::new_auto().context("failed to bind Wayland listening socket")?;
    let socket_name = socket_source.socket_name().to_string_lossy().into_owned();
    state.wayland_socket_name = socket_name.clone();
    std::env::set_var("WAYLAND_DISPLAY", &socket_name);
    update_dbus_activation_env(&["WAYLAND_DISPLAY", "XDG_CURRENT_DESKTOP", "XDG_SESSION_TYPE"]);
    info!(wayland_display = %socket_name, "listening for Wayland clients");

    loop_handle
        .insert_source(socket_source, |client_stream, _, state| {
            if let Err(err) = state
                .display_handle
                .insert_client(client_stream, new_client_data())
            {
                warn!(error = %err, "failed to insert Wayland client");
            }
        })
        .map_err(|err| anyhow::anyhow!("failed to register Wayland socket source: {err}"))?;

    // 2. Wayland display event source.
    loop_handle
        .insert_source(
            Generic::new(display, Interest::READ, CalloopMode::Level),
            |_, display_wrapper, state| {
                // SAFETY: `display_wrapper` owns the `Display<AnjuState>` registered above.
                unsafe {
                    if let Err(err) = display_wrapper.get_mut().dispatch_clients(state) {
                        warn!(error = %err, "Wayland display dispatch error");
                    }
                }
                Ok(PostAction::Continue)
            },
        )
        .map_err(|err| anyhow::anyhow!("failed to register Wayland display source: {err}"))?;

    // 3. Advertise linux-dmabuf formats supported by `GlesRenderer`.
    let dmabuf_formats = renderer.dmabuf_formats();
    let dmabuf_global = state
        .dmabuf_state
        .create_global::<AnjuState>(&state.display_handle, dmabuf_formats);
    state.dmabuf_global = Some(dmabuf_global);

    // 4. Spawn XWayland for legacy X11 clients.
    spawn_xwayland(&loop_handle, &state.display_handle);

    // 5. Start Linux desktop services (`.desktop` scanner, PipeWire, NetworkManager, Notifications, logind).
    let (svc_tx, svc_rx) = calloop::channel::channel();
    match ServiceManager::start(svc_tx) {
        Ok(manager) => {
            manager.refresh_applications();
            state.services = Some(manager);
            loop_handle
                .insert_source(svc_rx, |event, _, state| {
                    if let ChannelEvent::Msg(svc_evt) = event {
                        state.handle_service_event(svc_evt);
                    }
                })
                .map_err(|err| {
                    anyhow::anyhow!("failed to register ServiceManager source: {err}")
                })?;
        }
        Err(err) => {
            warn!(error = %err, "failed to start anju-services; continuing with degraded services");
        }
    }

    // 6. Create shared EGL contexts & boot embedded `libflutter_engine.so`.
    let shared_egl = Arc::new(SharedEglCallbacks::from_primary(renderer.egl_context())?);
    let mut flutter_cfg = FlutterEngineConfig::new(
        bundle.assets_path.clone(),
        bundle.icu_data_path.clone(),
        bundle.aot_elf_path.clone(),
        metrics.phys_width.max(1),
        metrics.phys_height.max(1),
        metrics.scale,
    );
    flutter_cfg.refresh_rate_hz = metrics.refresh_hz;

    let (engine, handles) = FlutterEngine::start(flutter_cfg, shared_egl)
        .context("failed to start embedded Flutter engine")?;
    state.flutter = Some(engine);

    // Wire Flutter's platform-thread task runner onto `calloop`.
    register_task_runner(&loop_handle, handles.task_rx, |state, task| {
        if let Some(engine) = &state.flutter {
            if let Err(err) = engine.run_task(task) {
                warn!(error = %err, "FlutterEngineRunTask failed");
            }
        }
    })
    .context("failed to register Flutter platform task runner")?;

    // Wake compositor render pass whenever Flutter presents a new FBO frame.
    loop_handle
        .insert_source(handles.frame_ready, |_, _, state| {
            state.needs_redraw = true;
        })
        .map_err(|err| anyhow::anyhow!("failed to register Flutter frame_ready ping: {err}"))?;

    // Dispatch incoming `anju/*` and `flutter/*` channel messages from Flutter.
    loop_handle
        .insert_source(handles.event_rx, |event, _, state| {
            if let ChannelEvent::Msg(platform_evt) = event {
                dispatch_platform_event(state, platform_evt);
            }
        })
        .map_err(|err| {
            anyhow::anyhow!("failed to register Flutter platform channel source: {err}")
        })?;

    Ok(())
}

/// Best-effort propagation of compositor environment variables to D-Bus and `systemd --user`
/// activation environments so GDM3 sessions can launch D-Bus-activated apps (`gnome-terminal`,
/// `nautilus`, etc.) cleanly on this Wayland/XWayland display.
pub fn update_dbus_activation_env(var_names: &[&str]) {
    if var_names.is_empty() {
        return;
    }
    let mut cmd = std::process::Command::new("dbus-update-activation-environment");
    cmd.arg("--systemd")
        .args(var_names)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null());
    match cmd.spawn() {
        Ok(_) => {
            tracing::debug!(vars = ?var_names, "dispatched dbus-update-activation-environment");
        }
        Err(err) => {
            warn!(
                vars = ?var_names,
                error = %err,
                "failed to run dbus-update-activation-environment"
            );
        }
    }
}
