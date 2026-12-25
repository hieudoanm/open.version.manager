# open.version.manager

**OpenVM** — a dev tool and runtime version manager written in Rust. Install,
pin and switch versions of Node.js, Python, Go, Rust and other developer tools
from a single fast CLI.

- Landing site: <https://hieudoanm.github.io/open.version.manager/>
- License: MIT

## What it does

- `ovm install node@22 python@3.13` — install checksum-verified Node.js,
  Python 3, Go, Rust, Java, Kotlin, Bun, Deno and Ruby toolchains (Swift is
  registered but delegates to swiftly); Node installs include Corepack-backed
  `pnpm` and `yarn` shims
- `ovm use node@22` / `ovm use --path node@22` — set global defaults or pin
  per-project in `.ovm.toml` (or `.tool-versions`)
- Shims on PATH dispatch every tool invocation to the resolved version — project
  pin beats user default, no shell rc edits
- `ovm lock` writes `ovm.lock` for reproducible installs
- `ovm tui` opens a ratatui terminal UI for browsing, installing, pinning and
  removing tool versions
- Single static CLI binary for macOS, Linux and Windows; OVM Desktop is
  packaged as a macOS `.app` distributed in per-architecture DMGs

## Repository layout

```text
open.version.manager/
├── crates/
│   ├── ovm-core/      # library: config, plugin registry, resolution, lockfile
│   └── ovm-cli/       # `ovm` binary + library (clap CLI, shim dispatch)
├── packages/
│   ├── apps/desktop/rune/ # OVM Desktop native console (`ovm-desktop`)
│   └── landing/           # Next.js static-export site → GitHub Pages
├── assets/            # branding SVG sources + generated PNGs
├── docs/              # numbered product/engineering spec series
└── .github/workflows/ # CI: CLI, desktop, landing build/deploy, release
```

## Quick start

```sh
cargo install --path crates/ovm-cli --bin ovm   # or use a release binary
export PATH="$HOME/.ovm/shims:$PATH"        # once, in your shell profile

ovm setup                                   # create shims; add the printed PATH line once
ovm doctor
ovm tui                                     # optional interactive UI
ovm install node 22                         # node@22 also works
ovm use node 22
ovm alias node default 22                   # optional nvm-style default
node --version                              # via shim

ovm install go 1.23 python 3.12 rust stable
```

## Commands

```bash
# Rust workspace
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check

# JS workspace (landing)
pnpm install
pnpm typecheck && pnpm lint && pnpm test && pnpm build

# Everything
make check
```

See `AGENTS.md` for agent conventions and `docs/` for the full specification.
