import { test, expect } from '@playwright/test';

/**
 * Pre-compressed static assets (#32).
 *
 * The Docker build writes a Brotli 11 (.br) copy next to each static text file, and nginx
 * serves it with brotli_static. Anything else is served plain (HAProxy gzips it in
 * production), as is HTML.
 */
test.describe('Static asset compression', () => {
  const ASSETS = ['/generated/bundle.css', '/generated/bundle.js', '/generated/sprite.svg'];

  for (const path of ASSETS) {
    test(`${path} is served as pre-compressed Brotli when accepted`, async ({ page, request }) => {
      // Use the page's real (?v= versioned) URL when the page links it.
      await page.goto('/');
      const linked = await page
        .locator(`link[href^="${path}"], script[src^="${path}"]`)
        .evaluateAll(els => els.map(e => e.getAttribute('href') ?? e.getAttribute('src')));
      const url = linked[0] ?? path;

      const plain = await request.get(url, { headers: { 'Accept-Encoding': 'identity' } });
      expect(plain.status()).toBe(200);
      expect(plain.headers()['content-encoding']).toBeUndefined();

      const br = await request.get(url, { headers: { 'Accept-Encoding': 'br, gzip' } });
      expect(br.status()).toBe(200);
      expect(br.headers()['content-encoding'], `${url} with Accept-Encoding: br, gzip`).toBe('br');
      expect(br.headers()['vary'] ?? '').toMatch(/Accept-Encoding/i);
      // Same content once decoded (Playwright decodes br bodies).
      expect((await br.body()).equals(await plain.body())).toBe(true);

      // No .gz copies: a gzip-only client gets the plain file (HAProxy gzips it in production).
      const gz = await request.get(url, { headers: { 'Accept-Encoding': 'gzip' } });
      expect(gz.headers()['content-encoding']).toBeUndefined();
    });
  }

  test('static assets send a single immutable Cache-Control header', async ({ request }) => {
    for (const path of ASSETS) {
      const res = await request.get(path);
      const values = res.headersArray().filter(h => h.name.toLowerCase() === 'cache-control');
      expect(values.map(h => h.value), path).toEqual(['public, max-age=31536000, immutable']);
    }
  });

  test('HTML is not compressed by nginx (HAProxy does it)', async ({ request }) => {
    const res = await request.get('/', { headers: { 'Accept-Encoding': 'br, gzip' } });
    expect(res.status()).toBe(200);
    expect(res.headers()['content-encoding']).toBeUndefined();
  });
});
