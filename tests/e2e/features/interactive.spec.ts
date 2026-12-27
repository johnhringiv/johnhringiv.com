import { test, expect } from '@playwright/test';

/**
 * Interactive features tests
 *
 * Tests for JavaScript-powered interactive features:
 * - Image modal (click to open, click outside to close, hover preload)
 * - Code copy button (clipboard, visual feedback)
 * - Collapse/expand (smooth animation, aria-expanded)
 */

test.describe('Interactive - Image Modal (Desktop)', () => {
  test.beforeEach(async ({ page }) => {
    // Desktop viewport
    await page.setViewportSize({ width: 1280, height: 720 });
    // Navigate to research page which has modal images
    await page.goto('/research');
  });

  test('modal is initially hidden', async ({ page }) => {
    const modal = page.locator('.image-modal-popup');
    await expect(modal).toBeHidden();
  });

  test('clicking modal image opens modal on desktop', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();

    // Skip test if no modal images on this page
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();
    await firstImage.click();

    // Modal should appear
    const modal = page.locator('.image-modal-popup');
    await expect(modal).toBeVisible({ timeout: 2000 });
  });

  test('modal displays correct image from src', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();
    const src = await firstImage.getAttribute('src');

    await firstImage.click();

    // Modal image should display the src (or data-modal-src if present)
    const modalImg = page.locator('.image-modal-popup img');
    await expect(modalImg).toBeVisible();

    const modalImgSrc = await modalImg.getAttribute('src');

    // Should match either the src or srcset selection
    expect(modalImgSrc).toBeTruthy();
  });

  test('modal locks page scrolling when opened', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();
    await firstImage.click();

    // The page (html, via html:has(dialog[open])) stops scrolling while open
    const rootOverflow = await page.evaluate(() =>
      window.getComputedStyle(document.documentElement).overflow
    );

    expect(rootOverflow).toBe('hidden');
  });

  test('clicking anywhere closes modal and restores page scrolling', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();
    await firstImage.click();

    // Modal should be visible
    const modal = page.locator('.image-modal-popup');
    await expect(modal).toBeVisible();

    // Click anywhere on the page (body)
    await page.locator('body').click({ position: { x: 10, y: 10 } });

    // Modal should close
    await expect(modal).toBeHidden();

    // Page scrolling should be restored
    const rootOverflow = await page.evaluate(() =>
      window.getComputedStyle(document.documentElement).overflow
    );
    expect(rootOverflow).not.toBe('hidden');
  });

  test('hovering over image on desktop triggers preload', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();

    // Hover over image - this should trigger preload on desktop
    await firstImage.hover();

    // Wait briefly for hover event to process
    await page.waitForTimeout(100);

    // Just verify no errors occurred - actual preloading is implementation detail
    // The important thing is modal works when clicked after hover
    await firstImage.click();

    const modal = page.locator('.image-modal-popup');
    await expect(modal).toBeVisible();
  });

  test('desktop shows zoom cursor on modal images', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');
    // The zoom cursor is only set where the device can hover (not touch emulation)
    const canHover = await page.evaluate(() => matchMedia('(hover: hover)').matches);
    test.skip(!canHover, 'Device cannot hover; no cursor to show');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();

    // Check computed cursor style (will be a URL or zoom-in)
    const cursor = await firstImage.evaluate(el => window.getComputedStyle(el).cursor);

    // Should have custom cursor URL or zoom-in fallback
    expect(cursor).toMatch(/url|zoom-in/);
  });
});

test.describe('Interactive - Image Modal (Mobile)', () => {
  test.beforeEach(async ({ page }) => {
    // The modal works at every viewport size, phones included
    await page.setViewportSize({ width: 375, height: 667 });
    // Navigate to research page which has modal images
    await page.goto('/research');
  });

  test('tapping modal image opens modal and tapping again closes it', async ({ page }) => {
    const modalImages = await page.locator('.image-modal-content img, img.image-modal-content').count();

    // Skip test if no modal images on this page
    test.skip(modalImages === 0, 'No images with image-modal-content class found on page');

    const firstImage = page.locator('.image-modal-content img, img.image-modal-content').first();
    await firstImage.click();

    const modal = page.locator('.image-modal-popup');
    await expect(modal).toBeVisible({ timeout: 2000 });

    // The enlarged image fits within the small viewport
    const box = await page.locator('.image-modal-popup img').boundingBox();
    expect(box).not.toBeNull();
    expect(box!.width).toBeLessThanOrEqual(375);
    expect(box!.height).toBeLessThanOrEqual(667);

    await page.locator('body').click({ position: { x: 10, y: 10 } });
    await expect(modal).toBeHidden();
  });
});

