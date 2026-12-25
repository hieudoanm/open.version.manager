# AGENTS.md — crates/ovm

`ovm` package — the OpenVM CLI (`ovm` binary + `ovm` library). Root `AGENTS.md`
conventions apply.

## Structure

- `src/lib.rs` — `ovm` library: `Cli`/`Commands` clap definitions and all
  command implementations (`install`, `use`, `list`, `current`, `lock`, `which`,
  `plugins`, `doctor`, plus hidden `shim`/`exec` plumbing). `parse_spec()`
  splits `tool@version`.
- `src/main.rs` — thin `ovm` binary: argv[0] stem matching a plugin executable
  re-dispatches to `ovm shim <tool>` before clap parsing.

## Commands

```bash
cargo run -p ovm -- --help
cargo test -p ovm
cargo clippy -p ovm --all-targets -- -D warnings
```

## Rules

- `main.rs` stays a thin shim dispatcher — no command logic there; all behavior
  lives in `lib.rs`/`ovm-core` so it stays testable.
- Shim dispatch must not break real `ovm` subcommands: the argv rewrite only
  fires when argv[0]'s stem is a known tool and argv[1] is not a subcommand.
- User-facing strings use `ovm` (binary) / `OpenVM` (product); paths use
  `$OVM_HOME`/`~/.ovm`, config `.ovm.toml`, lock `ovm.lock`.
- `install` currently records the install layout and plugin kind; real archive
  fetching lands with plugin fetchers — keep the dry-run/record split intact
  when extending it.

## Validation

`cargo test -p ovm` + clippy `-D warnings` + fmt clean; manual smoke:
`OVM_HOME=/tmp/ovm cargo run -p ovm -- doctor`.
