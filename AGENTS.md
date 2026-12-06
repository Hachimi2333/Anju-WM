# AGENTS.md — Contributor & Agent Guidelines for `anju-wm`

This file defines the engineering, architectural, visual, and operational standards for `anju-wm`. All human contributors and AI agents working in this repository must follow these conventions.

## Project Overview

`anju-wm` is a single-process stacking Wayland Window Manager & Desktop Environment for Linux (targeting Debian 13 / `vmwgfx` & DRM/KMS):

- **Rust Compositor & Services (`crates/`)**: Built on Smithay `0.7`, `calloop`, `zbus`, and `libflutter_engine.so` via C FFI.
- **Embedded Flutter Desktop Shell (`shell/`)**: Renders the wallpaper, SSD window frames, classic left-aligned Windows 10 bottom taskbar, Full-Screen Win10 tile Start Screen, right-edge Action & Notification Center, and Alt+Tab live preview switcher in the same process using shared OpenGL ES external textures.
- **Development Workflow**: Edited on a Windows host, synced and built/verified on a Debian 13.8 VM via `python scripts/vm.py`.

---

## Architecture & Modularity (Single-Responsibility Principle)

- **One module, one responsibility**: Every Rust module and Dart file must own a single, cohesive concept (e.g., `wm/snap.rs` for Aero Snap geometry, `gl_surface.rs` for offscreen FBO swapchain management, `window_titlebar.dart` for SSD chrome).
- **No arbitrary line-count caps**: Do **not** split natural, cohesive logic into fragmented boilerplate solely to satisfy an artificial line threshold, and do **not** let unrelated responsibilities accumulate into a monolithic God file (`state.rs`, `main.rs`, `home.dart`).
- **Respect crate boundaries**:
  - `anju-protocol`: Pure serde data models and channel definitions (no Wayland, GL, or D-Bus dependencies).
  - `anju-flutter-sys`: Raw `bindgen` FFI bindings to `embedder.h` only.
  - `anju-flutter`: Safe Rust embedder wrapper decoupled from Smithay via `EglContextCallbacks`.
  - `anju-services`: Freedesktop app discovery, PipeWire audio, NetworkManager, `org.freedesktop.Notifications`, `systemd-logind`, and `config.toml` persistence.
  - `anju-compositor`: Smithay 0.7 Wayland/XWayland compositor, input router, DRM & Winit backends, and shell bridge.
  - `shell/`: Pure Flutter UI consuming `anju/*` channels via an abstract `CompositorBridge`.
- **Use proven Linux ecosystem crates**: Do not hand-roll `.desktop` parsers, icon lookup heuristics, or D-Bus wire codecs when battle-tested crates (`freedesktop-desktop-entry`, `freedesktop-icons`, `zbus`, `smithay`) exist.

---

## Code Quality, Formatting & Error Handling

### Rust
- **Formatting**: `cargo fmt --all -- --check` (`rustfmt.toml`: edition 2021, `max_width = 100`).
- **Linting**: `cargo clippy --workspace --all-targets -- -D warnings` (zero warnings tolerated).
- **Error handling**: Use structured `thiserror` error types in library crates and `anyhow` only at binary boundaries. Never use `.unwrap()` or `.expect()` in compositor runtime paths; propagate or log and recover gracefully so a misbehaving client never crashes the desktop session.
- **Unsafe isolation**: Keep `unsafe` strictly inside `anju-flutter-sys`, GL/EGL interop, and Smithay FFI wrappers with explicit `// SAFETY:` comments explaining every invariant.
- **Logging**: Use `tracing` (`info!`, `warn!`, `error!`, `debug!`) instead of `println!` / `eprintln!`.

### Flutter / Dart
- **Formatting**: `dart format --output=none --set-exit-if-changed --line-length=100 lib test`.
- **Linting**: `flutter analyze` with `package:very_good_analysis/analysis_options.yaml` (zero infos/warnings/errors).
- **State management**: Keep UI widgets declarative and thin; isolate state transitions in Riverpod `Notifier`s and keep `CompositorBridge` mockable with `FakeCompositorBridge` for fast widget tests.

---

## Visual Craft & Anti-AI-Slop Standards

All Flutter UI changes must adhere strictly to [`docs/design-system.md`](docs/design-system.md):

