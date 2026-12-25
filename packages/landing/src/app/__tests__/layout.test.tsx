import { renderToStaticMarkup } from 'react-dom/server';
import { describe, expect, it } from 'vitest';
import RootLayout, { metadata } from '../layout';

const renderLayout = () =>
  renderToStaticMarkup(
    <RootLayout>
      <p>page content</p>
    </RootLayout>
  );

describe('RootLayout', () => {
  it('renders children with the shared navbar and footer', () => {
    const html = renderLayout();

    expect(html).toContain('page content');
    expect(html).toContain('OpenVM');
    expect(html).toContain('dev tool version manager · MIT licensed');
    expect(html).toContain(
      'href="https://github.com/hieudoanm/open.version.manager"'
    );
    expect(html).toContain('rel="describedby"');
    expect(html).toContain('href="/llms.txt"');
  });

  it('embeds the theme initializer and rich JSON-LD graph', () => {
    const html = renderLayout();
    expect(html).toContain('openvm-theme');

    const jsonSource =
      /<script type="application\/ld\+json">(.*?)<\/script>/.exec(html)?.[1];
    expect(jsonSource).toBeTruthy();
    const jsonLd = JSON.parse(jsonSource ?? '{}') as {
      '@graph': { '@type': string; featureList?: string[] }[];
    };
    const types = jsonLd['@graph'].map((node) => node['@type']);
    expect(types).toEqual(
      expect.arrayContaining([
        'Person',
        'WebSite',
        'SoftwareApplication',
        'SoftwareSourceCode',
      ])
    );
    const app = jsonLd['@graph'].find(
      (node) => node['@type'] === 'SoftwareApplication'
    );
    expect(app?.featureList).toContain('Shim-based PATH resolution');
  });

  it('exports complete search and social metadata', () => {
    expect(metadata.metadataBase?.toString()).toBe(
      'https://hieudoanm.github.io/open.version.manager/'
    );
    expect(metadata.applicationName).toBe('OpenVM');
    expect(metadata.description).toContain('version manager');
    expect(metadata.openGraph).toMatchObject({ type: 'website' });
    expect(metadata.twitter).toMatchObject({ card: 'summary_large_image' });
    expect(metadata.robots).toMatchObject({ index: true, follow: true });
    expect(metadata.alternates).toMatchObject({
      canonical: '/',
      types: {
        'text/markdown': [
          { url: '/index.md', title: 'OpenVM overview in Markdown' },
        ],
      },
    });
  });
});
