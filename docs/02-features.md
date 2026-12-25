# 02 — Features

## CLI (`ovm`)

| Command | Description |
| ------- | ----------- |
| `ovm setup` | Create runtime shims and print the PATH setup line |
| `ovm install <tool>@<ver>… [--dry-run]` | Resolve and install versions; independent installs run in parallel |
| `ovm use <tool> [ver] [--path]` | Write user default or project pin; bare form reads project files |
| `ovm uninstall <tool> <ver>…` | Remove one or more installed versions |
| `ovm alias <tool> <name> <ver>` | Create nvm-style aliases, including `default` |
| `ovm unalias <tool> <name>` | Remove an alias |
| `ovm list` / `ovm ls` | Table of tools: resolved version, installed versions, source |
| `ovm ls-remote [tool]` | List remote versions for supported runtimes |
| `ovm outdated [tools…]` | Compare pinned/installed versions with latest compatible remote versions |
| `ovm upgrade <tool> [req]` | Install the newest version compatible with the selected requirement |
| `ovm upgrade --all` | Upgrade every pinned or installed tool |
| `ovm prune [--dry-run] [--yes]` | Remove versions not referenced by the current project, user defaults or aliases; dry-run unless `--yes` is explicit |
| `ovm lock [tools…]` | Write `ovm.lock` with resolved versions and available provenance |
| `ovm sync [--dry-run]` | Install exact versions from `ovm.lock` and fail on checksum/source mismatch |
| `ovm component list [toolchain]` | List Rust components |
| `ovm component add <components…>` | Add Rust components such as `rustfmt`, `clippy`, `rust-src` or `rust-analyzer` |
| `ovm component remove <components…>` | Remove Rust components |
| `ovm current <tool>` | Print the resolved version |
| `ovm which <tool>` | Print path to the resolved executable |
| `ovm plugins` | List registry plugins and executables |
| `ovm doctor` | Diagnose state paths, plugins, broken shims and shim PATH setup |
| `ovm bench [tool]` | Measure shim resolution latency and compare it with the 10ms target |
| `ovm mcp` | Run a stdio Model Context Protocol server for agents and editors |
| `ovm self-update [--tag <tag>]` | Install a checksum-verified release binary and retain the previous binary |
| `ovm tui` / `ovm ui` | Interactive ratatui UI for versions, remote browsing, installs, pins and diagnostics |
| `ovm exec <tool@ver> [args…]` | Run an explicit version (`run` alias) |
| `ovm shim <tool> [args…]` | Hidden: shim dispatch entrypoint |

`list`, `ls-remote`, `current`, `which`, `doctor`, `outdated`, `plugins` and
`bench` accept the global `--json` flag for machine-readable output.

## Runtime installers

- Node.js: official `nodejs.org` archives + `SHASUMS256.txt` verification;
  `pnpm` and `yarn` are managed through the bundled Corepack shims, with the
  Corepack cache under `$OVM_HOME/cache/corepack` unless `COREPACK_HOME` is set
- Go: official `go.dev` archives + `dl.google.com` SHA-256 verification
- Python 3: `python-build-standalone` install-only archives + GitHub asset
  SHA-256 digest verification
- Rust: OVM-local `rustup` bootstrap and toolchain installation; `stable`,
  `beta`, `nightly` and numeric toolchains are supported. New installs request
  the `rustfmt` and `clippy` components; components can be managed explicitly
  with `ovm component`.
- Java: Adoptium (Temurin) JDK archives via the Adoptium API with SHA-256
  verification; feature versions such as `java@21` resolve to the latest
  build in that feature release
- Kotlin: `kotlin-compiler` archives from JetBrains GitHub releases with
  SHA-256 digest verification
- Bun: single-binary `bun-<os>-<arch>.zip` archives from oven-sh/bun GitHub
  releases with `SHASUMS256.txt` verification; `bunx` is provided as a hardlink
  to `bun` (Bun dispatches on `argv[0]`)
- Deno: single-binary `deno-<target>.zip` archives from denoland/deno GitHub
  releases with `.sha256sum` sidecar verification
- Ruby: CRuby source builds via `ruby-build` (definition files from
  rbenv/ruby-build, latest release tag); requires a C toolchain and takes
  several minutes
- Swift: registered for pins and `ovm plugins`, but `ovm install swift` is
  unsupported — Swift toolchains are managed by swiftly

