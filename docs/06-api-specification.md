# 06 — API specification

## CLI surface

See `docs/02-features.md` for the command table. Contract details:

- `ovm current <tool>` prints **only** the version on stdout — scriptable.
- `ovm install` accepts `tool@version` or `tool version` specs. Builtin
  fetchers install Node.js, Go, Python 3, Rust, Java (Adoptium), Kotlin
  (JetBrains releases), Bun and Deno (GitHub release binaries) and Ruby
  (ruby-build source compile); `swift` resolves but refuses install with a
  pointer
  to swiftly; unknown tools still create `installs/<tool>/<req>` with a
  warning that no plugin provides fetch metadata.
- `ovm use`/`install` accept a bare tool in a project containing a recognized
  version file (for example `.nvmrc` for Node.js).
- `ovm use --path` merges into an existing `.ovm.toml` `[tools]` table without
  clobbering other keys.
- All commands honor `OVM_HOME`; `ovm doctor` prints the resolved paths.
- Exit codes: `0` success, `1` usage/resolution/exec failure.

## Shim protocol

- `ovm` invoked with argv[0] stem matching a plugin executable and argv[1] not
  an `ovm` subcommand → treated as `ovm shim <stem> <args…>`.
- `ovm shim` resolves via `ovm-core::resolve`, then execs the resolved executable (directly from `<install>/bin`, or through the OVM-local rustup for Rust)
  propagating stdio and exit status.
- Missing install → stderr hint `ovm install <tool>@<version>`, exit 1.

## Plugin schema

See `docs/05-data-model.md`. `PluginKind`:

- `Download { url_template }` — metadata for future generic archive fetchers;
  the four builtin runtimes currently use dedicated fetcher implementations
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
