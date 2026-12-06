//! Nested Winit display backend (`--backend winit`) sharing the exact same EGL
//! context-sharing and Flutter external texture pipeline as DRM/KMS, plus optional
//! `--screenshot <path>` automated visual verification capture.

use std::time::{Duration, Instant};

use anju_protocol::OutputInfo;
use anyhow::{anyhow, Context, Result};
use calloop::EventLoop;
use smithay::backend::input::{
    AbsolutePositionEvent, Axis, AxisSource, ButtonState, Event, InputEvent, KeyboardKeyEvent,
    PointerAxisEvent, PointerButtonEvent,
};
use smithay::backend::renderer::damage::OutputDamageTracker;
use smithay::backend::renderer::gles::GlesRenderer;
use smithay::backend::renderer::Color32F;
use smithay::backend::winit::{self, WinitEvent};
use smithay::reexports::wayland_server::Display;
use smithay::reexports::winit::dpi::LogicalSize;
use smithay::reexports::winit::window::WindowAttributes;
use tracing::{info, warn};

use crate::backend::screenshot::capture_presented_frame_png;
use crate::backend::{attach_core_subsystems, BackendOptions, FlutterFrameElement};
use crate::state::AnjuState;

/// Runs `anju-wm` inside a nested Winit window on an existing X11 or Wayland session.
pub fn run(options: BackendOptions) -> Result<()> {
    let attrs = WindowAttributes::default()
        .with_title("Anju Desktop")
        .with_inner_size(LogicalSize::new(
            options.initial_width.max(320),
            options.initial_height.max(240),
        ));

    let (mut backend, winit_evt_loop) = winit::init_from_attributes::<GlesRenderer>(attrs)
        .map_err(|err| anyhow!("failed to initialize Winit backend: {err:?}"))?;

    let scale = backend.scale_factor();
    let phys_size = backend.window_size();
    let logical_w = ((f64::from(phys_size.w) / scale).round() as i32).max(320);
    let logical_h = ((f64::from(phys_size.h) / scale).round() as i32).max(240);

    let output_info = OutputInfo {
        name: "Winit-1".to_string(),
        width: logical_w,
        height: logical_h,
        scale,
        refresh_mhz: 60_000,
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

    attach_core_subsystems(
        &mut event_loop,
        display,
        &mut state,
        backend.renderer(),
        &options.bundle,
        crate::backend::SurfaceMetrics {
            phys_width: phys_size.w.max(1) as usize,
            phys_height: phys_size.h.max(1) as usize,
            scale,
            refresh_hz: 60.0,
        },
    )?;

    let mut damage_tracker = OutputDamageTracker::from_output(&state.output);

    event_loop
        .handle()
        .insert_source(winit_evt_loop, |event, _, state| match event {
            WinitEvent::Resized { size, scale_factor } => {
                let lw = ((f64::from(size.w) / scale_factor).round() as i32).max(320);
                let lh = ((f64::from(size.h) / scale_factor).round() as i32).max(240);
                state.handle_output_resize(lw, lh, scale_factor, 60_000);
            }
            WinitEvent::Input(input_evt) => handle_winit_input(state, input_evt),
            WinitEvent::Redraw => {
                state.needs_redraw = true;
            }
            WinitEvent::CloseRequested => {
                info!("Winit window close requested; shutting down anju-wm");
                state.running = false;
            }
            WinitEvent::Focus(_) => {}
        })
        .map_err(|err| anyhow!("failed to register Winit event source: {err}"))?;

    let mut first_frame_at: Option<Instant> = None;
    let mut screenshot_taken = false;

    info!(
        width = logical_w,
        height = logical_h,
        scale,
        "Anju Winit compositor loop running"
    );

    while state.running {
        event_loop
            .dispatch(Some(Duration::from_millis(16)), &mut state)
            .context("calloop dispatch error in Winit backend")?;

        // 1. Upload any committed Wayland/XWayland surfaces into GL textures & wake Flutter.
        state.sync_dirty_surfaces(backend.renderer());

        // 2. Check if Flutter presented a fresh offscreen FBO frame.
        let latest_frame = state
            .flutter
            .as_ref()
            .and_then(|engine| engine.take_latest_frame());
        if latest_frame.is_some() {
            state.needs_redraw = true;
            if first_frame_at.is_none() {
                first_frame_at = Some(Instant::now());
            }
        }

        // 3. Composite Flutter's output texture onto the Winit window when dirty.
        if state.needs_redraw {
            state.needs_redraw = false;
            let active_frame = latest_frame.or_else(|| {
                state
                    .flutter
                    .as_ref()
                    .and_then(|engine| engine.current_frame())
            });

            let dst_size = backend.window_size();
            let submitted_damage = {
                if let Ok((renderer, mut framebuffer)) = backend.bind() {
                    let elements: Vec<FlutterFrameElement> = active_frame
                        .map(|frame| vec![FlutterFrameElement::new(frame, dst_size.w, dst_size.h)])
                        .unwrap_or_default();

                    let clear_color = Color32F::new(0.086, 0.078, 0.102, 1.0); // Anju dark canvas #16141A
                    match damage_tracker.render_output(
                        renderer,
                        &mut framebuffer,
                        0,
                        &elements,
                        clear_color,
                    ) {
                        Ok(render_out) => Some(render_out.damage.cloned()),
                        Err(err) => {
                            warn!(error = ?err, "Winit render_output failed");
                            None
                        }
                    }
                } else {
                    None
                }
            };
            if let Some(damage) = submitted_damage {
                if let Err(err) = backend.submit(damage.as_deref()) {
                    warn!(error = ?err, "Winit swap buffers failed");
                }
            }

            state.send_frame_callbacks();
        }

        // Capture screenshot once Flutter has painted and settled for `--screenshot-delay-ms`
        // (checked outside `needs_redraw` so an idle desktop still triggers capture cleanly).
        if !screenshot_taken {
            if let (Some(path), Some(started)) = (options.screenshot.as_deref(), first_frame_at) {
                if started.elapsed() >= Duration::from_millis(options.screenshot_delay_ms) {
                    if let Some(frame) = state
                        .flutter
                        .as_ref()
                        .and_then(|engine| engine.current_frame())
                    {
                        if let Err(err) =
                            capture_presented_frame_png(backend.renderer(), frame, path)
                        {
                            warn!(error = %err, "failed to capture screenshot");
                        }
                        screenshot_taken = true;
                        state.running = false;
                    }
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

fn handle_winit_input(state: &mut AnjuState, event: InputEvent<winit::WinitInput>) {
    match event {
        InputEvent::Keyboard { event } => {
            state.handle_keyboard_event(event.key_code(), event.state(), event.time_msec());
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
            let _ = event.source() == AxisSource::Wheel;
            state.handle_pointer_scroll(dx, dy, event.time_msec());
        }
        _ => {}
    }
}
