import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import DocsTemplate from '../DocsTemplate';

const pages = [
  { slug: '', title: 'Overview', section: '' },
  {
    slug: 'getting-started/quickstart',
    title: 'Quickstart',
    section: 'getting-started',
  },
  { slug: 'guides/cli-reference', title: 'CLI reference', section: 'guides' },
];

const sections = [
  { id: 'getting-started', label: 'Getting started' },
  { id: 'guides', label: 'Guides' },
];

const doc = {
  slug: 'getting-started/quickstart',
  title: 'Quickstart',
  html: '<h2 id="install">Install</h2><p>Body</p>',
  toc: [{ id: 'install', text: 'Install', level: 2 }],
};

describe('DocsTemplate', () => {
  it('renders the article, sidebar nav and on-this-page toc', () => {
    render(<DocsTemplate doc={doc} pages={pages} sections={sections} />);
    expect(screen.getByText('Quickstart')).toBeInTheDocument();
    expect(screen.getByText('On this page')).toBeInTheDocument();
    expect(screen.getByText('Getting started')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Install' })).toHaveAttribute(
      'href',
      '#install'
    );
  });

  it('renders previous and next links', () => {
    render(<DocsTemplate doc={doc} pages={pages} sections={sections} />);
    expect(screen.getByText('Previous')).toBeInTheDocument();
    expect(screen.getByText('Next')).toBeInTheDocument();
    const links = screen.getAllByRole('link', { name: /CLI reference/ });
    expect(
      links.some((l) => l.getAttribute('href') === '/docs/guides/cli-reference')
    ).toBe(true);
  });

  it('omits prev/next on the first and last pages', () => {
    const { rerender } = render(
      <DocsTemplate
        doc={{ ...doc, slug: '', title: 'Overview' }}
        pages={pages}
        sections={sections}
      />
    );
    expect(screen.queryByText('Previous')).not.toBeInTheDocument();
    rerender(
      <DocsTemplate
        doc={{ ...doc, slug: 'guides/cli-reference', title: 'CLI reference' }}
        pages={pages}
        sections={sections}
      />
    );
    expect(screen.queryByText('Next')).not.toBeInTheDocument();
  });
});
