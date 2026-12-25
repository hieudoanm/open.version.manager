# 11 — Deployment

## Landing

- `packages/landing` builds a static export (`out/`) deployed to GitHub Pages at
  `https://hieudoanm.github.io/open.version.manager/` by `ci-landing.yaml` on
  `master` pushes touching landing paths.
- `basePath`/`assetPrefix` are `/open.version.manager` in production only.

## CLI releases

- `ci-release.yaml` (workflow_dispatch) cross-compiles `ovm` for
  `x86_64-unknown-linux-gnu`, `aarch64-apple-darwin`, `x86_64-apple-darwin`,
  `x86_64-pc-windows-msvc` and attaches binaries + checksums to a GitHub release
  (see `RELEASE.md` for asset names).
- Users install via `cargo install --path crates/ovm-cli --bin ovm` or a release
  binary; state root is `$OVM_HOME`/`~/.ovm`.

## Versioning

- Workspace `version = "0.1.0"`; bump with Conventional Commits + release tags
  (`v0.1.0`, …). Renovate manages dependency PRs (`renovate.json`,
  `rangeStrategy: "pin"`).
