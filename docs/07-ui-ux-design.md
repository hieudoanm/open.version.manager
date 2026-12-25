# 07 — UI/UX design

## CLI

- Output is plain text, monochrome, grep-friendly: `ovm current` → version only
  on stdout.
- Tables align with fixed-width columns (`ovm list`); missing data shows `—`.
- Errors are one-line `ovm:`-prefixed messages on stderr with an
  actionable hint (e.g. `run ovm install node@22.14.0`).
- `--help` text is the documentation; hidden commands (`shim`, `exec`) are
  `#[command(hide = true)]`.
- `ovm tui` is a ratatui alternate-screen interface: left tool table, right
  detail plus installed/remote panes, monochrome with cyan focus. It is
  local-first; network and uninstall operations run on background threads and
  report stage-level progress in the operation log. Keys: `j/k`/arrows move,
  `Tab` cycles focus, `/` filters tools, `v` loads remote versions, `f` cycles
  stable/all/compatible remote filters, `Enter` installs the selected remote
  version, `i` enters a version requirement, `m` marks a version, `x` confirms
  single or bulk uninstall, `d` toggles doctor, `l` opens a scrollable operation log, `c` requests cooperative
  cancellation, `u` sets a user default, `p` writes a project pin, `r`
  refreshes, `q` exits.

## Landing (`packages/landing`)

- Next.js 16 App Router, `output: "export"`, Tailwind CSS v4 + DaisyUI 5.
- Themes `openvm-light` (default) / `openvm-dark`, persisted in
  `localStorage['openvm-theme']`; fully rounded monochrome `.btn` pills.
- Shared `components/molecules/` (Navbar, Hero, Features, CTA, Footer,
  SectionHead, Terminal, ThemeToggle) are byte-identical across `hieudoanm/*`
  landing repos — content via props only.
- Single route `/` plus SEO/GEO files: `sitemap.ts`, `robots.ts`, `manifest.ts`,
  `public/{humans,llms,llms-full,index}.md/txt`, `og.png`.
- No gradients, no decorative badges; monospace only for commands/output.
- Brand glyph: Phosphor `PiStack` on `#111` rounded tile (`assets/`).

## Design rules (AI-unslop)

Real CLI output in demos, obvious primary CTA, tabular numerals, purposeful
animation only.


## Desktop diagnostics

OVM Desktop exposes the same core diagnostic report through its Doctor button:
state paths, plugin count, shim count, broken shims and whether the shim
directory is on `PATH`. The sidebar and detail panes scroll independently.
