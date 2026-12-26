# packages/apps/desktop

Desktop applications for OpenVM.

- [`rune/`](rune/) — `ovm-desktop` binary (`OVM Desktop`): native Rust +
  Rune/rune-kit console over `ovm-core` and `ovm-cli`'s fetch backends,
  packaged on macOS as `OVM Desktop.app` + DMG by `rune/scripts/package-app.sh`.
  Standalone crate
  (own `Cargo.lock`, excluded from the root workspace). See its
  [`README.md`](rune/README.md) and [`AGENTS.md`](rune/AGENTS.md).
