# 09 — Testing strategy

## Rust (`cargo test --workspace`)

- **Unit tests in-module** (`#[cfg(test)]`) for pure logic:
  `Version::parse`/`satisfies`/`Ord`, `OpenVmPaths` layout derivation,
  requirement grammar edge cases.
- **Integration-style unit tests** with `std::env::temp_dir()` +
  `std::process::id()` unique dirs for config/plugin/lockfile round-trips —
  hermetic via explicit paths, no `OVM_HOME` mutation.
- **Resolution tests** (`resolve.rs`) cover precedence: project pin beats user
  default; highest satisfying installed version; unpinned error.
- CLI parsing tests cover shim argv rewriting, mixed install specs and
  `upgrade tool requirement` parsing. Report tests cover highest-version
  selection and numeric ordering. MCP tests cover `Content-Length` framing.
  TUI tests use ratatui `TestBackend` plus temp `OVM_HOME` fixtures for search,
  remote filtering, marking/bulk uninstall confirmation and rendering.

## Gates

```bash
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

## Landing (`pnpm test` / `test:coverage`)

- Vitest + Testing Library, jsdom, 80% coverage thresholds
  (`vitest.config.mts`).
- `src/test-stubs/next-font-google.ts` stubs `next/font` in tests.
- `e2e/screenshots.mjs` renders `out/` with Playwright → `screenshots/`
  (manual/visual, not a CI gate).

## CI

- `ci-cli.yaml`: fmt + clippy + test on ubuntu (workspace is
  platform-independent at this stage).
- `ci-landing.yaml`: typecheck/lint/test:coverage/build + Pages deploy on
  `master`.
- `ci-release.yaml`: builds `ovm` binaries per target on dispatch. Windows
  runtime behavior still requires real-host validation even though the CLI
  type-checks for `x86_64-pc-windows-msvc`.
