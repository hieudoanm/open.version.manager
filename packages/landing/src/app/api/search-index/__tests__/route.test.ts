import { describe, expect, it } from 'vitest';
import { GET } from '../route';

describe('GET /api/search-index', () => {
  it('returns a JSON array of search entries', async () => {
    const res = GET();
    expect(res.headers.get('content-type')).toContain('application/json');
    const data = await res.json();
    expect(Array.isArray(data)).toBe(true);
    expect(data.length).toBeGreaterThan(0);
    const entry = data.find((e: { slug: string }) => e.slug === '');
    expect(entry).toBeDefined();
    expect(entry.title).toBeTruthy();
    expect(Array.isArray(entry.headings)).toBe(true);
    expect(typeof entry.text).toBe('string');
  });
});