Windows support is initial and experimental: the CLI cross-compiles for
`x86_64-pc-windows-msvc`, shims are copied as `.exe` files, Windows target
triples are recognized, and zip-based runtimes use native zip extraction.
Python uses the Windows `python.exe`/`Scripts` layout and `.cmd`/`.bat`
launchers are invoked through `cmd.exe`. Runtime behavior still needs
validation on real Windows machines.

## Resolution

- Project `.ovm.toml` `[tools]` table or `.tool-versions` (`tool version` per
  line), nearest ancestor wins
- Runtime-specific project files are also recognized: `.nvmrc`,
  `.node-version`, `.python-version`, `.go-version`, `.rust-toolchain` and
  `rust-toolchain.toml`
- User `~/.ovm/config.toml` `[tools]` defaults via `ovm use`; named aliases and
  the `default` alias are stored in the same file
- Requirements: bare `22` = release line, `>=20`, `~3.12`, exact `22.14.0`
- Highest satisfying **installed** version wins; `latest`/`lts` choose the
  highest installed numeric version without performing network I/O in shims

## TUI

`ovm tui` provides:

- installed and remote version browsers side by side
- remote filters for stable, all and requirement-compatible versions
- `/` tool filtering
- install from a typed requirement or the selected remote version
- version marking and confirmed bulk uninstall
- stage-level operation progress and a scrollback log
- scrollable operation log (`l`)
- cooperative cancellation (`c`) for downloads, extraction, rustup operations
  and Ruby source builds; cancellation terminates the active child process but
  cannot guarantee cleanup of every grandchild process
- doctor view for PATH, shim and plugin state

## Desktop

OVM Desktop provides the native tool browser, install/remove/pin actions,
on-demand remote versions, independently scrolling sidebar/detail panes and a
doctor view backed by the same diagnostic report as the CLI/TUI.

## Plugins

- Builtin metadata: node, python, go, rust, java, kotlin, swift, bun, deno,
  ruby (executables + version-listing URL templates). Real installers
  currently cover node, python, go, rust, java, kotlin, bun, deno and ruby.
- Custom: `~/.ovm/plugins/<name>.toml` —
  `kind = "download" | "source" | "system"`, `url_template`/`command`,
  `executables`

## Shim model

- `~/.ovm/shims/<executable>` symlinks dispatch through `ovm shim` on Unix;
  Windows uses copied `.exe` shims
- argv[0] basename matching also works when the binary is hardlinked/renamed
- Resolution performs no network access and no rc-file writes
- `ovm bench` measures local resolution latency (`min`, mean, `p50`, `p95`,
  `max`) and exits nonzero when the mean exceeds 10ms

## Lockfile and provenance

`ovm.lock` (TOML) stores `[tools.<name>] version` plus optional `checksum` and
`url`. Each install writes `.ovm-provenance.toml` inside the install directory
with the installer version, install time, source URLs and checksums known to
the fetcher. `ovm sync` installs exact locked versions and refuses to treat an
installation as reproducible when locked checksum/source metadata differs from
the installed provenance.

This is provenance verification, not full cryptographic signature validation.
Where upstream only publishes checksums, a compromised upstream index and
artifact could still be modified together.

## Mirrors, offline mode and self-update

- `OVM_MIRROR=https://mirror.example` rewrites the origin of upstream HTTP(S)
  downloads while preserving the URL path. Mirrors must mirror upstream path
  structure.
- `OVM_OFFLINE=1` forbids remote metadata and archive downloads. Cached
  metadata and archives can be reused for direct archive runtimes; missing
  artifacts fail closed. Rust and Ruby installations fail closed because
  rustup/ruby-build perform their own downloads.
- `ovm self-update` downloads the release binary for the current target,
  verifies it against the release `SHA256SUMS`, retains the previous binary as
  `<name>.backup`, and never runs implicitly. It is currently unsupported on
  Windows because a running executable cannot replace itself there.

## MCP server

`ovm mcp` speaks JSON-RPC/MCP over stdio using `Content-Length` framing. Tools:

- `ovm_inventory`
- `ovm_current`
- `ovm_install`
- `ovm_sync`
- `ovm_outdated`
- `ovm_doctor`

The server performs no output on stdout other than protocol frames.
