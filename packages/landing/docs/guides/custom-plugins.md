# Custom plugins

Custom plugins live in `$OVM_HOME/plugins/*.toml` and are merged over the
builtin registry — a plugin with a builtin name overrides it.

## Format

```toml
name = "deno"
executables = ["deno", "deno fmt"]
kind = "download"
url_template = "https://github.com/denoland/deno/releases/download/v{version}/deno-{target}.zip"
versions_url = "https://api.github.com/repos/denoland/deno/releases"
latest = "2.4.0"
```

## Fields

| Field          | Required       | Meaning                                              |
| -------------- | -------------- | ---------------------------------------------------- |
| `name`         | yes            | Plugin/tool name used in specs (`deno@2`)            |
| `executables`  | yes            | Executable names that get shims                      |
| `kind`         | yes            | `download` or `command`                              |
| `url_template` | for `download` | Archive URL; `{version}` and `{target}` placeholders |
| `command`      | for `command`  | Install command run per version                      |
| `versions_url` | no             | Endpoint `ovm ls-remote` queries                     |
| `latest`       | no             | Version reported when nothing is pinned              |

## Example: command plugin

```toml
name = "terraform"
executables = ["terraform"]
kind = "command"
command = ["tfenv", "install", "{version}"]
```

After dropping the file, `ovm plugins` lists it and `ovm install deno@2`
resolves through it like any builtin tool.
