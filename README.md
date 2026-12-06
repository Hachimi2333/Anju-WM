# anju-wm

**anju-wm** is a single-process stacking Wayland Window Manager & Desktop Environment for Linux, built with **Rust**, **Smithay 0.7**, and an embedded **Flutter** desktop shell (`libflutter_engine.so`) sharing OpenGL ES textures.

Its visual design is inspired by **Nabari Anju (隐杏珠)** from *LimeLight Lemonade Jam* — translating her muted plum-slate (`#544460`, `#342C40`, `#241C2C`) and soft orchid (`#A868B0`, `#C488C4`) hair palette into a calm, architectural, high-craft Linux desktop supporting both **Dark Mode (default)** and **Light Mode**.

## Highlights

- **Single-Process Architecture**: Wayland/XWayland compositing (Smithay 0.7) and the entire desktop UI run inside one binary (`anju-wm`), displaying live application buffers as Flutter external OpenGL textures with zero IPC pixel copies.
- **Classic Windows 10 Productivity Ergonomics**:
  - Left-aligned `44px` bottom taskbar (Start button, Task View, pinned & running apps in compact or wide mode, system tray, clock, Action Center, Show Desktop sliver).
  - Full-Screen Start Screen with left navigation rail, live app search, categorized tile groups (`Small`, `Medium`, `Wide`), A–Z All Apps list, and power menu.
  - Right-edge slide-out Action & Notification Center wired to PipeWire (`wpctl`), NetworkManager (`zbus`), `org.freedesktop.Notifications`, and `systemd-logind`.
  - Aero Snap (`Super+Left/Right/Up/Down` and edge dragging), 4 virtual desktops (`Super+Ctrl+Left/Right`), and live-thumbnail `Alt+Tab` switcher.
- **Smart SSD vs CSD Negotiation**: Requests Server-Side Decorations via `xdg-decoration-unstable-v1` (rendering a refined `34px` Anju titlebar) while automatically respecting Client-Side Decoration (GTK4/CSD) windows so there are never double titlebars.
- **Native DRM/KMS + Nested Winit Backends**: Runs directly from GDM3 on VMware (`vmwgfx`) / Linux DRM/KMS and in nested Winit mode for fast iteration and automated screenshot verification.

## Workspace Layout

```text
anju-wm/
├── crates/
│   ├── anju-protocol/       # Shared Platform Channel JSON models & AnjuConfig schema
│   ├── anju-flutter-sys/    # Raw bindgen FFI bindings to Flutter embedder.h
│   ├── anju-flutter/        # Safe Rust wrapper (EGL surface pool, external textures, task runner)
│   ├── anju-services/       # Apps (.desktop), PipeWire, NetworkManager, Notifications, logind, config
│   └── anju-compositor/     # Smithay 0.7 stacking Wayland + XWayland compositor (`anju-wm`)
├── shell/                   # Embedded Flutter desktop UI (Riverpod, Dark & Light themes)
├── assets/
│   ├── config/              # Default `default-config.toml`
│   └── session/             # GDM3 Wayland session entry (`anju.desktop`)
├── scripts/                 # `vm.py` remote workflow CLI & Debian 13 provisioning/build scripts
└── docs/                    # Architecture, design system, protocol, development, & VM guides
```

## Quick Start (Windows Host -> Debian 13 VM)

1. Configure your local gitignored `.anju-vm.local.json` (see [`docs/vm-workflow.md`](docs/vm-workflow.md)).
2. Bootstrap SSH key auth and provision the Debian 13 VM (packages, Rust stable, Flutter SDK, and matching `libflutter_engine.so` release/debug binaries):
   ```powershell
   python scripts/vm.py bootstrap-ssh
   python scripts/vm.py setup
   ```
3. Run formatting, lints, static analysis, and unit tests across Rust and Flutter:
   ```powershell
   python scripts/vm.py check
   ```
4. Build the release AOT bundle and install the GDM3 Wayland session:
   ```powershell
   python scripts/vm.py build --release
   python scripts/vm.py install
   ```
5. Log out of your current desktop session in Debian 13 and select **Anju Desktop** in GDM3.

## Documentation

- [Architecture Overview](docs/architecture.md)
- [Anju Design System](docs/design-system.md)
- [Platform Channel Protocol](docs/protocol.md)
- [Development Guide](docs/development.md)
- [Debian 13 VM Workflow](docs/vm-workflow.md)
- [Contributor & Agent Guidelines](AGENTS.md)

## License

MIT — see [LICENSE](LICENSE).
