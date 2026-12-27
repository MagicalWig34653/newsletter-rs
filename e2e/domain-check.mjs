// Browser E2E: the hint for a mistyped or unusable mail domain (card 103686A2) on the signup page, in an embed form,
// in the administration and in the import preview. The program asks a fake DNS in this script, never the internet.
// Started by scripts/e2e.sh (own instance with NEWSLETTER_DNS_SERVER; sets BASE, ADMIN_LINK, DNS_PORT). With
// DOMAIN_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdirSync } from 'node:fs';
import { fakeDns, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, DNS_PORT, DOMAIN_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DNS_PORT, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const dns = await fakeDns(DNS_PORT, {
  'MX praxis.example': ['10 mx.praxis.example'],
  'MX nomail.example': ['0 .'],
});
const TYPO = 'mia@praxsi.example';
const HINT = 'Die Domain praxsi.example gibt es nicht. Bitte die Schreibweise prüfen.';
const NO_MAIL = 'Die Domain nomail.example nimmt keine E-Mails an.';

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const open = async (options = {}) => {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 }, ...options });
  const page = await ctx.newPage();
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return page;
};

/** Desktop and phone, light and dark; nothing may scroll sideways. */
async function images(page, name, caption) {
  for (const [device, width, height] of [['desktop', 1280, 800], ['phone', 390, 844]]) {
    await page.setViewportSize({ width, height });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      // Reader pages and foreign websites follow the system alone; only the administration has its own theme class.
      if (name.startsWith('admin')) await setScreenshotColorScheme(page, mode);
      else await page.emulateMedia({ colorScheme: mode });
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone', caption: `Hier prüfen: ${caption}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize({ width: 1280, height: 800 });
}
const focusedId = (page) => page.evaluate(() => document.activeElement?.id);

// ---------------------------------------------------------------- Administration: set up, one opt-in form
const admin = await open();
await passkeyEinrichten(admin, ADMIN_LINK);
await admin.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await admin.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const api = await verwaltungsApi(admin.context(), BASE);
await api.post('ways', { name: 'Fuß der Website', integration: 'domain', bot_protection: 'none', publish: true });
const snippet = (await api.get('ways'))[0].snippet;

// ---------------------------------------------------------------- Signup page
const page = await open();
await page.goto(`${BASE}/subscribe`);
const email = page.locator('#email');
await email.fill(TYPO);
await page.locator('#einwilligung').click();
await page.locator('form button[type=submit]').click();
await page.locator('#error p').filter({ hasText: HINT }).waitFor({ timeout: 30000 });
assert.equal(await email.getAttribute('aria-invalid'), 'true', 'the field is marked');
assert.equal(await email.getAttribute('aria-describedby'), 'error');
assert.equal(await focusedId(page), 'email', 'the cursor is back in the field');
assert.equal(await email.inputValue(), TYPO, 'the input stays for correcting');
await images(page, 'signup-page', 'Tippfehler in der Domain – Feld rot, Hinweis darunter, die Eingabe bleibt stehen.');
await email.fill('mia@nomail.example');
await page.locator('form button[type=submit]').click();
await page.locator('#error p').filter({ hasText: NO_MAIL }).waitFor({ timeout: 30000 });
await email.fill('mia@praxis.example');
await page.locator('form button[type=submit]').click();
await email.waitFor({ state: 'detached', timeout: 30000 });

// ---------------------------------------------------------------- Embed form on a foreign website
const site = createServer((_request, response) => {
  response.setHeader('content-type', 'text/html; charset=utf-8');
  response.end(`<!doctype html><html lang="de"><head><meta name="viewport" content="width=device-width, initial-scale=1"><title>Beispielpraxis</title>
<style>:root{color-scheme:light dark}body{font:17px system-ui,sans-serif;max-width:26rem;margin:2rem auto;padding:0 1rem}.nl-email,.nl-submit{font:inherit;width:100%;padding:.6rem;box-sizing:border-box;margin:.4rem 0}
[aria-invalid=true]{border:2px solid #c0262d}.nl-status[role=alert]{color:#c0262d;font-weight:600}</style></head><body><h1>Beispielpraxis</h1>${snippet}</body></html>`);
});
await new Promise((done) => site.listen(0, '127.0.0.1', done));
const embed = await open();
await embed.goto(`http://localhost:${site.address().port}/`);
const field = embed.locator('.nl-email');
await field.fill(TYPO);
await embed.locator('input[name=consent]').check();
await embed.locator('.nl-submit').click();
await embed.locator('.nl-status').filter({ hasText: HINT }).waitFor({ timeout: 30000 });
assert.equal(await field.getAttribute('aria-invalid'), 'true');
assert.ok(await field.evaluate((e) => e === document.activeElement), 'the cursor is back in the field');
await images(embed, 'embed-form', 'Eingebautes Formular auf einer fremden Website: Feld rot, Hinweis darunter.');
await field.fill('mia@praxis.example');
assert.equal(await field.getAttribute('aria-invalid'), null, 'the mark goes once the person types');

// ---------------------------------------------------------------- Administration: add and change
await admin.goto(`${BASE}/admin/recipients`);
await admin.getByRole('button', { name: 'Empfänger hinzufügen' }).filter({ visible: true }).first().click();
const dialog = admin.getByRole('dialog');
await dialog.locator('#neu-email').fill(TYPO);
await dialog.locator('button[type=submit]').click();
await dialog.getByText(HINT).waitFor({ timeout: 30000 });
assert.equal(await dialog.locator('#neu-email').getAttribute('aria-invalid'), 'true');
await images(admin, 'admin-add', 'Verwaltung, „Empfänger hinzufügen“: Hinweis direkt unter dem Feld, keine Mail.');
await dialog.locator('#neu-email').fill('ben@praxis.example');
await dialog.locator('button[type=submit]').click();
await dialog.waitFor({ state: 'detached', timeout: 30000 });
const ben = (await api.get('recipients')).empfaenger.find((e) => e.email === 'ben@praxis.example');
await admin.goto(`${BASE}/admin/recipients/${ben.id}`);
await admin.getByRole('button', { name: 'Adresse ändern' }).filter({ visible: true }).first().click();
await dialog.locator('#wechsel-email').fill('ben@nomail.example');
await dialog.locator('button[type=submit]').click();
await dialog.getByText(NO_MAIL).waitFor({ timeout: 30000 });
await images(admin, 'admin-change', 'Verwaltung, „Adresse ändern“: Die neue Domain nimmt keine Mails an.');

// ---------------------------------------------------------------- Import preview
await admin.goto(`${BASE}/admin/import`);
await admin.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
await admin.locator('#datei-angemeldet').setInputFiles({
  name: 'subscribed.csv', mimeType: 'text/csv',
  buffer: Buffer.from('Email Address,CONFIRM_TIME\nmia@praxsi.example,2024-07-01 12:00:00\nida@nomail.example,2024-07-01 12:00:00\ntom@praxis.example,2024-07-01 12:00:00\n'),
});
await admin.getByRole('button', { name: 'Probelauf', exact: true }).click();
const doubts = admin.getByTestId('import-domains');
await doubts.getByText('Schreibweise prüfen (2)').waitFor({ timeout: 30000 });
await doubts.getByText('Die Domain praxsi.example gibt es nicht.', { exact: false }).waitFor();
for (const [device, width, height] of [['desktop', 1280, 800], ['phone', 390, 844]]) {
  await admin.setViewportSize({ width, height });
  assert.ok(await admin.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `import scrolls sideways on ${device}`);
  if (!IMAGES) continue;
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(admin, mode);
    await doubts.scrollIntoViewIfNeeded();
    await foto(admin, `${IMAGES}/import-preview-${device}-${mode}.png`, { handy: device === 'phone', caption: 'Hier prüfen: Probelauf nennt die betroffenen Zeilen; sie werden trotzdem übernommen.' });
  }
}

assert.deepEqual(errors, []);
await browser.close();
site.close();
dns.close();
console.log('Browser E2E domain check green.');