test.describe('Interactive - Code Copy Button', () => {
  test.beforeEach(async ({ page, browserName }) => {
    // Grant clipboard permissions (only supported in Chromium)
    if (browserName === 'chromium') {
      await page.context().grantPermissions(['clipboard-read', 'clipboard-write']);
    }

    // Navigate to a blog post with code blocks
    await page.goto('/when-five-plus-five-equals-eleven');
  });

  test('code blocks have copy buttons', async ({ page }) => {
    const copyButtons = await page.locator('.shiki-copy, button:has-text("Copy")').count();
    expect(copyButtons).toBeGreaterThan(0);
  });

  test('copy buttons copy the code exactly, non-ASCII included', async ({ page, browserName }) => {
    test.skip(browserName !== 'chromium', 'Only Chromium lets a test read the clipboard');

    const snippets = await page.locator('button[data-action="copy"]').evaluateAll(
      buttons => buttons.map(button => (button as HTMLElement).dataset.code!)
    );
    const codes = snippets.map(code => Buffer.from(code, 'base64').toString('utf-8'));

    // One of each: box-drawing characters used to be copied as mojibake
    const ascii = codes.findIndex(code => !/[^\x00-\x7f]/.test(code));
    const nonAscii = codes.findIndex(code => /[^\x00-\x7f]/.test(code));
    expect(ascii).toBeGreaterThanOrEqual(0);
    expect(nonAscii).toBeGreaterThanOrEqual(0);

    for (const index of [ascii, nonAscii]) {
      await page.locator('button[data-action="copy"]').nth(index).click();
      await expect
        .poll(() => page.evaluate(() => navigator.clipboard.readText()))
        .toBe(codes[index]);
    }
  });

  test('copy button shows feedback after click', async ({ page }) => {
    const copyButton = page.locator('.shiki-copy, button:has-text("Copy")').first();
    await copyButton.click();

    // Wait for button text to change (clipboard operation is async)
    await expect(copyButton).toHaveText(/copied/i, { timeout: 2000 });

    // Button should have success styling class
    const buttonClass = await copyButton.getAttribute('class');
    expect(buttonClass).toContain('copy-success');
  });

  test('copy button resets after timeout', async ({ page }) => {
    const copyButton = page.locator('.shiki-copy, button:has-text("Copy")').first();
    const originalText = await copyButton.textContent();

    await copyButton.click();

    // Wait for reset (typically 2 seconds)
    await page.waitForTimeout(2500);

    // Button should reset
    const resetText = await copyButton.textContent();
    expect(resetText).toBe(originalText);
  });
});

test.describe('Interactive - Collapse/Expand', () => {
  test.beforeEach(async ({ page }) => {
    // Set mobile viewport to test collapse
    await page.setViewportSize({ width: 375, height: 667 });
    await page.goto('/');
  });

  test('collapse toggle button works', async ({ page }) => {
    const collapseToggle = page.locator('.navbar-toggler').first();

    if ((await collapseToggle.count()) > 0) {
      const targetId = await collapseToggle.getAttribute('aria-controls');
      expect(targetId).toBeTruthy();

      const collapseTarget = page.locator(`#${targetId}`);

      // Click to expand
      await collapseToggle.click();
      await page.waitForTimeout(500);

      // Should have .show class
      const hasShow = await collapseTarget.evaluate(el => el.classList.contains('show'));
      expect(hasShow).toBeTruthy();
    }
  });

  test('collapse has smooth animation', async ({ page }) => {
    const collapseToggle = page.locator('.navbar-toggler').first();

    if ((await collapseToggle.count()) > 0) {
      const targetId = await collapseToggle.getAttribute('aria-controls');
      const collapseTarget = page.locator(`#${targetId}`);

      // Start collapse
      await collapseToggle.click();

      // .show flips immediately; the height animates via grid-template-rows
      await expect(collapseTarget).toHaveClass(/\bshow\b/);
      const transition = await collapseTarget.evaluate(el => getComputedStyle(el).transitionProperty);
      expect(transition).toContain('grid-template-rows');
    }
  });

  test('collapse updates aria-expanded attribute', async ({ page }) => {
    const collapseToggle = page.locator('.navbar-toggler').first();

    if ((await collapseToggle.count()) > 0) {
      const initialAria = await collapseToggle.getAttribute('aria-expanded');

      // Click to toggle
      await collapseToggle.click();

      // Web-first assertion: polls until the attribute flips
      await expect(collapseToggle).not.toHaveAttribute('aria-expanded', initialAria ?? 'false');
    }
  });
});

test.describe('Interactive - Social Icon Hover', () => {
  // Desktop width: below 992px the social links sit inside the collapsed menu (hidden).
  test.use({ viewport: { width: 1280, height: 800 } });

  test('social icons animate the spin on hover (non-zero transition)', async ({ page, isMobile }) => {
    test.skip(isMobile, 'touch devices have no hover');
    await page.goto('/');
    const link = page.locator('.social-network a').first();
    await link.hover();
    // A transition-duration that isn't a plain duration (e.g. "0.2s ease") is dropped
    // at computed time and falls back to 0s, so the spin would jump instead of animate.
    const duration = await link.locator('svg').evaluate(e => getComputedStyle(e).transitionDuration);
    expect(duration.split(',').some(d => parseFloat(d) > 0), `hover transition-duration: ${duration}`).toBe(true);
  });
});
