#!/usr/bin/env bash
# Idempotent provisioning script for the Debian 13 (trixie) x86_64 VM.
# Installs system libraries, Rust stable toolchain, Flutter stable Linux SDK,
# and matching official Flutter C Embedder binaries (release + debug).

set -euo pipefail

FLUTTER_ROOT="/opt/flutter"
ENGINE_ROOT="/opt/anju-flutter-engine"

run_sudo() {
  if [[ -n "${SUDO_ASKPASS:-}" ]]; then
    sudo -A "$@"
  else
    sudo "$@"
  fi
}

echo "[setup] 0/5 Checking network mirror speed for Debian, Rust, and Flutter..."
USE_CN_MIRRORS="${ANJU_USE_CN_MIRRORS:-auto}"
if [[ "$USE_CN_MIRRORS" == "auto" ]]; then
  USE_CN_MIRRORS="$(python3 - <<'PYEOF'
import time, urllib.request
def probe(url):
    t0 = time.time()
    try:
        with urllib.request.urlopen(url, timeout=8) as r:
            data = r.read()
        return len(data) / max(time.time() - t0, 0.001)
    except Exception:
        return 0.0
cn_bps = probe("https://storage.flutter-io.cn/flutter_infra_release/releases/releases_linux.json")
us_bps = probe("https://storage.googleapis.com/flutter_infra_release/releases/releases_linux.json")
print("1" if cn_bps > us_bps and cn_bps > 50_000 else "0")
PYEOF
)"
fi

if [[ "$USE_CN_MIRRORS" == "1" ]]; then
  echo "[setup] Fast regional mirrors detected; configuring Aliyun apt, rsproxy rustup/cargo, and flutter-io.cn."
  if [[ -f /etc/apt/sources.list ]] && grep -q "deb.debian.org" /etc/apt/sources.list; then
    run_sudo cp -n /etc/apt/sources.list /etc/apt/sources.list.bak || true
    run_sudo sed -i \
      -e 's|http://deb.debian.org/debian|http://mirrors.aliyun.com/debian|g' \
      -e 's|http://security.debian.org/debian-security|http://mirrors.aliyun.com/debian-security|g' \
      /etc/apt/sources.list
  fi
  export RUSTUP_DIST_SERVER="https://rsproxy.cn"
  export RUSTUP_UPDATE_ROOT="https://rsproxy.cn/rustup"
  export FLUTTER_STORAGE_BASE_URL="https://storage.flutter-io.cn"
  export PUB_HOSTED_URL="https://pub.flutter-io.cn"
else
  export FLUTTER_STORAGE_BASE_URL="${FLUTTER_STORAGE_BASE_URL:-https://storage.googleapis.com}"
fi

echo "[setup] 1/5 Installing Debian 13 build, Wayland/DRM/GL, and desktop packages..."
run_sudo apt-get update -y
run_sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends \
  build-essential \
  ca-certificates \
  clang \
  cmake \
  curl \
  dbus-x11 \
  file \
  git \
  jq \
  libclang-dev \
  libdrm-dev \
  libegl-dev \
  libfontconfig1-dev \
  libfreetype-dev \
  libgbm-dev \
  libgles-dev \
  libgtk-3-dev \
  libinput-dev \
  liblzma-dev \
  libnotify-bin \
  libpixman-1-dev \
  libseat-dev \
  libudev-dev \
  libwayland-dev \
  libx11-dev \
  libx11-xcb-dev \
  libxcb-composite0-dev \
  libxcb-render0-dev \
  libxcb-xfixes0-dev \
  libxkbcommon-dev \
  lld \
  mesa-utils \
  ninja-build \
  pkg-config \
  python3-pil \
  rsync \
  unzip \
  xvfb \
  xz-utils

# Install typography & optional visual verification utilities gracefully if present in repos.
for pkg in fonts-inter fonts-noto-cjk fonts-jetbrains-mono grim; do
  if apt-cache show "$pkg" >/dev/null 2>&1; then
    run_sudo DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$pkg"
  else
    echo "[setup] Optional package not available in apt: $pkg (skipping)"
  fi
