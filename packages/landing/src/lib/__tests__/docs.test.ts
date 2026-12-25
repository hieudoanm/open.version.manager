import { describe, expect, it } from 'vitest';
import { getDocPages } from '../docs';
import { DOC_SECTIONS, sectionLabel } from '../sections';

describe('getDocPages', () => {
  const pages = getDocPages();

  it('includes the docs index page with an empty slug', () => {
    const index = pages.find((p) => p.slug === '');
    expect(index).toBeDefined();
    expect(index?.title).toContain('OpenVM');
  });

  it('produces slugs without the .md extension', () => {
    const slugs = pages.map((p) => p.slug);
    expect(slugs).toContain('getting-started/quickstart');
    expect(slugs).toContain('concepts/resolution');
    expect(slugs).toContain('guides/cli-reference');
    expect(slugs.every((s) => !s.endsWith('.md'))).toBe(true);
  });

  it('renders markdown to html with heading ids and a toc', () => {
    const page = pages.find((p) => p.slug === 'getting-started/quickstart');
    expect(page).toBeDefined();
    expect(page?.html).toContain('<h1 id=');
    expect(page?.toc.length).toBeGreaterThan(0);
    expect(page?.toc[0].level).toBeGreaterThanOrEqual(2);
  });

  it('strips tags for the plain-text search index', () => {
    const page = pages.find((p) => p.slug === '');
    expect(page?.text).not.toContain('<');
    expect(page?.text.length).toBeGreaterThan(0);
  });

  it('points links escaping the docs tree at the repo blob', () => {
    const html = pages.find((p) => p.slug === 'guides/cli-reference');
    expect(html?.html).toContain(
      'https://github.com/hieudoanm/open.version.manager/blob/master/README'
    );
  });

  it('rewrites relative .md links to docs routes', () => {
    const html = pages.find((p) => p.slug === 'concepts/plugins');
    expect(html?.html).toContain('/docs/guides/custom-plugins/');
  });

  it('sorts pages by file path', () => {
    const slugs = pages.map((p) => p.slug);
    expect(slugs).toEqual([...slugs].sort());
  });
});

describe('DOC_SECTIONS', () => {
  it('covers the top-level doc directories', () => {
    const ids = DOC_SECTIONS.map((s) => s.id);
    expect(ids).toEqual(['getting-started', 'concepts', 'guides']);
  });

  it('labels known sections and falls back to the id', () => {
    expect(sectionLabel('guides')).toBe('Guides');
    expect(sectionLabel('unknown')).toBe('unknown');
  });
});
