import { chromium, webkit, firefox } from './node_modules/playwright/index.mjs';
import { readFileSync, existsSync } from 'node:fs';
export const TMP = import.meta.dirname;
export const BASE = 'http://localhost:18093';
export const ENGINES = { chromium, webkit, firefox };
export const DIST = { before: TMP + '/dist-before', after: TMP + '/dist-after' };
export const SIZES = { desktop: { width: 1280, height: 800 }, phone: { width: 390, height: 844 } };
/** Signed-in context showing the administration UI of the variant against the 0.29.0 server. */
export async function open(browser, variant, engine, device, mode, extra = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: SIZES[device], colorScheme: mode, storageState: TMP + '/state.json',
    ...(device === 'phone' && engine !== 'firefox' ? { isMobile: true, hasTouch: true } : {}), ...extra });
  const dist = DIST[variant];
  if (dist) {
    await ctx.route((u) => u.origin === BASE && (/^\/admin(\/|$)/.test(u.pathname) && !/^\/admin\/(api\/|theme|branding|icon|preview|text-edit|page-preview)/.test(u.pathname) || /^\/(assets|icon)\//.test(u.pathname)), (route) => {
      const path = new URL(route.request().url()).pathname;
      const file = path.startsWith('/admin') ? dist + '/verwaltung.html' : dist + path;
      if (!existsSync(file)) return route.continue();
      const type = file.endsWith('.js') ? 'text/javascript' : file.endsWith('.css') ? 'text/css' : file.endsWith('.svg') ? 'image/svg+xml' : file.endsWith('.png') ? 'image/png' : file.endsWith('.woff2') ? 'font/woff2' : 'text/html; charset=utf-8';
      return route.fulfill({ body: readFileSync(file), contentType: type });
    });
  }
  return ctx;
}
/** A slow network: every read takes this long. */
export const slow = (ctx, ms) => ctx.route(/\/admin\/api\//, async (route) => {
  if (route.request().method() === 'GET') await new Promise((r) => setTimeout(r, ms));
  await route.continue().catch(() => {});
});
