# open.version.manager — releases

OpenVM is a dev tool and runtime version manager written in Rust. It installs,
pins, upgrades and switches versions of Node.js, Python, Go, Rust and other
tools from a single `ovm` binary, resolved through shims on PATH. It also
includes a terminal UI, reproducible lockfile sync, diagnostics, benchmarks,
offline/mirror controls and an MCP server for editor/agent integrations.

This document describes the published release artifacts and how to install,
verify and upgrade them. Maintainers cutting a release should read
[Cutting a release](#cutting-a-release) at the end.

## Download

Prebuilt binaries are attached to each
[GitHub release](https://github.com/hieudoanm/open.version.manager/releases);
the rolling tag is
[`latest`](https://github.com/hieudoanm/open.version.manager/releases/tag/latest).

### CLI

| Platform              | Asset                                  |
| --------------------- | -------------------------------------- |
| Linux x86_64 glibc    | `ovm-x86_64-unknown-linux-gnu`         |
| Linux x86_64 musl     | `ovm-x86_64-unknown-linux-musl`        |
| Linux ARM64 glibc     | `ovm-aarch64-unknown-linux-gnu`        |
| Linux ARM64 musl      | `ovm-aarch64-unknown-linux-musl`       |
| macOS Apple Silicon   | `ovm-aarch64-apple-darwin`             |
| macOS Intel           | `ovm-x86_64-apple-darwin`              |
| Windows x86_64        | `ovm-x86_64-pc-windows-msvc.exe`       |
| Windows ARM64         | `ovm-aarch64-pc-windows-msvc.exe`      |

Windows runtime installation support is initial/experimental: the binary runs
and shims are native executables, but the per-runtime archive layouts are
validated only by the manually dispatched Windows CI matrix.

### OVM Desktop

| Platform            | Asset                                  |
| ------------------- | -------------------------------------- |
| macOS Apple Silicon | `ovm-desktop-aarch64-apple-darwin.dmg` |
| macOS Intel         | `ovm-desktop-x86_64-apple-darwin.dmg`  |

The app is ad-hoc signed rather than notarized. `scripts/install.sh` removes
the quarantine attribute automatically; when installing the DMG manually,
either right-click → Open once or run
`xattr -dr com.apple.quarantine "/Applications/OVM Desktop.app"`.

## Install

The installer downloads the correct asset for this machine, verifies it
against the release `SHA256SUMS` and installs the CLI plus, on macOS,
`OVM Desktop.app` (`--cli` or `--desktop` select one component):

```sh
curl -fsSL https://raw.githubusercontent.com/hieudoanm/open.version.manager/master/scripts/install.sh | bash
```

From source instead:

```sh
git clone https://github.com/hieudoanm/open.version.manager
cd open.version.manager
cargo install --path crates/ovm-cli --bin ovm
```

Then add the shim directory to PATH once in the shell profile:

```sh
export PATH="$HOME/.ovm/shims:$PATH"
```

On Windows, `ovm setup --apply-path` can back up and update the user PATH, and
`ovm setup --restore-path` restores the backup.

## Verify a manual download

Every release carries a `SHA256SUMS` file covering all assets:

```sh
curl -fLO https://github.com/hieudoanm/open.version.manager/releases/download/latest/SHA256SUMS
curl -fLO https://github.com/hieudoanm/open.version.manager/releases/download/latest/ovm-aarch64-apple-darwin
grep ovm-aarch64-apple-darwin SHA256SUMS | shasum -a 256 -c -
```

Use `sha256sum -c` instead of `shasum -a 256 -c` on Linux.

## Upgrade

```sh
ovm self-update
```

The update is checksum-verified against the release `SHA256SUMS` and the
previous binary is retained alongside for rollback. The installer can also be
re-run at any time; both paths install the rolling `latest` tag.

## Quick start

```sh
ovm install node@22 python@3.13
ovm use node@22            # global default
ovm use --path node@22     # project pin (.ovm.toml)
ovm current node           # resolved version
ovm doctor                 # inspect paths, shims and plugins
ovm tui                    # interactive version manager UI
ovm outdated               # check compatible updates
ovm lock                   # write ovm.lock
ovm sync                   # install exact locked versions
```

Useful operational commands:

```sh
ovm upgrade node 22        # upgrade within a requirement
ovm prune --dry-run        # review unreferenced versions
ovm cache verify           # validate cached runtime archives
ovm cache prune --dry-run  # review unreferenced archive cleanup
ovm component add rustfmt clippy
ovm bench node             # shim resolution latency
ovm mcp                    # stdio MCP server
```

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

## Repository layout

- `crates/ovm-core/` — core library: config, plugins, resolution, lockfile.
- `crates/ovm-cli/` — `ovm` CLI binary, installers, shims, TUI and MCP server.
- `packages/apps/desktop/rune/` — OVM Desktop (`ovm-desktop`) native console.
- `packages/landing/` — static Next.js landing site.
- `assets/` — branding sources and generated images.
- `docs/` — product and engineering specification.

## Validation

```sh
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
pnpm typecheck && pnpm lint && pnpm test && pnpm build

cd packages/apps/desktop/rune
cargo fmt -- --check && cargo clippy --all-targets -- -D warnings && cargo test
```
