# 06 — API specification

## CLI surface

See `docs/02-features.md` for the command table. Contract details:

- `ovm current <tool>` prints **only** the version on stdout — scriptable.
- `ovm install` accepts `tool@version` or `tool version` specs. Builtin
  fetchers install Node.js, Go, Python 3, Rust, Java (Adoptium), Kotlin
  (JetBrains releases), Bun and Deno (GitHub release binaries) and Ruby
  (ruby-build source compile); `swift` resolves but refuses install with a
  pointer to swiftly. Unknown tools fail closed because custom plugin kinds are
  metadata-only until generic fetchers land.
- `ovm use`/`install` accept a bare tool in a project containing a recognized
  version file (for example `.nvmrc` for Node.js).
- `ovm use --path` merges into an existing `.ovm.toml` `[tools]` table without
  clobbering other keys.
- All commands honor `OVM_HOME`; `ovm doctor` prints the resolved paths.
- `list`, `ls-remote`, `current`, `which`, `doctor`, `outdated`, `plugins`,
  `bench` and cache inspection/verification honor the global `--json` flag.
  JSON schema is additive: consumers should ignore unknown fields.
- `ovm upgrade` accepts `tool`, `tool@requirement` or `tool requirement`.
  `--all` selects pinned/installed tools; independent installs execute in
  parallel and failures are summarized after all jobs finish.
- `ovm sync` reads `ovm.lock` in the current directory only. Locked checksums
  and source URLs are compared with `.ovm-provenance.toml`; mismatch is an
  error even if the runtime is already present.
- Archive installers stage into hidden sibling directories, verify executables
  and provenance before activation, and recover preserved backups if a process
  is interrupted during replacement.
- `ovm cache list` and `ovm cache verify` provide machine-readable output with
  `--json`; `clean` and `prune` are plan-only unless `--yes` is passed.
- On Windows, `ovm setup --apply-path` writes `$OVM_HOME/windows-user-path.backup`
  before updating the user PATH; `--restore-path` writes the backup back.
- `ovm verify` reports errors (missing executables — the install is unusable)
  separately from warnings (missing provenance or corrupt cached artifacts,
  which only affect reinstalls and auditing) and exits nonzero on errors.
- `ovm repair` recreates shims, removes interrupted `.tmp-*` staging
  directories, recovers or drops `.backup-*` directories depending on whether
  the final install survived, removes checksum-corrupt cache artifacts and
  broken symlink shims, then reports installations that still need reinstall.
- `ovm migrate [nvm|pyenv|asdf|mise]` is strictly read-only: it reports
  versions installed by other managers, shell startup hooks that take PATH
  precedence over ovm shims, project pin files ovm already reads and the
  equivalent `ovm install` commands.
- `ovm shell tool@version …` starts `$SHELL` with the resolved install `bin`
  directories prepended to PATH; `ovm exec tool@version [args…]` runs a single
  command against an explicit version. Both bypass pin resolution.
- Runtime variants are `+<variant>` suffixes on versions: Python free-threaded
  builds install as `python@3.13+freethreaded` (a distinct ABI and install
  directory — plain requirements never select them) and Java image types as
  `java@21.0.5+jre` or `+jdk`. Variant-aware filtering applies to remote
  resolution: a requirement without a variant never matches a variant build.
- `OVM_RUST_COMPONENTS` is a comma-separated list of extra rustup components
  installed alongside the default `rustfmt`/`clippy` set at toolchain install
  time.
- Downloads report byte-level progress through the progress handler (bytes
  received and transfer rate), surfaced in the TUI status line and the desktop
  operations panel.
- `ls-remote` annotates versions with upstream metadata where published:
  Node.js release dates and LTS codenames, GitHub-backed runtimes (Python,
  Kotlin, Bun, Deno) publish dates and accurate prerelease flags; the TUI
  stable filter uses those flags instead of string heuristics.
- `OVM_MIRROR` rewrites download origins while preserving paths;
  `OVM_OFFLINE=1` forbids uncached downloads.
- Exit codes: `0` success, `1` usage/resolution/exec failure.

## Shim protocol

- `ovm` invoked with argv[0] stem matching a plugin executable → treated as
  `ovm shim <stem> <args…>`, regardless of the runtime arguments that follow.
- `ovm shim` resolves via `ovm-core::resolve`, then execs the resolved executable (directly from `<install>/bin`, or through the OVM-local rustup for Rust)
  propagating stdio and exit status.
- Missing install → stderr hint `ovm install <tool>@<version>`, exit 1.

## Plugin schema

See `docs/05-data-model.md`. `PluginKind`:

- `Download { url_template }` — metadata for future generic archive fetchers;
  builtin runtimes currently use dedicated fetcher implementations
- `Source { command }` — argv template run in a build dir
- `System` — delegate to OS package manager (metadata only for now)

## Library API (`ovm-core`)

```rust
pub fn resolve(paths, registry, tool, cwd, available) -> Result<Resolution, ResolveError>
pub struct Resolution { tool, req, version, source }
pub enum ResolutionSource { Project, User, Explicit }
```

`available` is the caller-supplied list of installed versions (keeps the crate
free of implicit filesystem scans beyond config discovery).


## MCP surface

`ovm mcp` implements MCP JSON-RPC over stdio with `Content-Length` framing.
Supported methods are `initialize`, `ping`, `tools/list` and `tools/call`.
Tool names and payloads are documented in `docs/02-features.md`; tool results
are returned as MCP text content containing JSON. Install and sync are real
side-effecting operations and clients should require user confirmation before
calling them.
