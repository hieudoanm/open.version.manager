# 10 — Implementation plan

## Phase 1 — scaffold (this commit)

- Workspace + crates `ovm-core`/`ovm-cli` with config, plugins, resolution,
  lockfile, CLI commands, shim dispatch
- Landing shell (adapted shared molecules), docs series, CI workflows, assets
  pipeline

## Phase 2 — real installs (in progress)

- Done: dedicated Node.js, Go, Python 3, Rust, Java, Kotlin, Bun, Deno and Ruby
  installers with SHA-256 verification (Ruby compiles via ruby-build),
  `~/.ovm/shims/` creation, `ovm uninstall`, nvm-style aliases, runtime-specific
  version files and `ls-remote`
- Remaining: generic plugin fetchers per `PluginKind` (archive, source command
  runner), checksums recorded into `ovm.lock`, `outdated`/`upgrade`/`prune`,
  generic version listing via `versions_url`

## Phase 3 — ecosystem

- `.tool-versions` write support (`--asdf` flag on `use`)
- `ovm env`/`ovm exec` shell integration helpers (`eval "$(ovm env)"`)
- Windows shim strategy (hardlink + `.exe` resolution already stubbed)
- MCP server exposing resolve/install tools (pattern from sibling repos)

## Phase 4 — polish

- Landing downloads page wired to release assets
- `scripts/install.sh` / `install-local.sh` curl-install helpers
- Benchmarks for shim resolution latency
