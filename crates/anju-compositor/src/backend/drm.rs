//! Native DRM/KMS + GBM + `libseat` + `udev` + `libinput` backend targeting Debian 13
//! and VMware SVGA II (`vmwgfx` `/dev/dri/card0`) for GDM3 Wayland sessions.
//!
//! Includes explicit `vmwgfx` resilience:
//! - Falls back cleanly if atomic KMS or explicit format modifiers are unsupported.
//! - Handles VMware dynamic display resolution changes via `udev` hotplug events.
//! - Supports `Ctrl+Alt+F1..F12` VT switching via `libseat` pause/resume lifecycle.
//! - Composites Flutter's shared-EGL output texture + crisp software pointer cursor.

use std::os::unix::io::OwnedFd;
use std::path::PathBuf;
use std::time::Duration;

use anju_protocol::OutputInfo;
use anyhow::{anyhow, Context, Result};
use calloop::EventLoop;
use smithay::backend::allocator::gbm::{GbmAllocator, GbmBufferFlags, GbmDevice};
use smithay::backend::allocator::Fourcc;
use smithay::backend::drm::compositor::DrmCompositor;
use smithay::backend::drm::exporter::gbm::GbmFramebufferExporter;
use smithay::backend::drm::{DrmDevice, DrmDeviceFd, DrmEvent, DrmNode};
use smithay::backend::egl::{EGLContext, EGLDisplay};
use smithay::backend::input::{
    AbsolutePositionEvent, Axis, ButtonState, Event, InputEvent, KeyboardKeyEvent,
    PointerAxisEvent, PointerButtonEvent, PointerMotionEvent,
};
use smithay::backend::libinput::{LibinputInputBackend, LibinputSessionInterface};
use smithay::backend::renderer::element::memory::{
    MemoryRenderBuffer, MemoryRenderBufferRenderElement,
};
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::Color32F;
use smithay::backend::session::libseat::LibSeatSession;
use smithay::backend::session::{Event as SessionEvent, Session};
use smithay::backend::udev::{primary_gpu, UdevBackend, UdevEvent};
use smithay::reexports::drm::control::{connector, crtc, Device as ControlDevice, Mode as DrmMode};
use smithay::reexports::input::Libinput;
use smithay::reexports::rustix::fs::OFlags;
use smithay::reexports::wayland_server::Display;
use smithay::render_elements;
use smithay::utils::{DeviceFd, Physical, Point, Transform};
use tracing::{debug, info, warn};

use crate::backend::cursor::build_default_cursor_buffer;
use crate::backend::{attach_core_subsystems, BackendOptions, FlutterFrameElement};
use crate::state::AnjuState;

render_elements! {
    pub DrmSceneElement<=GlesRenderer>;
    Flutter=FlutterFrameElement,
    Cursor=MemoryRenderBufferRenderElement<GlesRenderer>,
}

type AnjuDrmCompositor =
    DrmCompositor<GbmAllocator<DrmDeviceFd>, GbmFramebufferExporter<DrmDeviceFd>, (), DrmDeviceFd>;

struct SelectedConnector {
    connector: connector::Handle,
    crtc: crtc::Handle,
    mode: DrmMode,
    name: String,
}

struct DrmRuntime {
    drm: DrmDevice,
    gbm: GbmDevice<DrmDeviceFd>,
    renderer: GlesRenderer,
    compositor: AnjuDrmCompositor,
    connector: connector::Handle,
    crtc: crtc::Handle,
    current_mode: DrmMode,
    cursor_buffer: MemoryRenderBuffer,
    session_active: bool,
    page_flip_pending: bool,
    needs_modeset_check: bool,
}

