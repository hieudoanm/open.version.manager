# ovm-core

Core library for **OVM** — the dev tool and runtime version manager. Handles
version parsing and requirement matching, the `~/.ovm` filesystem layout,
user/project configuration, the plugin registry, version resolution, and
`ovm.lock` lockfiles. Framework-free; all I/O is confined to OVM state paths.

## Modules

| Module     | Contents                                                                                             |
| ---------- | ---------------------------------------------------------------------------------------------------- |
| `version`  | `Version` — parse/compare + `satisfies()` (`22`, `>=20`, `~3.12`, exact)                             |
| `paths`    | `OpenVmPaths` — `$OVM_HOME` or `~/.ovm` layout                                                       |
| `config`   | `UserConfig` (`config.toml`), `ProjectConfig` (`.ovm.toml`, `.tool-versions`, runtime version files) |
| `plugin`   | `Registry` — builtin + custom TOML plugins                                                           |
| `resolve`  | `resolve()` — project → user resolution order                                                        |
| `lockfile` | `Lockfile` — `ovm.lock` version/checksum/source records                                              |

## Commands

```bash
cargo test -p ovm-core
cargo clippy -p ovm-core --all-targets -- -D warnings
```

See `AGENTS.md` for conventions.
