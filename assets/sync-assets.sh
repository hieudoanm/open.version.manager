#!/usr/bin/env bash
# Sync canonical branding assets into packages/landing/public/.
set -euo pipefail

REPO_ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
BRANDING_SVG="$REPO_ROOT/assets/branding/svg"
PUBLIC_DIR="$REPO_ROOT/packages/landing/public"

[ -d "$PUBLIC_DIR" ] || mkdir -p "$PUBLIC_DIR"
command -v rsvg-convert >/dev/null 2>&1 || {
  echo "rsvg-convert is required; install librsvg" >&2
  exit 1
}

cp "$BRANDING_SVG/logo.svg" "$PUBLIC_DIR/logo.svg"
cp "$BRANDING_SVG/favicon.svg" "$PUBLIC_DIR/favicon.svg"
rsvg-convert -w 1200 -h 630 -o "$PUBLIC_DIR/og.png" "$BRANDING_SVG/og.svg"
rsvg-convert -w 180 -h 180 -o "$PUBLIC_DIR/apple-touch-icon.png" "$BRANDING_SVG/square.svg"
rsvg-convert -w 192 -h 192 -o "$PUBLIC_DIR/icon-192.png" "$BRANDING_SVG/square.svg"
rsvg-convert -w 512 -h 512 -o "$PUBLIC_DIR/icon-512.png" "$BRANDING_SVG/square.svg"

if command -v magick >/dev/null 2>&1; then
  magick -background none "$PUBLIC_DIR/logo.svg" \
    \( -clone 0 -resize 16x16 \) \
    \( -clone 0 -resize 32x32 \) \
    \( -clone 0 -resize 48x48 \) \
    \( -clone 0 -resize 256x256 \) \
    -delete 0 "$PUBLIC_DIR/favicon.ico"
fi

echo "synced branding assets into $PUBLIC_DIR"
