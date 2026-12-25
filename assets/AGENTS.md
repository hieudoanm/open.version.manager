# AGENTS.md — assets

Rules for working in `assets/`.

## Structure

- `branding/svg/*.svg` are canonical sources.
- `branding/png/*.png` are generated outputs — never edit them directly.

## Commands

```bash
./assets/svg-to-png.sh
./assets/sync-assets.sh
```

## Conventions

- Brand glyphs must come from `react-icons/pi` (Phosphor), currently `PiStack`;
  do not hand-draw replacement glyphs.
- Keep the identity monochrome. Gray is allowed for secondary text only.
- After changing an SVG, regenerate PNGs and run `sync-assets.sh` so the landing
  `public/` assets stay in sync.

## Validation

Regenerated PNGs and synced landing assets are committed alongside SVG changes.
