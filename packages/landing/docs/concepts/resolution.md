# Version resolution

When a shim fires, `ovm` resolves a concrete version for the tool by walking the
following sources, highest priority first:

1. **Project pin** — the nearest `.ovm.toml` `[tools]` entry (or
   `.tool-versions` line) found by walking up from the working directory.
2. **Lock file** — `ovm.lock` in the project directory, when present.
3. **User default** — `~/.ovm/config.toml`, written by `ovm use` without
   `--path`.
4. **Latest known** — the plugin's recorded `latest` version, if any.

## Requirement syntax

Pins and installs accept the same requirement strings:

| Requirement | Meaning                              |
| ----------- | ------------------------------------ |
| `22`        | Latest 22.x                          |
| `22.11`     | Latest 22.11.x                       |
| `22.11.0`   | Exactly 22.11.0                      |
| `>=20`      | Any version ≥ 20                     |
| `~22.11`    | ≥22.11, <22.12                       |
| `lts`       | Plugin-defined alias where supported |

## Where versions live

Each installed version is unpacked under `$OVM_HOME/installs/<tool>/<version>/`
with its executables in `bin/`. Shims in `$OVM_HOME/shims/` are tiny launchers
that ask `ovm` for the resolved version at call time — so changing a pin takes
effect immediately with no PATH or shell changes.
