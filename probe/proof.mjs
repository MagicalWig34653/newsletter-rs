// Pictures of the published 1.0.0 image with test data, and of the public release page.
import { chromium } from './node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';
import { TMP, BASE, SIZES, open } from './common.mjs';
const out = TMP + '/upload';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch();
for (const [name, device, mode, path] of [
  ['uebersicht-rechner-hell', 'desktop', 'light', '/'],
  ['entwuerfe-rechner-dunkel', 'desktop', 'dark', '/drafts'],
  ['uebersicht-handy-hell', 'phone', 'light', '/'],
]) {
  const ctx = await open(browser, undefined, 'chromium', device, mode);
  const p = await ctx.newPage();
  await p.goto(BASE + '/admin' + path);
  await p.locator('h1').first().waitFor();
  await p.waitForTimeout(2500);
  await p.screenshot({ path: `${out}/${name}.png` });
  console.log(name, await p.locator('h1').first().innerText());
  await ctx.close();
}
const ctx = await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 900 } });
const p = await ctx.newPage();
await p.goto('https://github.com/MagicalWig34653/newsletter-rs/releases/tag/v1.0.0', { waitUntil: 'networkidle' });
await p.screenshot({ path: out + '/github-release.png' });
await ctx.close();
await browser.close();
