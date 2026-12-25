# AGENTS.md — packages/apps/desktop/rune

Native Rust/Rune desktop console for OpenVM. Package and binary
`ovm-desktop`; display name `OVM Desktop`. No webview — tool list, version
requirements, install/uninstall and project/user pinning are rendered by Rune +
rune-kit over `ovm-core`.

## Commands

```bash
cargo run                 # the app (OVM_MOCK=1 for canned data)
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 e2e/capture.py   # headless screenshots (debug binary)
```

## Structure

- `src/main.rs` — thin `AppSpec` entry; `App::handle()` feeds `State::new`.
- `src/state.rs` — `State`: snapshot, selection, `req` TextEdit, remote
  versions, busy/status, `ThemeMode` (System/Light/Dark, `RUNE_THEME` env).
- `src/data.rs` — pure snapshot builder over `ovm-core` (`installed_versions`,
  registry + project/user pins → `ToolRow`s); `mock_snapshot` for e2e.
- `src/actions.rs` — `Job` enum + worker threads; results land via
  `AppHandle::update_if` and always refresh the snapshot afterwards.
- `src/view.rs` — header, scrollable tool sidebar, detail card (requirement
  input, Install / Set as user default / Pin to project / Remote versions,
  installed + remote version lists), status bar.
- `src/theme.rs` — Linear palette (`#5e6ad2` accent), same as sibling apps.
- `tests/` — headless tests only; no inline `#[cfg(test)]` modules.
- `e2e/capture.py` — headless `--snap` screenshots into
  `e2e/screenshots/{light,dark}/`; `OVM_MOCK=1` + `RUNE_THEME` env.

## Conventions

- The crate is **standalone**: excluded from the root Cargo workspace, own
  committed `Cargo.lock`; Rune/rune-kit are git-pinned at `fe9b5cf` and must
  be updated together (`default-features = false`, features
  `shell-layout`/`table`/`extra-widgets`).
- Business logic stays in `ovm-core`/`ovm-cli` (`ovm_cli::fetch`) — the GUI
  only orchestrates; never reimplement resolution, fetching or shim logic.
- Networking and installs must stay off the UI thread: spawn a `std::thread`
  per `Job` and push results through `AppHandle::update_if`.
- `OVM_MOCK=1` renders canned rows; `OVM_HOME` is honoured via
  `OpenVmPaths::discover` like the CLI.
- Pin semantics mirror `ovm use`: user default → `~/.ovm/config.toml`,
  project pin → `.ovm.toml` `[tools]` in the launch directory.

## Validation

`cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, and
`cargo test` must pass from this directory.
