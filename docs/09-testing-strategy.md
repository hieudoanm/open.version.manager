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
- CLI parsing tests cover shim argv rewriting, mixed install specs, Windows
  PATH quoting/backup location and `upgrade tool requirement` parsing. Report
  tests cover highest-version selection, numeric ordering and hiding atomic
  staging/backup directories. Fetch tests cover staged-install replacement,
  interrupted-install backup recovery, exact Adoptium version matching and
  dated Rust nightly resolution. Cache tests cover artifact-only pruning and
  preservation of Corepack state. MCP tests cover `Content-Length` framing.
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

- `ci-cli.yaml`: fmt + clippy + test on ubuntu and Windows x64, including
  Windows doctor/plugins/cache smoke coverage.
- `ci-landing.yaml`: typecheck/lint/test:coverage/build + Pages deploy on
  `master`.
- `ci-release.yaml`: builds `ovm` binaries per target on dispatch for macOS,
  Linux glibc/musl and Windows x64/ARM64.
- `ci-windows-runtime.yaml`: manually dispatched real-host validation on
  `windows-latest` and `windows-11-arm`. It installs and executes Node/npm/
  npx/Corepack/pnpm, Python/pip, Go, Java, Kotlin, Bun, Deno and Rust
  components through the generated `.exe` shims.