/// Runs `anju-wm` natively on DRM/KMS with `libseat` and `libinput`.
pub fn run(options: BackendOptions) -> Result<()> {
    let (mut session, session_notifier) =
        LibSeatSession::new().context("failed to open libseat session (are you on a TTY/GDM3?)")?;
    let seat_name = session.seat();

    let gpu_path = primary_gpu(&seat_name)
        .ok()
        .flatten()
        .unwrap_or_else(|| PathBuf::from("/dev/dri/card0"));
    info!(gpu = %gpu_path.display(), seat = %seat_name, "opening primary DRM GPU");

    let fd: OwnedFd = session
        .open(
            &gpu_path,
            OFlags::RDWR | OFlags::CLOEXEC | OFlags::NOCTTY | OFlags::NONBLOCK,
        )
        .map_err(|err| anyhow!("libseat failed to open {}: {err:?}", gpu_path.display()))?;
    let drm_fd = DrmDeviceFd::new(DeviceFd::from(fd));

    // Try atomic KMS first; fall back transparently to legacy KMS via `SMITHAY_USE_LEGACY=1`
    // if `vmwgfx` rejects atomic modesetting.
    let (mut drm, drm_notifier) = match DrmDevice::new(drm_fd.clone(), true) {
        Ok(pair) => {
            info!("initialized DRM device with atomic KMS");
            pair
        }
        Err(atomic_err) => {
            warn!(
                error = ?atomic_err,
                "atomic KMS initialization failed; forcing SMITHAY_USE_LEGACY=1 for vmwgfx fallback"
            );
            std::env::set_var("SMITHAY_USE_LEGACY", "1");
            DrmDevice::new(drm_fd.clone(), false)
                .map_err(|err| anyhow!("DRM legacy fallback failed: {err:?}"))?
        }
    };

    let gbm = GbmDevice::new(drm_fd.clone())
        .map_err(|err| anyhow!("failed to initialize GBM device: {err:?}"))?;

    // SAFETY: `gbm` lives for the duration of `EGLDisplay` and `GlesRenderer`.
    let egl_display = unsafe { EGLDisplay::new(gbm.clone()) }
        .map_err(|err| anyhow!("failed to create GBM EGLDisplay: {err:?}"))?;
    let egl_context = EGLContext::new(&egl_display)
        .map_err(|err| anyhow!("failed to create primary EGLContext: {err:?}"))?;
    // SAFETY: `egl_context` is freshly created and exclusively owned by `GlesRenderer`.
    let renderer = unsafe { GlesRenderer::new(egl_context) }
        .map_err(|err| anyhow!("failed to initialize Smithay GlesRenderer: {err:?}"))?;

    let selected = find_primary_connector(&drm)?;
    let (phys_width, phys_height) = (
        i32::from(selected.mode.size().0),
        i32::from(selected.mode.size().1),
    );
    let refresh_mhz = mode_refresh_mhz(&selected.mode);
    let scale = if options.config.output_scale.is_finite() && options.config.output_scale > 0.0 {
        options.config.output_scale
    } else {
        1.0
    };
    let logical_w = ((f64::from(phys_width) / scale).round() as i32).max(320);
    let logical_h = ((f64::from(phys_height) / scale).round() as i32).max(240);

    let output_info = OutputInfo {
        name: selected.name.clone(),
        width: logical_w,
        height: logical_h,
        scale,
        refresh_mhz,
    };

    let mut event_loop: EventLoop<'static, AnjuState> =
        EventLoop::try_new().context("failed to create calloop EventLoop")?;
    let display: Display<AnjuState> = Display::new().context("failed to create Wayland Display")?;

    let mut state = AnjuState::new(
        display.handle(),
        event_loop.handle(),
        String::new(),
        options.config_path.clone(),
        options.config.clone(),
        output_info,
    );

    let compositor = create_drm_compositor(&mut drm, &gbm, &renderer, &state.output, &selected)?;

    attach_core_subsystems(
        &mut event_loop,
        display,
        &mut state,
        &renderer,
        &options.bundle,
        crate::backend::SurfaceMetrics {
            phys_width: phys_width.max(1) as usize,
            phys_height: phys_height.max(1) as usize,
            scale,
            refresh_hz: f64::from(refresh_mhz) / 1000.0,
        },
    )?;

    // Register libinput input backend via libseat.
    let mut libinput_ctx = Libinput::new_with_udev(LibinputSessionInterface::from(session.clone()));
    libinput_ctx
        .udev_assign_seat(&seat_name)
        .map_err(|()| anyhow!("failed to assign libinput seat {seat_name}"))?;
    let libinput_backend = LibinputInputBackend::new(libinput_ctx.clone());

    event_loop
        .handle()
        .insert_source(libinput_backend, |event, _, state| {
            handle_libinput_event(state, event);
        })
        .map_err(|err| anyhow!("failed to register libinput source: {err}"))?;

    // Shared runtime flag channels for DRM vblank, udev hotplug, and libseat pause/resume.
    let (drm_tx, drm_rx) = std::sync::mpsc::channel::<DrmLoopMsg>();

    let tx_vblank = drm_tx.clone();
    event_loop
        .handle()
        .insert_source(drm_notifier, move |event, _, state| match event {
            DrmEvent::VBlank(_) => {
                let _ = tx_vblank.send(DrmLoopMsg::VBlank);
                state.needs_redraw = true;
            }
            DrmEvent::Error(err) => {
                warn!(error = ?err, "DRM device event error");
            }
        })
        .map_err(|err| anyhow!("failed to register DRM notifier source: {err}"))?;

    let udev_backend = UdevBackend::new(&seat_name)
        .map_err(|err| anyhow!("failed to initialize udev backend: {err:?}"))?;
    let primary_dev_id = DrmNode::from_path(&gpu_path).ok().map(|n| n.dev_id());
    let tx_udev = drm_tx.clone();
    event_loop
        .handle()
        .insert_source(udev_backend, move |event, _, _| {
            if let UdevEvent::Changed { device_id } = event {
                if primary_dev_id.map_or(true, |id| id == device_id) {
                    let _ = tx_udev.send(DrmLoopMsg::Hotplug);
                }
            }
        })
        .map_err(|err| anyhow!("failed to register udev source: {err}"))?;

    let tx_session = drm_tx;
    let mut libinput_for_session = libinput_ctx;
    event_loop
        .handle()
        .insert_source(session_notifier, move |event, _, state| match event {
            SessionEvent::PauseSession => {
                info!("VT switched away; suspending libinput and DRM session");
                libinput_for_session.suspend();
                let _ = tx_session.send(DrmLoopMsg::PauseSession);
            }
            SessionEvent::ActivateSession => {
                info!("VT activated; resuming libinput and DRM session");
                if let Err(()) = libinput_for_session.resume() {
                    warn!("libinput resume failed after VT activation");
                }
                let _ = tx_session.send(DrmLoopMsg::ActivateSession);
                state.needs_redraw = true;
            }
        })
        .map_err(|err| anyhow!("failed to register libseat notifier: {err}"))?;

    let mut runtime = DrmRuntime {
        drm,
        gbm,
        renderer,
        compositor,
        connector: selected.connector,
        crtc: selected.crtc,
        current_mode: selected.mode,
        cursor_buffer: build_default_cursor_buffer(),
        session_active: true,
        page_flip_pending: false,
        needs_modeset_check: false,
    };

    info!(
        connector = %selected.name,
        phys_width,
        phys_height,
        logical_w,
        logical_h,
        scale,
        refresh_hz = f64::from(refresh_mhz) / 1000.0,
        "Anju DRM/KMS compositor loop running"
    );

    while state.running {
        event_loop
            .dispatch(Some(Duration::from_millis(16)), &mut state)
            .context("calloop dispatch error in DRM backend")?;

        // Handle VT switch requests (`Ctrl+Alt+F1..F12`).
        if let Some(vt) = state.pending_vt_switch.take() {
            info!(vt, "switching virtual terminal via libseat");
            if let Err(err) = session.change_vt(vt) {
                warn!(vt, error = ?err, "libseat change_vt failed");
            }
        }

        // Drain DRM/udev/session lifecycle messages.
        while let Ok(msg) = drm_rx.try_recv() {
            match msg {
                DrmLoopMsg::VBlank => {
                    runtime.page_flip_pending = false;
                    if let Err(err) = runtime.compositor.frame_submitted() {
                        debug!(error = ?err, "DrmCompositor::frame_submitted warning");
                    }
                    state.send_frame_callbacks();
                }
                DrmLoopMsg::Hotplug => {
                    runtime.needs_modeset_check = true;
                }
                DrmLoopMsg::PauseSession => {
                    runtime.session_active = false;
                    runtime.drm.pause();
                }
                DrmLoopMsg::ActivateSession => {
                    runtime.session_active = true;
                    if let Err(err) = runtime.drm.activate(true) {
                        warn!(error = ?err, "failed to reactivate DRM device after VT switch");
                    }
                    runtime.compositor.reset_buffers();
                    if let Err(err) = runtime.compositor.reset_state() {
                        warn!(error = ?err, "failed to reset DRM compositor state after VT activation");
                    }
                    runtime.page_flip_pending = false;
                    runtime.needs_modeset_check = true;
                    state.needs_redraw = true;
                }
            }
        }

        if !runtime.session_active {
            continue;
        }

        // Handle VMware dynamic display resolution change gracefully.
        if runtime.needs_modeset_check {
            runtime.needs_modeset_check = false;
            handle_dynamic_modeset(&mut runtime, &mut state);
        }

        // Import newly committed Wayland/XWayland surfaces into GL textures & wake Flutter.
        state.sync_dirty_surfaces(&mut runtime.renderer);

        // Consume any newly presented Flutter frame.
        let latest = state
            .flutter
            .as_ref()
            .and_then(|engine| engine.take_latest_frame());
        if latest.is_some() {
            state.needs_redraw = true;
        }

        if state.needs_redraw && !runtime.page_flip_pending {
            let active_frame = latest.or_else(|| {
                state
                    .flutter
                    .as_ref()
                    .and_then(|engine| engine.current_frame())
            });

            let mut elements: Vec<DrmSceneElement> = Vec::with_capacity(2);

            // Topmost: software pointer cursor.
            let cursor_loc = Point::<f64, Physical>::from((
                state.input_router.pointer_x * state.output_info.scale,
                state.input_router.pointer_y * state.output_info.scale,
            ));
            if let Ok(cursor_elem) = MemoryRenderBufferRenderElement::from_buffer(
                &mut runtime.renderer,
                cursor_loc,
                &runtime.cursor_buffer,
                None,
                None,
                None,
                smithay::backend::renderer::element::Kind::Cursor,
            ) {
                elements.push(DrmSceneElement::Cursor(cursor_elem));
            }

            // Full-screen Flutter desktop shell (includes wallpaper, windows, popups, taskbar, overlays).
            if let Some(frame) = active_frame {
                let dst_w = i32::from(runtime.current_mode.size().0);
                let dst_h = i32::from(runtime.current_mode.size().1);
                elements.push(DrmSceneElement::Flutter(FlutterFrameElement::new(
                    frame, dst_w, dst_h,
                )));
            }

            let clear_color = Color32F::new(0.086, 0.078, 0.102, 1.0);
            match runtime.compositor.render_frame(
                &mut runtime.renderer,
                &elements,
                clear_color,
                smithay::backend::drm::compositor::FrameFlags::empty(),
            ) {
                Ok(render_res) => {
                    if !render_res.is_empty {
                        match runtime.compositor.queue_frame(()) {
                            Ok(()) => {
                                runtime.page_flip_pending = true;
                                state.needs_redraw = false;
                            }
                            Err(err) => {
                                warn!(error = ?err, "DRM queue_frame failed; resetting surface buffers");
                                runtime.compositor.reset_buffers();
                            }
                        }
                    } else {
                        state.needs_redraw = false;
                        state.send_frame_callbacks();
                    }
                }
                Err(err) => {
                    warn!(error = ?err, "DRM render_frame failed");
                    state.needs_redraw = false;
                }
            }
        }

        if let Err(err) = state.display_handle.flush_clients() {
            warn!(error = %err, "failed to flush Wayland clients");
        }
    }

    if let Some(mut engine) = state.flutter.take() {
        engine.shutdown();
    }
    Ok(())
}

