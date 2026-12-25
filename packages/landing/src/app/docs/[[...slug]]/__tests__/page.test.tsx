import { describe, expect, it } from 'vitest';
import DocsPage, { generateMetadata, generateStaticParams } from '../page';

describe('docs [[...slug]] page', () => {
  it('generates static params for every doc page', () => {
    const params = generateStaticParams();
    expect(params.length).toBeGreaterThan(0);
    expect(params).toContainEqual({ slug: [] });
    expect(params).toContainEqual({ slug: ['getting-started', 'quickstart'] });
  });

  it('generates metadata for a known doc', async () => {
    const meta = await generateMetadata({
      params: Promise.resolve({ slug: ['getting-started', 'quickstart'] }),
    });
    expect(meta.title).toBe('Quickstart');
    expect(meta.alternates?.canonical).toBe(
      '/docs/getting-started/quickstart/'
    );
  });

  it('uses the index doc title for the docs root', async () => {
    const meta = await generateMetadata({ params: Promise.resolve({}) });
    expect(meta.title).toBe('OpenVM documentation');
    expect(meta.alternates?.canonical).toBe('/docs/');
  });

  it('renders a doc page element for a known slug', async () => {
    const el = await DocsPage({
      params: Promise.resolve({ slug: ['concepts', 'shims'] }),
    });
    expect(el).toBeTruthy();
  });
});
