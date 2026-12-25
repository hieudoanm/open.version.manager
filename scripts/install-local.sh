#!/usr/bin/env bash
#
# Build OpenVM from this checkout and install it locally.
#
# Usage:
#   ./scripts/install-local.sh [--setup]
#
# Environment:
#   INSTALL_DIR Installation directory (default: ~/.local/bin)

set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"
run_setup=false

usage() {
  cat <<'USAGE'
Usage: install-local.sh [--setup]

Build the ovm CLI from this checkout and install it locally.

Options:
  --setup     Run `ovm setup` after installation to create runtime shims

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

command -v cargo >/dev/null 2>&1 || die "cargo is required; install Rust from https://rustup.rs"

log "Building ovm from ${ROOT}"
cargo build --manifest-path "${ROOT}/Cargo.toml" --release --locked --package ovm-cli

binary="${ROOT}/target/release/ovm"
binary_name="ovm"
if [[ -f "${binary}.exe" ]]; then
  binary="${binary}.exe"
  binary_name="ovm.exe"
fi
[[ -f "$binary" ]] || die "build did not produce ${binary}"

mkdir -p "$INSTALL_DIR"
target_path="${INSTALL_DIR}/${binary_name}"
if ! install -m 0755 "$binary" "$target_path" 2>/dev/null; then
  cp "$binary" "$target_path"
  chmod 0755 "$target_path"
fi

log "Installed ${target_path}"

if [[ "$run_setup" == true ]]; then
  log "Creating runtime shims"
  "$target_path" setup
fi

ovm_home="${OVM_HOME:-$HOME/.ovm}"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) warn "add ${INSTALL_DIR} to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

printf '\nNext steps:\n'
if [[ "$run_setup" != true ]]; then
  printf '  %s setup\n' "$target_path"
fi
printf "  export PATH=\"%s/shims:\$PATH\"\n" "$ovm_home"
printf '  ovm doctor\n'
