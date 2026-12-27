// Browser E2E: symbol of a newsletter on its reader pages (card F687B460): upload in the settings, readers get it,
// removing it brings the neutral mark back. Started by scripts/e2e.sh (own instance; sets BASE, ADMIN_LINK); alone with
// E2E_ONLY_SYMBOL=1. With
// SYMBOL_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, SYMBOL_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };
const GREEN = [21, 122, 92];
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const context = () => browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await (await context()).newPage();
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

/** Colour in the upper middle of the icon the page shows or links to (the middle itself holds the letter). */
const colourOf = (page, url) =>
  page.evaluate(async (u) => {
    const img = new Image();
    img.src = u.startsWith('data:') ? u : `${u}${u.includes('?') ? '&' : '?'}t=${Math.random()}`;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.naturalWidth;
    c.height = img.naturalHeight;
    const g = c.getContext('2d');
    g.drawImage(img, 0, 0);
    return [...g.getImageData(Math.floor(c.width / 2), Math.floor(c.height * 0.15), 1, 1).data.slice(0, 3)];
  }, url);
const near = (a, b) => a.every((v, i) => Math.abs(v - b[i]) < 8);

const card = () => p.getByRole('region', { name: 'Branding', exact: true });
const field = () => p.getByRole('group', { name: 'Symbol (Browser-Tab und Home-Bildschirm)' });
const picker = () => p.locator('[data-testid="media-picker"][data-state="open"]');
/** Opens the upload of "Medien" from the symbol field and hands it one file. */
async function upload(file) {
  await field().getByRole('button', { name: /^(Bild wählen|Ändern)$/ }).click();
  await picker().getByRole('button', { name: 'Hochladen' }).click();
  await p.getByLabel('Bilder auswählen').setInputFiles(file);
}
const save = async () => {
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText('Gespeichert.', { exact: true }).waitFor();
};
/** What a person checks on each picture. */
const CAPTIONS = {
  'settings-neutral': 'ohne eigenes Bild. Hier prüfen: Unter „Symbol“ steht, was ohne eigenes Bild erscheint.',
  'settings-error': 'falsche Datei gewählt. Hier prüfen: Die Meldung im Fenster „Hochladen“ sagt, warum die Datei nicht geht.',
  'settings-own': 'Bild gewählt. Hier prüfen: Das neue Symbol steht im Feld „Symbol“ und ist gespeichert.',
};
async function images(name) {
  for (const [device, viewport, label] of [['desktop', DESKTOP, 'Rechner'], ['tablet', TABLET, 'Tablet'], ['phone', PHONE, 'Handy']]) {
    await p.setViewportSize({ ...viewport, height: 1100 });
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const [mode, scheme] of [['light', 'hell'], ['dark', 'dunkel']]) {
      await setScreenshotColorScheme(p, mode);
      // The whole window, so the picture shows on which page the card is.
      // With the upload window open the card behind it is out of reach and the window itself is the picture.
      if (await card().count()) {
        await card().evaluate((el) => el.scrollIntoView({ block: 'center' }));
        // Both previews loaded: until then the home screen one still shows the old symbol.
        await card().locator('img').evaluateAll((imgs) => Promise.all(imgs.map((i) => i.decode())));
      }
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, {
        voll: false, handy: device === 'phone', caption: `Seite „Einstellungen“ → „Branding“ (${label}, ${scheme}), ${CAPTIONS[name]}`,
      });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.goto(`${BASE}/admin/settings/branding`);
await field().getByText('Ohne eigenes: der Anfangsbuchstabe').waitFor();
await images('settings-neutral');

// A file that is no image: said in words, and nothing changes.
await upload({ name: 'kein-bild.png', mimeType: 'image/png', buffer: Buffer.from('no image') });
await p.getByRole('dialog').getByRole('alert').waitFor();
await images('settings-error');
await p.getByRole('button', { name: 'Fertig' }).click();
await p.keyboard.press('Escape');
await picker().waitFor({ state: 'detached' });
assert.equal(await field().getByRole('button', { name: 'Entfernen' }).count(), 0, 'a broken file became the symbol');

// A drawn example symbol: a white leaf on green.
const png = await p.evaluate(([r, g, b]) => {
  const c = document.createElement('canvas');
  c.width = c.height = 512;
  const x = c.getContext('2d');
  x.fillStyle = `rgb(${r},${g},${b})`;
  x.fillRect(0, 0, 512, 512);
  x.fillStyle = '#ffffff';
  x.beginPath();
  x.moveTo(120, 390);
  x.bezierCurveTo(100, 170, 260, 100, 410, 110);
  x.bezierCurveTo(420, 280, 320, 410, 120, 390);
  x.fill();
  return c.toDataURL('image/png').split(',')[1];
}, GREEN);
await upload({ name: 'praxis-symbol.png', mimeType: 'image/png', buffer: Buffer.from(png, 'base64') });
await p.getByRole('button', { name: 'Fertig' }).click();
await picker().getByRole('button', { name: /praxis-symbol/ }).click();
await field().getByRole('button', { name: 'Entfernen' }).waitFor();
const preview = p.getByRole('region', { name: 'Vorschau', exact: true });
await preview.getByRole('tab', { name: 'Browser-Tab' }).click();
const tab = preview.getByRole('img', { name: 'Symbol im Browser-Tab' });
for (let i = 0; i < 100 && !near(await colourOf(p, await tab.getAttribute('src')), GREEN); i++) await p.waitForTimeout(100);
assert.ok(near(await colourOf(p, await tab.getAttribute('src')), GREEN), 'preview does not show the chosen image before saving');
await save();
await images('settings-own');

// What a reader gets: the page names the files and they carry the uploaded image.
const reader = await (await context()).newPage();
reader.on('pageerror', (e) => errors.push(String(e)));
await reader.goto(`${BASE}/subscribe`);
await reader.getByRole('button', { name: /anmelden/i }).first().waitFor();
for (const selector of ['link[rel="icon"][href$="favicon.ico"]', 'link[rel="apple-touch-icon"]']) {
  const href = await reader.locator(selector).getAttribute('href');
  assert.ok(near(await colourOf(reader, href), GREEN), `${selector} does not show the upload`);
}

// Board for the card: a browser screenshot shows no tab bar, so it is drawn around the real page and the real files.
if (IMAGES) {
  const served = async (path) => `data:${path.endsWith('.ico') ? 'image/x-icon' : 'image/png'};base64,${Buffer.from(await (await fetch(`${BASE}${path}`)).arrayBuffer()).toString('base64')}`;
  for (const [device, viewport] of [['desktop', { width: 1000, height: 620 }], ['phone', PHONE]]) {
    for (const mode of ['light', 'dark']) {
      await reader.setViewportSize(viewport);
      await reader.emulateMedia({ colorScheme: mode });
      // Loaded anew: a switched scheme fades over, and the shot would show half of each.
      await reader.reload();
      await reader.getByRole('button', { name: /anmelden/i }).first().waitFor();
      const shot = `data:image/png;base64,${(await reader.screenshot()).toString('base64')}`;
      const dark = mode === 'dark';
      const [bar, chip, ink, muted] = dark ? ['#202124', '#35363a', '#e8eaed', '#9aa0a6'] : ['#dee1e6', '#ffffff', '#202124', '#5f6368'];
      const board = await (await context()).newPage();
      await board.setViewportSize({ width: viewport.width + 48, height: 200 });
      await board.setContent(`<body style="margin:0;padding:24px;background:${dark ? '#111' : '#f1f3f4'};color:${ink};font:15px system-ui">
        <p style="margin:0 0 12px"><b>Hier prüfen:</b> das Symbol im Tab${device === 'phone' ? ' und auf dem Home-Bildschirm' : ''} (${device === 'phone' ? 'Handy' : 'Rechner'}, ${dark ? 'dunkel' : 'hell'}; Tab-Leiste nachgestellt, Symbol und Seite echt)</p>
        <div style="background:${bar};padding:8px 8px 0;border-radius:10px 10px 0 0">
          <div style="display:flex;align-items:center;gap:8px;width:220px;background:${chip};padding:9px 12px;border-radius:8px 8px 0 0">
            <img src="${await served('/favicon.ico')}" width="16" height="16"><span>Anmeldung</span></div></div>
        <img src="${shot}" style="display:block;width:${viewport.width}px">
        ${device === 'phone' ? `<div style="margin-top:20px;display:grid;justify-items:center;gap:6px;width:110px"><img src="${await served('/apple-touch-icon.png')}" width="60" height="60" style="border-radius:14px"><span>Beispielpraxis</span><span style="color:${muted};font-size:12px">Home-Bildschirm</span></div>` : ''}`);
      await board.screenshot({ path: `${IMAGES}/reader-${device}-${mode}.png`, fullPage: true });
      await board.context().close();
    }
  }
}

await field().getByRole('button', { name: 'Entfernen' }).click();
await save();
assert.ok(!near(await colourOf(reader, '/favicon.ico'), GREEN), 'the removed symbol is still served');

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('reader symbol: ok');
