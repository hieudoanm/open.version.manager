# 12 — Operations

## Telemetry stance

OVM is local-first: no accounts, analytics, crash reporting or network calls
outside explicit plugin fetches (`install`, version listing). The landing site
is fully static — no API routes, no client-side fetching.

## State inspection

```sh
ovm doctor                 # resolved paths + plugin count
ls ~/.ovm/installs          # installed tool versions
cat ~/.ovm/config.toml      # user defaults
cat ovm.lock                # project lockfile
```

## Troubleshooting

| Symptom                  | Check                                                            |
| ------------------------ | ---------------------------------------------------------------- |
| `ovm: no version pinned` | `ovm use <tool>@<ver>` or add to `.ovm.toml`/`.tool-versions`    |
| shim runs wrong version  | `ovm current <tool>` — project pin may shadow the global default |
| `not installed` on exec  | `ovm install <tool>@<resolved-version>`                          |
| state in wrong place     | `OVM_HOME` env override; `ovm doctor` shows the root in use      |

## Reset

```sh
rm -rf ~/.ovm                # full reset (installs, config, shims, cache)
```

Project pins are repo files — delete `.ovm.toml`/`.tool-versions`/`ovm.lock` to
unpin.

## Security

- Plugin `url_template`/`command` are user-controlled TOML — treat
  `~/.ovm/plugins/` like shell rc files.
- Checksums in `ovm.lock` are verified at install time once fetchers land
  (sha256, Phase 2).
- No secrets are stored; config contains only tool requirements.
