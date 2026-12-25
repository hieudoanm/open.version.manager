# 11 — Deployment

## Landing

- `packages/landing` builds a static export (`out/`) deployed to GitHub Pages at
  `https://hieudoanm.github.io/open.version.manager/` by `ci-landing.yaml` on
  `master` pushes touching landing paths.
- `basePath`/`assetPrefix` are `/open.version.manager` in production only.

## Releases

- `ci-release.yaml` (workflow_dispatch) cross-compiles the `ovm` CLI for
  `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `x86_64-pc-windows-msvc`, plus ad-hoc-signed `OVM Desktop.app` bundles
  packaged as per-architecture DMGs for both macOS targets, and attaches
  binaries/images + checksums to a GitHub release (see `RELEASE.md` for asset
  names).
- Users install the CLI via `cargo install --path crates/ovm-cli --bin ovm` or
  `scripts/install.sh`; on macOS the installer also mounts the desktop DMG and
  installs `OVM Desktop.app` under `/Applications` or `~/Applications`. State
  root is `$OVM_HOME`/`~/.ovm`. `ovm self-update` consumes these release assets
  and `SHA256SUMS`; Windows self-update remains disabled because a running
  executable cannot replace itself on that platform.

## Versioning

- Workspace `version = "0.0.1"`; bump with Conventional Commits + release tags
  (`v0.0.1`, …). Renovate manages dependency PRs (`renovate.json`,
  `rangeStrategy: "pin"`).
