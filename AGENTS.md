# AGENTS.md — open.version.manager

Guidance for AI agents working in this repository.

OpenVM is a dev tool and runtime version manager written in Rust: a single `ovm`
binary that installs, pins and switches versions of developer tools (Node.js,
Python, Go, Rust, …) through shims on PATH. The repo also contains a Next.js
static-export landing site.

## Structure

- `crates/ovm-core/` — `ovm-core` library: `version` (parsed versions +
  requirement matching), `paths` (`$OVM_HOME`/`~/.ovm` layout), `config`
  (`.ovm.toml`, `.tool-versions` and runtime-specific files such as `.nvmrc` project pins, `config.toml` user defaults),
  `plugin` (builtin + TOML custom plugin registry), `resolve` (project → user
  resolution), `lockfile` (`ovm.lock`). Own `AGENTS.md`.
- `crates/ovm-cli/` — `ovm-cli` package: `src/lib.rs` clap command
  implementations, `src/cache.rs` cache management, `src/report.rs` shared
  inventory/doctor/outdated data, `src/mcp.rs` stdio MCP server,
  `src/tui/` ratatui terminal UI, `src/fetch.rs` runtime
  download/install/execution backends
  (Node.js, Go, Python 3, Rust, Java, Kotlin, Bun, Deno, Ruby), `src/main.rs`
  thin binary + shim dispatch
  (argv[0] stem matching a plugin executable re-dispatches to `ovm shim <tool>`).
  Own `AGENTS.md`.
- `packages/apps/desktop/rune/` — `ovm-desktop` package and binary (`OVM
  Desktop` display name): native Rune/rune-kit console over `ovm-core` +
  `ovm-cli`'s `fetch`/`report` modules. Standalone crate (excluded from the workspace,
  own `Cargo.lock`). Own `AGENTS.md`. Because it is standalone, every Rust
  workspace dependency bump (including Renovate PRs) must refresh its lockfile
  with `cargo update -p <crate>` in that directory, or the desktop CI
  `--locked` gate fails.
- `packages/landing/` — `@open.version.manager/landing`, Next.js 16 static
  export → GitHub Pages at `/open.version.manager`. Own `AGENTS.md`.
- `assets/` — canonical branding SVGs (`PiStack` glyph) + generated PNGs;
  `packages/landing/public/` is generated output, never hand-edit.
- `docs/` — numbered spec series `00-overview` … `12-operations`.
- `.github/workflows/` — `ci-cli.yaml` (CLI gate incl. Windows quality),
  `ci-desktop-rune.yaml` (desktop gate), `ci-landing.yaml` (landing + Pages deploy),
  `ci-release.yaml` (binary/DMG releases), `ci-windows-runtime.yaml` (manual
  real-host Windows runtime matrix).
- `scripts/` — reserved for install/release helpers.

## Commands

```bash
pnpm install
cargo build --workspace
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings
cargo fmt --all -- --check
pnpm typecheck && pnpm lint && pnpm test && pnpm build   # landing via turbo
make check          # full local gate
```

## Conventions

- pnpm 12 + Node 26, Turborepo; Husky + commitlint (Conventional Commits, no AI
  attribution).
- Rust: edition 2024, `rust-version` 1.89; dependency versions pinned with `=`
  in the root `Cargo.toml` `[workspace.dependencies]`.
- **Resolution semantics are the product contract**: project config beats user
  defaults; a bare version (`22`) matches the same release line, `>=` and `~`
  are ordering operators; the highest satisfying installed version wins. Changes
  here need tests.
- Shim dispatch must stay dependency-free: `main.rs` only rewrites argv and
  delegates to `ovm shim`; all logic lives in the library.
- User state lives under `$OVM_HOME` or `~/.ovm` — never commit it; the repo
  must build and test without it (`OVM_HOME` overrides in tests/CI).
- Landing: `output: "export"` stays; `basePath`/`assetPrefix` are
  `/open.version.manager` in production only; DaisyUI themes
  `openvm-light`/`openvm-dark` monochrome pills; shared `components/molecules/`
  are byte-identical across `hieudoanm/*` landing repos — pass content via
  props.
- Branding: edit `assets/branding/svg/` only (Phosphor `PiStack` glyph), then
  `svg-to-png.sh` + `sync-assets.sh`.
- Docs: keep `docs/` and per-crate `AGENTS.md` in sync with behavior changes.
  In particular document destructive commands (`prune --yes`), provenance
  limitations, mirror/offline behavior and Windows caveats accurately.

## Validation

`make check` — cargo fmt/clippy/test plus landing lint/typecheck/test/build. CI
mirrors this in `ci-cli.yaml` and `ci-landing.yaml`.
