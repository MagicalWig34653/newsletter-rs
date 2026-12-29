// Renders the proposal mockup (write-send-mock.html) in every view, state, size and colour scheme (card BB05585F).
// Usage: node docs/konzept/write-send-mockups.mjs <output directory>   (needs scripts/node_modules/playwright)
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';

const out = process.argv[2];
const mock = new URL('write-send-mock.html', import.meta.url).href;
const sizes = { phone: { width: 390, height: 844 }, tablet: { width: 820, height: 1180 }, desktop: { width: 1280, height: 800 } };
const views = {
  overview: ['full', 'empty', 'loading', 'error', 'norights'],
  draft: ['full', 'empty', 'loading', 'error', 'norights', 'readonly'],
  code: ['full', 'later', 'error'],
  drafts: ['full', 'empty', 'loading', 'error', 'norights'],
  new: ['full', 'empty', 'loading', 'error', 'norights'],
  sending: ['full', 'empty', 'loading', 'error', 'norights'],
  planned: ['full', 'change', 'cancel', 'empty', 'loading', 'error', 'norights'],
  sends: ['full', 'empty', 'loading', 'error', 'norights'],
  report: ['full', 'empty', 'loading', 'error', 'norights'],
};
const browser = await chromium.launch();
const page = await browser.newPage({ locale: 'de-DE' });
for (const [view, states] of Object.entries(views))
  for (const state of states)
    for (const [device, size] of Object.entries(sizes))
      for (const scheme of ['light', 'dark']) {
        await page.setViewportSize(size);
        await page.emulateMedia({ colorScheme: scheme, reducedMotion: 'reduce' });
        await page.goto(`${mock}?view=${view}&state=${state}`);
        await page.screenshot({ path: `${out}/${view}-${state}-${device}-${scheme}.png`, fullPage: device !== 'phone' });
      }
await browser.close();
