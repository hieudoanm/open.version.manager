import { afterEach, describe, expect, it, vi } from 'vitest';

describe('BASE', () => {
  afterEach(() => {
    vi.unstubAllEnvs();
    vi.resetModules();
  });

  it('uses the GitHub Pages base path in production', async () => {
    vi.resetModules();
    vi.stubEnv('NODE_ENV', 'production');
    const { BASE } = await import('../paths');
    expect(BASE).toBe('/open.version.manager');
  });

  it('uses an empty base path outside production', async () => {
    vi.resetModules();
    vi.stubEnv('NODE_ENV', 'development');
    const { BASE } = await import('../paths');
    expect(BASE).toBe('');
  });
});
