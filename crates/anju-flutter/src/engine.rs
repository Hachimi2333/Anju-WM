//! Safe lifecycle and interaction wrapper around `libflutter_engine.so`.

use std::ffi::{c_char, c_int, c_void, CStr, CString};
use std::mem::size_of;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use anju_flutter_sys as sys;
use anju_protocol::CompositorEvent;
use calloop::channel::{self, Channel, Sender};
use calloop::ping::{self, PingSource};
use serde::Serialize;
use tracing::{debug, error, info, trace, warn};

use crate::error::FlutterError;
use crate::external_texture::{ExternalTextureDescriptor, ExternalTextureRegistry};
use crate::gl_surface::{
    build_renderer_config, EglContextCallbacks, GlCallbackContext, GlSurfacePool, PresentedFrame,
};
use crate::keyboard::KeyEvent;
use crate::platform_channel::{
    encode_text_input_action, encode_text_input_update, route_incoming_message, PlatformEvent,
    RawEnginePtr, TextEditingState, CHANNEL_LIFECYCLE, CHANNEL_TEXT_INPUT,
};
use crate::pointer::PointerEvent;
use crate::task_runner::{
    engine_current_time_nanos, FlutterTask, PlatformTaskRunner, TaskReceiver,
};

/// Configuration required to boot the embedded Flutter Engine.
#[derive(Debug, Clone)]
pub struct FlutterEngineConfig {
    /// Directory containing Flutter bundle assets (`flutter_assets`, including `kernel_blob.bin` in Debug).
    pub assets_path: PathBuf,
    /// Path to `icudtl.dat`.
    pub icu_data_path: PathBuf,
    /// Optional path to AOT compiled `libapp.so` (required when linking release `libflutter_engine.so`).
    pub aot_elf_path: Option<PathBuf>,
    /// Initial physical surface width in pixels.
    pub initial_width: usize,
    /// Initial physical surface height in pixels.
    pub initial_height: usize,
    /// Output device pixel ratio (`>= 1.0`, e.g. `1.0` or `2.0`).
    pub pixel_ratio: f64,
    /// Target output refresh rate in Hz (default `60.0`).
    pub refresh_rate_hz: f64,
    /// Additional Dart VM / Flutter engine command-line flags.
    pub vm_args: Vec<String>,
}

impl FlutterEngineConfig {
    /// Construct a configuration with a 60 Hz default refresh rate and empty VM args.
    #[must_use]
    pub fn new(
        assets_path: PathBuf,
        icu_data_path: PathBuf,
        aot_elf_path: Option<PathBuf>,
        initial_width: usize,
        initial_height: usize,
        pixel_ratio: f64,
    ) -> Self {
        Self {
            assets_path,
            icu_data_path,
            aot_elf_path,
            initial_width,
            initial_height,
            pixel_ratio,
            refresh_rate_hz: 60.0,
            vm_args: Vec::new(),
        }
    }
}

/// `calloop` event sources returned by [`FlutterEngine::start`] for integration into
/// Smithay's main compositor event loop.
pub struct FlutterHandles {
    /// Wakes the main loop whenever Flutter presents a completed frame into the FBO swapchain.
    pub frame_ready: PingSource,
    /// Platform-thread Flutter tasks; wire into `calloop` via [`crate::register_task_runner`].
    pub task_rx: TaskReceiver,
    /// Incoming messages from Flutter (`anju/*` custom channels and built-in system channels).
    pub event_rx: Channel<PlatformEvent>,
}

/// Shared callback state passed as `user_data` to `FlutterEngineInitialize`.
pub(crate) struct EngineCallbackContext {
    pub(crate) gl: GlCallbackContext,
    event_tx: Sender<PlatformEvent>,
    engine_slot: Arc<Mutex<Option<RawEnginePtr>>>,
}

