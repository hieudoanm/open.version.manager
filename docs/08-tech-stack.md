# 08 — Tech stack

| Layer           | Choice                                                                            | Why                                                |
| --------------- | --------------------------------------------------------------------------------- | -------------------------------------------------- |
| CLI core        | Rust 2024, rust-version 1.89                                                      | single static binary, fast startup                 |
| CLI parsing     | clap 4 (derive)                                                                   | standard for sibling `open.*`/`companion.*` CLIs   |
| Config/lockfile | TOML via `toml` + `serde`                                                         | human-editable, matches `.tool-versions` ecosystem |
| Errors          | `thiserror`                                                                       | lightweight, no anyhow in the library              |
| Archives/hashing | `zip` (deflate only), `sha2`, `hex`                                              | cross-platform zip extraction + checksum verification |
| JSON            | `serde_json`                                                                      | `--json` output, upstream APIs and MCP framing      |
| Terminal UI     | `ratatui` + `crossterm`                                                           | local interactive version-management workflows      |
| Paths           | `dirs`                                                                            | cross-platform home/config dirs                    |
| Landing         | Next.js 16 static export, Tailwind v4, DaisyUI 5                                  | shared `hieudoanm/*` landing conventions           |
| JS tooling      | pnpm 12 + Turborepo, Node 26                                                      | workspace standard                                 |
| Quality         | rustfmt + clippy `-D warnings`, eslint, prettier, vitest 80% coverage, commitlint | repo gates                                         |
| CI              | GitHub Actions (`ci-cli`, `ci-landing`, `ci-release`)                             | mirrors `make check`                               |

## Pinned dependencies

All Rust deps pinned with `=` in root `Cargo.toml` (`[workspace.dependencies]`);
JS deps pinned exactly (Renovate `rangeStrategy: "pin"`).

## Explicitly not used

- No async runtime (resolution is synchronous fs reads)
- No HTTP client in `ovm-core` — fetching is a CLI/plugin-fetcher concern; the
  CLI currently shells out to platform `curl` rather than adding a large TLS
  dependency tree
- No Tauri/Electron/webview anywhere
