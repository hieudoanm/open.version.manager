# ovm-desktop — OVM Desktop console

Native desktop GUI for [OpenVM](../../../../README.md) (`ovm`), built with
[Rune](https://github.com/anomalyco/rune) + rune-kit. No webview: it renders
the same state the CLI manages — installed runtimes, resolved versions,
project/user pins — and exposes install, uninstall, remote-version listing
and pinning actions.

## Features

- Tool sidebar: every registry plugin plus pinned tools, with resolved
  version and source (`project` / `user` / `unpinned`) badges.
- Detail pane per tool: requirement input (`22`, `>=20`, `~3.13`, `lts`),
  Install, Set as user default, Pin to project (`.ovm.toml`), Remote versions.
- Installed-version list with per-version Remove.
- Status bar: `OVM_HOME`, launch `cwd`, discovered project config and
  `ovm.lock` path; errors surface inline.
- Light/dark theme (Auto follows the OS; `RUNE_THEME` overrides for e2e).

## Commands

```bash
cargo run                 # debug build + launch
cargo test                # headless model/view tests
cargo clippy --all-targets -- -D warnings
cargo fmt -- --check
python3 e2e/capture.py   # headless screenshots -> e2e/screenshots/
./scripts/package-app.sh # release .app + DMG -> target/dist/
```

`OVM_MOCK=1` renders canned data (no disk/network); `OVM_HOME` overrides the
data directory exactly like the CLI.

## Layout

- `src/data.rs` — snapshot model over `ovm-core` (pure, testable)
- `src/state.rs` — UI state + `ThemeMode`
- `src/actions.rs` — background jobs (`ovm_cli::fetch` install/uninstall,
  remote versions, config writes) reported via `AppHandle::update_if`
- `src/view.rs` — Rune element tree
- `src/theme.rs` — shared Linear palette

The crate is intentionally standalone (own `Cargo.lock`, excluded from the
root workspace) because Rune is pinned by git revision.
