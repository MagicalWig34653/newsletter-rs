// Creates the image files of the newsletter icon from the SVG sources in frontend/icon/ to frontend/public/icon/
// (Vite copies them into the built UI, the server serves them under /admin/icon/).
// Run via scripts/icons.sh; the generated files are checked in so that the build needs no browser.
//   klein-16.svg  -> favicon-16.png   (simplified version for 16 px: gradients and speed stripes blur there)
//   gross.svg     -> favicon-32.png   (large version from 32 px)
//   kachel.svg    -> apple-touch-icon.png (180), icon-192.png, icon-512.png, kachel.svg
//                    (tile with a margin all around: the operating system rounds the corners)
//   kachel-maskable.svg -> icon-maskable-512.png (motif at 90 %: the phone cuts a shape, safe zone radius 40 %)
//   favicon.ico   = favicon-16.png and favicon-32.png in one file (for browsers that ask for /favicon.ico)
import { chromium } from './node_modules/playwright/index.mjs';
import { copyFileSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';

const wurzel = join(dirname(fileURLToPath(import.meta.url)), '..');
const quelle = join(wurzel, 'frontend/icon');
const ziel = join(wurzel, 'frontend/public/icon');
mkdirSync(ziel, { recursive: true });

const browser = await chromium.launch();
const seite = await browser.newPage();
await seite.setContent('<canvas></canvas>');

/** Draws the SVG file onto a square of edge length `kante` (vector, no later downscaling) and returns the PNG bytes. */
async function png(svgDatei, kante) {
  const svg = readFileSync(join(quelle, svgDatei)).toString('base64');
  const daten = await seite.evaluate(
    async ({ svg, kante }) => {
      const bild = new Image();
      bild.src = `data:image/svg+xml;base64,${svg}`;
      await bild.decode();
      const c = document.querySelector('canvas');
      c.width = c.height = kante;
      const g = c.getContext('2d');
      g.clearRect(0, 0, kante, kante);
      g.drawImage(bild, 0, 0, kante, kante);
      return c.toDataURL('image/png').split(',')[1];
    },
    { svg, kante },
  );
  return Buffer.from(daten, 'base64');
}

const dateien = {
  'favicon-16.png': await png('klein-16.svg', 16),
  'favicon-32.png': await png('gross.svg', 32),
  'apple-touch-icon.png': await png('kachel.svg', 180),
  'icon-192.png': await png('kachel.svg', 192),
  'icon-512.png': await png('kachel.svg', 512),
  'icon-maskable-512.png': await png('kachel-maskable.svg', 512),
};
await browser.close();

// ICO with two PNG images: header (6 bytes), one entry per image (16 bytes), then the image data.
const bilder = [
  [16, dateien['favicon-16.png']],
  [32, dateien['favicon-32.png']],
];
const kopf = Buffer.alloc(6 + 16 * bilder.length);
kopf.writeUInt16LE(1, 2); // type: icon
kopf.writeUInt16LE(bilder.length, 4);
let lage = kopf.length;
bilder.forEach(([kante, daten], i) => {
  const o = 6 + 16 * i;
  kopf.writeUInt8(kante, o);
  kopf.writeUInt8(kante, o + 1);
  kopf.writeUInt16LE(1, o + 4); // color planes
  kopf.writeUInt16LE(32, o + 6); // bits per pixel
  kopf.writeUInt32LE(daten.length, o + 8);
  kopf.writeUInt32LE(lage, o + 12);
  lage += daten.length;
});
dateien['favicon.ico'] = Buffer.concat([kopf, ...bilder.map(([, d]) => d)]);

for (const [name, daten] of Object.entries(dateien)) writeFileSync(join(ziel, name), daten);
copyFileSync(join(quelle, 'kachel.svg'), join(ziel, 'kachel.svg'));
console.log(`${Object.keys(dateien).length + 1} Dateien nach ${ziel}`);
