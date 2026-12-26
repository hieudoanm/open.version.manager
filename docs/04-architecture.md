# 04 — Architecture

## Workspace

```text
open.version.manager/
├── Cargo.toml              # workspace: members crates/*, pinned deps
├── crates/
│   ├── ovm-core/           # library — all domain logic
│   └── ovm-cli/            # CLI package: lib (commands/fetch/cache/MCP/TUI) + bin (shim dispatch)
├── packages/landing/       # Next.js static-export marketing site
├── assets/                 # branding sources → packages/landing/public
└── docs/                   # this spec series
```

## Dependency direction

```text
ovm-cli (bin+lib) ──▶ ovm-core ──▶ std only + serde/toml/thiserror/dirs
ovm-desktop ─────▶ ovm-cli fetch/report + ovm-core
```

`ovm-core` never depends on clap or process spawning; `ovm-cli` owns network,
archive extraction, shim execution, JSON reports and MCP stdio framing. The
desktop orchestrates those library operations rather than reimplementing them.

## Data flow

```text
shell ──▶ shim (~/.ovm/shims/node) or argv[0] dispatch
      ──▶ ovm shim node --version
      ──▶ resolve(paths, registry, "node", cwd, installed)
            1. ProjectConfig::discover(cwd)   (.ovm.toml | .tool-versions)
            2. UserConfig::load(config.toml)
            3. pick highest satisfying installed version
      ──▶ exec ~/.ovm/installs/node/<ver>/bin/node --version
```

## State layout (`$OVM_HOME` or `~/.ovm`)

```text
.ovm/
├── config.toml        # user defaults ([tools] table)
├── installs/<tool>/<version>/bin/…   # versioned installs
│   └── .ovm-provenance.toml          # source/checksum/installer metadata
├── installs/<tool>/.<version>.tmp-*  # hidden staged installs during extraction
├── installs/<tool>/.<version>.backup-* # rollback copies during replacement
├── shims/<tool>       # PATH shims (`.exe` copies on Windows)
├── plugins/*.toml     # custom plugin definitions
├── cache/             # downloaded runtime archives + metadata
│   └── corepack/      # Corepack package-manager cache (not pruned as an artifact)
├── windows-user-path.backup # Windows user PATH backup from `setup --apply-path`
└── (per-project) ovm.lock
```

## Key decisions

- **Config over env**: project files are discovered by ancestor walk (nearest
  wins), matching mise/asdf conventions.
- **Data-driven plugins**: builtin registry + TOML files; `PluginKind` separates
  download/source/system strategies so fetchers can be added per-kind without
  touching resolution.
- **Shim via argv[0]**: the `ovm` binary doubles as every tool's shim —
  hardlink/copy/symlink into `~/.ovm/shims/` and dispatch on the file stem. No
  per-tool shim code.
- **Lockfile in TOML**: same parser as config; exact versions plus optional
  checksum/source provenance are consumed by `ovm sync`.
- **Shared reports**: CLI JSON, TUI diagnostics, desktop doctor and MCP use the
  same inventory/doctor/outdated report layer instead of divergent formatting
  logic.
- **Staged activation**: archive installers write hidden sibling staging
  directories and activate only after executable/provenance verification. A
  replaced directory is preserved as a hidden rollback copy, and an interrupted
  replacement is recovered before reinstalling.
