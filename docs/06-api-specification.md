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
