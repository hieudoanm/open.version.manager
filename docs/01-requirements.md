# 01 — Requirements

## Functional

- FR-1 Install a tool version: `ovm install <tool>@<version>…`
- FR-2 Set versions: `ovm use <tool>@<version>` (global) and `ovm use --path`
  (project `.ovm.toml`)
- FR-3 Resolve active version per directory: project pin → user default → error
- FR-4 Shim dispatch: executables on PATH resolve and exec the pinned install's
  real binary
- FR-5 List/inspect: `ovm list`, `ovm current`, `ovm which`
- FR-6 Lockfile: `ovm lock` writes `ovm.lock` with versions + checksums
- FR-7 Plugin registry: builtin plugins + `~/.ovm/plugins/*.toml` custom plugins
  (download / source / system kinds)
- FR-8 State root override: `$OVM_HOME` for tests and portable setups
- FR-9 Lifecycle management: `ovm outdated`, `ovm upgrade` and safe-by-default
  `ovm prune`
- FR-10 Locked sync: `ovm sync` installs exact `ovm.lock` versions and fails on
  locked checksum/source provenance mismatch
- FR-11 Machine-readable `--json` output for inventory, remote versions,
  resolution, diagnostics, outdated state, plugins and benchmarks
- FR-12 Interactive TUI with installed/remote browsing, search/filtering,
  confirmed bulk uninstalls, operation progress/cancellation and doctor state
- FR-13 Rust component management (`rustfmt`, `clippy`, `rust-src`,
  `rust-analyzer`) through the OVM-local rustup installation
- FR-14 Mirror/offline operation for direct archive downloads, explicit
  checksum-verified self-update, shim benchmark and stdio MCP integration
- FR-15 Verified staging installation with rollback recovery for interrupted
  or failed replacements
- FR-16 Cache inspection, checksum verification, cleaning and pruning commands
- FR-17 Exact Java update resolution and dated Rust nightly toolchain support
- FR-18 Windows user-PATH backup/apply/restore workflow and release targets
  for Linux ARM64/musl and Windows ARM64
- FR-19 Installation verification with error/warning severity and repair of
  shims, staging residue, interrupted backups and corrupt cache artifacts
- FR-20 Read-only migration reporting for nvm, pyenv, asdf and mise
- FR-21 Runtime variants: Python free-threaded builds and Java JRE/JDK image
  types install side by side as `+<variant>` version suffixes
- FR-22 `ovm shell` subshells and `ovm exec` one-off commands with explicit
  versions; byte-level download progress in CLI, TUI and desktop
- FR-23 Remote metadata (release dates, LTS labels, accurate prerelease
  flags), TUI dry-run install confirmation and the desktop operation queue
- FR-24 Composite GitHub Action for CI setup from release binaries and
  lockfile sync

## Non-functional

- NFR-1 Single CLI binary for resolution/dispatch; installers may use platform
  `curl`/`tar` and runtime-specific bootstrappers such as rustup/ruby-build
- NFR-2 Resolution must be fast (<10ms cached) and deterministic
- NFR-3 No network access during resolution or shim dispatch
- NFR-4 Runtime state stays inside `$OVM_HOME`/`~/.ovm`; project commands may
  write `.ovm.toml`/`ovm.lock`, and explicit `self-update` replaces the CLI
  binary after verification
- NFR-5 Cross-platform CLI: macOS and Linux fully supported; Windows uses
  copied `.exe` shims and initial runtime/archive support. Windows x64/ARM64
  smoke and manually dispatched runtime matrices provide real-host validation,
  but support remains experimental.
- NFR-6 MIT licensed, Conventional Commits, CI green on master

## Constraints

- Rust 2024 edition, rust-version 1.89
- pnpm 12 + Node 26 for the landing; static export only
