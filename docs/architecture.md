# Architecture Overview

`anju-wm` is a single-process stacking Wayland compositor and desktop environment written in Rust (Smithay 0.7) with an embedded Flutter UI engine (`libflutter_engine.so`).

## High-Level Component Diagram

```text
+-----------------------------------------------------------------------------+
|                          anju-wm (single process)                           |
|                                                                             |
|  +-----------------------------+       +---------------------------------+  |
|  |     anju-compositor         |       |       anju-flutter              |  |
|  |  (Smithay 0.7 + calloop)    |       |  (Safe libflutter_engine.so)    |  |
|  |                             |       |                                 |  |
|  |  - DRM/GBM/libseat/libinput |<----->|  - Shared EGL Render & Resource |  |
|  |  - Nested Winit backend     |       |    contexts + triple FBO pool   |  |
|  |  - XdgShell + XdgDecoration |       |  - ExternalTextureRegistry      |  |
|  |  - XWayland (X11Wm)         |       |  - calloop platform TaskRunner  |  |
|  |  - Stacking WM & Aero Snap  |       |  - Platform Channel JSON bridge |  |
|  |  - Deterministic Input      |       +----------------+----------------+  |
|  |    Router & Keybindings     |                        |                   |
|  +--------------+--------------+                        | C Embedder FFI    |
|                 |                                       v                   |
|                 |                      +---------------------------------+  |
|                 |                      |     Embedded Flutter Shell      |  |
|                 v                      |            (shell/)             |  |
|  +-----------------------------+       |                                 |  |
|  |        anju-services        |       |  - Nabari Anju Dark/Light theme |  |
|  |  - .desktop app discovery   |       |  - Wallpaper & Window Frames    |  |
|  |  - PipeWire (wpctl)         |       |  - External Texture windows     |  |
|  |  - NetworkManager (zbus)    |       |  - Classic Win10 Taskbar (44px) |  |
|  |  - Notifications D-Bus      |       |  - Full-Screen Tile Start       |  |
|  |  - systemd-logind power     |       |  - Action & Notification Center |  |
|  |  - ~/.config/anju/config    |       |  - Live Alt+Tab Switcher        |  |
|  +-----------------------------+       +---------------------------------+  |
+-----------------------------------------------------------------------------+
```

## Shared OpenGL ES Rendering Pipeline

1. **Primary Context Ownership**: `anju-compositor` initializes the primary EGL display and `GlesRenderer` (via GBM/DRM on bare metal / VMware `vmwgfx`, or via Winit in nested testing).
2. **Shared EGL Context Group**: Two sibling contexts are created via `EGLContext::new_shared` and injected into `anju-flutter` behind the backend-agnostic `EglContextCallbacks` trait:
   - **Render context**: Used by Flutter's raster thread to draw into a triple-buffered offscreen RGBA8 FBO swapchain (`GlSurfacePool`).
   - **Resource context**: Used by Flutter's IO thread to upload UI assets asynchronously.
3. **Zero-Copy Client Surface Import**:
   - When a Wayland or XWayland client commits a buffer (`wl_shm` or `dmabuf`), `surface_sync.rs` imports it into `GlesRenderer`, obtains the GL texture name, target (`GL_TEXTURE_2D` or `GL_TEXTURE_EXTERNAL_OES`), and dimensions, issues `glFlush()`, and updates `ExternalTextureRegistry`.
   - `anju-flutter` notifies `libflutter_engine.so` via `FlutterEngineMarkExternalTextureFrameAvailable(texture_id)`.
   - During rasterization, Flutter binds that exact GL texture directly inside each `Texture(textureId: window.textureId)` widget (including live `Alt+Tab` previews and `xdg_popup` overlays).
4. **Scanout Presentation**:
   - After Flutter finishes drawing a frame into its offscreen FBO, `present_with_info` calls `glFlush()`, publishes the completed color attachment texture ID, and wakes Smithay's `calloop` main loop via `calloop::ping::Ping`.
   - `anju-compositor` wraps the presented GL texture with `GlesTexture::from_raw` and composites it (plus the cursor) onto the DRM/KMS scanout buffer or Winit surface.

## Threading Model

- **Main `calloop` Thread**: Owns Smithay's `Display`, DRM/Winit backends, input routing, stacking WM state, and executes all Flutter platform-thread tasks (`FlutterEngineRunTask`) scheduled through `task_runner.rs`.
- **Flutter Engine Threads**: Internal UI (Dart isolate), Raster (OpenGL FBO rendering), and IO threads managed by `libflutter_engine.so`.
- **Service Worker Runtime**: Asynchronous Tokio + `zbus` tasks inside `anju-services` communicate with PipeWire, NetworkManager, `org.freedesktop.Notifications`, and `systemd-logind`, forwarding state updates into `calloop` channels without ever blocking compositor frames.

## Input Routing Priority

`crates/anju-compositor/src/input/router.rs` resolves pointer events deterministically in top-to-bottom hit order:

1. Global compositor keybindings (`Super`, `Alt+Tab`, `Super+A`, `Super+Left/Right/Up/Down`, `Super+Ctrl+Left/Right`, `Alt+F4`, `Super+Q`, `Super+Return`, `Super+D`, `Ctrl+Alt+F1..F12`).
2. Active interactive move / 8-edge resize grabs.
3. Active shell overlays (Start Screen, Action Center, Task View, Alt+Tab) -> forwarded to Flutter.
4. `44px` bottom Taskbar -> forwarded to Flutter.
5. Client `xdg_popup` / X11 override-redirect overlays -> forwarded to Wayland client seat.
6. SSD window titlebar (`34px`) and 8-edge resize borders -> handled natively / forwarded to Flutter chrome.
7. Client window content area -> forwarded directly to Smithay's `Seat::get_pointer()` and `Seat::get_keyboard()`.

When a Flutter text field is active (e.g., Start Screen search bar via `flutter/textinput`), keyboard events route to `anju-flutter` instead of Wayland clients.

## Crate Responsibilities

| Crate | Purpose |
| --- | --- |
| `anju-protocol` | Pure serde data models (`WindowSnapshot`, `AnjuConfig`, `ShellCommand`, `CompositorEvent`) and channel constants. |
| `anju-flutter-sys` | Raw `bindgen`-generated FFI declarations for Flutter's `embedder.h` and linker directives for `libflutter_engine.so`. |
| `anju-flutter` | Safe Rust wrapper: `FlutterEngine`, AOT & JIT startup, triple-buffered FBO pool, `ExternalTextureRegistry`, `calloop` task runner, input event encoders, and standard Flutter system channel codecs. |
| `anju-services` | `.desktop` application scanner/launcher, PipeWire audio control, NetworkManager telemetry, `org.freedesktop.Notifications` D-Bus server, `systemd-logind` power actions, and `config.toml` persistence. |
| `anju-compositor` | Smithay 0.7 Wayland + XWayland stacking compositor binary (`anju-wm`) integrating DRM/KMS, Winit, stacking WM core, Aero Snap, input routing, and Flutter bridge. |
