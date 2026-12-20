#!/usr/bin/env bash
set -euo pipefail

ROOT_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
DESKTOP_DIR="${ROOT_DIR}/apps/desktop"

MODE="all"        # all | cli | desktop
PROFILE="release" # release | debug
TARGET_OVERRIDE=""
SKIP_INSTALL=false

usage() {
  cat <<'EOF'
Code Structure Generator — Cross-Platform Auto-Build Script

Usage:
  ./build.sh [options]

Options:
  --target <target>   Override auto-detected platform target:
                        macos-arm64      (aarch64-apple-darwin)
                        macos-x86        (x86_64-apple-darwin)
                        macos-universal  (universal-apple-darwin)
                        windows-x86      (x86_64-pc-windows-msvc)
                        windows-arm64    (aarch64-pc-windows-msvc)
                        linux-x86        (x86_64-unknown-linux-gnu)
                        linux-arm64      (aarch64-unknown-linux-gnu)
                        or any raw Rust target triple
  --cli-only          Build only the `csg` CLI binary
  --desktop-only      Build only the Tauri v2 desktop application bundle
  --debug             Build debug profile instead of release
  --skip-install      Skip `npm install` check in apps/desktop
  -h, --help          Show this help message

Examples:
  ./build.sh                          # Auto-detect OS & CPU arch, build CLI + Desktop
  ./build.sh --cli-only               # Build only `csg` CLI for host OS/arch
  ./build.sh --target macos-x86       # Build for macOS Intel (x86_64)
  ./build.sh --target macos-universal # Build macOS Universal binary (arm64 + x86_64)
  ./build.sh --target windows-x86     # Build for Windows x86_64 (MSVC)
EOF
}

while [[ $# -gt 0 ]]; do
  case "$1" in
    --target)
      TARGET_OVERRIDE="${2:-}"
      if [[ -z "${TARGET_OVERRIDE}" ]]; then
        echo "[error] --target requires a value" >&2
        exit 1
      fi
      shift 2
      ;;
    --cli-only)
      MODE="cli"
      shift
      ;;
    --desktop-only)
      MODE="desktop"
      shift
      ;;
    --debug)
      PROFILE="debug"
      shift
      ;;
    --skip-install)
      SKIP_INSTALL=true
      shift
      ;;
    -h|--help)
      usage
      exit 0
      ;;
    *)
      echo "[error] Unknown option: $1" >&2
      usage
      exit 1
      ;;
  esac
done

detect_platform() {
  local raw_os raw_arch
  raw_os="$(uname -s)"
  raw_arch="$(uname -m)"

  case "${raw_os}" in
    Darwin)
      DETECTED_OS="macos"
      case "${raw_arch}" in
        arm64|aarch64)
          DETECTED_ARCH="arm64"
          DETECTED_TRIPLE="aarch64-apple-darwin"
          ;;
        x86_64|amd64)
          DETECTED_ARCH="x86_64"
          DETECTED_TRIPLE="x86_64-apple-darwin"
          ;;
        *)
          echo "[error] Unsupported macOS architecture: ${raw_arch}" >&2
          exit 1
          ;;
      esac
      ;;
    Linux)
      DETECTED_OS="linux"
      case "${raw_arch}" in
        x86_64|amd64)
          DETECTED_ARCH="x86_64"
          DETECTED_TRIPLE="x86_64-unknown-linux-gnu"
          ;;
        aarch64|arm64)
          DETECTED_ARCH="arm64"
          DETECTED_TRIPLE="aarch64-unknown-linux-gnu"
          ;;
        *)
          echo "[error] Unsupported Linux architecture: ${raw_arch}" >&2
          exit 1
          ;;
      esac
      ;;
    MINGW*|MSYS*|CYGWIN*|Windows_NT)
      DETECTED_OS="windows"
      case "${raw_arch}" in
        x86_64|amd64|AMD64)
          DETECTED_ARCH="x86_64"
          DETECTED_TRIPLE="x86_64-pc-windows-msvc"
          ;;
        aarch64|arm64|ARM64)
          DETECTED_ARCH="arm64"
          DETECTED_TRIPLE="aarch64-pc-windows-msvc"
          ;;
        *)
          echo "[error] Unsupported Windows architecture: ${raw_arch}" >&2
          exit 1
          ;;
      esac
      ;;
    *)
      echo "[error] Unsupported OS: ${raw_os}" >&2
      exit 1
      ;;
  esac
}