done

echo "[setup] 2/5 Installing Rust stable toolchain (rustup, rustfmt, clippy)..."
if ! command -v rustup >/dev/null 2>&1; then
  if [[ "$USE_CN_MIRRORS" == "1" ]]; then
    curl --proto '=https' --tlsv1.2 -sSf https://rsproxy.cn/rustup-init.sh | sh -s -- -y --default-toolchain stable --profile minimal
  else
    curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain stable --profile minimal
  fi
fi
# shellcheck source=/dev/null
source "$HOME/.cargo/env"
if ! rustc --version >/dev/null 2>&1; then
  rustup toolchain install stable --profile minimal --force
fi
rustup default stable
rustup component add rustfmt clippy

if [[ "$USE_CN_MIRRORS" == "1" ]]; then
  mkdir -p "$HOME/.cargo"
  cat > "$HOME/.cargo/config.toml" <<'CARGOEOF'
[source.crates-io]
replace-with = 'rsproxy-sparse'

[source.rsproxy-sparse]
registry = "sparse+https://rsproxy.cn/index/"

[net]
git-fetch-with-cli = true
CARGOEOF
fi

echo "[setup] 3/5 Installing Flutter stable Linux SDK to ${FLUTTER_ROOT}..."
if [[ ! -x "${FLUTTER_ROOT}/bin/flutter" ]]; then
  FLUTTER_URL="$(FLUTTER_STORAGE_BASE_URL="$FLUTTER_STORAGE_BASE_URL" python3 - <<'PYEOF'
import json, os, urllib.request
storage_base = os.environ.get("FLUTTER_STORAGE_BASE_URL", "https://storage.googleapis.com").rstrip("/")
manifest_url = f"{storage_base}/flutter_infra_release/releases/releases_linux.json"
with urllib.request.urlopen(manifest_url, timeout=30) as resp:
    data = json.load(resp)
stable_hash = data["current_release"]["stable"]
for rel in data["releases"]:
    if rel.get("hash") == stable_hash:
        print(f"{storage_base}/flutter_infra_release/releases/{rel['archive']}")
        break
else:
    raise SystemExit("Unable to locate stable Linux Flutter release in manifest")
PYEOF
)"
  echo "[setup] Downloading Flutter SDK from ${FLUTTER_URL}"
  TMP_WORK="$(mktemp -d /var/tmp/flutter-setup-XXXXXX)"
  trap 'rm -rf "$TMP_WORK"' EXIT
  TMP_TAR="${TMP_WORK}/flutter.tar.xz"
  curl -fL --retry 3 --retry-delay 2 "$FLUTTER_URL" -o "$TMP_TAR"

  echo "[setup] Extracting Flutter SDK on disk..."
  tar -xf "$TMP_TAR" -C "$TMP_WORK"
  rm -f "$TMP_TAR"

  run_sudo rm -rf "$FLUTTER_ROOT"
  run_sudo mv "$TMP_WORK/flutter" "$FLUTTER_ROOT"
  run_sudo chown -R "$(id -u):$(id -g)" "$FLUTTER_ROOT"
  rm -rf "$TMP_WORK"
else
  echo "[setup] Flutter SDK already present at ${FLUTTER_ROOT}"
fi

export PATH="${FLUTTER_ROOT}/bin:$HOME/.cargo/bin:$PATH"
git config --global --add safe.directory "$FLUTTER_ROOT" || true

for rcfile in "$HOME/.profile" "$HOME/.bashrc"; do
  touch "$rcfile"
  if ! grep -Fq "${FLUTTER_ROOT}/bin" "$rcfile"; then
    printf '\nexport PATH="%s/bin:$HOME/.cargo/bin:$PATH"\n' "$FLUTTER_ROOT" >> "$rcfile"
  fi
  if [[ "$USE_CN_MIRRORS" == "1" ]] && ! grep -Fq "FLUTTER_STORAGE_BASE_URL" "$rcfile"; then
    cat >> "$rcfile" <<'MIRROREOF'
