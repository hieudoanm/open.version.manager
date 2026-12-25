# open.version.manager — latest build

OpenVM is a dev tool and runtime version manager written in Rust. It installs,
pins, upgrades and switches versions of Node.js, Python, Go, Rust and other
tools from a single `ovm` binary, resolved through shims on PATH. It also
includes a terminal UI, reproducible lockfile sync, diagnostics, benchmarks,
offline/mirror controls and an MCP server for editor/agent integrations.

## Download

Prebuilt binaries are attached to each
[GitHub release](https://github.com/hieudoanm/open.version.manager/releases):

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

### OVM Desktop

| Platform            | Asset                                  |
| ------------------- | -------------------------------------- |
| macOS Apple Silicon | `ovm-desktop-aarch64-apple-darwin.dmg` |
| macOS Intel         | `ovm-desktop-x86_64-apple-darwin.dmg`  |

## Install

From source:

```sh
git clone https://github.com/hieudoanm/open.version.manager
cd open.version.manager
cargo install --path crates/ovm-cli --bin ovm
```

Or use the release installer, which installs the CLI and, on macOS,
`OVM Desktop.app`:

```sh
curl -fsSL https://raw.githubusercontent.com/hieudoanm/open.version.manager/master/scripts/install.sh | bash
```

Then add the shim directory to PATH once:

```sh
export PATH="$HOME/.ovm/shims:$PATH"
```

On Windows, `ovm setup --apply-path` can back up and update the user PATH, and
`ovm setup --restore-path` restores the backup.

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
