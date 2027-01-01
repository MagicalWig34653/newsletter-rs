// Sketches of the concept "Mehrere Newsletter" as PNG: node scripts/konzept-skizzen.mjs
// Reads docs/konzept/mehrfach-skizzen.html, writes docs/bilder/konzept-mehrfach/<id>-<hell|dunkel>.png.
// Needs Playwright like scripts/konzept-pdf.sh (npm install --prefix scripts).
import { chromium } from './node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';
import { resolve, dirname } from 'node:path';
import { fileURLToPath, pathToFileURL } from 'node:url';

const wurzel = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const quelle = pathToFileURL(resolve(wurzel, 'docs/konzept/mehrfach-skizzen.html')).href;
const ziel = resolve(wurzel, 'docs/bilder/konzept-mehrfach');
mkdirSync(ziel, { recursive: true });

const browser = await chromium.launch();
const seite = await browser.newPage({ viewport: { width: 1200, height: 900 }, deviceScaleFactor: 2 });
await seite.goto(quelle);
const ids = await seite.$$eval('.screen', (e) => e.map((x) => x.id));
for (const thema of ['hell', 'dunkel']) {
  await seite.evaluate((t) => document.documentElement.setAttribute('data-theme', t), thema);
  for (const id of ids) await seite.locator('#' + id).screenshot({ path: `${ziel}/${id}-${thema}.png` });
}
await browser.close();
console.log(`${ids.length * 2} Bilder in ${ziel}`);
