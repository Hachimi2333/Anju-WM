#!/usr/bin/env python3
"""Cross-platform VM automation CLI for building and testing anju-wm on Debian 13.

Uses only Python 3 standard library plus system OpenSSH (`ssh`, `scp`, `ssh-keygen`).
Connection settings are read from gitignored `.anju-vm.local.json` and/or environment
variables (`ANJU_VM_HOST`, `ANJU_VM_USER`, `ANJU_VM_PORT`, `ANJU_VM_KEY`,
`ANJU_VM_REMOTE_DIR`, `ANJU_VM_PASSWORD`).
"""

from __future__ import annotations

import argparse
import io
import json
import os
import shlex
import subprocess
import sys
import tarfile
import tempfile
from dataclasses import dataclass
from pathlib import Path
from typing import Iterable

REPO_ROOT = Path(__file__).resolve().parent.parent
LOCAL_CONFIG_PATH = REPO_ROOT / ".anju-vm.local.json"

EXCLUDED_DIRS = {
    ".git",
    "target",
    "dist",
    "__pycache__",
    ".vscode",
    ".idea",
    "build",
    ".dart_tool",
    "ephemeral",
}

EXCLUDED_PREFIXES = (
    "shell/build/",
    "shell/.dart_tool/",
    "shell/linux/flutter/ephemeral/",
)

EXCLUDED_FILENAMES = {
    ".anju-vm.local.json",
    "Cargo.lock",
    ".DS_Store",
    "Thumbs.db",
}

EXCLUDED_SUFFIXES = (
    ".local.json",
    ".log",
    ".pyc",
    ".pyo",
    ".swp",
    ".swo",
)

PRUNE_SOURCE_DIRS = (
    "crates",
    "shell/lib",
    "shell/test",
    "scripts",
    "docs",
    "assets",
)

REMOTE_PATH_PREAMBLE = (
    '[ -f "$HOME/.profile" ] && . "$HOME/.profile"; '
    'export PATH="$HOME/.cargo/bin:/opt/flutter/bin:/usr/local/bin:$PATH"; '
    '[ -f "$HOME/.cargo/env" ] && . "$HOME/.cargo/env"; '
)


@dataclass(frozen=True)
class VmConfig:
    host: str
    user: str
    port: int
    key_path: Path
    remote_dir: str
    password: str | None


def load_config() -> VmConfig:
    raw: dict[str, object] = {}
    if LOCAL_CONFIG_PATH.is_file():
        raw = json.loads(LOCAL_CONFIG_PATH.read_text(encoding="utf-8"))

    host = os.environ.get("ANJU_VM_HOST") or str(raw.get("host") or "")
    user = os.environ.get("ANJU_VM_USER") or str(raw.get("user") or "")
    port = int(os.environ.get("ANJU_VM_PORT") or raw.get("port") or 22)
    key_raw = os.environ.get("ANJU_VM_KEY") or str(
        raw.get("key_path") or "~/.ssh/id_ed25519_anju_vm"
    )
    remote_dir = os.environ.get("ANJU_VM_REMOTE_DIR") or str(
        raw.get("remote_dir") or f"/home/{user}/anju-wm"
    )
    password_val = os.environ.get("ANJU_VM_PASSWORD")
    if password_val is None and raw.get("password") is not None:
        password_val = str(raw["password"])

    if not host or not user:
        raise SystemExit(
            "VM host/user not configured. Create gitignored `.anju-vm.local.json` "
            "or set ANJU_VM_HOST and ANJU_VM_USER."
        )

    return VmConfig(
        host=host,
        user=user,
        port=port,
        key_path=Path(os.path.expanduser(key_raw)),
        remote_dir=remote_dir,
        password=password_val,
    )


def base_ssh_args(cfg: VmConfig, *, use_key: bool = True, batch_mode: bool = True) -> list[str]:
    args = [
        "ssh",
        "-p",
        str(cfg.port),
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "ServerAliveInterval=30",
        "-o",
        "ServerAliveCountMax=6",
    ]
    if batch_mode:
        args.extend(["-o", "BatchMode=yes"])
    if use_key and cfg.key_path.is_file():
        args.extend(["-i", str(cfg.key_path), "-o", "IdentitiesOnly=yes"])
    args.append(f"{cfg.user}@{cfg.host}")
    return args


