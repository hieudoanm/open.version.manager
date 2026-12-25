# Configuration

## Files

| File                    | Scope                          | Written by              |
| ----------------------- | ------------------------------ | ----------------------- |
| `$OVM_HOME/config.toml` | user defaults                  | `ovm use` (no `--path`) |
| `.ovm.toml`             | project pins                   | `ovm use --path`        |
| `.tool-versions`        | project pins (asdf-compatible) | hand-edited             |
| `ovm.lock`              | resolved versions              | `ovm lock`              |

## `~/.ovm/config.toml`

```toml
[tools]
node = "22"
python = ">=3.12"
```

## `.ovm.toml`

```toml
[tools]
node = "22.11.0"
python = "~3.13"
```

Project discovery walks up from the working directory and uses the nearest
`.ovm.toml`, falling back to `.tool-versions` at the same level:

```text
nodejs 22.11.0
python 3.13.1
```

## Environment

- `OVM_HOME` — override the data directory (default `~/.ovm`).
