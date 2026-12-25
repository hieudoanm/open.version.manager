# 03 — User stories

## Install & pin

- As a developer, I can `ovm install node@22` so the runtime is available
  without touching my system package manager.
- As a developer, I can commit `.ovm.toml` (or `.tool-versions`) so every
  teammate and CI job resolves identical tool versions.
- As a developer, I can `ovm use --path node@22` so the pin is written in the
  format my team already reviews.

## Resolution

- As a developer, running `node --version` inside a pinned project gives me the
  project version; outside it, my global default — with zero shell configuration
  changes after the one-time PATH setup.
- As a CI author, `ovm lock` + `ovm sync` reproduces exact locked tool versions
  on every runner and fails when artifact provenance no longer matches.

## Inspection

- As a developer, `ovm list` shows at a glance which version each tool resolves
  to and where the pin came from (project vs user).
- As a developer, `ovm current node` is scriptable (only the version on
  stdout); `ovm list` and `--json` expose source/provenance details.

## Maintenance

- As a developer, `ovm outdated` shows which pinned lines have compatible
  updates, and `ovm upgrade` installs them without changing the requirement.
- As a developer, `ovm prune --dry-run` shows unreferenced versions before I
  explicitly authorize deletion with `--yes`.
- As a developer, `ovm tui` lets me browse remote versions, filter tools, mark
  versions for removal, watch operation progress and inspect doctor state.
- As an automation author, `--json` output and `ovm mcp` expose stable
  machine-readable inventory, resolution and diagnostic operations.

## Extensibility

- As a developer, I can drop `~/.ovm/plugins/deno.toml` to manage a tool the
  builtin registry doesn't cover — no rebuild required.

## Acceptance criteria (v1)

- `ovm install` records installs under `~/.ovm/installs/<tool>/<version>/`
- `ovm use` writes valid TOML that `ovm-core` round-trips
- `ovm shim` execs the resolved binary and propagates its exit code
- All commands work with `OVM_HOME` pointed at a temp dir (hermetic tests)
- `ovm sync` installs exact lockfile versions and fails on provenance mismatch
- `ovm bench` reports shim resolution latency and fails above the 10ms mean
  target
