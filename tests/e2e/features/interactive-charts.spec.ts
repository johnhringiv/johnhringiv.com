import { test, expect } from '@playwright/test';
import { BLOG_POST_SLUGS, BLOG_POST_METADATA } from '../../fixtures/test-data';

/**
 * Interactive Chart Tests
 *
 * Tests for blog posts with data-driven interactive content:
 * - Extra CSS/JS assets load successfully
 * - PHP→JS data pipeline works (window globals populated)
 * - Chart containers render content (not empty divs)
 * - JS-populated tables have data rows
 */

test.describe('Interactive Charts', () => {
  for (const slug of BLOG_POST_SLUGS) {
    const metadata = BLOG_POST_METADATA[slug as keyof typeof BLOG_POST_METADATA];
    if (!('interactiveCharts' in metadata)) continue;

    const charts = (metadata as typeof metadata & {
      interactiveCharts: {
        extraCss: readonly string[];
        extraJs: readonly string[];
        windowGlobals: readonly string[];
        chartIds: readonly string[];
        dataTableIds: readonly string[];
      };
    }).interactiveCharts;

    test.describe(`${slug}`, () => {

      // Asset loading tests don't need page navigation
      for (const css of charts.extraCss) {
        test(`extra CSS ${css} loads`, async ({ request }) => {
          const resp = await request.get(css);
          expect(resp.ok()).toBeTruthy();
          const content = await resp.text();
          expect(content.length).toBeGreaterThan(0);
        });
      }

      for (const js of charts.extraJs) {
        test(`extra JS ${js} loads`, async ({ request }) => {
          const resp = await request.get(js);
          expect(resp.ok()).toBeTruthy();
          const content = await resp.text();
          expect(content.length).toBeGreaterThan(0);
        });
      }

      test('chart data is loaded from database', async ({ page }) => {
        await page.goto(`/${slug}`);

        for (const name of charts.windowGlobals) {
          const value = await page.evaluate(
            (n) => (window as Record<string, unknown>)[n],
            name
          );
          expect(value, `window.${name} should not be null`).not.toBeNull();
        }
      });

      test('chart containers render content', async ({ page }) => {
        await page.goto(`/${slug}`);

        for (const id of charts.chartIds) {
          const container = page.locator(`#${id}`);
          await expect(container).toBeVisible();

          // Chart JS renders SVG/div children; use evaluate since
          // Playwright locators don't reliably match SVG children
          const childCount = await container.evaluate(el => el.children.length);
          expect(childCount, `#${id} should have rendered content`).toBeGreaterThan(0);
        }
      });

      test('data tables are populated by JS', async ({ page }) => {
        await page.goto(`/${slug}`);

        for (const id of charts.dataTableIds) {
          const firstRow = page.locator(`#${id} tbody tr`).first();
          await expect(firstRow).toBeAttached({ timeout: 5000 });

          // Should have more than one row (multiple data entries)
          const rowCount = await page.locator(`#${id} tbody tr`).count();
          expect(rowCount, `#${id} should have multiple data rows`).toBeGreaterThan(1);
        }
      });
    });
  }

  // Sorting the models table must move whole rows: a row's click handler and its
  // data-base (which model the charts drop) have to travel with the name shown.
  test('models table: a sorted row still filters the model it shows', async ({ page }) => {
    await page.goto('/small-brains-big-test');
    const table = page.locator('#cissp-table-models');
    const row = table.locator('tbody tr', { hasText: 'Llama 3.2 1B Instruct' });
    const base = 'llama3.2_1b-instruct';
    const position = () => row.evaluate(tr => [...tr.parentElement!.children].indexOf(tr));

    await expect(row).toHaveAttribute('data-base', base);
    const before = await position();
    await table.locator('thead th').first().click(); // sort by model name
    expect(await position(), 'sorting should move the row').not.toBe(before);
    await expect(row).toHaveAttribute('data-base', base);

    await row.click();
    await expect(row).toHaveClass(/cissp-struck/);
    await expect(table.locator('tbody tr.cissp-struck')).toHaveCount(1);
    // The tables below drop that model, and only that one
    const hidden = await page.locator('#cissp-table-baseline tbody tr').evaluateAll(trs =>
      [...new Set(trs.filter(tr => (tr as HTMLElement).style.display === 'none')
        .map(tr => (tr as HTMLElement).dataset.base))]);
    expect(hidden).toEqual([base]);
    // Sorting a lower table rebuilds its rows: the model stays hidden
    await page.locator('#cissp-table-baseline thead th').first().click();
    const stillHidden = page.locator(`#cissp-table-baseline tbody tr[data-base="${base}"]`);
    expect(await stillHidden.count()).toBeGreaterThan(0);
    for (const tr of await stillHidden.all()) await expect(tr).toBeHidden();

    // Sorting again keeps the strike on the same model
    await table.locator('thead th').first().click();
    await expect(row).toHaveClass(/cissp-struck/);
    await expect(row).toHaveAttribute('data-base', base);
  });
});
