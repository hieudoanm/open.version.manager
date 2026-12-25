# 05 — Data model

All schemas are TOML unless noted. State lives under `$OVM_HOME` (default
`~/.ovm`); project files live in the repository.

## `~/.ovm/config.toml` — user defaults

```toml
[tools]
node = "22"
python = "~3.13"
```

`UserConfig { tools: BTreeMap<String, String> }` — requirement strings, not
resolved versions.

## `.ovm.toml` — project pins

```toml
[tools]
node = "22.14.0"
python = "3.13"
```

Equivalent asdf-style `.tool-versions` (nearest ancestor wins; `.ovm.toml` is
checked first in each directory):

```text
node 22.14.0
python 3.13
```

`ProjectConfig { pins: Vec<Pin{tool, req}>, path }`.

## `~/.ovm/plugins/<name>.toml` — custom plugin

```toml
name = "deno"
executables = ["deno", "deno_fmt"]
kind = "download"            # download | source | system
url_template = "https://github.com/denoland/deno/releases/download/v{version}/deno-{version}-x86_64-unknown-linux-gnu.zip"
versions_url = "https://api.github.com/repos/denoland/deno/releases"
latest = "2.4.0"

# kind = "source" instead uses:
# command = ["cargo", "install", "--locked", "deno"]
```

## `ovm.lock` — project lockfile

```toml
version = 1

[tools.node]
version = "22.14.0"
checksum = "sha256:…"        # optional until fetchers land
url = "https://nodejs.org/dist/v22.14.0/…"
```

`Lockfile { version: u32, tools: BTreeMap<String, LockedTool> }`.

## Requirement grammar (`Version::satisfies`)

| Req            | Meaning                           |
| -------------- | --------------------------------- |
| `22`           | any `22.x.y` (release line)       |
| `22.14`        | any `22.14.x`                     |
| `22.14.0`      | exactly `22.14.0`                 |
| `>=20`         | `>= 20.0.0`                       |
| `~3.12`        | `>=3.12.0`, same major+minor line |
| `latest` / `*` | unpinned — resolves to itself     |

Versions parse `v`-prefixes and `-pre`/`+build` suffixes; ordering is numeric
per dotted component.
