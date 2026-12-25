# CLI reference

## Commands

| Command                             | Description                                               |
| ----------------------------------- | --------------------------------------------------------- |
| `ovm setup`                         | Create shims and print the `PATH` line                    |
| `ovm install <spec>…`               | Install `tool@version` specs; `--dry-run` prints the plan |
| `ovm use <tool> [version] [--path]` | Set a user default or project pin                         |
| `ovm uninstall <tool> [version]`    | Remove an installed version                               |
| `ovm list`                          | List installed tools and resolved versions                |
| `ovm ls-remote [tool]`              | List remote versions for supported runtimes               |
| `ovm current <tool>`                | Show the resolved version and its source                  |
| `ovm lock [tools…]`                 | Record resolved versions into `ovm.lock`                  |
| `ovm which <tool>`                  | Print the executable path for a tool shim                 |
| `ovm plugins`                       | List plugins known to the registry                        |
| `ovm doctor`                        | Print OpenVM paths for debugging                          |

## Spec syntax

Most commands accept `tool@version` or `tool version`:

```bash
ovm install node@22 python@3.13
ovm install node 22 python 3.13
ovm use node@22 --path
ovm exec node@22 -- npm --version
```

## Aliases

`i` → `install`, `remove` → `uninstall`, `ls` → `list`, `list-remote` →
`ls-remote`, `run` → `exec`.

## Hidden plumbing

`ovm shim <tool> [args…]` is what shim binaries dispatch to; `ovm exec` is the
user-facing equivalent. Neither needs to be called directly.

## See also

- [Repository README](../../README.md) — project overview and links.
