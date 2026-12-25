# open.version.manager

**OpenVM** — a dev tool and runtime version manager written in Rust. Install,
pin and switch versions of Node.js, Python, Go, Rust and other developer tools
from a single fast CLI.

- Landing site: <https://hieudoanm.github.io/open.version.manager/>
- License: MIT

## What it does

- `ovm install node@22 python@3.13` — install checksum-verified Node.js,
  Python 3, Go, Rust, Java, Kotlin, Bun, Deno and Ruby toolchains through
  verified staging directories with rollback recovery (Swift is registered but
  delegates to swiftly); Node installs include Corepack-backed `pnpm` and
  `yarn` shims
- `ovm use node@22` / `ovm use --path node@22` — set global defaults or pin
  per-project in `.ovm.toml`; `.tool-versions` and runtime version files are
  also read
- Shims on PATH dispatch every tool invocation to the resolved version — project
  pin beats user default, no shell rc edits
- `ovm outdated`, `ovm upgrade` and `ovm prune` manage version lifecycles;
  installs and upgrades can run independent jobs in parallel
- `ovm lock` records versions plus checksum/source provenance when available;
  `ovm sync` installs exact locked versions and fails on provenance mismatch
- `ovm cache list|verify|clean|prune` inspects, validates and reclaims the
  download cache while preserving Corepack package-manager state
- `ovm verify` checks executables, provenance and cached checksums per install;
  `ovm repair` recreates shims, cleans interrupted staging/backup directories,
  recovers interrupted installs and removes corrupt cache artifacts
- `ovm migrate nvm|pyenv|asdf|mise` produces a read-only migration report:
  versions installed elsewhere, shell hooks that shadow ovm shims and the
  equivalent ovm commands
- `ovm shell node@22` opens a subshell with explicit versions first on PATH;
  `ovm exec node@22 --version` runs a single command
- Runtime variants install side by side: Python free-threaded builds
  (`python@3.13+freethreaded`) and Java JRE/JDK image types (`java@21.0.5+jre`)
- `ovm list --json`, `ovm doctor --json` and related commands provide
  machine-readable output for scripts and editors
- `ovm tui` opens a ratatui terminal UI with metadata-annotated remote-version
  browsing (release dates, LTS labels, accurate prerelease flags), dry-run
  install confirmation, byte-level download progress, marked bulk uninstalls,
  cooperative cancellation and a doctor view; OVM Desktop shows the same
  operations in a visible queue with cancellation and completion history
- `ovm component add rustfmt clippy` manages Rust toolchain components through
  the OVM-local rustup installation
- `ovm mcp` exposes inventory, resolution, install, sync, outdated and doctor
  operations to Model Context Protocol clients
- `OVM_MIRROR` and `OVM_OFFLINE=1` support mirrored and cache-only direct-archive operation after metadata and artifacts are warmed;
  `ovm self-update` installs checksum-verified release binaries and retains the
  previous binary for rollback
- `ovm bench` measures shim resolution latency against the sub-10ms target
- Single static CLI binary for macOS x64/ARM64, Linux x64/ARM64 (glibc and
  musl) and Windows x64/ARM64. Windows runtime installation support is
  initial/experimental; OVM Desktop is packaged as a macOS `.app` distributed
  in per-architecture DMGs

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
ovm outdated
ovm upgrade node 22 --dry-run
ovm lock && ovm sync --dry-run
ovm bench node
```

Useful operational commands:

```sh
ovm list --json
ovm doctor --json
ovm cache list --json
ovm cache verify
ovm cache prune --dry-run
ovm component add rustfmt clippy --toolchain stable
ovm uninstall node@20.18.1 python@3.11.9   # bulk removal
ovm prune --dry-run                        # review before `--yes`
ovm mcp                                    # stdio MCP server for agents/IDEs
OVM_OFFLINE=1 ovm sync                     # cache-only direct-archive installs
OVM_MIRROR=https://mirror.example ovm install node 22
ovm self-update                            # explicit, checksum-verified update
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

## GitHub Action

```yaml
- uses: hieudoanm/open.version.manager@master
  with:
    lockfile: ovm.lock
```

The composite action installs the ovm CLI from release binaries, creates
shims, prepends them to `PATH` for later steps and runs `ovm sync` when the
lockfile exists; extra `tool@version` specs can be installed with the
`install` input.
