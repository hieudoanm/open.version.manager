# Contributing to open.version.manager

Thanks for contributing to OpenVM — a dev tool and runtime version manager
written in Rust, plus a native desktop console and Next.js static landing site.

## Repository layout

- `crates/ovm-core/` — core library (`ovm-core`): config, plugin registry,
  version resolution, lockfiles.
- `crates/ovm-cli/` — `ovm` binary and library: clap CLI, runtime installers,
  shim dispatch, TUI, reports and MCP server.
- `packages/apps/cross/rune/` — standalone OVM Desktop crate (`ovm-desktop`).
- `packages/landing/` — Next.js static-export site
  (`@open.version.manager/landing`).
- `assets/` — canonical branding SVGs and generated PNGs.
- `docs/` — numbered product and engineering specification.

## Development setup

```sh
pnpm install          # JS workspace + git hooks
cargo build --workspace
```

## Validation

Before opening a PR, all of these must pass:

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm typecheck && pnpm lint && pnpm test && pnpm build
```

(or `make check` for the CLI + landing gate). Desktop changes must also pass
from `packages/apps/cross/rune`:

```sh
cargo fmt -- --check
cargo clippy --all-targets -- -D warnings
cargo test
```

## Conventions

- Conventional Commits (enforced by commitlint via `.husky/commit-msg`).
- `.husky/pre-commit` runs lint-staged: prettier for JS/TS/MD, `rustfmt` for
  Rust.
- Rust: edition 2024, dependency versions pinned with `=` in the workspace
  `Cargo.toml`.
- Resolution semantics are the product contract — project pin beats user
  default; bare versions match the same release line. Add tests for any change
  in `version.rs`/`resolve.rs`.
- Landing: `output: "export"` stays; production `basePath` is
  `/open.version.manager`.
- No Devin/AI attribution in commits or PRs.

## Cutting a release

Binary artifacts are produced continuously: `CI / CLI` compiles every CLI
target and `CI / Desktop / Rune` packages the desktop app on each master
push, both uploading artifacts. The manually dispatched `CI / Release`
workflow only collects the newest green artifacts — preferring runs at the
HEAD sha, falling back to the most recent successful run on the default
branch — generates `SHA256SUMS` and creates the GitHub release:

```sh
scripts/release.sh            # tag "latest" from the default branch
scripts/release.sh v0.1.0     # a versioned tag
```

The rolling `latest` tag is the channel consumed by `scripts/install.sh`,
`ovm self-update` and the composite GitHub Action. Because the release job
only collects and publishes, it completes in about a minute — it never waits
on CI: if no run at the HEAD sha has finished yet, it publishes the freshest
successful artifacts instead. Artifacts expire after a few days, so a release
cut long after the last push may find nothing and skip that source. Cross-compilation targets are installed explicitly in
the CI build matrix because the repository `rust-toolchain.toml` overrides
the toolchain that action targets are added to; do not remove that step.
macOS runner capacity dominates CI wall-clock time.
