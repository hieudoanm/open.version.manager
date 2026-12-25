# 02 — Features

## CLI (`ovm`)

| Command                                 | Description                                                       |
| --------------------------------------- | ----------------------------------------------------------------- |
| `ovm setup`                             | Create runtime shims and print the PATH setup line                |
| `ovm install <tool>@<ver>… [--dry-run]` | Install versions; alternating `tool version` pairs also work      |
| `ovm use <tool> [ver] [--path]`         | Write user default or project pin; bare form reads project files  |
| `ovm uninstall <tool> <ver>`            | Remove an installed version                                       |
| `ovm alias <tool> <name> <ver>`         | Create nvm-style aliases, including `default`                     |
| `ovm unalias <tool> <name>`             | Remove an alias                                                   |
| `ovm list` / `ovm ls`                   | Table of tools: resolved version, installed versions, source      |
| `ovm ls-remote [tool]`                  | List remote versions for supported runtimes                        |
| `ovm current <tool>`                    | Print the resolved version                                        |
| `ovm lock [tools…]`                     | Write `ovm.lock` for project pins (or given tools)                |
| `ovm which <tool>`                      | Print path to the resolved executable                             |
| `ovm plugins`                           | List registry plugins and executables                             |
| `ovm doctor`                            | Diagnose state paths, plugins and shim PATH setup                 |
| `ovm tui` / `ovm ui`                    | Interactive ratatui UI for versions, installs and pins            |
| `ovm exec <tool@ver> [args…]`           | Run an explicit version (`run` alias)                             |
| `ovm shim <tool> [args…]`               | Hidden: shim dispatch entrypoint                                  |

## Runtime installers

- Node.js: official `nodejs.org` archives + `SHASUMS256.txt` verification;
  `pnpm` and `yarn` are managed through the bundled Corepack shims, with the
  Corepack cache under `$OVM_HOME/cache/corepack` unless `COREPACK_HOME` is set
- Go: official `go.dev` archives + `dl.google.com` SHA-256 verification
- Python 3: `python-build-standalone` install-only archives + GitHub asset
  SHA-256 digest verification
- Rust: OVM-local `rustup` bootstrap and toolchain installation; `stable`,
  `beta`, `nightly` and numeric toolchains are supported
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

## Plugins

- Builtin metadata: node, python, go, rust, java, kotlin, swift, bun, deno,
  ruby (executables + version-listing URL templates). Real installers
  currently cover node, python, go, rust, java, kotlin, bun, deno and ruby.
- Custom: `~/.ovm/plugins/<name>.toml` —
  `kind = "download" | "source" | "system"`, `url_template`/`command`,
  `executables`

## Shim model

- `~/.ovm/shims/<executable>` symlinks dispatch through `ovm shim`
- argv[0] basename matching also works when the binary is hardlinked/renamed
- Resolution performs no network access and no rc-file writes

## Lockfile

`ovm.lock` (TOML): `[tools.<name>] version`, optional `checksum`, `url` —
intended for reproducible environments and CI.
