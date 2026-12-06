#!/usr/bin/env bash
# Runs all Rust and Flutter formatting, lint, static analysis, and unit tests on the VM.

set -euo pipefail

export PATH="/opt/flutter/bin:$HOME/.cargo/bin:$PATH"
# shellcheck source=/dev/null
[[ -f "$HOME/.cargo/env" ]] && source "$HOME/.cargo/env"

REPO_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
cd "$REPO_DIR"

export ANJU_FLUTTER_ENGINE_DIR="${ANJU_FLUTTER_ENGINE_DIR:-/opt/anju-flutter-engine/release}"
export CARGO_BUILD_JOBS="${CARGO_BUILD_JOBS:-4}"
export RUSTFLAGS="-C link-arg=-fuse-ld=lld ${RUSTFLAGS:-}"

echo "[check] 1/6 Rust formatting..."
cargo fmt --all -- --check

echo "[check] 2/6 Rust clippy (-D warnings)..."
cargo clippy --workspace --all-targets -- -D warnings

echo "[check] 3/6 Rust workspace tests..."
cargo test --workspace

if [[ -f "${REPO_DIR}/shell/pubspec.yaml" ]]; then
  pushd "${REPO_DIR}/shell" >/dev/null

  echo "[check] 4/6 Flutter pub get & Dart formatting (100-col)..."
  flutter pub get
  dart format --output=none --set-exit-if-changed --line-length=100 lib test

  echo "[check] 5/6 Flutter static analysis..."
  flutter analyze

  echo "[check] 6/6 Flutter unit & widget tests..."
  flutter test

  popd >/dev/null
else
  echo "[check] Skipping Flutter checks (shell/pubspec.yaml not present yet)."
fi

echo "[check] All checks passed."
