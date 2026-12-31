# 02 — Features

## CLI (`ovm`)

| Command | Description |
| ------- | ----------- |
| `ovm setup [--apply-path\|--restore-path]` | Create runtime shims and print the PATH setup line; on Windows optionally back up, apply or restore the user PATH |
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
| `ovm verify [tool@ver…] [--all]` | Check executables, provenance and cached-artifact checksums; errors are unusable installs, warnings affect reinstalls only |
| `ovm repair` | Recreate shims, remove interrupted staging directories, recover or drop interrupted-install backups, delete corrupt cache artifacts and broken shims, then report anything still needing reinstall |
| `ovm migrate [nvm\|pyenv\|asdf\|mise]` | Read-only migration report: installed versions, conflicting shell hooks, project pins ovm already reads and equivalent ovm commands |
| `ovm shell <tool@ver>…` | Open a subshell with the explicit versions first on PATH; on Windows prefers `pwsh`, falls back to `powershell` then `cmd`, and PowerShell/cmd prompts gain an `[ovm]` prefix |
| `ovm cache list` | Show cached artifacts and metadata, size and provenance references |
| `ovm cache verify` | Verify checksum-backed cached artifacts against install provenance |
| `ovm cache clean [--yes]` | Remove runtime archives and refreshable metadata after explicit confirmation; preserves Corepack state |
| `ovm cache prune [--yes]` | Remove runtime archives not referenced by any installed provenance after explicit confirmation |
| `ovm lock [tools…]` | Write `ovm.lock` with resolved versions and available provenance |
| `ovm sync [--dry-run]` | Install exact versions from `ovm.lock` and fail on checksum/source mismatch |
| `ovm component list [toolchain]` | List Rust components |
| `ovm component add <components…>` | Add Rust components such as `rustfmt`, `clippy`, `rust-src` or `rust-analyzer` |
| `ovm component add --target <triple…>` | Add compilation targets such as `aarch64-unknown-linux-gnu` or `wasm32-wasip2` (also on `remove`) |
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

`list`, `ls-remote`, `current`, `which`, `doctor`, `outdated`, `plugins`,
`bench`, `verify`, `repair`, `migrate` and cache inspection accept the global
`--json` flag for machine-readable output.

## Runtime installers

- Node.js: official `nodejs.org` archives + `SHASUMS256.txt` verification;
  `pnpm` and `yarn` are managed through the bundled Corepack shims, with the
  Corepack cache under `$OVM_HOME/cache/corepack` unless `COREPACK_HOME` is set
- Go: official `go.dev` archives + `dl.google.com` SHA-256 verification
- Python 3: `python-build-standalone` install-only archives + GitHub asset
  SHA-256 digest verification. Free-threaded builds are a distinct variant:
  `python@3.13+freethreaded` installs into its own directory and plain
  requirements never select it
- Rust: OVM-local `rustup` bootstrap and toolchain installation; `stable`,
  `beta`, `nightly`, dated channels such as `nightly-2024-01-01` and numeric
  toolchains are supported. New installs request the `rustfmt` and `clippy`
  components; components can be managed explicitly with `ovm component`, and
  `OVM_RUST_COMPONENTS` names extra components to install with new toolchains.
  When the nearest `rust-toolchain.toml` declares `components` or `targets`
  (for example `wasm32-unknown-unknown`), installs provision them into the
  toolchain exactly like rustup would, and failure to do so fails the install.
- Java: Adoptium (Temurin) JDK archives via the Adoptium API with SHA-256
  verification. Feature requirements such as `java@21` resolve to the newest
  exact OpenJDK update in that feature line (for example `21.0.13.1`), and
  exact updates can be pinned directly. The image type is a variant suffix:
  `java@21.0.5+jre` installs the smaller JRE instead of the default JDK.
- Kotlin: `kotlin-compiler` archives from JetBrains GitHub releases with
  SHA-256 digest verification
