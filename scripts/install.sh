#!/usr/bin/env bash
#
# Install OpenVM from a GitHub release.
#
# Usage:
#   ./scripts/install.sh
#   curl -fsSL https://raw.githubusercontent.com/hieudoanm/open.version.manager/master/scripts/install.sh | bash
#
# Environment:
#   REPO        GitHub repository (default: hieudoanm/open.version.manager)
#   RELEASE     Release tag to install (default: latest)
#   INSTALL_DIR Installation directory (default: ~/.local/bin)

set -euo pipefail

REPO="${REPO:-hieudoanm/open.version.manager}"
RELEASE="${RELEASE:-latest}"
INSTALL_DIR="${INSTALL_DIR:-$HOME/.local/bin}"

usage() {
  cat <<'USAGE'
Usage: install.sh

Install the prebuilt ovm binary for this machine from GitHub Releases.

Environment:
  REPO        GitHub repository (default: hieudoanm/open.version.manager)
  RELEASE     Release tag to install (default: latest)
  INSTALL_DIR Installation directory (default: ~/.local/bin)
USAGE
}

log() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

if [[ "${1:-}" == "-h" || "${1:-}" == "--help" ]]; then
  usage
  exit 0
fi
if [[ $# -gt 0 ]]; then
  usage >&2
  exit 2
fi

command -v curl >/dev/null 2>&1 || die "curl is required"
command -v awk >/dev/null 2>&1 || die "awk is required"

sha256_file() {
  if command -v sha256sum >/dev/null 2>&1; then
    sha256sum "$1" | awk '{print $1}'
  elif command -v shasum >/dev/null 2>&1; then
    shasum -a 256 "$1" | awk '{print $1}'
  else
    die "sha256sum or shasum is required to verify the download"
  fi
}

kernel="$(uname -s)"
machine="$(uname -m)"

case "$machine" in
  x86_64 | amd64) arch="x86_64" ;;
  arm64 | aarch64) arch="aarch64" ;;
  *) die "unsupported architecture: $machine" ;;
esac

ext=""
case "$kernel" in
  Linux)
    [[ "$arch" == "x86_64" ]] || die "linux aarch64 release binaries are not published yet"
    target="x86_64-unknown-linux-gnu"
    ;;
  Darwin)
    target="${arch}-apple-darwin"
    ;;
  MINGW* | MSYS* | CYGWIN* | Windows*)
    [[ "$arch" == "x86_64" ]] || die "windows aarch64 release binaries are not published yet"
    target="x86_64-pc-windows-msvc"
    ext=".exe"
    ;;
  *) die "unsupported operating system: $kernel" ;;
esac

asset="ovm-${target}${ext}"
binary_name="ovm${ext}"
target_path="${INSTALL_DIR}/${binary_name}"

if [[ "$RELEASE" == "latest" ]]; then
  base_url="https://github.com/${REPO}/releases/latest/download"
else
  base_url="https://github.com/${REPO}/releases/download/${RELEASE}"
fi

tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/ovm-install.XXXXXX")"
trap 'rm -rf "$tmp_dir"' EXIT

log "Installing OpenVM from ${REPO} (${RELEASE}) for ${target}"
curl -fsSL --connect-timeout 10 --max-time 300 --retry 3 \
  "${base_url}/SHA256SUMS" -o "${tmp_dir}/SHA256SUMS" \
  || die "failed to download SHA256SUMS for release ${RELEASE}"
curl -fsSL --connect-timeout 10 --max-time 300 --retry 3 \
  "${base_url}/${asset}" -o "${tmp_dir}/${asset}" \
  || die "failed to download ${asset}"

expected="$(awk -v asset="$asset" '$2 == asset { print $1; exit }' "${tmp_dir}/SHA256SUMS")"
[[ -n "$expected" ]] || die "release checksums do not contain ${asset}"
actual="$(sha256_file "${tmp_dir}/${asset}")"
[[ "$actual" == "$expected" ]] || die "checksum mismatch for ${asset}"
log "Checksum verified"

mkdir -p "$INSTALL_DIR"
if ! install -m 0755 "${tmp_dir}/${asset}" "$target_path" 2>/dev/null; then
  cp "${tmp_dir}/${asset}" "$target_path"
  chmod 0755 "$target_path"
fi

log "Installed ${target_path}"

ovm_home="${OVM_HOME:-$HOME/.ovm}"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) warn "add ${INSTALL_DIR} to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

printf '\nNext steps:\n'
printf '  %s setup\n' "$target_path"
printf "  export PATH=\"%s/shims:\$PATH\"\n" "$ovm_home"
printf '  ovm doctor\n'
