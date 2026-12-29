// Photographs HTML files (terminal views) as PNG: node scripts/html-zu-png.mjs IN.html OUT.png [IN2.html OUT2.png …]
import { createRequire } from 'node:module';
const require = createRequire(new URL('./node_modules/', import.meta.url).pathname);
const { chromium } = require('playwright');
const args = process.argv.slice(2);
const b = await chromium.launch();
const p = await b.newPage({ deviceScaleFactor: 2 });
for (let i = 0; i < args.length; i += 2) {
  await p.goto('file://' + args[i]);
  await p.locator('body').screenshot({ path: args[i + 1] });
}
await b.close();