export FLUTTER_STORAGE_BASE_URL="https://storage.flutter-io.cn"
export PUB_HOSTED_URL="https://pub.flutter-io.cn"
MIRROREOF
  fi
done

flutter config --no-analytics --enable-linux-desktop >/dev/null
flutter precache --linux

echo "[setup] 4/5 Resolving Flutter Engine hashes and downloading C Embedder artifacts..."
ENGINE_INFO="$(flutter --version --machine)"
ENGINE_REV="$(printf '%s' "$ENGINE_INFO" | jq -r '.engineRevision // empty')"
ENGINE_CONTENT_HASH="$(printf '%s' "$ENGINE_INFO" | jq -r '.engineContentHash // empty')"
if [[ -z "$ENGINE_REV" && -f "${FLUTTER_ROOT}/bin/internal/engine.version" ]]; then
  ENGINE_REV="$(tr -d '[:space:]' < "${FLUTTER_ROOT}/bin/internal/engine.version")"
fi
ENGINE_HASH="${ENGINE_CONTENT_HASH:-$ENGINE_REV}"
if [[ -z "$ENGINE_HASH" ]]; then
  echo "[setup] ERROR: Could not determine Flutter engine hash!" >&2
  exit 1
fi
echo "[setup] Flutter Engine revision: ${ENGINE_REV:-unknown} | artifact hash: ${ENGINE_HASH}"

run_sudo mkdir -p "${ENGINE_ROOT}/release" "${ENGINE_ROOT}/debug"
run_sudo chown -R "$(id -u):$(id -g)" "$ENGINE_ROOT"

try_download_zip() {
  local hash="$1"
  local bucket_path="$2"
  local filename="$3"
  local dest_zip="$4"
  local primary="${FLUTTER_STORAGE_BASE_URL%/}/flutter_infra_release/flutter/${hash}/${bucket_path}/${filename}"
  local fallback="https://storage.googleapis.com/flutter_infra_release/flutter/${hash}/${bucket_path}/${filename}"
  if curl -fLs --retry 2 --retry-delay 1 "$primary" -o "$dest_zip"; then
    echo "[setup] Downloaded ${primary}"
    return 0
  fi
  if [[ "$primary" != "$fallback" ]] && curl -fLs --retry 2 --retry-delay 1 "$fallback" -o "$dest_zip"; then
    echo "[setup] Downloaded ${fallback}"
    return 0
  fi
  return 1
}

install_embedder_zip() {
  local zip_path="$1"
  local target_dir="$2"
  local stamp="$3"
  rm -f "${target_dir}/libflutter_engine.so" "${target_dir}/embedder.h" "${target_dir}/flutter_embedder.h"
  unzip -qo "$zip_path" -d "$target_dir"
  # Flutter 3.x archives name the C header flutter_embedder.h; provide embedder.h symlink too.
  if [[ -f "${target_dir}/flutter_embedder.h" && ! -e "${target_dir}/embedder.h" ]]; then
    ln -sf flutter_embedder.h "${target_dir}/embedder.h"
  elif [[ -f "${target_dir}/embedder.h" && ! -e "${target_dir}/flutter_embedder.h" ]]; then
    ln -sf embedder.h "${target_dir}/flutter_embedder.h"
  fi
  local icu_src="${FLUTTER_ROOT}/bin/cache/artifacts/engine/linux-x64/icudtl.dat"
  if [[ ! -f "$icu_src" ]]; then
    echo "[setup] ERROR: icudtl.dat not found at ${icu_src}" >&2
    exit 1
  fi
  cp -f "$icu_src" "${target_dir}/icudtl.dat"
  python3 - "${target_dir}/libflutter_engine.so" "${target_dir}/.runs_aot" <<'PYEOF'
import ctypes, sys
lib = ctypes.CDLL(sys.argv[1])
lib.FlutterEngineRunsAOTCompiledDartCode.restype = ctypes.c_bool
runs_aot = bool(lib.FlutterEngineRunsAOTCompiledDartCode())
with open(sys.argv[2], "w", encoding="utf-8") as f:
    f.write("true\n" if runs_aot else "false\n")
print(f"[setup] {sys.argv[1]} -> FlutterEngineRunsAOTCompiledDartCode={runs_aot}")
PYEOF
  printf '%s\n' "$stamp" > "${target_dir}/.engine_sha"
}