/// Owned handle to a running embedded `libflutter_engine.so` instance.
///
/// Shuts down cleanly on [`Drop`], releasing FBOs, textures, and AOT snapshots.
pub struct FlutterEngine {
    handle: Option<sys::FlutterEngine>,
    aot_data: Option<sys::FlutterEngineAOTData>,
    is_aot: bool,
    surface_pool: Arc<GlSurfacePool>,
    external_textures: Arc<ExternalTextureRegistry>,
    engine_slot: Arc<Mutex<Option<RawEnginePtr>>>,
    /// Raw `Arc::into_raw` pointer owned by `libflutter_engine.so` until `FlutterEngineShutdown`.
    raw_callback_ctx: Option<*const EngineCallbackContext>,
    /// Raw `Arc::into_raw` pointer owned by `FlutterTaskRunnerDescription` until `FlutterEngineShutdown`.
    raw_task_runner: Option<*const PlatformTaskRunner>,
}

impl FlutterEngine {
    /// Start the embedded Flutter Engine on the calling thread (which becomes Flutter's
    /// platform thread for `calloop` task execution).
    pub fn start<E: EglContextCallbacks>(
        config: FlutterEngineConfig,
        egl: Arc<E>,
    ) -> Result<(Self, FlutterHandles), FlutterError> {
        validate_config(&config)?;

        let egl_dyn: Arc<dyn EglContextCallbacks> = egl;
        let (frame_ping, frame_ready) = ping::make_ping()
            .map_err(|err| FlutterError::Calloop(format!("make_ping failed: {err}")))?;
        let (event_tx, event_rx) = channel::channel();
        let (task_runner, task_rx) = PlatformTaskRunner::new_on_current_thread();
        let task_runner = Arc::new(task_runner);

        let surface_pool = Arc::new(GlSurfacePool::new(Arc::clone(&egl_dyn), frame_ping));
        let external_textures = Arc::new(ExternalTextureRegistry::new());
        let engine_slot = Arc::new(Mutex::new(None));

        let callback_ctx = Arc::new(EngineCallbackContext {
            gl: GlCallbackContext {
                egl: egl_dyn,
                surface_pool: Arc::clone(&surface_pool),
                external_textures: Arc::clone(&external_textures),
            },
            event_tx,
            engine_slot: Arc::clone(&engine_slot),
        });

        let assets_cstr = path_to_cstring(&config.assets_path, "assets_path")?;
        let icu_cstr = path_to_cstring(&config.icu_data_path, "icu_data_path")?;

        // Build argv with argv[0] = "anju-wm" as expected by Flutter Engine.
        let mut argv_cstrings = Vec::with_capacity(config.vm_args.len() + 1);
        argv_cstrings.push(
            CString::new("anju-wm").map_err(|_| FlutterError::InteriorNul { field: "argv[0]" })?,
        );
        for arg in &config.vm_args {
            argv_cstrings.push(
                CString::new(arg.as_str())
                    .map_err(|_| FlutterError::InteriorNul { field: "vm_args" })?,
            );
        }
        let argv_ptrs: Vec<*const c_char> = argv_cstrings.iter().map(|s| s.as_ptr()).collect();

        // Detect AOT Release vs Debug JIT automatically.
        // SAFETY: `FlutterEngineRunsAOTCompiledDartCode` is a pure build-configuration query.
        let is_aot = unsafe { sys::FlutterEngineRunsAOTCompiledDartCode() };
        let aot_data = load_aot_data_if_needed(is_aot, config.aot_elf_path.as_deref())?;

        let raw_callback_ctx = Arc::into_raw(Arc::clone(&callback_ctx));
        let raw_task_runner = Arc::into_raw(Arc::clone(&task_runner));

        let mut cleanup_guard = StartupCleanupGuard {
            raw_callback_ctx: Some(raw_callback_ctx),
            raw_task_runner: Some(raw_task_runner),
            aot_data,
        };

        // SAFETY: `raw_task_runner` remains valid until after `FlutterEngineShutdown`.
        let platform_runner_desc =
            unsafe { PlatformTaskRunner::to_sys_description(raw_task_runner.cast_mut().cast()) };

        let custom_task_runners = sys::FlutterCustomTaskRunners {
            struct_size: size_of::<sys::FlutterCustomTaskRunners>(),
            platform_task_runner: &platform_runner_desc,
            ..Default::default()
        };

        let renderer_config = build_renderer_config();

        let project_args = sys::FlutterProjectArgs {
            struct_size: size_of::<sys::FlutterProjectArgs>(),
            assets_path: assets_cstr.as_ptr(),
            icu_data_path: icu_cstr.as_ptr(),
            command_line_argc: argv_ptrs.len() as c_int,
            command_line_argv: argv_ptrs.as_ptr(),
            platform_message_callback: Some(platform_message_cb),
            custom_task_runners: &custom_task_runners,
            aot_data: aot_data.unwrap_or(std::ptr::null_mut()),
            log_message_callback: Some(log_message_cb),
            ..Default::default()
        };

        let mut raw_engine: sys::FlutterEngine = std::ptr::null_mut();

        // Step 1: Initialize without launching Dart isolates yet so we can safely populate
        // `engine_slot` before any platform message callback can fire.
        // SAFETY: All pointers in `renderer_config` and `project_args` are valid for the duration
        // of `FlutterEngineInitialize`, and `raw_callback_ctx` / `raw_task_runner` outlive shutdown.
        let init_res = unsafe {
            sys::FlutterEngineInitialize(
                sys::FLUTTER_ENGINE_VERSION as usize,
                &renderer_config,
                &project_args,
                raw_callback_ctx.cast_mut().cast(),
                &mut raw_engine,
            )
        };
        FlutterError::check_result("FlutterEngineInitialize", init_res)?;

        if raw_engine.is_null() {
            return Err(FlutterError::EngineResult {
                operation: "FlutterEngineInitialize",
                code: sys::FlutterEngineResult_kInternalInconsistency,
                reason: "engine handle was null after initialization",
            });
        }

        // Publish engine handle before starting Dart isolates.
        {
            let mut slot = engine_slot
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            *slot = Some(RawEnginePtr(raw_engine));
        }

        // Step 2: Launch Dart isolates & engine threads.
        // SAFETY: `raw_engine` was freshly initialized by `FlutterEngineInitialize`.
        let run_res = unsafe { sys::FlutterEngineRunInitialized(raw_engine) };
        if let Err(err) = FlutterError::check_result("FlutterEngineRunInitialized", run_res) {
            {
                let mut slot = engine_slot
                    .lock()
                    .unwrap_or_else(|poison| poison.into_inner());
                *slot = None;
            }
            // SAFETY: Shut down partially initialized engine before releasing callback contexts.
            unsafe {
                let _ = sys::FlutterEngineShutdown(raw_engine);
            }
            surface_pool.destroy_all();
            return Err(err);
        }

        // Ownership of raw callback contexts and AOT handle now transfers into `FlutterEngine`.
        let (owned_cb_ctx, owned_task_runner, owned_aot) = cleanup_guard.disarm();

        let engine = Self {
            handle: Some(raw_engine),
            aot_data: owned_aot,
            is_aot,
            surface_pool,
            external_textures,
            engine_slot,
            raw_callback_ctx: owned_cb_ctx,
            raw_task_runner: owned_task_runner,
        };

        info!(
            is_aot,
            width = config.initial_width,
            height = config.initial_height,
            pixel_ratio = config.pixel_ratio,
            refresh_rate_hz = config.refresh_rate_hz,
            assets = %config.assets_path.display(),
            "Flutter engine started"
        );

        // Notify display configuration, initial viewport metrics, and resumed lifecycle state.
        if let Err(err) = engine.notify_display_update(
            config.initial_width,
            config.initial_height,
            config.pixel_ratio,
            config.refresh_rate_hz,
        ) {
            warn!(error = %err, "initial FlutterEngineNotifyDisplayUpdate failed");
        }
        engine.send_window_metrics(
            config.initial_width,
            config.initial_height,
            config.pixel_ratio,
        )?;
        if let Err(err) = engine.send_lifecycle_state("AppLifecycleState.resumed") {
            warn!(error = %err, "failed to send initial AppLifecycleState.resumed");
        }

        let handles = FlutterHandles {
            frame_ready,
            task_rx,
            event_rx,
        };
        Ok((engine, handles))
    }

