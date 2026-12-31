# AGENTS.md — crates/ovm-cli

`ovm-cli` package — the OpenVM CLI (`ovm` binary + `ovm_cli` library). Root
`AGENTS.md` conventions apply.

## Structure

- `src/lib.rs` — `ovm_cli` library: `Cli`/`Commands` clap definitions and all
  command implementations (`setup`, `install`, `use`, `uninstall`, `alias`, `unalias`,
  `list`, `ls-remote`, `outdated`, `upgrade`, `prune`, `cache`, `sync`, `component`,
  `bench`, `mcp`, `self-update`, `current`, `lock`, `which`, `plugins`,
  `doctor`, `tui`, plus hidden `shim` plumbing). `parse_spec()` splits `tool@version`; alternating
  `tool version` pairs are accepted for nvm-compatible invocations.
- `src/fetch.rs` — runtime installers and network/archive behavior. Builtins:
  Node.js (`nodejs.org`), Go (`go.dev`/`dl.google.com`), Python 3
  (`python-build-standalone`), Rust (an OVM-local rustup bootstrap), Java
  (Adoptium), Kotlin (JetBrains release archives), Gradle
  (services.gradle.org), Android SDK/NDK (Google repository index), dotnet
  SDK (Microsoft release-metadata index), Bun and Deno (GitHub
  release binaries) and Ruby (`ruby-build` source compile via
  `RUBY_BUILD_DEFINITIONS`). Swift is registered but refuses install — toolchains
  belong to swiftly. Archives
  are extracted into hidden staging siblings of `installs/<tool>/<version>`,
  SHA-256-verified where the upstream publishes a digest, checked for expected
  executables and then activated with rollback preservation. Successful installs write
  `.ovm-provenance.toml`; `OVM_MIRROR` rewrites download origins and
  `OVM_OFFLINE=1` reuses warmed metadata/artifact caches for direct archive
  runtimes while failing closed otherwise. Downloads report byte-level progress
  (with totals probed through a content-length HEAD request) and extractions
  report zip entry counts or tar elapsed time through the shared progress
  handler; plain CLI invocations print progress to stderr while the TUI and
  desktop register their own handlers. This module also owns shim creation
  and process execution, including rustup dispatch, Python `python`/`pip`
  fallbacks and Corepack-backed Node `pnpm`/`yarn` execution.
- `src/cache.rs` — cache listing, checksum verification, clean/prune planning
  and deletion helpers. Corepack cache state is intentionally preserved.
- `src/report.rs` — shared inventory, doctor and outdated data structures used
  by human output, `--json`, the TUI, desktop and MCP.
- `src/mcp.rs` — stdio MCP server with `Content-Length` framing and
  inventory/current/install/sync/outdated/doctor tools.
- `src/verify.rs` — `ovm verify`/`ovm repair`: executable/provenance/checksum
  verification with error/warning severity, staging/backup cleanup, corrupt
  cache removal and shim recovery. `src/migrate.rs` — read-only migration
  reporting for nvm/pyenv/asdf/mise (never modifies anything).
- `src/tui/` — ratatui terminal UI behind the default `tui` feature: pure
  snapshot/state in `model.rs`, key handling in `input.rs`, rendering in
  `render.rs`, terminal lifecycle, remote browsing/filtering, marked bulk
  uninstalls, operation progress/cancellation and doctor display in `mod.rs`.
  Embedders such as the desktop app use `default-features = false`.
- `src/main.rs` — thin `ovm` binary: argv[0] stem matching a plugin executable
  re-dispatches to `ovm shim <tool>` before clap parsing.

## Commands

```bash
cargo run -p ovm-cli -- --help
cargo test -p ovm-cli
cargo clippy -p ovm-cli --all-targets -- -D warnings
```

## Rules

- `main.rs` stays a thin shim dispatcher — no command logic there; all behavior
  lives in `lib.rs`/`fetch.rs`/`ovm-core` so it stays testable.
- Shim dispatch must treat every argv[0] whose stem is a known tool as a
  runtime invocation. Never inspect argv[1] as an `ovm` subcommand there:
  `npm install` and similar runtime arguments must reach the tool unchanged.
- User-facing strings use `ovm` (binary) / `OpenVM` (product); paths use
  `$OVM_HOME`/`~/.ovm`, config `.ovm.toml`, lock `ovm.lock`.
- Network I/O belongs in `src/fetch.rs` (the CLI crate), never in `ovm-core`.
  Prefer upstream checksums/signatures and fail closed on checksum or locked
  provenance mismatch.
- Windows support is initial/experimental: keep target/archive/shim/PATH
  behavior compiling for `x86_64-pc-windows-msvc` and
  `aarch64-pc-windows-msvc`, but document runtime-layout limitations rather
  than claiming full parity. Linux musl and ARM64 targets should keep
  type-checking where upstream makes cross-checking possible.
- Keep both spec forms working: `ovm install node@22` and `ovm install node 22`.

## Validation

`cargo test -p ovm-cli` + clippy `-D warnings` + fmt clean; manual smoke:
`OVM_HOME=/tmp/ovm cargo run -p ovm-cli -- doctor`.
