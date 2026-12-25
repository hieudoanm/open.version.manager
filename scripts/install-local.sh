#!/usr/bin/env bash
#
# Build OpenVM from this checkout and install it locally.
#
# Usage:
#   ./scripts/install-local.sh [--setup] [--cli] [--desktop]
#
# Environment:
#   INSTALL_DIR      CLI installation directory (default: ~/.local/bin)
#   APP_INSTALL_DIR  Desktop installation directory (default: /Applications,
#                    falling back to ~/Applications)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
APP_INSTALL_DIR="${APP_INSTALL_DIR:-}"
run_setup=false
want_cli=false
want_desktop=false

usage() {
  cat <<'USAGE'
Usage: install-local.sh [--setup] [--cli] [--desktop]

Build the ovm CLI and/or the OVM Desktop app from this checkout and install
them locally. With no component flag, both are installed. The desktop install
is the packaged macOS OVM Desktop.app bundle.

Options:
  --setup     Run `ovm setup` after installation to create runtime shims
  --cli       Install the ovm CLI
  --desktop   Install the OVM Desktop app (macOS only)

Environment:
  INSTALL_DIR      CLI installation directory (default: ~/.local/bin)
  APP_INSTALL_DIR  Desktop installation directory (default: /Applications,
                   falling back to ~/Applications)
USAGE
}

log() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

for arg in "$@"; do
  case "$arg" in
    --setup) run_setup=true ;;
    --cli) want_cli=true ;;
    --desktop) want_desktop=true ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      die "unknown option: $arg"
      ;;
  esac
done

if [[ "$want_cli" == false && "$want_desktop" == false ]]; then
  want_cli=true
  want_desktop=true
fi

if [[ "$want_desktop" == true && "$(uname -s)" != "Darwin" ]]; then
  if [[ "$want_cli" == true ]]; then
    warn "the desktop app is currently packaged for macOS only; skipping"
    want_desktop=false
  else
    die "the desktop app is currently packaged for macOS only"
  fi
fi

command -v cargo >/dev/null 2>&1 || die "cargo is required; install Rust from https://rustup.rs"

mkdir -p "$INSTALL_DIR"
cli_path=""

if [[ "$want_cli" == true ]]; then
  log "Building ovm from ${ROOT}"
  cargo build --manifest-path "${ROOT}/Cargo.toml" --release --locked --package ovm-cli

  binary="${ROOT}/target/release/ovm"
  binary_name="ovm"
  if [[ -f "${binary}.exe" ]]; then
    binary="${binary}.exe"
    binary_name="ovm.exe"
  fi
  [[ -f "$binary" ]] || die "build did not produce ${binary}"

  cli_path="${INSTALL_DIR}/${binary_name}"
  if ! install -m 0755 "$binary" "$cli_path" 2>/dev/null; then
    cp "$binary" "$cli_path"
    chmod 0755 "$cli_path"
  fi

  log "Installed ${cli_path}"
fi

desktop_app_path=""
if [[ "$want_desktop" == true ]]; then
  desktop_dir="${ROOT}/packages/apps/desktop/rune"
  package_script="${desktop_dir}/scripts/package-app.sh"
  [[ -x "$package_script" ]] || die "desktop packager not found at ${package_script}"

  log "Packaging OVM Desktop app"
  "$package_script"

  desktop_app_source="${desktop_dir}/target/dist/OVM Desktop.app"
  [[ -d "$desktop_app_source" ]] || die "desktop package not found at ${desktop_app_source}"

  if [[ -z "$APP_INSTALL_DIR" ]]; then
    APP_INSTALL_DIR="/Applications"
    [[ -w "$APP_INSTALL_DIR" ]] || APP_INSTALL_DIR="${HOME}/Applications"
  fi
  mkdir -p "$APP_INSTALL_DIR"
  desktop_app_path="${APP_INSTALL_DIR}/OVM Desktop.app"

  osascript -e 'tell application "OVM Desktop" to quit' >/dev/null 2>&1 || true
  pkill -f 'ovm-desktop' >/dev/null 2>&1 || true
  sleep 0.5

  rm -rf "$desktop_app_path"
  cp -R "$desktop_app_source" "$desktop_app_path"
  xattr -dr com.apple.quarantine "$desktop_app_path" 2>/dev/null || true
  log "Installed ${desktop_app_path}"
fi

if [[ "$run_setup" == true ]]; then
  if [[ -z "$cli_path" ]]; then
    warn "--setup requires the CLI; skipping"
  else
    log "Creating runtime shims"
    "$cli_path" setup
  fi
fi

ovm_home="${OVM_HOME:-$HOME/.ovm}"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) warn "add ${INSTALL_DIR} to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

printf '\nNext steps:\n'
if [[ -n "$cli_path" ]]; then
  if [[ "$run_setup" != true ]]; then
    printf '  %s setup\n' "$cli_path"
  fi
  printf "  export PATH=\"%s/shims:\$PATH\"\n" "$ovm_home"
  printf '  ovm doctor\n'
fi
if [[ -n "$desktop_app_path" ]]; then
  printf '  open "%s"    # desktop app\n' "$desktop_app_path"
fi