    /// Returns `true` when running against an AOT release `libflutter_engine.so`.
    #[must_use]
    pub const fn is_aot(&self) -> bool {
        self.is_aot
    }

    /// Access the shared external texture registry.
    #[must_use]
    pub fn external_textures(&self) -> Arc<ExternalTextureRegistry> {
        Arc::clone(&self.external_textures)
    }

    /// Execute a scheduled platform-thread task delivered by [`crate::register_task_runner`].
    pub fn run_task(&self, task: FlutterTask) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        let raw_task = task.into_sys();
        // SAFETY: Must be called on the platform thread (`calloop` main thread) with a live engine.
        let res = unsafe { sys::FlutterEngineRunTask(engine, &raw_task) };
        FlutterError::check_result("FlutterEngineRunTask", res)
    }

    /// Return the newest presented Flutter frame if a new frame arrived since the last call,
    /// pinning its swapchain slot as the compositor's active display texture.
    #[must_use]
    pub fn take_latest_frame(&self) -> Option<PresentedFrame> {
        self.surface_pool.take_latest_frame()
    }

    /// Return the currently active Flutter frame (or promote the newest pending frame if none yet).
    #[must_use]
    pub fn current_frame(&self) -> Option<PresentedFrame> {
        self.surface_pool.current_frame()
    }

    /// Notify Flutter of the display's refresh rate and geometry.
    pub fn notify_display_update(
        &self,
        width: usize,
        height: usize,
        pixel_ratio: f64,
        refresh_rate_hz: f64,
    ) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        let display = sys::FlutterEngineDisplay {
            struct_size: size_of::<sys::FlutterEngineDisplay>(),
            display_id: 0,
            single_display: true,
            refresh_rate: if refresh_rate_hz > 1.0 {
                refresh_rate_hz
            } else {
                60.0
            },
            width,
            height,
            device_pixel_ratio: pixel_ratio,
        };
        // SAFETY: `display` points to a single valid `FlutterEngineDisplay` element.
        let res = unsafe {
            sys::FlutterEngineNotifyDisplayUpdate(
                engine,
                sys::FlutterEngineDisplaysUpdateType_kFlutterEngineDisplaysUpdateTypeStartup,
                &display,
                1,
            )
        };
        FlutterError::check_result("FlutterEngineNotifyDisplayUpdate", res)
    }

    /// Update Flutter's viewport physical dimensions and device pixel ratio.
    pub fn send_window_metrics(
        &self,
        width: usize,
        height: usize,
        pixel_ratio: f64,
    ) -> Result<(), FlutterError> {
        if width == 0 || height == 0 || !pixel_ratio.is_finite() || pixel_ratio <= 0.0 {
            return Err(FlutterError::InvalidDimensions(format!(
                "width={width}, height={height}, pixel_ratio={pixel_ratio}"
            )));
        }
        let engine = self.require_handle()?;
        let event = sys::FlutterWindowMetricsEvent {
            struct_size: size_of::<sys::FlutterWindowMetricsEvent>(),
            width,
            height,
            pixel_ratio,
            ..Default::default()
        };
        // SAFETY: `engine` is alive and `event` is properly initialized with `struct_size`.
        let res = unsafe { sys::FlutterEngineSendWindowMetricsEvent(engine, &event) };
        FlutterError::check_result("FlutterEngineSendWindowMetricsEvent", res)
    }

    /// Send a pointer or scroll event to Flutter.
    pub fn send_pointer_event(&self, event: &PointerEvent) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        let now_us = (engine_current_time_nanos() / 1_000) as usize;
        let raw = event.to_sys(now_us);
        // SAFETY: `engine` is alive and `raw` is a single initialized `FlutterPointerEvent`.
        let res = unsafe { sys::FlutterEngineSendPointerEvent(engine, &raw, 1) };
        FlutterError::check_result("FlutterEngineSendPointerEvent", res)
    }

    /// Send a hardware keyboard event to Flutter without awaiting a handled/unhandled callback.
    pub fn send_key_event(&self, event: &KeyEvent) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        let now_us = (engine_current_time_nanos() as f64) / 1_000.0;
        let (raw, _char_guard) = event.to_sys(now_us)?;
        // SAFETY: `engine` is alive and `_char_guard` keeps `raw.character` valid across the call.
        let res =
            unsafe { sys::FlutterEngineSendKeyEvent(engine, &raw, None, std::ptr::null_mut()) };
        FlutterError::check_result("FlutterEngineSendKeyEvent", res)
    }

    /// Send a hardware keyboard event to Flutter and receive the asynchronous `handled` result.
    pub fn send_key_event_with_callback<F>(
        &self,
        event: &KeyEvent,
        on_result: F,
    ) -> Result<(), FlutterError>
    where
        F: FnOnce(bool) + Send + 'static,
    {
        let engine = self.require_handle()?;
        let now_us = (engine_current_time_nanos() as f64) / 1_000.0;
        let (raw, _char_guard) = event.to_sys(now_us)?;

        let boxed = Box::new(KeyEventCompletion(Box::new(on_result)));
        let raw_cb = Box::into_raw(boxed);

        // SAFETY: `engine` is alive, `_char_guard` keeps `raw.character` valid, and `raw_cb` is
        // owned by `key_event_completion_cb` iff `FlutterEngineSendKeyEvent` returns `kSuccess`.
        let res = unsafe {
            sys::FlutterEngineSendKeyEvent(
                engine,
                &raw,
                Some(key_event_completion_cb),
                raw_cb.cast::<c_void>(),
            )
        };

        if let Err(err) = FlutterError::check_result("FlutterEngineSendKeyEvent", res) {
            // SAFETY: Engine rejected the call so the callback will never fire; reclaim Box.
            unsafe {
                drop(Box::from_raw(raw_cb));
            }
            return Err(err);
        }
        Ok(())
    }

    /// Send raw bytes to Flutter on a named Platform Channel.
    pub fn send_platform_message(&self, channel: &str, payload: &[u8]) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        let channel_cstr =
            CString::new(channel).map_err(|_| FlutterError::InteriorNul { field: "channel" })?;
        let message = sys::FlutterPlatformMessage {
            struct_size: size_of::<sys::FlutterPlatformMessage>(),
            channel: channel_cstr.as_ptr(),
            message: if payload.is_empty() {
                std::ptr::null()
            } else {
                payload.as_ptr()
            },
            message_size: payload.len(),
            response_handle: std::ptr::null(),
        };
        // SAFETY: `channel_cstr` and `payload` remain valid for the duration of the FFI call.
        let res = unsafe { sys::FlutterEngineSendPlatformMessage(engine, &message) };
        FlutterError::check_result("FlutterEngineSendPlatformMessage", res)
    }

    /// Serialize `value` as UTF-8 JSON and send it on `channel` (`BasicMessageChannel<String>`).
    pub fn send_json_message<T: Serialize>(
        &self,
        channel: &str,
        value: &T,
    ) -> Result<(), FlutterError> {
        let bytes = serde_json::to_vec(value)?;
        self.send_platform_message(channel, &bytes)
    }

    /// Emit a typed [`anju_protocol::CompositorEvent`] on its canonical `anju/*` channel.
    pub fn send_compositor_event(&self, event: &CompositorEvent) -> Result<(), FlutterError> {
        self.send_json_message(event.channel(), event)
    }

    /// Push updated text editing state to Flutter's active `TextInputClient`.
    pub fn send_text_input_update(
        &self,
        client_id: i64,
        state: &TextEditingState,
    ) -> Result<(), FlutterError> {
        let bytes = encode_text_input_update(client_id, state)?;
        self.send_platform_message(CHANNEL_TEXT_INPUT, &bytes)
    }

    /// Trigger a `TextInputClient.performAction` (e.g. `"TextInputAction.done"` or `"TextInputAction.search"`).
    pub fn send_text_input_action(&self, client_id: i64, action: &str) -> Result<(), FlutterError> {
        let bytes = encode_text_input_action(client_id, action)?;
        self.send_platform_message(CHANNEL_TEXT_INPUT, &bytes)
    }

    /// Send a lifecycle string (for example `"AppLifecycleState.resumed"`) on `flutter/lifecycle`.
    pub fn send_lifecycle_state(&self, state: &str) -> Result<(), FlutterError> {
        self.send_platform_message(CHANNEL_LIFECYCLE, state.as_bytes())
    }

    /// Register an external OpenGL texture ID with Flutter and our registry.
    pub fn register_external_texture(&self, texture_id: i64) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        self.external_textures.register(texture_id);
        // SAFETY: `engine` is alive and `texture_id` is a valid identifier.
        let res = unsafe { sys::FlutterEngineRegisterExternalTexture(engine, texture_id) };
        if let Err(err) = FlutterError::check_result("FlutterEngineRegisterExternalTexture", res) {
            self.external_textures.unregister(texture_id);
            return Err(err);
        }
        Ok(())
    }

    /// Update the GL texture descriptor for `texture_id` and notify Flutter that a new frame is ready.
    pub fn update_external_texture(
        &self,
        texture_id: i64,
        descriptor: ExternalTextureDescriptor,
    ) -> Result<(), FlutterError> {
        self.external_textures.update(texture_id, descriptor);
        self.mark_external_texture_frame_available(texture_id)
    }

    /// Notify Flutter that `texture_id` has a newly committed frame available.
    pub fn mark_external_texture_frame_available(
        &self,
        texture_id: i64,
    ) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        // SAFETY: `engine` is alive.
        let res =
            unsafe { sys::FlutterEngineMarkExternalTextureFrameAvailable(engine, texture_id) };
        FlutterError::check_result("FlutterEngineMarkExternalTextureFrameAvailable", res)
    }

    /// Unregister an external OpenGL texture ID from Flutter and remove it from our registry.
    pub fn unregister_external_texture(&self, texture_id: i64) -> Result<(), FlutterError> {
        let engine = self.require_handle()?;
        self.external_textures.unregister(texture_id);
        // SAFETY: `engine` is alive.
        let res = unsafe { sys::FlutterEngineUnregisterExternalTexture(engine, texture_id) };
        FlutterError::check_result("FlutterEngineUnregisterExternalTexture", res)
    }

    /// Gracefully shut down the Flutter Engine, freeing GL FBOs and AOT snapshots.
    pub fn shutdown(&mut self) {
        let Some(handle) = self.handle.take() else {
            return;
        };

        // Prevent deferred responders (such as ClipboardResponder) from calling into a closing engine.
        {
            let mut slot = self
                .engine_slot
                .lock()
                .unwrap_or_else(|poison| poison.into_inner());
            *slot = None;
        }

        info!("shutting down Flutter engine");
        // SAFETY: `handle` is live and `FlutterEngineShutdown` joins all engine threads before returning.
        let res = unsafe { sys::FlutterEngineShutdown(handle) };
        if res != sys::FlutterEngineResult_kSuccess {
            warn!(code = res, "FlutterEngineShutdown returned non-success");
        }

        self.external_textures.clear();
        self.surface_pool.destroy_all();

        if let Some(aot) = self.aot_data.take() {
            // SAFETY: `aot` was created by `FlutterEngineCreateAOTData` and engine is now shut down.
            let aot_res = unsafe { sys::FlutterEngineCollectAOTData(aot) };
            if aot_res != sys::FlutterEngineResult_kSuccess {
                warn!(
                    code = aot_res,
                    "FlutterEngineCollectAOTData returned non-success"
                );
            }
        }

        // Release raw Arc references only AFTER `FlutterEngineShutdown` has joined all threads.
        if let Some(raw_cb) = self.raw_callback_ctx.take() {
            // SAFETY: Reconstructs the `Arc::into_raw` created in `FlutterEngine::start`.
            unsafe {
                drop(Arc::from_raw(raw_cb));
            }
        }
        if let Some(raw_runner) = self.raw_task_runner.take() {
            // SAFETY: Reconstructs the `Arc::into_raw` created in `FlutterEngine::start`.
            unsafe {
                drop(Arc::from_raw(raw_runner));
            }
        }
    }

    fn require_handle(&self) -> Result<sys::FlutterEngine, FlutterError> {
        self.handle.ok_or(FlutterError::NotRunning)
    }
}

