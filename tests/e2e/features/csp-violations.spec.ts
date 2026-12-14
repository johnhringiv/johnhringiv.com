import { test, expect, type Page } from '@playwright/test';
import { ALL_PAGE_PATHS } from '../../fixtures/test-data';

/**
 * Content Security Policy (CSP) violation detection tests
 *
 * CRITICAL FOR SECURITY - Catches CSP violations that could indicate:
 * - Inline styles in HTML or SVG (the page CSP has no 'unsafe-inline' for styles)
 * - Unsafe script execution
 * - Resource loading from unauthorized domains
 *
 * Tests include:
 * - No inline style attributes or <style> elements in the served HTML
 * - No CSP violations on page load
 * - No CSP violations after interactions
 *
 * Violations are collected two ways: the `securitypolicyviolation` event (fired by every
 * engine) and the engine's console message (each words it differently). The browser
 * tests run in chromium, firefox and webkit; enforcement is engine-specific, not
 * viewport-specific, so the mobile and tablet projects skip them.
 */

const CSP_ENGINES = ['chromium', 'firefox', 'webkit'];

/**
 * Start recording CSP violations on `page`. `list()` gives the current document's
 * (each navigation starts a fresh list in the page); `reset()` clears the console's
 * before the next navigation.
 */
async function watchCsp(page: Page): Promise<{ list: () => Promise<string[]>; reset: () => void }> {
  const consoleViolations: string[] = [];
  page.on('console', msg => {
    const text = msg.text();
    if (/Content[- ]Security[- ]Policy|\bCSP\b/i.test(text)) {
      consoleViolations.push(`console: ${text}`);
    }
  });
  // Runs before any page script, so violations during parsing are caught too.
  await page.addInitScript(() => {
    const w = window as unknown as { __cspViolations: string[] };
    w.__cspViolations = [];
    document.addEventListener('securitypolicyviolation', e => {
      w.__cspViolations.push(`event: ${e.violatedDirective} blocked ${e.blockedURI || '(inline)'}` +
        (e.sample ? ` sample "${e.sample}"` : ''));
    });
  });
  return {
    list: async () => [
      ...consoleViolations,
      ...(await page.evaluate(() => (window as unknown as { __cspViolations?: string[] }).__cspViolations ?? [])),
    ],
    reset: () => {
      consoleViolations.length = 0;
    },
  };
}

test.describe('No inline styles in served HTML', () => {
  // Markup check: engine-independent, so one project runs it.
  test.beforeEach(async ({}, testInfo) => {
    if (testInfo.project.name !== 'chromium') {
      test.skip();
    }
  });

  test('no page has a style attribute or <style> element', async ({ page, request }) => {
    test.slow();
    await page.goto('about:blank');
    for (const path of ALL_PAGE_PATHS) {
      const html = await (await request.get(path)).text();
      // Parse the served markup (no scripts run), so styles set later by JS through
      // the CSSOM, which the CSP allows, don't count, and code text that mentions
      // style="..." isn't mistaken for an attribute.
      const found = await page.evaluate(source => {
        const doc = new DOMParser().parseFromString(source, 'text/html');
        return [...doc.querySelectorAll('[style], style')].map(el =>
          el.outerHTML.slice(0, 120)
        );
      }, html);
      expect(found, `inline styles on ${path}:\n${found.join('\n')}`).toHaveLength(0);
    }
  });
});

test.describe('CSP Violation Detection', () => {
  test.beforeEach(async ({}, testInfo) => {
    if (!CSP_ENGINES.includes(testInfo.project.name)) {
      test.skip();
    }
  });

  test('all pages load without CSP violations', async ({ page }) => {
    // Crawls every page (or runs a heavy check): give it 3x the default timeout, so a
    // full parallel run (20 workers locally) doesn't push it past 30 s.
    test.slow();
    const csp = await watchCsp(page);

    // Test each page
    for (const path of ALL_PAGE_PATHS) {
      csp.reset();
      await page.goto(path);

      // Wait for page to be fully loaded
      await page.waitForLoadState('networkidle');

      // Interact with page to trigger dynamic content
      await page.locator('body').click({ position: { x: 10, y: 10 } });

      // Wait for any deferred violations to surface
      await page.waitForTimeout(100);

      // Check for CSP violations
      const violations = await csp.list();
      expect(violations, `CSP violations on ${path}:\n${violations.join('\n')}`).toHaveLength(0);
    }
  });

  test('social icons do not cause CSP violations', async ({ page }) => {
    const csp = await watchCsp(page);

    await page.goto('/');
    await page.waitForLoadState('networkidle');

    // Hover over social icons to ensure SVGs are rendered
    const socialIcons = await page.locator('.social-network a').all();
    for (const icon of socialIcons) {
      await icon.hover();
      await page.waitForTimeout(50);
    }

    // Check for CSP violations
    const violations = await csp.list();
    expect(violations, `CSP violations from social icons:\n${violations.join('\n')}`).toHaveLength(0);
  });

  test('interactive elements do not cause CSP violations', async ({ page }) => {
    const csp = await watchCsp(page);

    await page.goto('/');
    await page.waitForLoadState('networkidle');

    // Test navbar toggler (mobile menu)
    const toggler = page.locator('.navbar-toggler');
    if (await toggler.isVisible()) {
      await toggler.click();
      await page.waitForTimeout(500);
    }

    // Test image modals (if present)
    const modalImages = await page.locator('.image-modal-content').all();
    if (modalImages.length > 0) {
      await modalImages[0].click();
      await page.waitForTimeout(500);
      await page.keyboard.press('Escape');
    }

    // Check for CSP violations
    const violations = await csp.list();
    expect(violations, `CSP violations during interaction:\n${violations.join('\n')}`).toHaveLength(0);
  });
});
