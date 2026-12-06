# Development Guide

This guide covers building, running, testing, and configuring `anju-wm` during active development.

## Toolchain Requirements (Debian 13 VM)

Provisioned automatically by `scripts/vm-setup.sh`:

- **OS**: Debian GNU/Linux 13 (`trixie`, x86_64) with Mesa GL/EGL, DRM/GBM, `libseat`, `libinput`, `libudev`, `libxkbcommon`, Wayland, XWayland, PipeWire, and NetworkManager.
- **Rust**: Stable toolchain via `rustup` with `rustfmt`, `clippy`, and `lld` linker.
- **Flutter**: Stable Linux SDK in `/opt/flutter` with Linux desktop enabled.
- **Flutter C Embedder**: Exact matching `libflutter_engine.so`, `embedder.h`, and `icudtl.dat` in:
  - `/opt/anju-flutter-engine/release/` (AOT Release engine)
  - `/opt/anju-flutter-engine/debug/` (JIT Debug engine)

## Build Modes

### Release Mode

```bash
python scripts/vm.py build --release
```

Produces:
- `dist/anju-wm` — optimized Rust compositor binary linked against `/opt/anju-flutter-engine/release/libflutter_engine.so`.
- `dist/bundle/` — `flutter_assets/`, `icudtl.dat`, `libflutter_engine.so`, and (when `libflutter_engine.so` reports `FlutterEngineRunsAOTCompiledDartCode() == true`) `libapp.so`. When using Google's official prebuilt `linux-x64-embedder.zip` (which runs JIT kernel bytecode), `vm-build.sh` automatically packages `flutter_assets/kernel_blob.bin` so the release compositor launches without snapshot mismatches.

### Debug Mode (JIT `kernel_blob.bin`)

```bash
python scripts/vm.py build --debug
```

Produces:
- `dist/anju-wm-debug` — debug compositor binary linked against debug `libflutter_engine.so`.
- `dist/bundle-debug/` — `flutter_assets/` (including `kernel_blob.bin`), `icudtl.dat`, and debug `libflutter_engine.so`.

> **Memory Constraint**: Because the VM has 3.8 GiB RAM, both `scripts/vm-build.sh` and `scripts/check.sh` default to `CARGO_BUILD_JOBS=4` and `-C link-arg=-fuse-ld=lld` to keep link memory well below OOM limits.

## Running Quality Checks

Run every static analysis check and unit/widget test suite across both Rust and Flutter:

```bash
python scripts/vm.py check
```

This executes:
1. `cargo fmt --all -- --check`
2. `cargo clippy --workspace --all-targets -- -D warnings`
3. `cargo test --workspace`
4. `dart format --output=none --set-exit-if-changed --line-length=100 lib test`
5. `flutter analyze`
6. `flutter test`

## CLI Flags & Runtime Diagnostics

`anju-wm` accepts the following CLI options:

- `--backend auto|drm|winit`: Select native DRM/KMS backend, nested Winit backend, or automatic selection (`auto`, the default, uses Winit inside an existing session and DRM on TTY/GDM3).
- `--bundle <path>`: Directory containing `flutter_assets/`, `icudtl.dat`, and optional `libapp.so`.
- `--config <path>`: Override configuration file path (defaults to `~/.config/anju/config.toml`).
- `--screenshot <path>`: Capture a PNG screenshot of the rendered Flutter desktop after startup and exit (nested Winit test mode).
- `--screenshot-delay-ms <ms>`: Milliseconds to wait after Flutter's first rendered frame before capturing `--screenshot` (default: `1500`).
- `--width <px>`: Initial logical window width in nested Winit mode (default: `1280`).
- `--height <px>`: Initial logical window height in nested Winit mode (default: `800`).

Runtime logs are written via `tracing` to stderr and `~/.local/state/anju-wm/anju.log` for GDM3 session diagnostics. Set `RUST_LOG=anju_compositor=debug,anju_flutter=debug` for verbose trace output.

## Default Keybindings

| Shortcut | Action |
| --- | --- |
| `Super` (tap release) | Toggle Full-Screen Start Screen |
| `Super+A` | Toggle Action & Notification Center |
| `Alt+Tab` / `Alt+Shift+Tab` | Live-thumbnail window switcher |
| `Super+Left` / `Super+Right` | Aero Snap focused window to left / right half |
| `Super+Up` | Maximize focused window (or restore if minimized) |
| `Super+Down` | Restore maximized/snapped window, or minimize if normal |
| `Super+Ctrl+Left` / `Right` | Switch to previous / next virtual desktop |
| `Super+Return` | Launch configured terminal (`gnome-terminal` by default) |
| `Super+D` | Toggle Show Desktop |
| `Alt+F4` / `Super+Q` | Close focused window |
| `Ctrl+Alt+F1..F12` | Switch virtual terminal (DRM backend) |

## Configuration (`~/.config/anju/config.toml`)

On first launch, `anju-wm` copies `/usr/local/share/anju-wm/default-config.toml` (or writes `AnjuConfig::default()`) to `~/.config/anju/config.toml`. Theme polarity (`dark` / `light`), taskbar item density (`compact` / `wide`), pinned taskbar apps, Start Screen tile groups, custom wallpaper paths, terminal command, output scale, and workspace count are persisted there.

## Git & Commit Workflow

Commits must follow **Conventional Commits 1.0.0** (`<type>(<scope>): <description>`) as documented in [`AGENTS.md`](../AGENTS.md#git--commit-conventions-conventional-commits). Keep commits atomic and dependency-ordered, run `python scripts/vm.py check` before committing code changes, and verify `git status` never includes `.anju-vm.local.json` or host-specific credentials.
