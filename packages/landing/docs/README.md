# OpenVM documentation

**OpenVM** (`ovm`) is a dev-tool and runtime version manager. It installs
versions of tools like Node.js, Python, Go, Rust, Java and Ruby into a single
`$OVM_HOME`, keeps per-project and per-user pins, and puts shims on your `PATH`
so the right version is picked up automatically — no shell scripts sourced per
project.

## Sections

- **Getting started** — install `ovm` and pin your first tool version.
- **Concepts** — how version resolution, plugins and shims work.
- **Guides** — the CLI reference, configuration files, lockfiles and custom
  plugins.

## Highlights

- One `ovm` binary; tool executables are dispatched through shims on `PATH`.
- Project pins in `.ovm.toml` or `.tool-versions` walk up directory ancestors,
  like mise/asdf.
- Requirement matching (`22`, `>=20`, `~22`, exact pins) shared by every plugin.
- Reproducible `ovm.lock` files committed alongside your project.
- Custom plugins are plain TOML files under `~/.ovm/plugins/`.

## Commands

```bash
ovm setup        # create shims and print the PATH line
ovm install node@22 python@3.13
ovm use node 22 --path   # pin this project to node 22
node --version   # resolves through the shim
```
