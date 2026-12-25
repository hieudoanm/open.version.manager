# ovm-cli

The **OVM** command-line interface — a dev tool and runtime version manager.
`src/lib.rs` implements the command surface over `ovm-core`; `src/fetch.rs`
contains the runtime downloaders; `src/main.rs` is a thin binary that handles
shim dispatch (when the executable name matches a tool like `node`, argv is
rewritten to `ovm shim node …`).

## Commands

```bash
ovm setup                         # create shims and print PATH setup
ovm install node@22 python@3.13   # or: ovm install node 22 python 3.13
ovm install go 1.23 rust stable
ovm use node 22 [--path]          # global default or project pin (.ovm.toml)
ovm uninstall node 22
ovm alias node default 22         # nvm-style aliases
ovm unalias node default
ovm list                          # resolved + installed versions per tool
ovm ls-remote node                # remote versions
ovm current node                  # resolved version
ovm lock [tools…]                 # write ovm.lock
ovm which node                    # path to the resolved binary
ovm plugins                       # list registry plugins
ovm doctor                        # diagnose paths and shim PATH setup
ovm tui                           # interactive ratatui UI (alias: ui)
```

Project pins are read from `.ovm.toml`, `.tool-versions`, `.nvmrc`,
`.node-version`, `.python-version`, `.go-version`, `.rust-toolchain` and
`rust-toolchain.toml`. Node installations expose `pnpm` and `yarn` through
Corepack; Corepack honors each project's `packageManager` field and stores its
cache under `$OVM_HOME/cache/corepack` unless `COREPACK_HOME` is already set.
Hidden plumbing: `ovm shim <tool> [args…]`.

## Build

```bash
cargo build -p ovm-cli             # target/debug/ovm
cargo install --path crates/ovm-cli --bin ovm
```

See `AGENTS.md` for conventions.
