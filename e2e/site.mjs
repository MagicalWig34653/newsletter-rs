// Browser test of the project page (site/, published on GitHub Pages).
// Every engine, width and colour scheme: nothing from another host, nothing missing, nothing cut off, controls work.
// Usage: node e2e/site.mjs           (needs the package playwright; PLAYWRIGHT=<path to its index.mjs> if not installed here)
//        ENGINES=chromium            (default chromium,firefox,webkit)
//        SHOTS=<folder>              (full page screenshot per engine, width and scheme)
//        SITE_URL=https://…/         (test a published page instead of the folder)
import assert from 'node:assert/strict';
import fs from 'node:fs';
import http from 'node:http';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const playwright = await import(process.env.PLAYWRIGHT || 'playwright');
const root = path.resolve(path.dirname(fileURLToPath(import.meta.url)), '..', 'site');
const types = { '.html': 'text/html; charset=utf-8', '.webp': 'image/webp', '.woff2': 'font/woff2' };

let base = process.env.SITE_URL;
let server;
if (!base) {
  server = http.createServer((req, res) => {
    const file = path.join(root, decodeURIComponent(new URL(req.url, 'http://x').pathname).replace(/\/$/, '/index.html'));
    if (!file.startsWith(root) || !fs.existsSync(file)) return res.writeHead(404).end();
    res.writeHead(200, { 'content-type': types[path.extname(file)] ?? 'application/octet-stream' }).end(fs.readFileSync(file));
  });
  await new Promise((done) => server.listen(0, '127.0.0.1', done));
  base = `http://127.0.0.1:${server.address().port}/`;
}

const shots = process.env.SHOTS;
if (shots) fs.mkdirSync(shots, { recursive: true });

async function check(browser, engine, width, scheme) {
  const context = await browser.newContext({ viewport: { width, height: 800 }, colorScheme: scheme });
  const page = await context.newPage();
  const problems = [];
  page.on('pageerror', (e) => problems.push(`script: ${e.message}`));
  page.on('requestfailed', (r) => problems.push(`failed: ${r.url()}`));
  page.on('response', (r) => r.status() >= 400 && problems.push(`${r.status()}: ${r.url()}`));
  page.on('request', (r) => {
    const url = r.url();
    if (!url.startsWith('data:') && !url.startsWith(base)) problems.push(`foreign: ${url}`);
  });
  await page.goto(base, { waitUntil: 'networkidle' });
  await page.evaluate(() => document.fonts.ready);
  assert.equal(await page.title(), 'Newsletter');
  assert.equal(await page.locator('h1').innerText(), 'Newsletter vom eigenen Server.');
  assert.equal(await page.locator('#p.d').count(), scheme === 'dark' ? 1 : 0, 'colour scheme');

  // Anchors of the page itself exist.
  const missing = await page.$$eval('a[href^="#"]', (links) =>
    links.map((a) => a.getAttribute('href')).filter((h) => !document.getElementById(h.slice(1))));
  assert.deepEqual(missing, [], 'anchors');

  // The envelope: test mail, code, sent, new letter.
  const say = page.locator('#say');
  await page.locator('#go').click();
  assert.match(await say.innerText(), /Mit dem Code/);
  await page.locator('#go').click();
  assert.match(await say.innerText(), /Unterwegs/);
  await page.locator('#go').click();
  assert.match(await say.innerText(), /Erst testen/);

  // The three pictures, each one loaded.
  const image = page.locator('#pic img');
  const seen = new Set();
  for (const name of ['Versände', 'Handy', 'Übersicht']) {
    await page.getByRole('button', { name, exact: true }).click();
    // decode() alone resolves for the previous picture while the new one is still loading (Firefox).
    await page.waitForFunction(() => {
      const i = document.querySelector('#pic img');
      return i.complete && i.naturalWidth && i.currentSrc === i.src;
    });
    seen.add(await image.getAttribute('src'));
  }
  assert.equal(seen.size, 3, 'three different pictures');
  assert.equal((await image.getAttribute('src')).includes('dunkel'), scheme === 'dark', 'picture follows the scheme');

  // Nothing sticks out of the window or is cut off inside its own box.
  const cut = await page.evaluate(() => [...document.querySelectorAll('h1,h2,h3,p,a,button,b,li,span,label,input')]
    .filter((el) => {
      const box = el.getBoundingClientRect();
      if (!box.width || el.closest('pre')) return false;
      const spills = el.clientWidth && el.scrollWidth > el.clientWidth + 1 && el.tagName !== 'INPUT';
      return box.right > innerWidth + 1 || box.left < -1 || spills;
    })
    .map((el) => `${el.tagName} ${el.textContent.trim().slice(0, 40)}`));
  assert.deepEqual(cut, [], 'cut off');
  const subject = await page.locator('#sub').evaluate((i) => i.scrollWidth - i.clientWidth);
  assert.ok(subject <= 1, `subject line cut off by ${subject}px`);

  assert.deepEqual(problems, []);
  if (shots) {
    await page.reload({ waitUntil: 'networkidle' });
    // A screenshot can be taken before a picture is painted (seen in WebKit): decode first, then one more frame.
    await page.evaluate(async () => {
      await Promise.all([...document.images].map((i) => i.decode()));
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
    });
    await page.screenshot({ path: path.join(shots, `newsletter-${engine}-${width}-${scheme}.png`), fullPage: true });
  }
  await context.close();
}

const failures = [];
for (const engine of (process.env.ENGINES || 'chromium,firefox,webkit').split(',')) {
  const browser = await playwright[engine].launch();
  for (const width of [360, 728, 1280]) {
    for (const scheme of ['light', 'dark']) {
      const name = `${engine} ${width} ${scheme}`;
      try {
        await check(browser, engine, width, scheme);
        console.log(`ok   ${name}`);
      } catch (error) {
        failures.push(name);
        console.log(`FAIL ${name}: ${error.message.slice(0, 600)}`);
      }
    }
  }
  await browser.close();
}
server?.close();
if (failures.length) process.exit(1);
