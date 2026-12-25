#!/usr/bin/env bash
#
# Install OpenVM from a GitHub release.
#
# Usage:
#   ./scripts/install.sh [--cli] [--desktop]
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
want_cli=false
want_desktop=false

usage() {
  cat <<'USAGE'
Usage: install.sh [--cli] [--desktop]

Install the prebuilt ovm CLI and/or the OVM Desktop app (macOS only) for
this machine from GitHub Releases. With no component flag, both are
installed.

Options:
  --cli       Install the ovm CLI
  --desktop   Install the OVM Desktop app (macOS only)

Environment:
  REPO        GitHub repository (default: hieudoanm/open.version.manager)
  RELEASE     Release tag to install (default: latest)
  INSTALL_DIR Installation directory (default: ~/.local/bin)
USAGE
}

log() { printf '==> %s\n' "$*"; }
warn() { printf 'warning: %s\n' "$*" >&2; }
die() { printf 'error: %s\n' "$*" >&2; exit 1; }

for arg in "$@"; do
  case "$arg" in
    --cli) want_cli=true ;;
    --desktop) want_desktop=true ;;
    -h | --help)
      usage
      exit 0
      ;;
    *)
      usage >&2
      exit 2
      ;;
  esac
done

if [[ "$want_cli" == false && "$want_desktop" == false ]]; then
  want_cli=true
  want_desktop=true
fi

if [[ "$want_desktop" == true && "$(uname -s)" != "Darwin" ]]; then
  if [[ "$want_cli" == true ]]; then
    warn "the desktop app is currently published for macOS only; skipping"
    want_desktop=false
  else
    die "the desktop app is currently published for macOS only"
  fi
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

if [[ "$want_cli" == true ]]; then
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
fi

if [[ "$RELEASE" == "latest" ]]; then
  base_url="https://github.com/${REPO}/releases/latest/download"
else
  base_url="https://github.com/${REPO}/releases/download/${RELEASE}"
fi

tmp_dir="$(mktemp -d "${TMPDIR:-/tmp}/ovm-install.XXXXXX")"
trap 'rm -rf "$tmp_dir"' EXIT

mkdir -p "$INSTALL_DIR"

# Download SHA256SUMS once; both components verify against it.
log "Installing OpenVM from ${REPO} (${RELEASE})"
curl -fsSL --connect-timeout 10 --max-time 300 --retry 3 \
  "${base_url}/SHA256SUMS" -o "${tmp_dir}/SHA256SUMS" \
  || die "failed to download SHA256SUMS for release ${RELEASE}"

download_verified() {
  local asset="$1" dest="$2"
  local expected actual
  expected="$(awk -v a="$asset" '$2 == a { print $1; exit }' "${tmp_dir}/SHA256SUMS")"
  [[ -n "$expected" ]] || return 1
  curl -fsSL --connect-timeout 10 --max-time 300 --retry 3 \
    "${base_url}/${asset}" -o "${tmp_dir}/${asset}" \
    || die "failed to download ${asset}"
  actual="$(sha256_file "${tmp_dir}/${asset}")"
  [[ "$actual" == "$expected" ]] || die "checksum mismatch for ${asset}"
  if ! install -m 0755 "${tmp_dir}/${asset}" "$dest" 2>/dev/null; then
    cp "${tmp_dir}/${asset}" "$dest"
    chmod 0755 "$dest"
  fi
}

cli_path=""
if [[ "$want_cli" == true ]]; then
  asset="ovm-${target}${ext}"
  cli_path="${INSTALL_DIR}/ovm${ext}"
  download_verified "$asset" "$cli_path" \
    || die "release checksums do not contain ${asset}"
  log "Installed ${cli_path}"
fi

if [[ "$want_desktop" == true ]]; then
  desktop_asset="ovm-desktop-${arch}-apple-darwin"
  desktop_path="${INSTALL_DIR}/ovm-desktop"
  if download_verified "$desktop_asset" "$desktop_path"; then
    log "Installed ${desktop_path} (desktop app)"
  elif [[ "$want_cli" == true ]]; then
    warn "release ${RELEASE} does not include the desktop app; skipping"
  else
    die "release ${RELEASE} does not include the desktop app"
  fi
fi

ovm_home="${OVM_HOME:-$HOME/.ovm}"
case ":$PATH:" in
  *":$INSTALL_DIR:"*) ;;
  *) warn "add ${INSTALL_DIR} to PATH: export PATH=\"${INSTALL_DIR}:\$PATH\"" ;;
esac

printf '\nNext steps:\n'
if [[ -n "$cli_path" ]]; then
  printf '  %s setup\n' "$cli_path"
  printf "  export PATH=\"%s/shims:\$PATH\"\n" "$ovm_home"
  printf '  ovm doctor\n'
fi
if [[ "$want_desktop" == true ]]; then
  printf '  ovm-desktop    # desktop app\n'
fi
