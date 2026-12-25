# ovm

The **OVM** command-line interface — dev tool and runtime version manager.
`src/lib.rs` implements every subcommand over `ovm-core`; `src/main.rs` is a
thin binary that also handles shim dispatch (when the executable name matches a
tool like `node`, argv is rewritten to `ovm shim node …`).

## Commands

```bash
ovm install node@22 python@3.13 [--dry-run]
ovm use node@22 [--path]        # global default or project pin (.ovm.toml)
ovm list                       # resolved + installed versions per tool
ovm current node               # resolved version and its source
ovm lock [tools…]               # write ovm.lock
ovm which node                 # path to the resolved binary
ovm plugins                    # list registry plugins
ovm doctor                     # print OVM paths
```

Hidden plumbing: `ovm shim <tool> [args…]` and `ovm exec <tool@ver> [args…]`.

## Build

```bash
cargo build -p ovm            # target/debug/ovm
cargo install --path crates/ovm --bin ovm
```

See `AGENTS.md` for conventions.