def make_local_askpass_script() -> Path:
    if os.name == "nt":
        fd, name = tempfile.mkstemp(prefix="anju_askpass_", suffix=".cmd")
        os.close(fd)
        path = Path(name)
        path.write_text("@echo off\r\necho %ANJU_ASKPASS_SECRET%\r\n", encoding="ascii")
        return path
    fd, name = tempfile.mkstemp(prefix="anju_askpass_", suffix=".sh")
    os.close(fd)
    path = Path(name)
    path.write_text('#!/bin/sh\nprintf "%s\\n" "$ANJU_ASKPASS_SECRET"\n', encoding="ascii")
    path.chmod(0o700)
    return path


def cmd_bootstrap_ssh(cfg: VmConfig) -> int:
    key_path = cfg.key_path
    pub_path = key_path.with_suffix(key_path.suffix + ".pub")
    key_path.parent.mkdir(parents=True, exist_ok=True)

    if not key_path.is_file():
        print(f"[vm] Generating ED25519 SSH key at {key_path}")
        subprocess.run(
            [
                "ssh-keygen",
                "-t",
                "ed25519",
                "-N",
                "",
                "-C",
                "anju-wm-dev",
                "-f",
                str(key_path),
            ],
            check=True,
        )

    pub_key = pub_path.read_text(encoding="utf-8").strip()
    if not pub_key:
        raise SystemExit(f"Public key file is empty: {pub_path}")

    # Fast path: check if key authentication already works.
    probe = subprocess.run(
        base_ssh_args(cfg, use_key=True, batch_mode=True) + ["true"],
        stdout=subprocess.DEVNULL,
        stderr=subprocess.DEVNULL,
    )
    if probe.returncode == 0:
        print(f"[vm] SSH key auth already working for {cfg.user}@{cfg.host}")
        return 0

    if not cfg.password:
        raise SystemExit(
            "SSH key is not installed on VM and no password was provided via "
            "ANJU_VM_PASSWORD or .anju-vm.local.json."
        )

    print(f"[vm] Installing public key into {cfg.user}@{cfg.host}:~/.ssh/authorized_keys")
    askpass = make_local_askpass_script()
    try:
        env = os.environ.copy()
        env["SSH_ASKPASS"] = str(askpass)
        env["SSH_ASKPASS_REQUIRE"] = "force"
        env["DISPLAY"] = env.get("DISPLAY") or "anju:0"
        env["ANJU_ASKPASS_SECRET"] = cfg.password

        remote_script = (
            "umask 077; mkdir -p ~/.ssh && touch ~/.ssh/authorized_keys && "
            'read -r KEY && grep -qxF "$KEY" ~/.ssh/authorized_keys || '
            'printf "%s\\n" "$KEY" >> ~/.ssh/authorized_keys'
        )
        cmd = [
            "ssh",
            "-p",
            str(cfg.port),
            "-o",
            "StrictHostKeyChecking=accept-new",
            "-o",
            "PubkeyAuthentication=no",
            "-o",
            "PreferredAuthentications=password,keyboard-interactive",
            f"{cfg.user}@{cfg.host}",
            remote_script,
        ]
        subprocess.run(
            cmd,
            input=(pub_key + "\n").encode("utf-8"),
            env=env,
            check=True,
        )
    finally:
        askpass.unlink(missing_ok=True)

    # Verify passwordless SSH key auth now succeeds.
    subprocess.run(
        base_ssh_args(cfg, use_key=True, batch_mode=True) + ["echo '[vm] SSH key auth verified.'"],
        check=True,
    )
    return 0


def should_include_relpath(rel_posix: str) -> bool:
    parts = rel_posix.split("/")
    if any(p in EXCLUDED_DIRS for p in parts[:-1]):
        return False
    if any(rel_posix.startswith(prefix) for prefix in EXCLUDED_PREFIXES):
        return False
    name = parts[-1]
    if name in EXCLUDED_FILENAMES:
        return False
    if any(name.endswith(suffix) for suffix in EXCLUDED_SUFFIXES):
        return False
    return True


