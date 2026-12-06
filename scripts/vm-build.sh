#!/usr/bin/env bash
# Builds the Flutter desktop shell bundle and Rust workspace on the Debian 13 VM.
# Usage: bash scripts/vm-build.sh [--release | --debug]

set -euo pipefail

MODE="release"
for arg in "$@"; do
  case "$arg" in
    --release) MODE="release" ;;
    --debug) MODE="debug" ;;
    *)
      echo "Unknown option: $arg (expected --release or --debug)" >&2
      exit 2
      ;;
  esac
done

export PATH="/opt/flutter/bin:$HOME/.cargo/bin:$PATH"
# shellcheck source=/dev/null
[[ -f "$HOME/.cargo/env" ]] && source "$HOME/.cargo/env"

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_DIR"

ENGINE_DIR="/opt/anju-flutter-engine/${MODE}"
if [[ ! -f "${ENGINE_DIR}/libflutter_engine.so" || ! -e "${ENGINE_DIR}/embedder.h" ]]; then
  echo "[build] ERROR: Missing Flutter engine artifacts in ${ENGINE_DIR}. Run scripts/vm-setup.sh first." >&2
  exit 1
fi

ENGINE_RUNS_AOT="false"
if [[ -f "${ENGINE_DIR}/.runs_aot" ]]; then
  ENGINE_RUNS_AOT="$(tr -d '[:space:]' < "${ENGINE_DIR}/.runs_aot")"
else
  ENGINE_RUNS_AOT="$(python3 - "${ENGINE_DIR}/libflutter_engine.so" <<'PYEOF'
import ctypes, sys
lib = ctypes.CDLL(sys.argv[1])
lib.FlutterEngineRunsAOTCompiledDartCode.restype = ctypes.c_bool
print("true" if lib.FlutterEngineRunsAOTCompiledDartCode() else "false")
PYEOF
)"
fi

export ANJU_FLUTTER_ENGINE_DIR="$ENGINE_DIR"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export RUSTFLAGS="-C link-arg=-fuse-ld=lld -C link-arg=-Wl,-rpath,\$ORIGIN/bundle:/usr/local/lib/anju-wm:${ENGINE_DIR} ${RUSTFLAGS:-}"

if [[ "$MODE" == "release" ]]; then
  BUNDLE_DIR="${REPO_DIR}/dist/bundle"
  BIN_OUT="${REPO_DIR}/dist/anju-wm"
else
  BUNDLE_DIR="${REPO_DIR}/dist/bundle-debug"
  BIN_OUT="${REPO_DIR}/dist/anju-wm-debug"
fi

echo "[build] Mode: ${MODE} | Engine AOT: ${ENGINE_RUNS_AOT} | Jobs: ${CARGO_BUILD_JOBS} | Engine: ${ENGINE_DIR}"

if [[ -f "${REPO_DIR}/shell/pubspec.yaml" ]]; then
  echo "[build] 1/2 Building Flutter shell (${MODE}, engine AOT=${ENGINE_RUNS_AOT})..."
  pushd "${REPO_DIR}/shell" >/dev/null
  flutter pub get

  rm -rf "$BUNDLE_DIR"
  mkdir -p "$BUNDLE_DIR"

  if [[ "$MODE" == "release" && "$ENGINE_RUNS_AOT" == "true" ]]; then
    if [[ -d "${REPO_DIR}/shell/linux" ]]; then
      flutter build linux --release
      SRC_BUNDLE="${REPO_DIR}/shell/build/linux/x64/release/bundle"
      cp -a "${SRC_BUNDLE}/data/flutter_assets" "${BUNDLE_DIR}/flutter_assets"
      cp -f "${SRC_BUNDLE}/data/icudtl.dat" "${BUNDLE_DIR}/icudtl.dat"
      cp -f "${SRC_BUNDLE}/lib/libapp.so" "${BUNDLE_DIR}/libapp.so"
    else
      echo "[build] shell/linux not found; building AOT snapshot directly via flutter assemble..."
      flutter assemble \
        -dTargetPlatform=linux-x64 \
        -dBuildMode=release \
        -dTargetFile=lib/main.dart \
        --output="${REPO_DIR}/shell/build/anju_release" \
        release_bundle_linux-x64_assets
      cp -a "${REPO_DIR}/shell/build/anju_release/flutter_assets" "${BUNDLE_DIR}/flutter_assets"
      cp -f "${REPO_DIR}/shell/build/anju_release/lib/libapp.so" "${BUNDLE_DIR}/libapp.so"
      cp -f "${ENGINE_DIR}/icudtl.dat" "${BUNDLE_DIR}/icudtl.dat"
    fi
  else
    # JIT-capable official libflutter_engine.so executes flutter_assets/kernel_blob.bin.
    flutter build bundle
    cp -a "${REPO_DIR}/shell/build/flutter_assets" "${BUNDLE_DIR}/flutter_assets"
    cp -f "${ENGINE_DIR}/icudtl.dat" "${BUNDLE_DIR}/icudtl.dat"
  fi

  cp -f "${ENGINE_DIR}/libflutter_engine.so" "${BUNDLE_DIR}/libflutter_engine.so"
  popd >/dev/null
else
  echo "[build] Skipping Flutter shell build (shell/pubspec.yaml not present yet)."
fi

echo "[build] 2/2 Building Rust workspace (${MODE})..."
mkdir -p "${REPO_DIR}/dist"
if [[ "$MODE" == "release" ]]; then
  cargo build --workspace --release
  if [[ -f "${REPO_DIR}/target/release/anju-wm" ]]; then
    cp -f "${REPO_DIR}/target/release/anju-wm" "$BIN_OUT"
  fi
else
  cargo build --workspace
  if [[ -f "${REPO_DIR}/target/debug/anju-wm" ]]; then
    cp -f "${REPO_DIR}/target/debug/anju-wm" "$BIN_OUT"
  fi
fi

echo "[build] Done."
ls -lh "${REPO_DIR}/dist" "$BUNDLE_DIR" 2>/dev/null || true
