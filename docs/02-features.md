# 02 — Features

## CLI (`ovm`)

| Command                                 | Description                                                  |
| --------------------------------------- | ------------------------------------------------------------ |
| `ovm install <tool>@<ver>… [--dry-run]` | Install versions via plugin kind; `--dry-run` resolves only  |
| `ovm use <tool>@<ver> [--path]`         | Write user default or project pin                            |
| `ovm list`                              | Table of tools: resolved version, installed versions, source |
| `ovm current <tool>`                    | Print resolved version (stdout) + provenance (stderr)        |
| `ovm lock [tools…]`                     | Write `ovm.lock` for project pins (or given tools)           |
| `ovm which <tool>`                      | Print path to the resolved binary                            |
| `ovm plugins`                           | List registry plugins and executables                        |
| `ovm doctor`                            | Print state paths and plugin count                           |
| `ovm shim <tool> [args…]`               | Hidden: shim dispatch entrypoint                             |
| `ovm exec <tool@ver> [args…]`           | Hidden: run an explicit version                              |

## Resolution

- Project `.ovm.toml` `[tools]` table or `.tool-versions` (`tool version` per
  line), nearest ancestor wins
- User `~/.ovm/config.toml` `[tools]` defaults via `ovm use`
- Requirements: bare `22` = release line, `>=20`, `~3.12`, exact `22.14.0`
- Highest satisfying **installed** version wins

## Plugins

- Builtin: node, python, go, rust, java, ruby (executables + version-listing URL
  templates)
- Custom: `~/.ovm/plugins/<name>.toml` —
  `kind = "download" | "source" | "system"`, `url_template`/`command`,
  `executables`

## Shim model

- `~/.ovm/shims/<tool>` entries dispatch through `ovm shim`
- argv[0] basename matching also works when the binary is hardlinked/renamed
- Resolution result is cached per process; no network, no rc-file writes

## Lockfile

`ovm.lock` (TOML): `[tools.<name>] version`, optional `checksum`, `url` —
consumed by `ovm install` for reproducible environments and CI.
