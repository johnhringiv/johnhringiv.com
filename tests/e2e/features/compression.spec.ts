import { test, expect } from '@playwright/test';

/**
 * Pre-compressed static assets (#32).
 *
 * The Docker build writes Brotli 11 (.br) and gzip 9 (.gz) copies next to each static
 * text file, and nginx serves them with brotli_static/gzip_static. HTML stays
 * uncompressed at nginx (HAProxy compresses it in production).
 */
test.describe('Static asset compression', () => {
  const ASSETS = ['/generated/bundle.css', '/generated/bundle.js', '/generated/sprite.svg'];

  for (const path of ASSETS) {
    test(`${path} is served pre-compressed per Accept-Encoding`, async ({ page, request }) => {
      // Use the page's real (?v= versioned) URL when the page links it.
      await page.goto('/');
      const linked = await page
        .locator(`link[href^="${path}"], script[src^="${path}"]`)
        .evaluateAll(els => els.map(e => e.getAttribute('href') ?? e.getAttribute('src')));
      const url = linked[0] ?? path;

      const plain = await request.get(url, { headers: { 'Accept-Encoding': 'identity' } });
      expect(plain.status()).toBe(200);
      expect(plain.headers()['content-encoding']).toBeUndefined();

      for (const [accept, expected] of [['br, gzip', 'br'], ['gzip', 'gzip']] as const) {
        const res = await request.get(url, { headers: { 'Accept-Encoding': accept } });
        expect(res.status()).toBe(200);
        expect(res.headers()['content-encoding'], `${url} with Accept-Encoding: ${accept}`).toBe(expected);
        expect(res.headers()['vary'] ?? '').toMatch(/Accept-Encoding/i);
        // Same content once decoded (Playwright decodes br/gzip bodies).
        expect((await res.body()).equals(await plain.body())).toBe(true);
      }
    });
  }

  test('HTML is not compressed by nginx (HAProxy does it)', async ({ request }) => {
    const res = await request.get('/', { headers: { 'Accept-Encoding': 'br, gzip' } });
    expect(res.status()).toBe(200);
    expect(res.headers()['content-encoding']).toBeUndefined();
  });
});