DEBUG_DIR="${ENGINE_ROOT}/debug"
RELEASE_DIR="${ENGINE_ROOT}/release"

if [[ -f "${DEBUG_DIR}/libflutter_engine.so" && -e "${DEBUG_DIR}/embedder.h" && -f "${DEBUG_DIR}/.engine_sha" ]] \
   && [[ "$(cat "${DEBUG_DIR}/.engine_sha")" == "$ENGINE_HASH" ]]; then
  echo "[setup] debug embedder already matches ${ENGINE_HASH}"
else
  TMP_DEBUG_ZIP="$(mktemp /var/tmp/flutter-embedder-debug-XXXXXX.zip)"
  trap 'rm -f "$TMP_DEBUG_ZIP"' EXIT
  FOUND_DEBUG=0
  for h in "$ENGINE_HASH" "$ENGINE_REV"; do
    [[ -z "$h" ]] && continue
    for fname in "linux-x64-embedder.zip" "linux-x64-embedder"; do
      if try_download_zip "$h" "linux-x64" "$fname" "$TMP_DEBUG_ZIP"; then
        FOUND_DEBUG=1
        break 2
      fi
    done
  done
  if [[ "$FOUND_DEBUG" -ne 1 ]]; then
    echo "[setup] ERROR: Unable to download official linux-x64 embedder archive for ${ENGINE_HASH}" >&2
    exit 1
  fi
  install_embedder_zip "$TMP_DEBUG_ZIP" "$DEBUG_DIR" "$ENGINE_HASH"
  rm -f "$TMP_DEBUG_ZIP"
fi

if [[ -f "${RELEASE_DIR}/libflutter_engine.so" && -e "${RELEASE_DIR}/embedder.h" && -f "${RELEASE_DIR}/.engine_sha" ]] \
   && [[ "$(cat "${RELEASE_DIR}/.engine_sha")" == "$ENGINE_HASH" ]]; then
  echo "[setup] release embedder already matches ${ENGINE_HASH}"
else
  TMP_REL_ZIP="$(mktemp /var/tmp/flutter-embedder-release-XXXXXX.zip)"
  FOUND_REL=0
  for h in "$ENGINE_HASH" "$ENGINE_REV"; do
    [[ -z "$h" ]] && continue
    for fname in "linux-x64-embedder.zip" "linux-x64-embedder"; do
      if try_download_zip "$h" "linux-x64-release" "$fname" "$TMP_REL_ZIP"; then
        FOUND_REL=1
        break 2
      fi
    done
  done
  if [[ "$FOUND_REL" -eq 1 ]]; then
    install_embedder_zip "$TMP_REL_ZIP" "$RELEASE_DIR" "$ENGINE_HASH"
  else
    echo "[setup] Note: Flutter GCS does not publish a separate linux-x64-release embedder archive for ${ENGINE_HASH}; mirroring official linux-x64 embedder into ${RELEASE_DIR}."
    cp -a "${DEBUG_DIR}/." "${RELEASE_DIR}/"
  fi
  rm -f "$TMP_REL_ZIP"
fi

printf '%s\n' "$ENGINE_HASH" > "${ENGINE_ROOT}/ENGINE_VERSION"
printf '%s\n' "${ENGINE_REV:-$ENGINE_HASH}" > "${ENGINE_ROOT}/ENGINE_REVISION"

echo "[setup] 5/5 Verifying provisioned environment..."
rustc --version
cargo --version
flutter --version
dart --version
ls -lh "${ENGINE_ROOT}/release" "${ENGINE_ROOT}/debug"
echo "[setup] Provisioning complete."