enum DrmLoopMsg {
    VBlank,
    Hotplug,
    PauseSession,
    ActivateSession,
}

fn find_primary_connector(drm: &DrmDevice) -> Result<SelectedConnector> {
    let res = drm
        .resource_handles()
        .map_err(|err| anyhow!("failed to query DRM resources: {err:?}"))?;

    for &conn_handle in res.connectors() {
        let Ok(info) = drm.get_connector(conn_handle, true) else {
            continue;
        };
        if info.state() != connector::State::Connected {
            continue;
        }
        let Some(&mode) = info
            .modes()
            .iter()
            .find(|m| {
                m.mode_type()
                    .contains(smithay::reexports::drm::control::ModeTypeFlags::PREFERRED)
            })
            .or_else(|| info.modes().first())
        else {
            continue;
        };

        let crtc = info
            .current_encoder()
            .and_then(|enc| drm.get_encoder(enc).ok())
            .and_then(|enc| enc.crtc())
            .or_else(|| {
                info.encoders()
                    .iter()
                    .filter_map(|&enc| drm.get_encoder(enc).ok())
                    .find_map(|enc| res.filter_crtcs(enc.possible_crtcs()).into_iter().next())
            })
            .or_else(|| res.crtcs().first().copied())
            .ok_or_else(|| anyhow!("no CRTC available for connected DRM display"))?;

        let name = format!("{}-{}", info.interface().as_str(), info.interface_id());
        return Ok(SelectedConnector {
            connector: conn_handle,
            crtc,
            mode,
            name,
        });
    }

    Err(anyhow!("no connected DRM display output found"))
}

