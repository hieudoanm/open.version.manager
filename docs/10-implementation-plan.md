# 10 — Implementation plan

## Phase 1 — scaffold (this commit)

- Workspace + crates `ovm-core`/`ovm` with config, plugins, resolution,
  lockfile, CLI commands, shim dispatch
- Landing shell (adapted shared molecules), docs series, CI workflows, assets
  pipeline

## Phase 2 — real installs

- Plugin fetchers per `PluginKind`: archive download (ureq/reqwest + tar/zip
  extraction) for builtin tools; `source` command runner; checksum verification
  (sha256) recorded into `ovm.lock`
- `ovm install` creates `bin/` entries + `~/.ovm/shims/` links
- `ovm outdated` / `ovm upgrade` / `ovm uninstall` / `ovm prune`
- Version listing via `versions_url` (JSON index per plugin)

## Phase 3 — ecosystem

- `.tool-versions` write support (`--asdf` flag on `use`)
- `ovm env`/`ovm exec` shell integration helpers (`eval "$(ovm env)"`)
- Windows shim strategy (hardlink + `.exe` resolution already stubbed)
- MCP server exposing resolve/install tools (pattern from sibling repos)

## Phase 4 — polish

- Landing downloads page wired to release assets
- `scripts/install.sh` / `install-local.sh` curl-install helpers
- Benchmarks for shim resolution latency
