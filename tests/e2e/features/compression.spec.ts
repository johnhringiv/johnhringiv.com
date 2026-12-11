import { test, expect } from '@playwright/test';

/**
 * Pre-compressed static assets (#32).
 *
 * The Docker build writes a Brotli 11 (.br) copy next to each static text file, and the
 * server sends it to clients that accept br. Anything else is served plain (HAProxy gzips
 * it in production), as is HTML.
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

  test('versioned assets are immutable, unversioned ones revalidate', async ({ page, request }) => {
    // The page links each asset as ?v=<md5 of the file>: only that URL can never change.
    await page.goto('/');
    const linked = await page
      .locator('link[href^="/generated/bundle.css"], script[src^="/generated/bundle.js"]')
      .evaluateAll(els => els.map(e => e.getAttribute('href') ?? e.getAttribute('src')));
    expect(linked.length).toBe(2);
    for (const url of linked) {
      const values = (await request.get(url!)).headersArray().filter(h => h.name.toLowerCase() === 'cache-control');
      expect(values.map(h => h.value), url!).toEqual(['public, max-age=31536000, immutable']);
    }
    for (const path of ASSETS) {
      for (const url of [path, `${path}?v=0000`]) {
        const values = (await request.get(url)).headersArray().filter(h => h.name.toLowerCase() === 'cache-control');
        expect(values.map(h => h.value), url).toEqual(['no-cache']);
      }
    }
  });

  test('every versioned image URL a page emits is immutable', async ({ page, request }) => {
    // src and every srcset candidate (AVIFs are versioned by their SOURCE image's hash)
    for (const path of ['/blog', '/research', '/secure-scalable-home-web-hosting']) {
      await page.goto(path);
      const urls = await page.locator('img').evaluateAll(imgs =>
        imgs.flatMap(img => [
          img.getAttribute('src') ?? '',
          ...(img.getAttribute('srcset') ?? '').split(',').map(c => c.trim().split(/\s+/)[0]),
        ])
      );
      const versioned = [...new Set(urls.filter(u => u.startsWith('/') && u.includes('?v=')))];
      expect(versioned.length, path).toBeGreaterThan(0);
      for (const url of versioned) {
        const cc = (await request.head(url)).headers()['cache-control'];
        expect(cc, url).toBe('public, max-age=31536000, immutable');
      }
    }
  });

  test('HTML is not compressed by the server (HAProxy does it)', async ({ request }) => {
    const res = await request.get('/', { headers: { 'Accept-Encoding': 'br, gzip' } });
    expect(res.status()).toBe(200);
    expect(res.headers()['content-encoding']).toBeUndefined();
  });
});
