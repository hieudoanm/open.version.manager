# @open.version.manager/landing

Static landing site for
[open.version.manager](https://github.com/hieudoanm/open.version.manager) —
OpenVM, a dev tool and runtime version manager written in Rust. Next.js 16
static export + Tailwind CSS v4 + DaisyUI 5.

Deployed to GitHub Pages at <https://hieudoanm.github.io/open.version.manager/>.

## Develop

From the repository root:

```bash
pnpm install
pnpm --filter @open.version.manager/landing dev
pnpm --filter @open.version.manager/landing lint
pnpm --filter @open.version.manager/landing typecheck
pnpm --filter @open.version.manager/landing test:coverage
pnpm --filter @open.version.manager/landing build   # static export → packages/landing/out/
pnpm --filter @open.version.manager/landing e2e:screenshots
```

`e2e:screenshots` serves the production `out/` export with the
`/open.version.manager` basePath and writes 16:9 PNGs to `screenshots/`.

## SEO and GEO

The static export includes canonical/social metadata, Open Graph images, JSON-LD
structured data, `sitemap.xml`, crawler-friendly `robots.txt`, a web app
manifest, `humans.txt`, `llms.txt`, `llms-full.txt`, and a Markdown alternate
for `/`. Keep those files synchronized when product copy, routes or install
instructions change.

See `AGENTS.md` for structure and conventions.
