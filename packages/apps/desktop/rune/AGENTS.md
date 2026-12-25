# AGENTS.md — packages/apps/desktop/rune

Native Rust/Rune desktop console for OpenVM. Package and binary
`ovm-desktop`; display name `OVM Desktop`. No webview — tool list, version
requirements, install/uninstall, project/user pinning, remote versions and a
doctor diagnostic dialog are rendered by Rune + rune-kit over `ovm-core`.

## Commands

```bash
cargo run                 # the app (OVM_MOCK=1 for canned data)
cargo test
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 e2e/capture.py   # headless screenshots (debug binary)
./scripts/package-app.sh # release .app + DMG in target/dist/
```

## Structure

- `src/main.rs` — thin `AppSpec` entry; `App::handle()` feeds `State::new`.
- `src/state.rs` — `State`: snapshot, selection, `req` TextEdit, remote
  versions, busy/status, `ThemeMode` (System/Light/Dark, `RUNE_THEME` env).
- `src/data.rs` — pure snapshot builder over `ovm-core` (`installed_versions`,
  registry + project/user pins → `ToolRow`s); `mock_snapshot` for e2e.
- `src/actions.rs` — `Job` enum + worker threads; results land via
  `AppHandle::update_if` and always refresh the snapshot afterwards. Jobs
  submitted while another operation runs wait in `State.queue` (FIFO, droppable
  from the view); the active operation streams byte-level progress through
  `fetch::set_progress_handler` into `State.progress`, `actions::cancel_active`
  cooperatively cancels it, and finished operations are recorded in the capped
  `State.operations` history rendered by the operations panel. Doctor
  data is filesystem-only and captured with each snapshot.
- `src/view.rs` — header, independently scrollable tool sidebar, detail card
  (requirement input, Install / Set as user default / Pin to project / Doctor /
  Remote versions, installed + remote version lists), status bar.
- `src/theme.rs` — Linear palette (`#5e6ad2` accent), same as sibling apps.
- `tests/` — headless tests only; no inline `#[cfg(test)]` modules.
- `e2e/capture.py` — headless `--snap` screenshots into
  `e2e/screenshots/{light,dark}/`; `OVM_MOCK=1` + `RUNE_THEME` env.

## Conventions

- The crate is **standalone**: excluded from the root Cargo workspace, own
  committed `Cargo.lock`; Rune/rune-kit are git-pinned at `fe9b5cf` and must
  be updated together (`default-features = false`, features
  `shell-layout`/`table`/`extra-widgets`).
- Business logic stays in `ovm-core`/`ovm-cli` (`ovm_cli::fetch` and
  `ovm_cli::report`) — the GUI only orchestrates; never reimplement resolution,
  fetching, diagnostics or shim logic.
- Networking and installs must stay off the UI thread: spawn a `std::thread`
  per `Job` and push results through `AppHandle::update_if`.
- `OVM_MOCK=1` renders canned rows; `OVM_HOME` is honoured via
  `OpenVmPaths::discover` like the CLI.
- The binary is dual-mode: a normal launch opens the GUI, while an argv[0]
  matching a plugin executable delegates to `ovm_cli`'s shim dispatcher before
  Rune starts. GUI-triggered installs can therefore refresh shims that point at
  the app binary.
- `scripts/package-app.sh` builds the release binary, renders the committed
  square PNG into `ovm-desktop.icns` with built-in macOS tools, writes the
  plist (bundle id `io.github.hieudoanm.ovm.desktop`), ad-hoc signs the bundle,
  and creates a per-architecture DMG. The stable native-arch bundle path is
  `target/dist/OVM Desktop.app`.
- Pin semantics mirror `ovm use`: user default → `~/.ovm/config.toml`,
  project pin → `.ovm.toml` `[tools]` in the launch directory.

## Validation

`cargo fmt -- --check`, `cargo clippy --all-targets -- -D warnings`, and
`cargo test` must pass from this directory. `./scripts/package-app.sh` must
produce a codesign-verifiable `OVM Desktop.app` and mountable DMG on macOS.