impl Drop for FlutterEngine {
    fn drop(&mut self) {
        self.shutdown();
    }
}

struct StartupCleanupGuard {
    raw_callback_ctx: Option<*const EngineCallbackContext>,
    raw_task_runner: Option<*const PlatformTaskRunner>,
    aot_data: Option<sys::FlutterEngineAOTData>,
}

impl StartupCleanupGuard {
    fn disarm(
        &mut self,
    ) -> (
        Option<*const EngineCallbackContext>,
        Option<*const PlatformTaskRunner>,
        Option<sys::FlutterEngineAOTData>,
    ) {
        (
            self.raw_callback_ctx.take(),
            self.raw_task_runner.take(),
            self.aot_data.take(),
        )
    }
}

impl Drop for StartupCleanupGuard {
    fn drop(&mut self) {
        if let Some(aot) = self.aot_data.take() {
            // SAFETY: Engine failed to start; collect unused AOT snapshot handle.
            unsafe {
                let _ = sys::FlutterEngineCollectAOTData(aot);
            }
        }
        if let Some(raw_cb) = self.raw_callback_ctx.take() {
            // SAFETY: Engine never retained or already shut down; reclaim `Arc::into_raw`.
            unsafe {
                drop(Arc::from_raw(raw_cb));
            }
        }
        if let Some(raw_runner) = self.raw_task_runner.take() {
            // SAFETY: Engine never retained or already shut down; reclaim `Arc::into_raw`.
            unsafe {
                drop(Arc::from_raw(raw_runner));
            }
        }
    }
}

