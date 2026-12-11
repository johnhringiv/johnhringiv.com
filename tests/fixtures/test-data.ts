/**
 * Centralized test data for Playwright E2E tests
 *
 * This file contains all the shared test data used across multiple test files,
 * including page paths, blog post slugs, expected canonical URLs, and other constants.
 */

import * as fs from 'fs';
import * as path from 'path';

const ROOT = path.resolve(__dirname, '../..');

/**
 * Blog post slugs, read from data/blog_posts.toml (the posts the site lists), so a new
 * post is tested without editing this file.
 */
export const BLOG_POST_SLUGS: readonly string[] = [
  ...fs.readFileSync(path.join(ROOT, 'data/blog_posts.toml'), 'utf-8').matchAll(/^slug\s*=\s*"([^"]+)"/gm),
].map(m => m[1]);

/**
 * All page paths including main pages and blog posts
 */
export const ALL_PAGE_PATHS: readonly string[] = [
  '/',
  '/blog',
  '/research',
  '/press',
  ...BLOG_POST_SLUGS.map(slug => `/${slug}`),
];

/**
 * Expected canonical URLs for all pages: the production domain plus the clean path
 */
export const EXPECTED_CANONICAL_URLS: Record<string, string> = Object.fromEntries(
  ALL_PAGE_PATHS.map(p => [p, `https://johnhringiv.com${p}`])
);

type InteractiveCharts = {
  extraCss: readonly string[];
  extraJs: readonly string[];
  windowGlobals: readonly string[];
  chartIds: readonly string[];
  dataTableIds: readonly string[];
};

export type BlogPostMetadata = {
  hasCodeBlocks: boolean;
  hasDiagrams: boolean;
  interactiveCharts?: InteractiveCharts;
};

/** Per-post chart expectations (the only metadata that can't be read off the template). */
const INTERACTIVE_CHARTS: Record<string, InteractiveCharts> = {
  'small-brains-big-test': {
    extraCss: ['/generated/cissp-charts.css'],
    extraJs: ['/generated/cissp-data.js', '/generated/cissp-charts.js'],
    windowGlobals: ['CISSP_MODELS', 'CISSP_PER_QUESTION', 'CISSP_AGREEMENT'],
    chartIds: ['cissp-heatmap', 'cissp-quant', 'cissp-quant-ladder', 'cissp-scatter', 'cissp-difficulty', 'cissp-agreement'],
    dataTableIds: ['cissp-table-baseline', 'cissp-table-quant'],
  },
};

/**
 * Blog post structural metadata for conditional testing, derived from each post's
 * template: code blocks are Shiki includes, diagrams are committed SVGs under /img/blog/.
 */
export const BLOG_POST_METADATA: Record<string, BlogPostMetadata> = Object.fromEntries(
  BLOG_POST_SLUGS.map(slug => {
    const template = fs.readFileSync(path.join(ROOT, 'server/templates/pages', `${slug}.html`), 'utf-8');
    const meta: BlogPostMetadata = {
      hasCodeBlocks: template.includes('/generated/highlighted-shiki/'),
      hasDiagrams: /<img[^>]*\/img\/blog\/[^"']+\.svg/.test(template),
    };
    if (INTERACTIVE_CHARTS[slug]) meta.interactiveCharts = INTERACTIVE_CHARTS[slug];
    return [slug, meta];
  })
);

/**
 * Expected asset paths for critical bundles and sprites
 */
export const CRITICAL_ASSETS = {
  cssBundle: '/generated/bundle.css',
  jsBundle: '/generated/bundle.js',
  iconSprite: '/generated/sprite.svg',
  cvPdf: 'PDF/John_Ring_CV.pdf'
} as const;

/**
 * Mobile viewport dimensions for responsive testing
 */
export const VIEWPORTS = {
  mobile: { width: 375, height: 667 },
  tablet: { width: 768, height: 1024 },
  laptop: { width: 1366, height: 768 },
  desktop: { width: 1920, height: 1080 }
} as const;

/**
 * Expected social media icons on homepage
 */
export const SOCIAL_ICONS = [
  { name: 'LinkedIn', href: 'https://www.linkedin.com/in/johnhringiv' },
  { name: 'GitHub', href: 'https://github.com/johnhringiv?tab=repositories' },
  { name: 'Email', href: 'mailto:johnhringiv@gmail.com' }
] as const;

/**
 * Navigation menu items
 */
export const NAV_ITEMS = [
  { text: 'Home', href: '/' },
  { text: 'Blog', href: '/blog' },
  { text: 'Research', href: '/research' },
  { text: 'Press', href: '/press' }
] as const;

/**
 * Open Graph image dimensions (optimal size for social media)
 */
export const OG_IMAGE_DIMENSIONS = {
  width: 1200,
  height: 630
} as const;

/**
 * Meta description length requirements (SEO best practices)
 */
export const META_DESCRIPTION_LENGTH = {
  min: 55,
  max: 200
} as const;

/**
 * Feed configuration
 */
export const FEED_CONFIG = {
  path: '/feed',
  contentType: 'application/atom+xml',
  minEntries: 4 // At least blog posts + research + press
} as const;
