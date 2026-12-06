# Debian 13 VM Workflow

`anju-wm` is authored on a Windows workstation and synced, compiled, tested, and installed on a Debian 13 (`trixie`) VMware virtual machine via `scripts/vm.py`.

## Local Configuration (`.anju-vm.local.json`)

Create a gitignored `.anju-vm.local.json` file in the repository root (never commit this file or embed passwords in tracked files):

```json
{
  "host": "192.168.x.y",
  "user": "your-user",
  "port": 22,
  "key_path": "~/.ssh/id_ed25519_anju_vm",
  "remote_dir": "/home/your-user/anju-wm",
  "password": "<optional-initial-password-for-bootstrap-and-sudo>"
}
```

Any field can also be overridden via environment variables:
`ANJU_VM_HOST`, `ANJU_VM_USER`, `ANJU_VM_PORT`, `ANJU_VM_KEY`, `ANJU_VM_REMOTE_DIR`, `ANJU_VM_PASSWORD`.

## `scripts/vm.py` Commands

| Command | Description |
| --- | --- |
| `python scripts/vm.py bootstrap-ssh` | Generates `~/.ssh/id_ed25519_anju_vm` if missing and installs its public key on the VM via temporary `SSH_ASKPASS`, enabling passwordless key auth for all subsequent commands. |
| `python scripts/vm.py status` | Displays VM kernel, CPU/RAM/swap/disk, Rust & Flutter versions, `/opt/anju-flutter-engine` artifacts, and installation status. |
| `python scripts/vm.py setup` | Syncs scripts and runs `scripts/vm-setup.sh` to install Debian 13 packages, Rust stable, Flutter stable Linux SDK, and matching release/debug `libflutter_engine.so` + `embedder.h` + `icudtl.dat`. |
| `python scripts/vm.py sync` | Streams repository source files to `~/anju-wm` via `tar.gz` over SSH (excluding `.git`, `target/`, `dist/`, `shell/build/`, `shell/.dart_tool/`, `.anju-vm.local.json`), normalizes `.sh` line endings to LF, and prunes deleted source files under an `flock` lock. |
| `python scripts/vm.py exec "<cmd>"` | Executes a command inside `~/anju-wm` on the VM with Rust and Flutter on `PATH`. |
| `python scripts/vm.py pull <remote> <local>` | Copies a file or directory (such as verification screenshots or logs) from the VM to Windows via `scp`. |
| `python scripts/vm.py check` | Syncs and runs `scripts/check.sh` (Rust fmt/clippy/test + Dart format/analyze/test). |
| `python scripts/vm.py build --release` | Syncs and builds the release AOT Flutter bundle + release `anju-wm` binary into `dist/`. |
| `python scripts/vm.py build --debug` | Syncs and builds the debug JIT Flutter bundle + debug `anju-wm-debug` binary into `dist/`. |
| `python scripts/vm.py install` | Installs `/usr/local/bin/anju-wm`, `/usr/local/lib/anju-wm/libflutter_engine.so`, `/usr/local/share/anju-wm/`, `/etc/ld.so.conf.d/anju-wm.conf`, and `/usr/share/wayland-sessions/anju.desktop`, then verifies `ldd`. |

## Installation Layout & GDM3 Session

Running `python scripts/vm.py install` deploys:

- `/usr/local/bin/anju-wm` — compositor binary
- `/usr/local/lib/anju-wm/libflutter_engine.so` — matching Flutter release engine library (registered via both ELF `RPATH` and `ldconfig`)
- `/usr/local/share/anju-wm/bundle/` — `flutter_assets/` (including `kernel_blob.bin` for official JIT embedder builds, or AOT assets + `libapp.so` when using a custom AOT engine build) and `icudtl.dat`
- `/usr/local/share/anju-wm/default-config.toml` — default user config template
- `/usr/share/wayland-sessions/anju.desktop` — GDM3 session entry (**Anju Desktop**)

To launch `anju-wm` natively on VMware (`vmwgfx`):
1. Log out of the active GNOME session in the VM.
2. Click the gear icon on the GDM3 login screen and select **Anju Desktop**.
3. Sign in to start the DRM/KMS session. Check `~/.local/state/anju-wm/anju.log` if troubleshooting.