- Gradle: distribution zips from services.gradle.org (version metadata from
  the `/versions/all` feed) with upstream SHA-256 checksum verification
- Android SDK: `cmdline-tools` archives resolved from the official Google
  repository index (`repository2-1.xml`) with upstream SHA-1 checksum
  verification — the index only publishes SHA-1. Installs use the
  `<sdk>/cmdline-tools/latest/` layout sdkmanager expects, so subsequent
  `sdkmanager "platforms;android-X" "build-tools;X"` invocations compose into
  the same SDK home; the action exports `ANDROID_HOME`/`ANDROID_SDK_ROOT`
- Android NDK: per-release archives from the same Google repository index
  with SHA-1 verification. Upstream release labels (`r29`, `r27c`) normalize
  to the numeric release line; the action exports `NDK_HOME` and
  `ANDROID_NDK_HOME`
- dotnet SDK: archives resolved from the official Microsoft release-metadata
  index (`builds.dotnet.microsoft.com`) with upstream SHA-512 checksum
  verification. The per-rid archives keep the `dotnet` host at the install
  root next to `sdk/`/`host/`/`shared/`; the action exports `DOTNET_ROOT`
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

## Platform matrix

OVM CLI release assets cover macOS x64/ARM64, Linux x64/ARM64 with glibc or
musl, and Windows x64/ARM64. Runtime availability is upstream-dependent:

| Runtime | musl Linux notes | Windows ARM64 notes |
| ------- | ---------------- | ------------------- |
| Node.js | Official musl archives are not published; OVM fails with an explicit unsupported-target error | Official archives are used when upstream publishes the requested version |
| Python | `python-build-standalone` x86_64 musl archives are supported; aarch64 musl is explicitly unsupported | Supported for versions with upstream ARM64 archives |
| Go | Archives are libc-independent for normal use | Supported upstream |
| Rust | rustup `*-unknown-linux-musl` targets are selected automatically | rustup `aarch64-pc-windows-msvc` is selected automatically |
| Java | Adoptium Alpine/musl packages are selected automatically where published | Supported for feature/update combinations published by Adoptium (currently strongest for Java 21+) |
| Kotlin | JVM archive is platform-neutral but needs a compatible Java runtime | JVM archive is platform-neutral but needs a compatible Java runtime |
| Bun | `*-musl` archives are selected where published | Native ARM64 archives are used for versions that publish them; older versions fail explicitly |
| Deno | musl target names are used where upstream publishes them; otherwise the missing-archive error is explicit | Native ARM64 archives are used where upstream publishes them |
| Ruby | Source builds can work with a musl C toolchain | Unsupported because `ruby-build` requires a Unix-like build environment |

Windows support is initial and experimental but now has real-host coverage:
the CLI builds and runs quality gates for `x86_64-pc-windows-msvc`, release
assets also target `aarch64-pc-windows-msvc`, shims are copied as `.exe` files,
and zip-based runtimes use native zip extraction. Python uses the Windows
`python.exe`/`Scripts` layout and `.cmd`/`.bat` launchers are invoked through
`cmd.exe`. `ovm setup --apply-path` saves the existing user PATH in
`$OVM_HOME/windows-user-path.backup` before prepending the shims directory;
`ovm setup --restore-path` restores that backup. `ci-windows-runtime.yaml` is
a manually dispatched validation matrix on Windows x64 and ARM64 covering
Node/npm/npx/Corepack, Python/pip, Go, Java, Kotlin, Bun, Deno and Rust.

## Resolution

- Project `.ovm.toml` `[tools]` table or `.tool-versions` (`tool version` per
  line) plus runtime-specific project files: `.nvmrc`, `.node-version`,
  `.python-version`, `.go-version`, `.rust-toolchain` and `rust-toolchain.toml`