- Use the exact Nabari Anju hair-color palette (`#544460`, `#342C40`, `#241C2C`, `#A868B0`, `#C488C4`, eye semantic green `#98CC58`).
- Maintain full parity between **Dark Mode (default)** and **Light Mode**.
- Reject AI-slop tropes: no neon rainbow gradients, no outer neon glow shadows, no noisy blur-on-blur cards, no emoji clutter in system UI.
- Keep animations fast and purposeful (`120ms–220ms`, smooth deceleration curves, zero cartoonish bounce).
- Respect smart SSD vs CSD negotiation: never draw an Anju titlebar over `client_side` (GTK4/CSD) windows.

---

## VM Development & Build Constraints

The target Debian 13 VM has **8 vCPUs and 3.8 GiB RAM (+ swap)**. Always respect memory limits when building Rust:

- Build with `CARGO_BUILD_JOBS=4` and `RUSTFLAGS="-C link-arg=-fuse-ld=lld"` (already configured in `scripts/vm-build.sh` and `scripts/check.sh`).
- Use `python scripts/vm.py` for all VM operations (`sync`, `check`, `build --release`, `build --debug`, `install`, `exec`, `pull`, `status`).
- Never hardcode or commit SSH passwords, private keys, or host-specific credentials anywhere in tracked files. Local VM overrides live exclusively in gitignored `.anju-vm.local.json`.

---

## Documentation Discipline

- **All documentation must be written in clear, idiomatic English** (`README.md`, `AGENTS.md`, and everything under `docs/`).
- Whenever you modify Platform Channels, `AnjuConfig`, keybindings, CLI flags, or build steps, update the corresponding file under `docs/` (`protocol.md`, `architecture.md`, `design-system.md`, `development.md`, `vm-workflow.md`) in the same change.

---

## Git & Commit Conventions (Conventional Commits)

All commits in this repository must follow the **Conventional Commits 1.0.0** specification:

```text
<type>(<scope>): <description>

[optional body]

[optional footer(s)]
```

### Standard Types
- `feat`: A new user-facing feature or subsystem capability.
- `fix`: A bug fix.
- `docs`: Documentation-only changes (`README.md`, `AGENTS.md`, `docs/*`).
- `style`: Formatting or whitespace changes with no semantic impact.
- `refactor`: Code restructuring that neither fixes a bug nor adds a feature.
- `perf`: Performance or resource-usage improvements.
- `test`: Adding or updating automated tests.
- `build`: Build system, toolchain, packaging, or dependency changes.
- `ci`: Continuous integration or automated verification scripts.
- `chore`: Maintenance tasks, repository hygiene, or configuration updates.
- `revert`: Reverting a previous commit.

### Recommended Scopes
- `protocol`: Shared IPC models and config schema (`crates/anju-protocol/`).
- `embedder`: Flutter C embedder FFI and GL/channel wrapper (`crates/anju-flutter-sys/`, `crates/anju-flutter/`).
- `services`: Linux desktop services (`crates/anju-services/`).
- `compositor`: Smithay Wayland/XWayland compositor (`crates/anju-compositor/`).
- `shell`: Embedded Flutter desktop UI (`shell/`).
- `vm`: Remote VM sync, provisioning, build, and check scripts (`scripts/`).
- `session`: Default session assets, GDM3 desktop entry, and config templates (`assets/`).
- `docs`: Repository documentation (`README.md`, `AGENTS.md`, `docs/`).
- `workspace`: Root workspace manifests, formatter/linter configs, and ignore rules.

### Commit Discipline & Hygiene
- **Imperative, concise headers**: Write `<description>` in imperative mood, lowercase, with no trailing period, keeping the subject line at or under 72 characters (use `!` after `<type>(<scope>)` or a `BREAKING CHANGE:` footer for breaking changes).
- **Atomic, step-by-step commits**: Keep every commit focused on a single cohesive logical change in dependency order so history stays reviewable and bisectable — never bundle unrelated subsystems into one catch-all commit.
- **Zero leaked secrets**: Verify `git status` and staged diffs before committing; never commit passwords, SSH keys, host-specific VM IP addresses/usernames, or local override files (`.anju-vm.local.json`, `*.local.json`).