def collect_sync_files() -> list[tuple[Path, str]]:
    files: list[tuple[Path, str]] = []
    for root, dirs, filenames in os.walk(REPO_ROOT):
        rel_root = Path(root).relative_to(REPO_ROOT).as_posix()
        dirs[:] = [
            d
            for d in sorted(dirs)
            if d not in EXCLUDED_DIRS
            and not any(
                (f"{rel_root}/{d}/" if rel_root != "." else f"{d}/").startswith(prefix)
                for prefix in EXCLUDED_PREFIXES
            )
        ]
        for filename in sorted(filenames):
            full_path = Path(root) / filename
            rel_posix = full_path.relative_to(REPO_ROOT).as_posix()
            if should_include_relpath(rel_posix):
                files.append((full_path, rel_posix))
    return files


def build_tar_gz_bytes(files: Iterable[tuple[Path, str]]) -> tuple[bytes, list[str]]:
    buf = io.BytesIO()
    rel_paths: list[str] = []
    with tarfile.open(fileobj=buf, mode="w:gz") as tar:
        for full_path, rel_posix in files:
            data = full_path.read_bytes()
            if rel_posix.endswith(".sh"):
                data = data.replace(b"\r\n", b"\n")

            info = tarfile.TarInfo(name=rel_posix)
            info.size = len(data)
            info.mtime = int(full_path.stat().st_mtime)
            if rel_posix.startswith("scripts/") and rel_posix.endswith((".sh", ".py")):
                info.mode = 0o755
            else:
                info.mode = 0o644
            tar.addfile(info, io.BytesIO(data))
            rel_paths.append(rel_posix)

        # Include a manifest of synced paths so the VM can prune deleted source files safely.
        manifest_bytes = ("\n".join(rel_paths) + "\n").encode("utf-8")
        manifest_info = tarfile.TarInfo(name=".anju-sync-manifest")
        manifest_info.size = len(manifest_bytes)
        manifest_info.mode = 0o644
        tar.addfile(manifest_info, io.BytesIO(manifest_bytes))

    return buf.getvalue(), rel_paths


def cmd_sync(cfg: VmConfig) -> int:
    files = collect_sync_files()
    payload, rel_paths = build_tar_gz_bytes(files)
    print(f"[vm] Syncing {len(rel_paths)} files ({len(payload) / 1024:.1f} KiB) -> {cfg.remote_dir}")

    prune_dirs_json = json.dumps(list(PRUNE_SOURCE_DIRS))
    remote_dir_q = shlex.quote(cfg.remote_dir)
    remote_cmd = (
        f"mkdir -p {remote_dir_q} && "
        f"flock /tmp/anju-vm-sync.lock bash -c "
        + shlex.quote(
            f"set -euo pipefail; "
            f"tar -xzf - --no-same-owner -C {remote_dir_q}; "
            f"python3 - {remote_dir_q} {shlex.quote(prune_dirs_json)} <<'PYEOF'\n"
            "import json, os, sys\n"
            "from pathlib import Path\n"
            "root = Path(sys.argv[1])\n"
            "prune_dirs = json.loads(sys.argv[2])\n"
            "manifest = set((root / '.anju-sync-manifest').read_text(encoding='utf-8').splitlines())\n"
            "removed = 0\n"
            "for sub in prune_dirs:\n"
            "    base = root / sub\n"
            "    if not base.is_dir():\n"
            "        continue\n"
            "    for dirpath, dirnames, filenames in os.walk(base, topdown=False):\n"
            "        for fname in filenames:\n"
            "            p = Path(dirpath) / fname\n"
            "            rel = p.relative_to(root).as_posix()\n"
            "            if rel not in manifest:\n"
            "                p.unlink(missing_ok=True)\n"
            "                removed += 1\n"
            "        for dname in dirnames:\n"
            "            d = Path(dirpath) / dname\n"
            "            try:\n"
            "                if not any(d.iterdir()):\n"
            "                    d.rmdir()\n"
            "            except OSError:\n"
            "                pass\n"
            "if removed:\n"
            "    print(f'[vm] Pruned {removed} stale source file(s)')\n"
            "PYEOF"
        )
    )

    subprocess.run(
        base_ssh_args(cfg) + [remote_cmd],
        input=payload,
        check=True,
    )
    return 0


