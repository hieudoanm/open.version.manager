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

## Non-functional

- NFR-1 Single static binary; no runtime dependencies
- NFR-2 Resolution must be fast (<10ms cached) and deterministic
- NFR-3 No network access during resolution or shim dispatch
- NFR-4 No writes outside `$OVM_HOME`/`~/.ovm` and the project config file
- NFR-5 Cross-platform: macOS, Linux, Windows (shim = small launcher binary or
  argv[0] dispatch)
- NFR-6 MIT licensed, Conventional Commits, CI green on master

## Constraints

- Rust 2024 edition, rust-version 1.89
- pnpm 12 + Node 26 for the landing; static export only
