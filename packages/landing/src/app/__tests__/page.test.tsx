import { render, screen } from '@testing-library/react';
import { describe, expect, it } from 'vitest';
import HomePage, { metadata } from '../page';

describe('HomePage', () => {
  it('renders the hero, features, install, resolution and CTA sections', () => {
    render(<HomePage />);

    expect(
      screen.getByRole('heading', {
        level: 1,
        name: /every tool version, one command away/i,
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole('heading', {
        name: /one manager for every runtime/i,
      })
    ).toBeInTheDocument();
    expect(
      screen.getByRole('heading', { name: /one cargo command away/i })
    ).toBeInTheDocument();
    expect(
      screen.getByRole('heading', { name: /how version resolution works/i })
    ).toBeInTheDocument();
    expect(
      screen.getByRole('heading', { name: /stop juggling version managers/i })
    ).toBeInTheDocument();
  });

  it('shows real build commands in the install terminal', () => {
    const { container } = render(<HomePage />);
    expect(container.textContent).toContain(
      'cargo install --path crates/ovm-cli --bin ovm'
    );
    expect(container.textContent).toContain('ovm install node@22');
    expect(container.textContent).toContain('ovm use node@22');
    expect(container.textContent).toContain('v22.14.0');
  });

  it('links to GitHub and the install section', () => {
    render(<HomePage />);
    expect(
      screen.getAllByRole('link', { name: /install openvm/i })[0]
    ).toHaveAttribute('href', '#install');
    expect(
      screen.getAllByRole('link', { name: /view on github/i })[0]
    ).toHaveAttribute(
      'href',
      'https://github.com/hieudoanm/open.version.manager'
    );
    expect(
      screen.getByRole('link', { name: /download release/i })
    ).toHaveAttribute(
      'href',
      'https://github.com/hieudoanm/open.version.manager/releases'
    );
  });

  it('renders citation-friendly FAQ content and FAQ structured data', () => {
    const { container } = render(<HomePage />);
    expect(screen.getByText('What is OpenVM?')).toBeInTheDocument();
    expect(
      screen.getAllByText(/open-source version manager for developer tools/)
        .length
    ).toBeGreaterThan(0);

    const scripts = [
      ...container.querySelectorAll('script[type="application/ld+json"]'),
    ];
    expect(scripts).toHaveLength(1);
    const jsonLd = JSON.parse(scripts[0].textContent ?? '{}') as {
      '@type': string;
      mainEntity: { name: string; acceptedAnswer: { text: string } }[];
    };
    expect(jsonLd['@type']).toBe('FAQPage');
    expect(jsonLd.mainEntity).toHaveLength(5);
    expect(jsonLd.mainEntity.map((item) => item.name)).toContain(
      'How is OpenVM different from nvm or asdf?'
    );
  });

  it('exports canonical metadata for the home page', () => {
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
