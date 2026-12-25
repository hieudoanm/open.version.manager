# ovm-cli

The **OVM** command-line interface — a dev tool and runtime version manager.
`src/lib.rs` implements the command surface over `ovm-core`; `src/fetch.rs`
contains runtime downloaders, staged installation/rollback, provenance, shim
creation and execution; `src/cache.rs` implements cache inspection,
verification, cleaning and pruning; `src/verify.rs` implements installation
verification and repair; `src/migrate.rs` implements read-only migration
reporting for nvm, pyenv, asdf and mise; `src/report.rs` contains shared
machine-readable inventory/diagnostics; `src/mcp.rs` implements the stdio MCP
server; `src/tui/` implements the ratatui UI. `src/main.rs` is a thin binary
that handles shim dispatch (when the
executable name matches a tool like `node`, argv is rewritten to
`ovm shim node …`).

## Commands

```bash
ovm setup                         # create shims and print PATH setup
ovm setup --apply-path            # Windows: backup + prepend user PATH
ovm setup --restore-path          # Windows: restore saved user PATH
ovm install node@22 python@3.13   # or: ovm install node 22 python 3.13
ovm install python@3.13+freethreaded  # free-threaded ABI variant
ovm install java@21.0.5+jre       # JRE image instead of the default JDK
ovm install go 1.23 rust stable   # independent installs run in parallel
ovm use node 22 [--path]          # global default or project pin (.ovm.toml)
ovm uninstall node 22             # multiple specs are accepted
ovm alias node default 22         # nvm-style aliases
ovm unalias node default
ovm list [--json]                 # resolved + installed versions per tool
ovm ls-remote node [--json]       # remote versions
ovm outdated [tools…] [--json]    # compatible updates
ovm upgrade node 22 [--dry-run]   # or: ovm upgrade --all
ovm prune --dry-run               # destructive only with --yes
ovm verify --all [--json]         # check executables/provenance/checksums
ovm repair [--json]               # fix shims, staging residue, corrupt cache
ovm migrate nvm [--json]          # read-only nvm/pyenv/asdf/mise report
ovm shell node@22                 # subshell with explicit versions on PATH
ovm exec node@22 --version        # run one command with an explicit version
ovm cache list [--json]           # inspect artifact/metadata cache
ovm cache verify [--json]         # verify checksum-backed cached artifacts
ovm cache prune --dry-run         # destructive only with --yes
ovm cache clean --dry-run         # destructive only with --yes
ovm lock [tools…]                 # write ovm.lock with available provenance
ovm sync [--dry-run]              # install exact locked versions
ovm component add rustfmt clippy  # manage Rust components
ovm current node [--json]         # resolved version
ovm which node [--json]           # path to the resolved binary
ovm plugins [--json]              # list registry plugins
ovm doctor [--json]               # diagnose paths and shim PATH setup
ovm bench node [--json]           # shim resolution latency
ovm mcp                           # stdio MCP server
ovm self-update                   # checksum-verified CLI update
ovm tui                           # interactive ratatui UI (alias: ui)
```

Project pins are read from `.ovm.toml`, `.tool-versions`, `.nvmrc`,
`.node-version`, `.python-version`, `.go-version`, `.rust-toolchain` and
`rust-toolchain.toml`. Node installations expose `pnpm` and `yarn` through
Corepack; Corepack honors each project's `packageManager` field and stores its
cache under `$OVM_HOME/cache/corepack` unless `COREPACK_HOME` is already set.
Hidden plumbing: `ovm shim <tool> [args…]`.

`OVM_MIRROR` rewrites download origins while preserving paths, and
`OVM_OFFLINE=1` forbids uncached metadata/archive downloads. Windows runtime
support is initial and experimental. Linux musl, Linux ARM64 and Windows ARM64
release/runtime target behavior is documented in `docs/02-features.md`.

## Build

```bash
cargo build -p ovm-cli             # target/debug/ovm
cargo install --path crates/ovm-cli --bin ovm
```

See `AGENTS.md` for conventions.