struct KeyEventCompletion(Box<dyn FnOnce(bool) + Send>);

unsafe extern "C" fn key_event_completion_cb(handled: bool, user_data: *mut c_void) {
    if user_data.is_null() {
        return;
    }
    // SAFETY: Reconstructs the exact `Box<KeyEventCompletion>` passed to `FlutterEngineSendKeyEvent`.
    let completion = unsafe { Box::from_raw(user_data.cast::<KeyEventCompletion>()) };
    (completion.0)(handled);
}

unsafe extern "C" fn platform_message_cb(
    message: *const sys::FlutterPlatformMessage,
    user_data: *mut c_void,
) {
    if message.is_null() || user_data.is_null() {
        return;
    }
    // SAFETY: Both pointers are valid for the duration of this engine callback.
    let (msg, ctx) = unsafe { (&*message, &*user_data.cast::<EngineCallbackContext>()) };

    if msg.channel.is_null() {
        warn!("ignoring Flutter platform message with null channel name");
        crate::platform_channel::send_platform_response(
            &ctx.engine_slot,
            msg.response_handle,
            None,
        );
        return;
    }

    // Copy the channel name into an owned `String` before `route_incoming_message` can invoke
    // `FlutterEngineSendPlatformMessageResponse`, which may free the underlying C++ message.
    // SAFETY: `msg.channel` is a NUL-terminated UTF-8 C string provided by Flutter.
    let channel = match unsafe { CStr::from_ptr(msg.channel) }.to_str() {
        Ok(s) => s.to_owned(),
        Err(err) => {
            warn!(error = %err, "ignoring Flutter platform message with non-UTF-8 channel name");
            crate::platform_channel::send_platform_response(
                &ctx.engine_slot,
                msg.response_handle,
                None,
            );
            return;
        }
    };

    let payload = if msg.message.is_null() || msg.message_size == 0 {
        &[][..]
    } else {
        // SAFETY: `msg.message` points to `msg.message_size` readable bytes until we respond.
        unsafe { std::slice::from_raw_parts(msg.message, msg.message_size) }
    };

    trace!(
        channel = %channel,
        bytes = payload.len(),
        "received Flutter platform message"
    );

    if let Some(event) =
        route_incoming_message(&channel, payload, &ctx.engine_slot, msg.response_handle)
    {
        if let Err(err) = ctx.event_tx.send(event) {
            warn!(channel = %channel, error = %err, "failed to forward Flutter platform event to calloop");
        }
    }
}

