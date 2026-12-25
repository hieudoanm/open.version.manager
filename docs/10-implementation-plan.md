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
- Done: checksum/source provenance recorded into `ovm.lock`, exact `ovm sync`,
  `outdated`/`upgrade`/`prune`, Rust component management, parallel bulk
  install/upgrade operations and machine-readable output
- Done: verified staging/rollback installation, cache management, exact Java
  update resolution, Linux ARM64/musl and Windows ARM64 release targets, and
  real-host Windows validation workflows
- Remaining: generic plugin fetchers per `PluginKind` (archive, source command
  runner), generic version listing via `versions_url` and complete upstream
  signature verification

## Phase 3 — ecosystem

- `.tool-versions` write support (`--asdf` flag on `use`)
- `ovm env`/`ovm exec` shell integration helpers (`eval "$(ovm env)"`)
- Windows validation hardening beyond the manually dispatched runtime matrix
  (initial `.exe` shim/archive/target support and CI workflows are in)
- Done: MCP server exposing inventory, current, install, sync, outdated and
  doctor tools over stdio

## Phase 4 — polish

- Landing downloads page wired to release assets
- `scripts/install.sh` / `install-local.sh` curl-install helpers
- Done: `ovm bench` for shim resolution latency
- Remaining: byte-level download progress, process-tree cancellation and richer
  desktop bulk operations