def run_remote_shell(cfg: VmConfig, command: str) -> int:
    remote_dir_q = shlex.quote(cfg.remote_dir)
    full_cmd = f"{REMOTE_PATH_PREAMBLE}mkdir -p {remote_dir_q} && cd {remote_dir_q} && {command}"
    proc = subprocess.run(base_ssh_args(cfg) + [full_cmd])
    return proc.returncode


def run_remote_with_sudo(cfg: VmConfig, command: str) -> int:
    remote_dir_q = shlex.quote(cfg.remote_dir)
    if not cfg.password:
        full_cmd = f"{REMOTE_PATH_PREAMBLE}mkdir -p {remote_dir_q} && cd {remote_dir_q} && {command}"
        return subprocess.run(base_ssh_args(cfg) + [full_cmd]).returncode

    # Pass password solely over stdin (never in process argv) to create a 0700 askpass helper in /dev/shm.
    script = (
        "set -euo pipefail; "
        "ASKPASS=$(mktemp /dev/shm/anju-sudo-XXXXXX); "
        'trap \'rm -f "$ASKPASS"\' EXIT; '
        'chmod 700 "$ASKPASS"; '
        "IFS= read -r ANJU_PASS; "
        "printf '#!/bin/sh\\ncat <<\\x27EOF\\x27\\n%s\\nEOF\\n' \"$ANJU_PASS\" > \"$ASKPASS\"; "
        "unset ANJU_PASS; "
        'export SUDO_ASKPASS="$ASKPASS"; '
        f"{REMOTE_PATH_PREAMBLE}"
        f"mkdir -p {remote_dir_q} && cd {remote_dir_q}; "
        f"{command}"
    )
    proc = subprocess.run(
        base_ssh_args(cfg) + [f"bash -c {shlex.quote(script)}"],
        input=(cfg.password + "\n").encode("utf-8"),
    )
    return proc.returncode


def cmd_exec(cfg: VmConfig, args: list[str]) -> int:
    if not args:
        raise SystemExit("Usage: vm.py exec <command...>")
    command = args[0] if len(args) == 1 else " ".join(shlex.quote(a) for a in args)
    return run_remote_shell(cfg, command)


def cmd_pull(cfg: VmConfig, remote_path: str, local_path: str) -> int:
    dest = Path(local_path)
    dest.parent.mkdir(parents=True, exist_ok=True)
    scp_cmd = [
        "scp",
        "-r",
        "-P",
        str(cfg.port),
        "-o",
        "StrictHostKeyChecking=accept-new",
        "-o",
        "BatchMode=yes",
    ]
    if cfg.key_path.is_file():
        scp_cmd.extend(["-i", str(cfg.key_path), "-o", "IdentitiesOnly=yes"])
    remote_spec = (
        f"{cfg.user}@{cfg.host}:{remote_path}"
        if remote_path.startswith("/")
        else f"{cfg.user}@{cfg.host}:{cfg.remote_dir}/{remote_path}"
    )
    scp_cmd.extend([remote_spec, str(dest)])
    return subprocess.run(scp_cmd).returncode


def cmd_status(cfg: VmConfig) -> int:
    status_cmd = (
        "echo '=== Host ==='; uname -a; "
        "echo '=== Resources ==='; nproc; free -h; df -h /; "
        "echo '=== Rust ==='; (rustc --version && cargo --version) || echo 'missing'; "
        "echo '=== Flutter ==='; (flutter --version && dart --version) || echo 'missing'; "
        "echo '=== Engine Artifacts ==='; "
        "ls -lh /opt/anju-flutter-engine/release /opt/anju-flutter-engine/debug 2>/dev/null || echo 'missing'; "
        "echo '=== Installed Session ==='; "
        "ls -l /usr/local/bin/anju-wm /usr/share/wayland-sessions/anju.desktop 2>/dev/null || echo 'not installed'"
    )
    return run_remote_shell(cfg, status_cmd)


