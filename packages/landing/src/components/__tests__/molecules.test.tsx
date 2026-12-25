import { fireEvent, render, screen } from '@testing-library/react';
import { describe, expect, it, vi } from 'vitest';
import { PiCpu } from 'react-icons/pi';
import CTA from '@/components/molecules/CTA';
import Features from '@/components/molecules/Features';
import Footer from '@/components/molecules/Footer';
import Hero from '@/components/molecules/Hero';
import Navbar from '@/components/molecules/Navbar';
import SectionHead from '@/components/molecules/SectionHead';
import Terminal from '@/components/molecules/Terminal';
import ThemeToggle, {
  DARK_THEME,
  LIGHT_THEME,
  THEME_STORAGE_KEY,
} from '@/components/molecules/ThemeToggle';

describe('CTA', () => {
  it('renders internal, hash and external link variants', () => {
    render(
      <>
        <CTA
          title="Internal"
          description="description"
          primary={{ label: 'Internal action', href: '/info' }}
        />
        <CTA
          title="Hash"
          description="description"
          primary={{ label: 'Hash action', href: '#install' }}
          secondary={{
            label: 'External action',
            href: 'https://example.com',
            external: true,
          }}
        />
      </>
    );

    expect(
      screen.getByRole('link', { name: 'Internal action' })
    ).toHaveAttribute('href', '/info');
    expect(screen.getByRole('link', { name: 'Hash action' })).toHaveAttribute(
      'href',
      '#install'
    );
    expect(
      screen.getByRole('link', { name: 'External action' })
    ).toHaveAttribute('target', '_blank');
    expect(
      screen.queryByRole('link', { name: 'Missing secondary' })
    ).toBeNull();
  });
});

describe('Hero', () => {
  it('renders actions, stats and children', () => {
    render(
      <Hero
        title="Hero title"
        description="Hero description"
        primary={{ label: 'Primary hash', href: '#install' }}
        secondary={{ label: 'Secondary internal', href: '/info' }}
        stats={[
          { value: '7', label: 'groups' },
          { value: 1, label: 'binary' },
        ]}>
        <div>preview child</div>
      </Hero>
    );

    expect(
      screen.getByRole('heading', { name: 'Hero title' })
    ).toBeInTheDocument();
    expect(screen.getByRole('link', { name: 'Primary hash' })).toHaveAttribute(
      'href',
      '#install'
    );
    expect(
      screen.getByRole('link', { name: 'Secondary internal' })
    ).toHaveAttribute('href', '/info');
    expect(screen.getByText('binary')).toBeInTheDocument();
    expect(screen.getByText('preview child')).toBeInTheDocument();
  });

  it('supports an external primary action without secondary content', () => {
    render(
      <Hero
        title="External hero"
        description="description"
        primary={{
          label: 'Open externally',
          href: 'https://example.com',
          external: true,
        }}
        stats={[]}
      />
    );
    expect(
      screen.getByRole('link', { name: 'Open externally' })
    ).toHaveAttribute('rel', 'noreferrer');
  });
});

describe('Features and SectionHead', () => {
  it('renders section copy and feature cards', () => {
    render(
      <>
        <SectionHead
          title="Section title"
          description={<span>Section copy</span>}
        />
        <Features
          title="Feature list"
          description="Feature description"
          features={[{ icon: PiCpu, title: 'CPU', body: 'Per-core usage' }]}
        />
      </>
    );
    expect(
      screen.getByRole('heading', { name: 'Section title' })
    ).toBeInTheDocument();
    expect(screen.getByText('Section copy')).toBeInTheDocument();
    expect(screen.getByRole('heading', { name: 'CPU' })).toBeInTheDocument();
    expect(screen.getByText('Per-core usage')).toBeInTheDocument();
  });
});

describe('Footer', () => {
  it('renders project metadata and links', () => {
    render(
      <Footer
        name="OpenVM"
        tagline="MIT licensed"
        githubUrl="https://github.com/x/y"
      />
    );
    expect(screen.getByText(/© \d+ OpenVM/)).toBeInTheDocument();
    expect(screen.getByText('MIT licensed')).toBeInTheDocument();
    expect(screen.getByRole('link', { name: /GitHub/ })).toHaveAttribute(
      'href',
      'https://github.com/x/y'
    );
    expect(screen.getByRole('link', { name: 'README' })).toHaveAttribute(
      'href',
      'https://github.com/x/y#readme'
    );
  });
});

describe('ThemeToggle', () => {
  it('toggles dark and light themes while persisting the choice', () => {
    document.documentElement.setAttribute('data-theme', LIGHT_THEME);
    render(<ThemeToggle />);
    const button = screen.getByRole('button', { name: 'Toggle dark mode' });

    fireEvent.click(button);
    expect(document.documentElement).toHaveAttribute('data-theme', DARK_THEME);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe(DARK_THEME);

    fireEvent.click(button);
    expect(document.documentElement).toHaveAttribute('data-theme', LIGHT_THEME);
    expect(localStorage.getItem(THEME_STORAGE_KEY)).toBe(LIGHT_THEME);
  });

  it('still toggles when local storage is unavailable', () => {
    const setItem = vi
      .spyOn(Storage.prototype, 'setItem')
      .mockImplementation(() => {
        throw new Error('denied');
      });
    document.documentElement.setAttribute('data-theme', LIGHT_THEME);
    render(<ThemeToggle className="custom-class" />);
    fireEvent.click(screen.getByRole('button', { name: 'Toggle dark mode' }));
    expect(document.documentElement).toHaveAttribute('data-theme', DARK_THEME);
    expect(
      screen.getByRole('button', { name: 'Toggle dark mode' })
    ).toHaveClass('custom-class');
    setItem.mockRestore();
  });
});

