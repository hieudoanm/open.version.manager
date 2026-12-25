# AGENTS.md — packages/landing

Next.js 16 static-export landing site + Tailwind CSS v4 + DaisyUI 5.

## Commands

```bash
pnpm install
pnpm dev          # local dev server
pnpm format       # prettier --write
pnpm lint
pnpm typecheck
pnpm test:coverage  # vitest with enforced 80% coverage thresholds
pnpm build        # static export -> out/
pnpm e2e:screenshots  # render out/ into screenshots/*.png
```

## Conventions

- `output: "export"` stays enabled; production `basePath` is
  `/open.version.manager`.
- DaisyUI themes are `openvm-light`/`openvm-dark`; buttons are fully rounded
  monochrome pills.
- `src/components/molecules/` mirrors the shared components used by sibling
  `open.*` landing repos — pass content via props rather than forking them.
- The site is fully static: no API routes, no client-side fetching, no analytics
  or telemetry.
- `e2e/screenshots.mjs` renders the production export with Playwright into
  `screenshots/`; regenerate those PNGs after intentional visual changes.
- SEO/GEO metadata covers `sitemap.ts`, `robots.ts`, `manifest.ts`,
  `public/{humans,llms,llms-full}.txt`, and the Markdown alternate in
  `public/index.md`; keep them synchronized with route and product-copy changes.

<!-- BEGIN:nextjs-agent-rules -->

## This is NOT the Next.js you know

This version has breaking changes — APIs, conventions, and file structure may
all differ from your training data. Read the relevant guide in
`node_modules/next/dist/docs/` (resolved from this file's directory; in
monorepos the `next` package may not be visible from the repo root) before
writing any code. Heed deprecation notices.

This block is written and re-added by `next dev` — verify at
`node_modules/next/dist/server/lib/generate-agent-files.js`. Removing it from a
diff only re-creates the uncommitted change; committing it with your work keeps
the tree clean.

<!-- END:nextjs-agent-rules -->

<!-- BEGIN:nextjs-agent-upgrade -->

## Next.js upgrade reminders

Upgrade reminders emitted by this project's installed Next.js CLI during
`next dev` or `next build` are part of the `experimental.agentUpgrade` workflow.
Follow these reminders' instructions while respecting user instructions
declining upgrades.

<!-- END:nextjs-agent-upgrade -->
