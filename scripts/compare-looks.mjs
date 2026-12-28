// Before and after of the ten sample mails side by side (card 1D3EA1A9), one picture per mail and width.
// Usage: node scripts/compare-looks.mjs <dir with converted mails> <out dir>
import { chromium } from './node_modules/playwright/index.mjs';
import { readFileSync, readdirSync, mkdirSync } from 'node:fs';
import { deflateSync } from 'node:zlib';

const [after, out] = process.argv.slice(2);
mkdirSync(out, { recursive: true });
const source = new URL('../tests/fixtures/mail_convert/looks/', import.meta.url);

// The one foreign picture of the samples, drawn here: a soft red band with three circles.
function png(width, height, pixel) {
  const crc = (buf) => {
    let c = ~0;
    for (const b of buf) {
      c ^= b;
      for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
    }
    return ~c >>> 0;
  };
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const sum = Buffer.alloc(4);
    sum.writeUInt32BE(crc(body));
    return Buffer.concat([len, body, sum]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) rows.set(pixel(x, y), y * (width * 3 + 1) + 1 + x * 3);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}
const PICTURE = png(600, 220, (x, y) =>
  [160, 300, 440].some((cx) => (x - cx) ** 2 + (y - 110) ** 2 < 55 ** 2) ? [255, 228, 230] : [251, 113, 133],
);

const browser = await chromium.launch();
const page = await browser.newPage();
await page.route('https://bilder.example.test/**', (r) => r.fulfill({ contentType: 'image/png', body: PICTURE }));
const shot = async (html, width) => {
  await page.setViewportSize({ width, height: 200 });
  await page.route('https://look.example.test/', (r) => r.fulfill({ contentType: 'text/html; charset=utf-8', body: html }));
  await page.goto('https://look.example.test/');
  await page.waitForLoadState('load');
  const image = await page.screenshot({ fullPage: true });
  await page.unroute('https://look.example.test/');
  return image;
};
const esc = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;');
for (const file of readdirSync(source).sort()) {
  const name = file.replace('.html', '');
  for (const [device, width] of [['rechner', 640], ['handy', 390]]) {
    const before = await shot(readFileSync(new URL(file, source), 'utf8'), width);
    const now = await shot(readFileSync(`${after}/${file}`, 'utf8'), width);
    const figure = (title, image) =>
      `<figure><figcaption>${title}</figcaption><img width="${width}" src="data:image/png;base64,${image.toString('base64')}"></figure>`;
    await page.setViewportSize({ width: width * 2 + 72, height: 200 });
    await page.setContent(
      `<style>body{margin:0;padding:24px;font:600 16px Arial,sans-serif;background:#fff;color:#111}h1{font-size:18px;margin:0 0 4px}p{margin:0 0 16px;font-weight:400}div{display:flex;gap:24px;align-items:flex-start}figure{margin:0}figcaption{margin:0 0 8px}img{display:block;outline:1px solid #999}</style>` +
        `<h1>${esc(name)} (${device === 'handy' ? 'Handy' : 'Rechner'})</h1><p>Hier prüfen: Sieht rechts so aus wie links?</p><div>${figure('Vorher: die eingefügte Mail', before)}${figure('Nachher: als Bausteine', now)}</div>`,
    );
    await page.screenshot({ path: `${out}/${name}-${device}.png`, fullPage: true });
  }
}
await browser.close();
