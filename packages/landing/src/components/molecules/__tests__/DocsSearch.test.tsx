import { fireEvent, render, screen, waitFor } from '@testing-library/react';
import { afterEach, describe, expect, it, vi } from 'vitest';
import DocsSearch from '../DocsSearch';

const push = vi.fn();
vi.mock('next/navigation', () => ({ useRouter: () => ({ push }) }));

const index = [
  {
    slug: 'getting-started/quickstart',
    title: 'Quickstart',
    section: 'getting-started',
    headings: ['Install and pin a tool'],
    text: 'ovm install node@22 pins a version',
  },
  {
    slug: 'guides/cli-reference',
    title: 'CLI reference',
    section: 'guides',
    headings: ['Commands'],
    text: 'ovm list shows installed tools',
  },
];

describe('DocsSearch', () => {
  afterEach(() => {
    vi.unstubAllGlobals();
  });

  it('fetches the index and filters results by query', async () => {
    vi.stubGlobal(
      'fetch',
      vi
        .fn()
        .mockResolvedValue({ ok: true, json: () => Promise.resolve(index) })
    );
    render(<DocsSearch />);
    const input = screen.getByLabelText('Search docs');
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    fireEvent.change(input, { target: { value: 'quickstart' } });
    fireEvent.focus(input);
    await waitFor(() =>
      expect(screen.getByText('Quickstart')).toBeInTheDocument()
    );
    expect(
      screen.queryByRole('link', { name: /CLI reference/ })
    ).not.toBeInTheDocument();
  });

  it('shows a no-results message for unmatched queries', async () => {
    vi.stubGlobal(
      'fetch',
      vi
        .fn()
        .mockResolvedValue({ ok: true, json: () => Promise.resolve(index) })
    );
    render(<DocsSearch />);
    const input = screen.getByLabelText('Search docs');
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    fireEvent.change(input, { target: { value: 'zzzznotfound' } });
    fireEvent.focus(input);
    await waitFor(() =>
      expect(screen.getByText(/No results/)).toBeInTheDocument()
    );
  });

  it('handles fetch failure gracefully', async () => {
    vi.stubGlobal('fetch', vi.fn().mockRejectedValue(new Error('offline')));
    render(<DocsSearch />);
    const input = screen.getByLabelText('Search docs');
    fireEvent.change(input, { target: { value: 'quickstart' } });
    fireEvent.focus(input);
    await waitFor(() =>
      expect(screen.getByText(/No results/)).toBeInTheDocument()
    );
  });

  it('navigates results with arrow keys and enter', async () => {
    vi.stubGlobal(
      'fetch',
      vi
        .fn()
        .mockResolvedValue({ ok: true, json: () => Promise.resolve(index) })
    );
    push.mockClear();
    render(<DocsSearch />);
    const input = screen.getByLabelText('Search docs');
    await waitFor(() => expect(fetch).toHaveBeenCalled());
    fireEvent.change(input, { target: { value: 'ovm' } });
    fireEvent.focus(input);
    await waitFor(() =>
      expect(screen.getAllByRole('link').length).toBeGreaterThan(0)
    );
    fireEvent.keyDown(input, { key: 'ArrowDown' });
    fireEvent.keyDown(input, { key: 'Enter' });
    await waitFor(() => expect(push).toHaveBeenCalled());
  });
});