fn create_drm_compositor(
    drm: &mut DrmDevice,
    gbm: &GbmDevice<DrmDeviceFd>,
    renderer: &GlesRenderer,
    output: &smithay::output::Output,
    selected: &SelectedConnector,
) -> Result<AnjuDrmCompositor> {
    let surface = drm
        .create_surface(selected.crtc, selected.mode, &[selected.connector])
        .map_err(|err| anyhow!("failed to create DRM surface: {err:?}"))?;

    let allocator = GbmAllocator::new(
        gbm.clone(),
        GbmBufferFlags::RENDERING | GbmBufferFlags::SCANOUT,
    );
    let exporter = GbmFramebufferExporter::new(gbm.clone(), None);
    let render_formats = renderer.egl_context().dmabuf_render_formats().clone();

    DrmCompositor::new(
        output,
        surface,
        None,
        allocator,
        exporter,
        [Fourcc::Xrgb8888, Fourcc::Argb8888],
        render_formats,
        drm.cursor_size(),
        Some(gbm.clone()),
    )
    .map_err(|err| anyhow!("failed to create DrmCompositor: {err:?}"))
}

fn handle_dynamic_modeset(runtime: &mut DrmRuntime, state: &mut AnjuState) {
    let Ok(info) = runtime.drm.get_connector(runtime.connector, true) else {
        return;
    };
    let Some(&preferred) = info
        .modes()
        .iter()
        .find(|m| {
            m.mode_type()
                .contains(smithay::reexports::drm::control::ModeTypeFlags::PREFERRED)
        })
        .or_else(|| info.modes().first())
    else {
        return;
    };

    if preferred == runtime.current_mode {
        return;
    }

    let (phys_w, phys_h) = (i32::from(preferred.size().0), i32::from(preferred.size().1));
    let scale = state.output_info.scale;
    let logical_w = ((f64::from(phys_w) / scale).round() as i32).max(320);
    let logical_h = ((f64::from(phys_h) / scale).round() as i32).max(240);
    let refresh_mhz = mode_refresh_mhz(&preferred);
    info!(
        phys_w,
        phys_h,
        logical_w,
        logical_h,
        scale,
        refresh_mhz,
        "DRM connector mode changed (VMware dynamic resize); re-modesetting"
    );

    if let Err(err) = runtime.compositor.use_mode(preferred) {
        warn!(error = ?err, "DrmCompositor::use_mode failed; rebuilding compositor surface");
        let sel = SelectedConnector {
            connector: runtime.connector,
            crtc: runtime.crtc,
            mode: preferred,
            name: state.output_info.name.clone(),
        };
        match create_drm_compositor(
            &mut runtime.drm,
            &runtime.gbm,
            &runtime.renderer,
            &state.output,
            &sel,
        ) {
            Ok(new_comp) => runtime.compositor = new_comp,
            Err(recreate_err) => {
                warn!(error = %recreate_err, "failed to recreate DrmCompositor after resize");
                return;
            }
        }
    }

    runtime.current_mode = preferred;
    runtime.page_flip_pending = false;
    state.handle_output_resize(logical_w, logical_h, scale, refresh_mhz);
}

