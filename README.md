# open.version.manager

**OpenVM** — a dev tool and runtime version manager written in Rust. Install,
pin and switch versions of Node.js, Python, Go, Rust and other developer tools
from a single fast CLI.

- Landing site: <https://hieudoanm.github.io/open.version.manager/>
- License: MIT

## What it does

- `ovm install node@22 python@3.13` — install tool versions from builtin or
  custom TOML plugins
- `ovm use node@22` / `ovm use --path node@22` — set global defaults or pin
  per-project in `.ovm.toml` (or `.tool-versions`)
- Shims on PATH dispatch every tool invocation to the resolved version — project
  pin beats user default, no shell rc edits
- `ovm lock` writes `ovm.lock` for reproducible installs
- Single static binary for macOS, Linux and Windows

## Repository layout

```text
open.version.manager/
├── crates/
│   ├── ovm-core/      # library: config, plugin registry, resolution, lockfile
│   └── ovm/           # `ovm` binary + library (clap CLI, shim dispatch)
├── packages/
│   └── landing/       # Next.js static-export site → GitHub Pages
├── assets/            # branding SVG sources + generated PNGs
├── docs/              # numbered product/engineering spec series
└── .github/workflows/ # CI: Rust gate, landing build/deploy, release
```

## Quick start

```sh
cargo install --path crates/ovm --bin ovm   # or use a release binary
export PATH="$HOME/.ovm/shims:$PATH"        # once, in your shell profile

ovm doctor
ovm install node@22
ovm use node@22
node --version                              # via shim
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
