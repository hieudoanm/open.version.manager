# 12 — Operations

## Telemetry stance

OVM is local-first: no accounts, analytics, crash reporting or network calls
outside explicit plugin fetches (`install`, version listing). The landing site
is fully static — no API routes, no client-side fetching.

## State inspection

```sh
ovm doctor                 # resolved paths, shims + plugin count
ovm doctor --json           # machine-readable diagnostics
ovm outdated                # lifecycle status for pinned/installed tools
ovm bench node              # shim latency benchmark
ovm cache list              # cached artifacts/metadata and reference state
ovm cache verify            # checksum-verify referenced cached artifacts
ovm verify --all            # executables/provenance/checksums per install
ovm migrate                 # read-only report for nvm/pyenv/asdf/mise presence
ls ~/.ovm/installs          # installed tool versions
cat ~/.ovm/config.toml      # user defaults
cat ovm.lock                # project lockfile
cat ~/.ovm/installs/node/*/.ovm-provenance.toml  # install provenance
```

## Troubleshooting

| Symptom                  | Check                                                            |
| ------------------------ | ---------------------------------------------------------------- |
| `ovm: no version pinned` | `ovm use <tool>@<ver>` or add to `.ovm.toml`/`.tool-versions`    |
| shim runs wrong version  | `ovm current <tool>` — project pin may shadow the global default |
| `not installed` on exec  | `ovm install <tool>@<resolved-version>`                          |
| state in wrong place     | `OVM_HOME` env override; `ovm doctor` shows the root in use      |
| missing rustfmt/clippy   | `ovm component add rustfmt clippy --toolchain <version>`         |
| corrupt/partial install  | `ovm repair` removes staging residue, recovers interrupted backups and recreates shims; reinstall versions it still reports broken |
| missing provenance warnings | `ovm verify` warnings affect reinstalls/auditing only; errors mean the install cannot execute |
| wrong versions after nvm/pyenv/asdf/mise | `ovm migrate <manager>` lists shell hooks that shadow ovm shims |
| stale/corrupt cache      | `ovm cache verify`, then `ovm cache prune --yes` or `ovm cache clean --yes` after reviewing the plan |
| offline/corporate mirror | use `OVM_OFFLINE=1` with a warmed metadata/artifact cache for direct archive runtimes or `OVM_MIRROR=<origin>`   |

## Lifecycle operations

```sh
ovm outdated
ovm upgrade node 22 --dry-run
ovm upgrade --all
ovm prune --dry-run
ovm prune --yes              # destructive; review the dry-run first
ovm cache prune --dry-run
ovm cache prune --yes        # deletes unreferenced runtime archives
ovm cache clean --yes        # deletes runtime archives + refreshable metadata
ovm repair                   # shims + staging residue + corrupt cache cleanup
ovm lock
ovm sync
```

`prune` only understands references visible in the current project, user
defaults and aliases. Versions used exclusively by other projects can therefore
appear unreferenced; always review `--dry-run` output before `--yes`.

## Reset

```sh
rm -rf ~/.ovm                # full reset (installs, config, shims, cache)
```

Project pins are repo files — delete `.ovm.toml`/`.tool-versions`/`ovm.lock` to
unpin.

## Security

- Plugin `url_template`/`command` are user-controlled TOML — treat
  `~/.ovm/plugins/` like shell rc files.
- Install provenance records source URL, checksum, installer version and time
  in `.ovm-provenance.toml`; `ovm lock` copies the first artifact checksum/URL
  into `ovm.lock` when available and `ovm sync` fails closed on mismatch.
- This is not complete signature verification: checksums depend on the same
  upstream channel unless users pin and distribute trusted lockfiles.
- `ovm self-update` is explicit and keeps the previous binary as `.backup`
  beside the executable for manual rollback, but release authentication is
  currently checksum-based rather than a separate signing key.
- No secrets are stored; config contains only tool requirements.
