// Konzept als A4-PDF: Markdown → HTML (marked) → PDF (Chromium über Playwright), Bilder eingebettet.
// Aufruf über scripts/konzept-pdf.sh EINGABE.md AUSGABE.pdf
import { chromium } from './node_modules/playwright/index.mjs';
import { marked } from './node_modules/marked/lib/marked.esm.js';
import { readFileSync, writeFileSync, mkdtempSync, rmSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import { tmpdir } from 'node:os';
import { pathToFileURL } from 'node:url';

const [ein, aus] = process.argv.slice(2).map((p) => resolve(p));
const md = readFileSync(ein, 'utf8');
const titel = md.match(/^#\s+(.+)$/m)?.[1] ?? 'Konzept';
const basis = pathToFileURL(dirname(ein) + '/').href;

const html = `<!doctype html><html lang="de"><head><meta charset="utf-8"><title>${titel}</title>
<base href="${basis}">
<style>
  @page { size: A4; margin: 16mm 15mm 16mm; }
  body { font-family: -apple-system, "Helvetica Neue", Helvetica, Arial, sans-serif; color: #1c2a33;
    font-size: 10pt; line-height: 1.45; -webkit-print-color-adjust: exact; print-color-adjust: exact; }
  h1 { font-size: 21pt; color: #0054a3; margin: 0 0 3mm; }
  h2 { font-size: 13.5pt; color: #0054a3; margin: 7mm 0 2.5mm; break-after: avoid; }
  h3 { font-size: 11pt; margin: 5mm 0 2mm; break-after: avoid; }
  p, li { orphans: 3; widows: 3; }
  a { color: #0054a3; text-decoration: none; }
  code { font-family: "SF Mono", Menlo, monospace; font-size: 8.6pt; background: #eef3f8; padding: 0 1mm; border-radius: 1mm; }
  pre { background: #f4f7fa; border: .3mm solid #dfe6ea; border-radius: 2mm; padding: 3mm; break-inside: avoid; }
  pre code { background: none; padding: 0; font-size: 7.6pt; line-height: 1.25; }
  table { width: 100%; border-collapse: collapse; margin: 2mm 0 4mm; table-layout: fixed; font-size: 8.8pt; }
  th, td { border: .3mm solid #dfe6ea; padding: 1.6mm 2mm; vertical-align: top; text-align: left;
    overflow-wrap: break-word; hyphens: manual; }
  th { background: #eef3f8; }
  tr { break-inside: avoid; }
  img { max-width: 100%; max-height: 190mm; width: auto; height: auto; border: .3mm solid #dfe6ea; border-radius: 1.5mm; break-inside: avoid; }
  td code { white-space: nowrap; overflow-wrap: normal; hyphens: manual; }
  td img { max-height: 150mm; display: block; margin: 0 auto 1.5mm; }
  p:has(> img:only-child) { break-inside: avoid; margin: 2mm 0; }
  td { break-inside: avoid; }
</style></head><body>
${marked.parse(md)}
</body></html>`;

const tmp = mkdtempSync(join(tmpdir(), 'nl-konzept-'));
const datei = join(tmp, 'konzept.html');
writeFileSync(datei, html);
const browser = await chromium.launch();
const seite = await browser.newPage({ locale: 'de-DE' });
await seite.goto(pathToFileURL(datei).href, { waitUntil: 'load' });
// Alle Bilder müssen geladen sein (sonst fehlen sie im PDF).
const kaputt = await seite.evaluate(() => [...document.images].filter((i) => !i.complete || i.naturalWidth === 0).map((i) => i.src));
if (kaputt.length) throw new Error(`Bilder nicht gefunden:\n${kaputt.join('\n')}`);
await seite.pdf({ path: aus, format: 'A4', printBackground: true, displayHeaderFooter: true,
  headerTemplate: '<span></span>',
  footerTemplate: `<div style="font-family:-apple-system,Helvetica,Arial,sans-serif;font-size:7pt;color:#55626b;width:100%;padding:0 15mm;display:flex;justify-content:space-between"><span>${titel} · erzeugt aus ${ein.split('/').slice(-3).join('/')}</span><span><span class="pageNumber"></span> / <span class="totalPages"></span></span></div>`,
  margin: { top: '16mm', bottom: '16mm', left: '15mm', right: '15mm' } });
await browser.close();
rmSync(tmp, { recursive: true });
console.log(aus);
