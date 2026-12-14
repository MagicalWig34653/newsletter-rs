// Erzeugt die Bilddateien des Newsletter-Icons aus den SVG-Quellen in frontend/icon/ nach frontend/public/icon/
// (Vite kopiert sie in die gebaute Oberfläche, der Server liefert sie unter /verwaltung/icon/ aus).
// Aufruf über scripts/icons.sh; die erzeugten Dateien sind eingecheckt, damit der Bau ohne Browser auskommt.
//   klein-16.svg  -> favicon-16.png   (vereinfachte Fassung für 16 px: Verläufe und Tempo-Streifen verschwimmen dort)
//   gross.svg     -> favicon-32.png   (große Fassung ab 32 px)
//   kachel.svg    -> apple-touch-icon.png (180), icon-192.png, icon-512.png, kachel.svg
//                    (Kachel mit Rand ringsum: das Betriebssystem rundet die Ecken)
//   kachel-maskable.svg -> icon-maskable-512.png (Motiv auf 90 %: Das Handy schneidet eine Form zu, Sicherzone Radius 40 %)
//   favicon.ico   = favicon-16.png und favicon-32.png in einer Datei (für Browser, die /favicon.ico verlangen)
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

/** Zeichnet die SVG-Datei auf eine Fläche der Kantenlänge `kante` (Vektor, kein späteres Verkleinern) und gibt die PNG-Bytes zurück. */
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

// ICO mit zwei PNG-Bildern: Kopf (6 Bytes), je Bild ein Eintrag (16 Bytes), danach die Bilddaten.
const bilder = [
  [16, dateien['favicon-16.png']],
  [32, dateien['favicon-32.png']],
];
const kopf = Buffer.alloc(6 + 16 * bilder.length);
kopf.writeUInt16LE(1, 2); // Typ: Symbol
kopf.writeUInt16LE(bilder.length, 4);
let lage = kopf.length;
bilder.forEach(([kante, daten], i) => {
  const o = 6 + 16 * i;
  kopf.writeUInt8(kante, o);
  kopf.writeUInt8(kante, o + 1);
  kopf.writeUInt16LE(1, o + 4); // Farbebenen
  kopf.writeUInt16LE(32, o + 6); // Bit je Pixel
  kopf.writeUInt32LE(daten.length, o + 8);
  kopf.writeUInt32LE(lage, o + 12);
  lage += daten.length;
});
dateien['favicon.ico'] = Buffer.concat([kopf, ...bilder.map(([, d]) => d)]);

for (const [name, daten] of Object.entries(dateien)) writeFileSync(join(ziel, name), daten);
copyFileSync(join(quelle, 'kachel.svg'), join(ziel, 'kachel.svg'));
console.log(`${Object.keys(dateien).length + 1} Dateien nach ${ziel}`);
