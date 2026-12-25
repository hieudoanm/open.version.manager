# AGENTS.md — crates/ovm-core

Core library for OVM — dev tool and runtime version manager. Pure Rust, no I/O
beyond filesystem config/state under `$OVM_HOME`/`~/.ovm`. Root `AGENTS.md`
conventions apply.

## Structure

- `src/version.rs` — `Version` type: parsing (`v`-prefix tolerant, pre-release
  suffixes), numeric ordering, and `satisfies()` requirement matching (`22` =
  release line, `>=`, `~`, exact).
- `src/paths.rs` — `OpenVmPaths`: `$OVM_HOME` override else `~/.ovm`; derives
  `config.toml`, `installs/<tool>/<version>/bin`, `shims/`, `plugins/`,
  `ovm.lock` locations.
- `src/config.rs` — `UserConfig` (`config.toml` `[tools]` table),
  `ProjectConfig` (`.ovm.toml` `[tools]`, asdf-compatible `.tool-versions`, and
  runtime files such as `.nvmrc`/`.python-version`; nearest ancestor wins).
- `src/plugin.rs` — `Registry`: builtin plugins (node, python, go, rust, java,
  kotlin, swift, bun, deno, ruby) + custom `plugins/*.toml`; `PluginKind` =
  Download/Source/System. Registry presence is metadata only — `ovm-cli` decides
  which builtins have real installers.
- `src/resolve.rs` — `resolve()`: project pin → user default →
  `ResolveError::Unpinned`; picks the highest satisfying installed version.
- `src/lockfile.rs` — `ovm.lock` TOML: tool → exact version plus optional
  checksum/url provenance consumed by `ovm sync`.

## Commands

```bash
cargo test -p ovm-core
cargo clippy -p ovm-core --all-targets -- -D warnings
cargo fmt -p ovm-core -- --check
```

## Rules

- Resolution semantics are the contract — project beats user; bare versions
  match the release line. Any change needs a test in the same file.
- Keep the crate dependency-light and side-effect-free apart from the documented
  config/state paths; no network access in this crate.
- `Version` ordering must stay numeric-per-component and deterministic — no
  string comparison of versions.

## Validation

`cargo test -p ovm-core` + clippy `-D warnings` + fmt clean.
