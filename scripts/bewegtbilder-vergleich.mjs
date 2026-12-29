// Before/after side by side: combines the single frames of two recordings of scripts/bewegtbilder-laden.sh (FRAMES=…)
// into one animated WebP. Old state on the left, new one on the right, each with a labelled strip above.
// When the content arrives, one frame on the left shows the jump, on the right the content fades in.
// Usage: VORHER=<folder> NACHHER=<folder> OUT=<folder> TMP=<folder> [BESCHRIFTUNG_VORHER=… BESCHRIFTUNG_NACHHER=…] node
// scripts/bewegtbilder-vergleich.mjs
// The labels have to match the picture: name only what the recording shows.
// Needs ffmpeg and img2webp; Playwright draws the strips. Test data under example.test only.
import { execFileSync } from 'node:child_process';
import { existsSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { chromium } from 'playwright';

const { VORHER, NACHHER, OUT, TMP } = process.env;
const BESCHRIFTUNG_VORHER = process.env.BESCHRIFTUNG_VORHER ?? 'Vorher: Inhalt springt';
const BESCHRIFTUNG_NACHHER = process.env.BESCHRIFTUNG_NACHHER ?? 'Nachher: Platzhalter in Größe des Inhalts';
if (!VORHER || !NACHHER || !OUT || !TMP) throw new Error('VORHER, NACHHER, OUT und TMP setzen');
mkdirSync(OUT, { recursive: true });

const breite = (png) => readFileSync(png).readUInt32BE(16);
const streifen = async (browser, text, farbe, w, datei) => {
  const p = await browser.newPage({ viewport: { width: w, height: 44 } });
  await p.setContent(
    `<body style="margin:0"><div style="box-sizing:border-box;height:44px;width:${w}px;background:${farbe};color:#fff;font:600 17px/44px system-ui,sans-serif;padding:0 14px;white-space:nowrap;overflow:hidden">${text}</div></body>`,
  );
  await p.screenshot({ path: datei });
  await p.close();
};

const browser = await chromium.launch();
for (const name of readdirSync(NACHHER).sort()) {
  const neu = join(NACHHER, name);
  const alt = join(VORHER, name);
  if (!existsSync(alt)) continue;
  const bilder = readdirSync(neu).filter((f) => /^b\d+\.png$/.test(f)).sort();
  const w = breite(join(neu, 'fertig.png'));
  const dir = join(TMP, `vergleich-${name}`);
  mkdirSync(dir, { recursive: true });
  await streifen(browser, BESCHRIFTUNG_VORHER, '#6b7280', w, join(dir, 'v.png'));
  await streifen(browser, BESCHRIFTUNG_NACHHER, '#0054a3', w, join(dir, 'n.png'));
  const paare = [
    ...bilder.map((f) => [f, f, 67]),
    ['fertig.png', 'ein0.png', 150],
    ['fertig.png', 'ein100.png', 150],
    ['fertig.png', 'fertig.png', 2500],
  ].filter(([, n]) => existsSync(join(neu, n)));
  const dateien = [];
  paare.forEach(([v, n], i) => {
    const ziel = join(dir, `c${String(i).padStart(3, '0')}.png`);
    execFileSync('ffmpeg', [
      '-v', 'error', '-y',
      '-i', join(dir, 'v.png'), '-i', join(alt, v), '-i', join(dir, 'n.png'), '-i', join(neu, n),
      '-filter_complex', '[0][1]vstack[a];[2][3]vstack[b];[a][b]hstack',
      '-frames:v', '1', ziel,
    ]);
    dateien.push(['-d', String(paare[i][2]), ziel]);
  });
  const datei = join(OUT, `vergleich-${name}.webp`);
  execFileSync('img2webp', ['-loop', '0', '-lossless', ...dateien.flat(), '-o', datei]);
  console.log(`  ${datei}`);
}
await browser.close();
