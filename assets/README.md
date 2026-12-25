# assets

Canonical branding sources and generated images for `open.version.manager`.

## Layout

```text
assets/
├── branding/
│   ├── svg/           # canonical logo.svg, favicon.svg, square.svg, og.svg
│   └── png/           # rendered PNG outputs
├── svg-to-png.sh      # render every */svg/*.svg -> sibling */png/*.png
└── sync-assets.sh     # sync branding into packages/landing/public/
```

## Regenerating

```sh
assets/svg-to-png.sh   # requires librsvg (brew install librsvg)
assets/sync-assets.sh  # requires rsvg-convert + ImageMagick for favicon.ico
```
