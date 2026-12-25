#!/usr/bin/env bash
#
# Build OpenVM from this checkout and install it locally.
#
# Usage:
#   ./scripts/install-local.sh [--setup] [--cli] [--desktop]
#
# Environment:
#   INSTALL_DIR Installation directory (default: ~/.local/bin)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
run_setup=false
want_cli=false
want_desktop=false

usage() {
  cat <<'USAGE'
Usage: install-local.sh [--setup] [--cli] [--desktop]

Build the ovm CLI and/or the OVM Desktop app from this checkout and install
them locally. With no component flag, both are installed.

Options:
  --setup     Run `ovm setup` after installation to create runtime shims
  --cli       Install the ovm CLI
  --desktop   Install the OVM Desktop app

Environment:
  INSTALL_DIR Installation directory (default: ~/.local/bin)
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

if [[ "$want_desktop" == true ]]; then
  desktop_manifest="${ROOT}/packages/apps/desktop/rune/Cargo.toml"
  [[ -f "$desktop_manifest" ]] || die "desktop app not found at ${desktop_manifest}"
  log "Building OVM Desktop app"
  cargo build --manifest-path "$desktop_manifest" --release --locked
  desktop_binary="${ROOT}/packages/apps/desktop/rune/target/release/ovm-desktop"
  if [[ -f "${desktop_binary}.exe" ]]; then
    desktop_binary="${desktop_binary}.exe"
  fi
  [[ -f "$desktop_binary" ]] || die "desktop build did not produce ${desktop_binary}"
  desktop_name="$(basename "$desktop_binary")"
  desktop_path="${INSTALL_DIR}/${desktop_name}"
  if ! install -m 0755 "$desktop_binary" "$desktop_path" 2>/dev/null; then
    cp "$desktop_binary" "$desktop_path"
    chmod 0755 "$desktop_path"
  fi
  log "Installed ${desktop_path}"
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
if [[ "$want_desktop" == true ]]; then
  printf '  ovm-desktop    # desktop app\n'
fi
