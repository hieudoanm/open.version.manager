#!/usr/bin/env bash
# Convert every SVG under assets/**/svg/ to a sibling PNG under assets/**/png/.
set -euo pipefail

ASSETS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
command -v rsvg-convert >/dev/null 2>&1 || {
  echo "rsvg-convert is required; install librsvg" >&2
  exit 1
}

status=0
count=0
while IFS= read -r -d '' svg; do
  png="$(dirname "$svg" | sed 's|/svg$|/png|')/$(basename "${svg%.svg}").png"
  mkdir -p "$(dirname "$png")"
  if rsvg-convert -o "$png" "$svg"; then
    echo "converted $svg -> $png"
  else
    status=1
  fi
  count=$((count + 1))
done < <(find "$ASSETS_DIR" -type f -path '*/svg/*.svg' -print0)

if [ "$count" -eq 0 ]; then
  echo "no svg files found under $ASSETS_DIR/*/svg" >&2
fi
exit "$status"