unsafe extern "C" fn log_message_cb(
    tag: *const c_char,
    message: *const c_char,
    _user_data: *mut c_void,
) {
    let tag_str = if tag.is_null() {
        "flutter"
    } else {
        // SAFETY: NUL-terminated C string provided by Flutter.
        unsafe { CStr::from_ptr(tag) }.to_str().unwrap_or("flutter")
    };
    let msg_str = if message.is_null() {
        ""
    } else {
        // SAFETY: NUL-terminated C string provided by Flutter.
        unsafe { CStr::from_ptr(message) }
            .to_str()
            .unwrap_or("<non-utf8>")
    };
    debug!(target: "flutter_shell", tag = tag_str, "{msg_str}");
}

fn validate_config(config: &FlutterEngineConfig) -> Result<(), FlutterError> {
    if !config.assets_path.is_dir() {
        return Err(FlutterError::InvalidPath {
            label: "assets_path",
            path: config.assets_path.clone(),
        });
    }
    if !config.icu_data_path.is_file() {
        return Err(FlutterError::InvalidPath {
            label: "icu_data_path",
            path: config.icu_data_path.clone(),
        });
    }
    if config.initial_width == 0
        || config.initial_height == 0
        || !config.pixel_ratio.is_finite()
        || config.pixel_ratio <= 0.0
    {
        return Err(FlutterError::InvalidDimensions(format!(
            "initial {}x{} @ {}x",
            config.initial_width, config.initial_height, config.pixel_ratio
        )));
    }
    Ok(())
}

