# crates

Rust workspace for **OpenVM** — the dev tool and runtime version manager.

| Crate       | Package    | Contents                                                             |
| ----------- | ---------- | -------------------------------------------------------------------- |
| `ovm-core/` | `ovm-core` | Core library: versions, paths, config, plugins, resolution, lockfile |
| `ovm-cli/`  | `ovm-cli`  | `ovm` binary + library: CLI, installers, shims, TUI, reports and MCP |

## Commands

```bash
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
cargo run -p ovm-cli -- --help
cargo install --path crates/ovm-cli --bin ovm
```

## Conventions

- Edition 2024, `rust-version` 1.89; dependency versions pinned with `=` in the
  root `Cargo.toml`.
- `ovm-core` stays framework-free and does no network I/O; `ovm-cli` is the only
  crate that touches the process environment (`OVM_HOME`, cwd, argv).
- Resolution semantics (project → user → highest satisfying) are the product
  contract — changes need tests.

Per-crate details live in each crate's `README.md`/`AGENTS.md`.