def cmd_setup(cfg: VmConfig) -> int:
    rc = cmd_sync(cfg)
    if rc != 0:
        return rc
    return run_remote_with_sudo(cfg, "bash scripts/vm-setup.sh")


def cmd_build(cfg: VmConfig, mode: str, no_sync: bool) -> int:
    if not no_sync:
        rc = cmd_sync(cfg)
        if rc != 0:
            return rc
    return run_remote_shell(cfg, f"bash scripts/vm-build.sh --{mode}")


def cmd_check(cfg: VmConfig, no_sync: bool) -> int:
    if not no_sync:
        rc = cmd_sync(cfg)
        if rc != 0:
            return rc
    return run_remote_shell(cfg, "bash scripts/check.sh")


def cmd_install(cfg: VmConfig, no_sync: bool) -> int:
    if not no_sync:
        rc = cmd_sync(cfg)
        if rc != 0:
            return rc
    return run_remote_with_sudo(cfg, "bash scripts/vm-install.sh")


def build_parser() -> argparse.ArgumentParser:
    parser = argparse.ArgumentParser(
        prog="vm.py",
        description="Sync, provision, build, check, and install anju-wm on the Debian 13 VM.",
    )
    sub = parser.add_subparsers(dest="subcommand", required=True)

    sub.add_parser("bootstrap-ssh", help="Generate and install SSH key on the VM")
    sub.add_parser("status", help="Inspect VM resources, toolchains, and engine artifacts")
    sub.add_parser("sync", help="Sync repository source files to the VM")
    sub.add_parser("setup", help="Provision Debian 13 packages, Rust, Flutter SDK, and embedder")

    p_exec = sub.add_parser("exec", help="Execute a shell command inside the VM workspace")
    p_exec.add_argument("cmd", nargs=argparse.REMAINDER, help="Command to run on the VM")

    p_pull = sub.add_parser("pull", help="Copy a file or directory from the VM to Windows")
    p_pull.add_argument("remote", help="Remote path (absolute or relative to VM workspace)")
    p_pull.add_argument("local", help="Local destination path")

    p_build = sub.add_parser("build", help="Build Flutter shell and Rust workspace on the VM")
    mode_group = p_build.add_mutually_exclusive_group()
    mode_group.add_argument("--release", action="store_true", help="Release AOT build (default)")
    mode_group.add_argument("--debug", action="store_true", help="Debug JIT build")
    p_build.add_argument("--no-sync", action="store_true", help="Skip syncing files before build")

    p_check = sub.add_parser("check", help="Run formatting, clippy, analyze, and unit tests on VM")
    p_check.add_argument("--no-sync", action="store_true", help="Skip syncing files before check")

    p_install = sub.add_parser("install", help="Install release binary, bundle, and GDM3 session")
    p_install.add_argument("--no-sync", action="store_true", help="Skip syncing files before install")

    return parser


def main(argv: list[str] | None = None) -> int:
    parser = build_parser()
    args = parser.parse_args(argv)
    cfg = load_config()

    if args.subcommand == "bootstrap-ssh":
        return cmd_bootstrap_ssh(cfg)
    if args.subcommand == "status":
        return cmd_status(cfg)
    if args.subcommand == "sync":
        return cmd_sync(cfg)
    if args.subcommand == "setup":
        return cmd_setup(cfg)
    if args.subcommand == "exec":
        return cmd_exec(cfg, args.cmd)
    if args.subcommand == "pull":
        return cmd_pull(cfg, args.remote, args.local)
    if args.subcommand == "build":
        mode = "debug" if args.debug else "release"
        return cmd_build(cfg, mode, args.no_sync)
    if args.subcommand == "check":
        return cmd_check(cfg, args.no_sync)
    if args.subcommand == "install":
        return cmd_install(cfg, args.no_sync)

    parser.print_help()
    return 2


if __name__ == "__main__":
    sys.exit(main())