fn load_aot_data_if_needed(
    is_aot: bool,
    aot_elf_path: Option<&Path>,
) -> Result<Option<sys::FlutterEngineAOTData>, FlutterError> {
    if !is_aot {
        if let Some(path) = aot_elf_path {
            debug!(
                path = %path.display(),
                "ignoring aot_elf_path because linked libflutter_engine.so is a Debug JIT build"
            );
        }
        return Ok(None);
    }

    let path = aot_elf_path.ok_or(FlutterError::MissingAotSnapshot)?;
    if !path.is_file() {
        return Err(FlutterError::InvalidPath {
            label: "aot_elf_path",
            path: path.to_path_buf(),
        });
    }

    let elf_cstr = path_to_cstring(path, "aot_elf_path")?;
    let source = sys::FlutterEngineAOTDataSource {
        type_: sys::FlutterEngineAOTDataSourceType_kFlutterEngineAOTDataSourceTypeElfPath,
        __bindgen_anon_1: sys::FlutterEngineAOTDataSource__bindgen_ty_1 {
            elf_path: elf_cstr.as_ptr(),
        },
    };
    let mut aot_data: sys::FlutterEngineAOTData = std::ptr::null_mut();
    // SAFETY: `source.elf_path` is valid for the duration of `FlutterEngineCreateAOTData`.
    let res = unsafe { sys::FlutterEngineCreateAOTData(&source, &mut aot_data) };
    FlutterError::check_result("FlutterEngineCreateAOTData", res)?;
    if aot_data.is_null() {
        error!(path = %path.display(), "FlutterEngineCreateAOTData succeeded but returned null");
        return Err(FlutterError::EngineResult {
            operation: "FlutterEngineCreateAOTData",
            code: sys::FlutterEngineResult_kInternalInconsistency,
            reason: "AOT handle was null",
        });
    }
    Ok(Some(aot_data))
}

fn path_to_cstring(path: &Path, field: &'static str) -> Result<CString, FlutterError> {
    let raw = path.to_string_lossy();
    CString::new(raw.as_ref()).map_err(|_| FlutterError::InteriorNul { field })
}
