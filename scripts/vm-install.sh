#!/usr/bin/env bash
# Installs the release anju-wm binary, Flutter AOT bundle, shared engine library,
# default configuration, and GDM3 Wayland session entry onto Debian 13.

set -euo pipefail

run_sudo() {
  if [[ -n "${SUDO_ASKPASS:-}" ]]; then
    sudo -A "$@"
  else
    sudo "$@"
  fi
}

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_DIR"

BIN_SRC="${REPO_DIR}/dist/anju-wm"
BUNDLE_SRC="${REPO_DIR}/dist/bundle"
ENGINE_SRC="/opt/anju-flutter-engine/release/libflutter_engine.so"

if [[ ! -x "$BIN_SRC" || ! -d "${BUNDLE_SRC}/flutter_assets" || ! -f "${BUNDLE_SRC}/icudtl.dat" ]]; then
  echo "[install] Release artifacts not found in dist/; running vm-build.sh --release first..."
  bash "${REPO_DIR}/scripts/vm-build.sh" --release
fi

echo "[install] Installing binary, library, bundle, and session desktop entry..."
run_sudo install -d -m 0755 \
  /usr/local/bin \
  /usr/local/lib/anju-wm \
  /usr/local/share/anju-wm \
  /usr/share/wayland-sessions

run_sudo install -m 0755 "$BIN_SRC" /usr/local/bin/anju-wm
run_sudo install -m 0755 "$ENGINE_SRC" /usr/local/lib/anju-wm/libflutter_engine.so

run_sudo rm -rf /usr/local/share/anju-wm/bundle
run_sudo mkdir -p /usr/local/share/anju-wm/bundle
run_sudo cp -a "${BUNDLE_SRC}/flutter_assets" /usr/local/share/anju-wm/bundle/flutter_assets
run_sudo install -m 0644 "${BUNDLE_SRC}/icudtl.dat" /usr/local/share/anju-wm/bundle/icudtl.dat
if [[ -f "${BUNDLE_SRC}/libapp.so" ]]; then
  run_sudo install -m 0755 "${BUNDLE_SRC}/libapp.so" /usr/local/share/anju-wm/bundle/libapp.so
fi
run_sudo chown -R root:root /usr/local/share/anju-wm/bundle
run_sudo chmod -R a+rX /usr/local/share/anju-wm/bundle

run_sudo install -m 0644 "${REPO_DIR}/assets/config/default-config.toml" /usr/local/share/anju-wm/default-config.toml
run_sudo install -m 0644 "${REPO_DIR}/assets/session/anju.desktop" /usr/share/wayland-sessions/anju.desktop

echo "/usr/local/lib/anju-wm" | run_sudo tee /etc/ld.so.conf.d/anju-wm.conf >/dev/null
run_sudo ldconfig

echo "[install] Verifying dynamic library resolution..."
LDD_OUT="$(ldd /usr/local/bin/anju-wm)"
echo "$LDD_OUT"
if echo "$LDD_OUT" | grep -q "not found"; then
  echo "[install] ERROR: Unresolved shared library detected in /usr/local/bin/anju-wm!" >&2
  exit 1
fi

echo "[install] Installed successfully. Select 'Anju Desktop' in GDM3 to start a session."