describe('Navbar', () => {
  const groups = [
    {
      label: 'Products',
      items: [
        { label: 'Internal item', href: '/info' },
        { label: 'External item', href: 'https://example.com/docs' },
      ],
    },
    {
      label: 'Resources',
      items: [{ label: 'Resource item', href: '/resource/' }],
    },
  ];

  it('renders logo, navigation links, groups and GitHub actions', () => {
    render(
      <Navbar
        name="OpenVM"
        logoSrc="/logo.svg"
        links={[
          { label: 'Internal', href: '/info' },
          { label: 'External', href: 'https://example.com' },
        ]}
        groups={groups}
        githubUrl="https://github.com/x/y"
      />
    );

    expect(screen.getByAltText('')).toHaveAttribute('src', '/logo.svg');
    expect(screen.getByRole('link', { name: 'Internal' })).toHaveAttribute(
      'href',
      '/info'
    );
    expect(screen.getByRole('link', { name: 'External' })).toHaveAttribute(
      'href',
      'https://example.com'
    );
    expect(
      screen.getAllByRole('link', { name: /GitHub/ }).length
    ).toBeGreaterThan(0);
  });

  it('opens dropdowns, navigates to close them and switches groups', () => {
    const preventNavigation = (event: MouseEvent) => {
      if (event.target instanceof Element && event.target.closest('a')) {
        event.preventDefault();
      }
    };
    document.addEventListener('click', preventNavigation);
    try {
      render(
        <Navbar
          name="OpenVM"
          links={[]}
          groups={groups}
          githubUrl="https://github.com/x/y"
        />
      );
      const products = screen.getByRole('button', { name: /Products/ });
      expect(products).toHaveAttribute('aria-expanded', 'false');

      fireEvent.click(products);
      expect(products).toHaveAttribute('aria-expanded', 'true');
      expect(
        screen.getByRole('link', { name: 'Internal item' })
      ).toBeInTheDocument();

      fireEvent.click(screen.getByRole('link', { name: 'External item' }));
      expect(products).toHaveAttribute('aria-expanded', 'false');

      fireEvent.click(products);
      fireEvent.click(screen.getByRole('link', { name: 'Internal item' }));
      expect(products).toHaveAttribute('aria-expanded', 'false');

      fireEvent.click(products);
      fireEvent.click(screen.getByRole('button', { name: /Resources/ }));
      expect(screen.getByRole('button', { name: /Resources/ })).toHaveAttribute(
        'aria-expanded',
        'true'
      );
      expect(products).toHaveAttribute('aria-expanded', 'false');

      fireEvent.click(screen.getByRole('button', { name: /Resources/ }));
      expect(screen.getByRole('button', { name: /Resources/ })).toHaveAttribute(
        'aria-expanded',
        'false'
      );
    } finally {
      document.removeEventListener('click', preventNavigation);
    }
  });

  it('renders without a logo or groups', () => {
    render(
      <Navbar name="Plain" links={[]} githubUrl="https://github.com/x/y" />
    );
    expect(screen.queryByRole('img')).toBeNull();
    expect(screen.getByText('Plain')).toBeInTheDocument();
  });
});

describe('Terminal', () => {
  it('tokenizes prompts and every supported token kind', () => {
    const { container } = render(
      <Terminal
        className="extra"
        lines={[
          '$ cargo run --release',
          '# ./scripts/install.sh "hello world" \'single quoted\'',
          '> curl https://example.com:8080/path -H "accept": application/json',
          'plain output localhost:3000 "key": VALUE_NAME= {Error}',
          '❯ custom-command 127.0.0.1:8000 failed [panic] | tail',
          '➜ 123-not-a-command ok',
          'unprompted ERROR text',
        ]}
      />
    );

    const pres = container.querySelectorAll('pre');
    expect(pres[0]).toHaveAttribute('data-prefix', '$');
    expect(pres[0].textContent).toBe('cargo run --release');
    expect(container.querySelector('.mockup-code')).toHaveClass('extra');

    const text = container.textContent ?? '';
    for (const expected of [
      'cargo',
      '--release',
      'hello world',
      'single quoted',
      'https://example.com:8080/path',
      '"accept":',
      'localhost:3000',
      '"key":',
      'VALUE_NAME=',
      'Error',
      '127.0.0.1:8000',
      'failed',
      'panic',
      '123-not-a-command',
      'ERROR',
    ]) {
      expect(text).toContain(expected);
    }

    const classNames = [...container.querySelectorAll('span')].map(
      (span) => span.className
    );
    expect(classNames.some((name) => name.includes('text-sky-300'))).toBe(true);
    expect(classNames.some((name) => name.includes('text-amber-400'))).toBe(
      true
    );
    expect(classNames.some((name) => name.includes('text-green-300'))).toBe(
      true
    );
    expect(classNames.some((name) => name.includes('text-violet-300'))).toBe(
      true
    );
    expect(classNames.some((name) => name.includes('text-cyan-300'))).toBe(
      true
    );
    expect(
      classNames.some((name) => name.includes('text-base-content/50'))
    ).toBe(true);
    expect(classNames.some((name) => name.includes('text-red-400'))).toBe(true);
    expect(classNames.some((name) => name.includes('text-gray-200'))).toBe(
      true
    );
  });

  it('renders empty lines and unprefixed output', () => {
    const { container } = render(<Terminal lines={['', 'output']} />);
    expect(container.querySelectorAll('pre')).toHaveLength(2);
    expect(container.textContent).toContain('output');
  });
});
