#!/usr/bin/env bash
#
# Regenerate the README demo GIFs (ovm-cli.gif, ovm-tui.gif).
#
# Requires: vhs, ttyd, ffmpeg and a built target/debug/ovm. Stages a fabricated
# OVM_HOME under /tmp/ovm-demo so the demos show a rich inventory without
# touching real user state; the node install in cli.tape is a real download.
#
#   .github/assets/record.sh

set -euo pipefail

ROOT=/tmp/ovm-demo
REPO_ROOT="$(cd "$(dirname "$0")/../.." && pwd)"

cargo build --manifest-path "$REPO_ROOT/Cargo.toml" -p ovm-cli

rm -rf "$ROOT"
mkdir -p "$ROOT/home/installs" "$ROOT/proj" "$ROOT/bin"
cp "$REPO_ROOT/target/debug/ovm" "$ROOT/bin/ovm"

mk() {
  tool=$1; version=$2; shift 2
  dir="$ROOT/home/installs/$tool/$version/bin"
  mkdir -p "$dir"
  for exe in "$@"; do
    printf '#!/bin/sh\necho stub\n' > "$dir/$exe"
    chmod +x "$dir/$exe"
  done
}

mk python 3.15.3 python3 python pip3 pip
mk python 3.13.1 python3 python pip3 pip
mk go 1.27.5 go gofmt
mk rust 1.101.0 cargo rustc rustup
mk java 21.0.5 java javac
mk kotlin 2.1.21 kotlin kotlinc
mk bun 1.5.0 bun bunx
mk deno 2.9.10 deno

cat > "$ROOT/home/config.toml" <<'TOML'
[tools]
python = "3.15.3"
go = "1.27.5"
rust = "1.101.0"
kotlin = "2.1.21"
deno = "2.9.10"

[aliases]
TOML

cat > "$ROOT/proj/.ovm.toml" <<'TOML'
[tools]
java = "21.0.5"
bun = "1.5.0"
TOML

OVM_HOME="$ROOT/home" "$ROOT/bin/ovm" setup >/dev/null

here="$(cd "$(dirname "$0")" && pwd)"
cd "$here"
vhs cli.tape
vhs tui.tape
echo "wrote $here/ovm-cli.gif and $here/ovm-tui.gif"
