# 05 — Data model

All schemas are TOML unless noted. State lives under `$OVM_HOME` (default
`~/.ovm`); project files live in the repository.

## `~/.ovm/config.toml` — user defaults

```toml
[tools]
node = "22"
python = "~3.13"

[aliases.node]
default = "22"
work = "22.14.0"
```

`UserConfig { tools, aliases }` — requirement strings, not resolved versions.
Aliases are expanded before requirement matching; the `default` alias is used
when a tool has no direct user default.

## `.ovm.toml` — project pins

```toml
[tools]
node = "22.14.0"
python = "3.13"
```

Equivalent asdf-style `.tool-versions` (nearest ancestor wins; `.ovm.toml` is
checked first in each directory). Runtime-specific files `.nvmrc`,
`.node-version`, `.python-version`, `.go-version`, `.rust-toolchain` and
`rust-toolchain.toml` are recognized as single-tool project pins:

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
checksum = "abcdef…"            # optional artifact sha256
url = "https://nodejs.org/dist/v22.14.0/…"
```

`Lockfile { version: u32, tools: BTreeMap<String, LockedTool> }`.

## `<install>/.ovm-provenance.toml` — install provenance

```toml
tool = "node"
version = "22.14.0"
installer = "ovm-cli 0.0.1"
installed_at_unix = 1770000000

[[artifacts]]
file = "node-v22.14.0-darwin-arm64.tar.gz"
url = "https://nodejs.org/dist/v22.14.0/node-v22.14.0-darwin-arm64.tar.gz"
checksum = "abcdef…"
```

Written after successful installs when the fetcher knows artifact metadata.
`ovm lock` copies the first artifact checksum/URL into `ovm.lock`; `ovm sync`
fails closed when locked metadata disagrees with installed provenance.

## Requirement grammar (`Version::satisfies`)

| Req            | Meaning                           |
| -------------- | --------------------------------- |
| `22`           | any `22.x.y` (release line)       |
| `22.14`        | any `22.14.x`                     |
| `22.14.0`      | exactly `22.14.0`                 |
| `>=20`         | `>= 20.0.0`                       |
| `~3.12`        | `>=3.12.0`, same major+minor line |
| `latest` / `lts` | highest installed numeric version locally |

Versions parse `v`-prefixes and `-pre`/`+build` suffixes; ordering is numeric
per dotted component.