- Pins merge per-tool up the directory tree: the nearest pin *for each tool*
  wins, so a subdirectory `.nvmrc` never shadows a root `rust-toolchain.toml`.
  Within one directory precedence is `.ovm.toml` > `.tool-versions` >
  runtime-specific files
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
- byte-level download progress (bytes transferred, total when the upstream
  advertises a content length, percentage and rate), zip entry counts and tar
  extraction elapsed time, plus a scrollback log
- scrollable operation log (`l`)
- cooperative cancellation (`c`) for downloads, extraction, rustup operations
  and Ruby source builds; cancellation terminates the active child process but
  cannot guarantee cleanup of every grandchild process
- doctor view for PATH, shim and plugin state

## Desktop

OVM Desktop provides the native tool browser, install/remove/pin actions,
on-demand remote versions, independently scrolling sidebar/detail panes and a
doctor view backed by the same diagnostic report as the CLI/TUI. Background
operations form a visible queue: the active operation shows byte-level
download progress with a Cancel button, additional jobs queue FIFO and can be
dropped before they start, and finished operations remain visible in a capped
history with their outcomes.

## GitHub Action

The repository root is itself a composite GitHub Action, so CI can install
ovm and exact locked runtimes without a separate setup repository:

```yaml
- uses: hieudoanm/open.version.manager@master
  with:
    lockfile: ovm.lock   # default; `ovm sync` runs when it exists
    install: node@22     # optional extra specs
```

The action installs the CLI from release binaries, creates shims, prepends
them to `PATH` for subsequent steps and syncs the lockfile when present.

## Plugins

- Builtin metadata: node, python, go, rust, java, kotlin, swift, bun, deno,
  ruby (executables + version-listing URL templates). Real installers
  currently cover node, python, go, rust, java, kotlin, bun, deno and ruby.
- Custom: `~/.ovm/plugins/<name>.toml` —
  `kind = "download" | "source" | "system"`, `url_template`/`command`,
  `executables`

## Shim model

- `~/.ovm/shims/<executable>` symlinks dispatch through `ovm shim` on Unix;
  Windows uses copied `.exe` shims. Shims are created only for tools with at
  least one ovm-installed version and removed when the last version is
  uninstalled, so they never shadow system toolchains (system `python3`,
  rustup-managed `cargo`, ...) that ovm does not manage
- argv[0] basename matching also works when the binary is hardlinked/renamed
- Resolution performs no network access and no rc-file writes
- Shimmed processes export `OVM_TOOLCHAIN_<TOOL>` with the resolved version
  (mirroring `RUSTUP_TOOLCHAIN`), so nested shim invocations in the same
  process tree reuse it instead of re-resolving pins from their own working
  directory — cargo compiling registry crates spawns `rustc` with a cwd
  inside the cache, where no project pin exists
- `ovm bench` measures local resolution latency (`min`, mean, `p50`, `p95`,
  `max`) and exits nonzero when the mean exceeds 10ms

## Atomic installation and rollback

Archive-based installers extract into a hidden sibling staging directory such
as `installs/node/.22.14.0.tmp-<pid>`. The runtime executable and provenance
metadata are verified before activation; resolution filters hidden staging and
backup names. When replacing a corrupt existing directory, the old directory is
moved aside first and restored if activation fails. If a process is interrupted
in the small replacement window, the next install recovers the preserved backup
before downloading again. Directory replacement cannot be one atomic rename on
any supported platform, but incomplete extraction is never visible as a
version. Rust's external rustup toolchain store is delegated to rustup, while
OVM's marker/provenance directory uses the same staging workflow.

## Cache management

`ovm cache list` reports artifact/metadata size and whether an archive is still
referenced by installed provenance. `ovm cache verify` recomputes SHA-256 for
checksum-backed artifacts and exits nonzero when a referenced artifact is
missing or corrupt. `ovm cache clean` covers runtime archives and refreshable
metadata; `ovm cache prune` covers only unreferenced runtime archives. Both are
plan-only unless `--yes` is passed. Neither removes `$OVM_HOME/cache/corepack`,
because that directory is Corepack's package-manager cache rather than an OVM
runtime archive.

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
