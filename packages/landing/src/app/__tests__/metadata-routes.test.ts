import { readFileSync } from 'node:fs';
import type { MetadataRoute } from 'next';
import { describe, expect, it } from 'vitest';
import manifest from '../manifest';
import robots from '../robots';
import sitemap from '../sitemap';

describe('sitemap', () => {
  it('lists the home route first, then docs routes without duplicates', () => {
    const entries: MetadataRoute.Sitemap = sitemap();
    const urls = entries.map((entry) => entry.url);
    expect(urls[0]).toBe('https://hieudoanm.github.io/open.version.manager/');
    expect(urls).toContain(
      'https://hieudoanm.github.io/open.version.manager/docs/'
    );
    expect(urls).toContain(
      'https://hieudoanm.github.io/open.version.manager/docs/guides/cli-reference/'
    );
    expect(new Set(urls).size).toBe(urls.length);
    expect(entries[0]).toMatchObject({
      changeFrequency: 'weekly',
      priority: 1,
    });
  });
});

describe('robots', () => {
  it('welcomes search and AI crawlers and points to the sitemap', () => {
    const result = robots();
    expect(result.sitemap).toBe(
      'https://hieudoanm.github.io/open.version.manager/sitemap.xml'
    );
    expect(result.rules).toEqual([
      { userAgent: '*', allow: '/' },
      {
        userAgent: [
          'GPTBot',
          'OAI-SearchBot',
          'ChatGPT-User',
          'ClaudeBot',
          'Claude-User',
          'PerplexityBot',
          'Google-Extended',
          'Applebot-Extended',
          'CCBot',
        ],
        allow: '/',
      },
    ]);
  });
});

describe('manifest', () => {
  it('describes the installable application with production scoped URLs', () => {
    const result = manifest();
    expect(result).toMatchObject({
      name: 'OpenVM — dev tool version manager',
      short_name: 'OpenVM',
      id: '/open.version.manager/',
      start_url: '/open.version.manager/',
      scope: '/open.version.manager/',
      display: 'standalone',
    });
    expect(result.icons).toEqual(
      expect.arrayContaining([
        expect.objectContaining({ src: '/open.version.manager/favicon.ico' }),
        expect.objectContaining({
          src: '/open.version.manager/logo.svg',
          purpose: 'any',
        }),
      ])
    );
  });
});

describe('GEO text files', () => {
  it('ships llms.txt with canonical links and direct facts', () => {
    const llms = readFileSync('public/llms.txt', 'utf8');
    expect(llms).toContain('# OpenVM');
    expect(llms).toContain('https://github.com/hieudoanm/open.version.manager');
    expect(llms).toContain('version manager');
    expect(llms).toContain('local-first and privacy-first');
    expect(llms).toContain(
      '[OpenVM overview](https://hieudoanm.github.io/open.version.manager/index.md)'
    );
  });

  it('ships a Markdown alternate for the home page', () => {
    const home = readFileSync('public/index.md', 'utf8');
    expect(home).toContain('# OpenVM');
    expect(home).toContain('## Frequently asked questions');
    expect(home).toContain('ovm install');
  });

  it('ships an expanded llms-full.txt with concise answers for AI systems', () => {
    const full = readFileSync('public/llms-full.txt', 'utf8');
    expect(full).toContain('## Direct answers');
    expect(full).toContain('### What is OpenVM?');
    expect(full).toContain('ovm install');
  });
});
