# 06 — API specification

## CLI surface

See `docs/02-features.md` for the command table. Contract details:

- `ovm current <tool>` prints **only** the version on stdout; provenance
  (`# node 22 → 22.14.0 (project)`) goes to stderr — scriptable.
- `ovm install` accepts `tool@version` or `tool version` specs; unknown tools
  still install under `installs/<tool>/<req>` with a warning that no plugin
  provides fetch metadata.
- `ovm use --path` merges into an existing `.ovm.toml` `[tools]` table without
  clobbering other keys.
- All commands honor `OVM_HOME`; `ovm doctor` prints the resolved paths.
- Exit codes: `0` success, `1` usage/resolution/exec failure.

## Shim protocol

- `ovm` invoked with argv[0] stem matching a plugin executable and argv[1] not
  an `ovm` subcommand → treated as `ovm shim <stem> <args…>`.
- `ovm shim` resolves via `ovm-core::resolve`, then execs `<install>/bin/<tool>`
  propagating stdio and exit status.
- Missing install → stderr hint `ovm install <tool>@<version>`, exit 1.

## Plugin schema

See `docs/05-data-model.md`. `PluginKind`:

- `Download { url_template }` — `{version}` substitution; archive fetch +
  extract (fetcher TBD)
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