resolve_target_triple() {
  local input="$1"
  case "${input}" in
    macos-arm64|darwin-arm64)     echo "aarch64-apple-darwin" ;;
    macos-x86|macos-x86_64|darwin-x86) echo "x86_64-apple-darwin" ;;
    macos-universal|darwin-universal)  echo "universal-apple-darwin" ;;
    windows-x86|windows-x86_64|win-x86) echo "x86_64-pc-windows-msvc" ;;
    windows-arm64|win-arm64)      echo "aarch64-pc-windows-msvc" ;;
    linux-x86|linux-x86_64)       echo "x86_64-unknown-linux-gnu" ;;
    linux-arm64)                  echo "aarch64-unknown-linux-gnu" ;;
    *)                            echo "${input}" ;;
  esac
}

ensure_rust_target() {
  local triple="$1"
  if ! command -v rustup >/dev/null 2>&1; then
    return 0
  fi

  if [[ "${triple}" == "universal-apple-darwin" ]]; then
    ensure_rust_target "aarch64-apple-darwin"
    ensure_rust_target "x86_64-apple-darwin"
    return 0
  fi

  if ! rustup target list --installed | grep -qx "${triple}"; then
    echo "[build] Installing Rust target: ${triple}"
    rustup target add "${triple}"
  fi
}

require_cmd() {
  if ! command -v "$1" >/dev/null 2>&1; then
    echo "[error] Required command not found: $1" >&2
    exit 1
  fi
}

detect_platform

if [[ -n "${TARGET_OVERRIDE}" ]]; then
  TARGET_TRIPLE="$(resolve_target_triple "${TARGET_OVERRIDE}")"
else
  TARGET_TRIPLE="${DETECTED_TRIPLE}"
fi

echo "============================================================"
echo " Code Structure Generator — Auto Build"
echo "------------------------------------------------------------"
echo " Host OS      : ${DETECTED_OS} (${DETECTED_ARCH})"
echo " Rust Target  : ${TARGET_TRIPLE}"
echo " Build Mode   : ${MODE}"
echo " Profile      : ${PROFILE}"
echo "============================================================"

require_cmd cargo
ensure_rust_target "${TARGET_TRIPLE}"

# 1. Build CLI (`csg`)
if [[ "${MODE}" == "all" || "${MODE}" == "cli" ]]; then
  echo ""
  echo "[1/2] Building CLI (csg) for ${TARGET_TRIPLE} (${PROFILE})..."

  CARGO_FLAGS=(-p csg-cli)
  if [[ "${PROFILE}" == "release" ]]; then
    CARGO_FLAGS+=(--release)
  fi

  if [[ "${TARGET_TRIPLE}" == "universal-apple-darwin" ]]; then
    (
      cd "${ROOT_DIR}"
      cargo build "${CARGO_FLAGS[@]}" --target aarch64-apple-darwin
      cargo build "${CARGO_FLAGS[@]}" --target x86_64-apple-darwin
      mkdir -p "target/universal-apple-darwin/${PROFILE}"
      lipo -create \
        "target/aarch64-apple-darwin/${PROFILE}/csg" \
        "target/x86_64-apple-darwin/${PROFILE}/csg" \
        -output "target/universal-apple-darwin/${PROFILE}/csg"
    )
    CLI_BIN="${ROOT_DIR}/target/universal-apple-darwin/${PROFILE}/csg"
  else
    (
      cd "${ROOT_DIR}"
      cargo build "${CARGO_FLAGS[@]}" --target "${TARGET_TRIPLE}"
    )
    EXT=""
    if [[ "${TARGET_TRIPLE}" == *windows* ]]; then
      EXT=".exe"
    fi
    CLI_BIN="${ROOT_DIR}/target/${TARGET_TRIPLE}/${PROFILE}/csg${EXT}"
  fi

  echo "[ok] CLI binary ready: ${CLI_BIN}"
fi

# 2. Build Tauri v2 Desktop App
if [[ "${MODE}" == "all" || "${MODE}" == "desktop" ]]; then
  echo ""
  echo "[2/2] Building Tauri v2 Desktop App for ${TARGET_TRIPLE} (${PROFILE})..."

  require_cmd node
  require_cmd npm

  if [[ "${SKIP_INSTALL}" == false && ! -d "${DESKTOP_DIR}/node_modules" ]]; then
    echo "[build] Installing desktop npm dependencies..."
    (cd "${DESKTOP_DIR}" && npm install)
  fi

  TAURI_ARGS=(--target "${TARGET_TRIPLE}")
  if [[ "${PROFILE}" == "debug" ]]; then
    TAURI_ARGS+=(--debug)
  fi

  (
    cd "${DESKTOP_DIR}"
    node scripts/tauri-build.mjs "${TAURI_ARGS[@]}"
  )

  BUNDLE_DIR="${DESKTOP_DIR}/src-tauri/target/${TARGET_TRIPLE}/${PROFILE}/bundle"
  echo "[ok] Desktop bundles ready in: ${BUNDLE_DIR}"
fi

echo ""
echo "Build completed successfully!"