fn mode_refresh_mhz(mode: &DrmMode) -> i32 {
    let clock_hz = u64::from(mode.clock()) * 1_000;
    let total = u64::from(mode.hsync().2) * u64::from(mode.vsync().2);
    if total == 0 {
        return 60_000;
    }
    let mhz = (clock_hz * 1_000) / total;
    i32::try_from(mhz).unwrap_or(60_000).max(30_000)
}

fn handle_libinput_event(state: &mut AnjuState, event: InputEvent<LibinputInputBackend>) {
    match event {
        InputEvent::Keyboard { event } => {
            state.handle_keyboard_event(event.key_code(), event.state(), event.time_msec());
        }
        InputEvent::PointerMotion { event } => {
            let next_x = state.input_router.pointer_x + event.delta_x();
            let next_y = state.input_router.pointer_y + event.delta_y();
            state.handle_pointer_motion(next_x, next_y, event.time_msec());
        }
        InputEvent::PointerMotionAbsolute { event } => {
            let (out_w, out_h) = state.wm.output_size();
            let x = event.x_transformed(out_w);
            let y = event.y_transformed(out_h);
            state.handle_pointer_motion(x, y, event.time_msec());
        }
        InputEvent::PointerButton { event } => {
            let pressed = event.state() == ButtonState::Pressed;
            state.handle_pointer_button(event.button_code(), pressed, event.time_msec());
        }
        InputEvent::PointerAxis { event } => {
            let dx = event
                .amount(Axis::Horizontal)
                .or_else(|| {
                    event
                        .amount_v120(Axis::Horizontal)
                        .map(|v| v * 15.0 / 120.0)
                })
                .unwrap_or(0.0);
            let dy = event
                .amount(Axis::Vertical)
                .or_else(|| event.amount_v120(Axis::Vertical).map(|v| v * 15.0 / 120.0))
                .unwrap_or(0.0);
            state.handle_pointer_scroll(dx, dy, event.time_msec());
        }
        _ => {}
    }
}

// Keep Transform import used cleanly across Smithay 0.7 backends.
const _: Transform = Transform::Normal;
