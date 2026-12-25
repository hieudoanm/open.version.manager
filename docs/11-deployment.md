# 11 — Deployment

## Landing

- `packages/landing` builds a static export (`out/`) deployed to GitHub Pages at
  `https://hieudoanm.github.io/open.version.manager/` by `ci-landing.yaml` on
  `master` pushes touching landing paths.
- `basePath`/`assetPrefix` are `/open.version.manager` in production only.

## Releases

- `ci-release.yaml` (workflow_dispatch) cross-compiles the `ovm` CLI for
  `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `x86_64-pc-windows-msvc`, plus the `ovm-desktop` OVM Desktop binary for both
  macOS targets, and attaches binaries + checksums to a GitHub release (see
  `RELEASE.md` for asset names).
- Users install the CLI via `cargo install --path crates/ovm-cli --bin ovm` or a
  release binary; state root is `$OVM_HOME`/`~/.ovm`.

## Versioning

- Workspace `version = "0.0.1"`; bump with Conventional Commits + release tags
  (`v0.0.1`, …). Renovate manages dependency PRs (`renovate.json`,
  `rangeStrategy: "pin"`).
