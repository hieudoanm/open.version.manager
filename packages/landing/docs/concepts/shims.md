# Shims

Shims are small executables placed in `$OVM_HOME/shims/` — one per executable
name a plugin provides (`node`, `npm`, `pip`, …).

When you run `node --version`, the shim:

1. Reads your working directory to find project pins.
2. Resolves the active version for `node`.
3. `exec`s the real binary inside `$OVM_HOME/installs/node/<version>/bin/`.

## Why shims

- **No shell hooks.** Nothing is sourced into your shell; the `PATH` line is set
  once.
- **Per-project switching is automatic.** `cd` into a directory with a different
  `.ovm.toml` and the next `node` call uses that version.
- **Transparent tooling.** Editors, scripts and CI see ordinary executables on
  `PATH` — they don't need to know about `ovm`.

`ovm which node` shows the shim path; `ovm current node` shows what it resolves
to and why.

## `ovm exec`

For one-off explicit versions without touching pins:

```bash
ovm exec node@22 --version
ovm exec python 3.13 -- pip list
```
