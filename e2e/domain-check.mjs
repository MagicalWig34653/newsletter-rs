// Browser E2E: the hint for a mistyped or unusable mail domain (card 103686A2) on the signup page, in an embed form,
// in the administration and in the import preview. The program asks a fake DNS in this script, never the internet.
// Started by scripts/e2e.sh (own instance with NEWSLETTER_DNS_SERVER; sets BASE, ADMIN_LINK, DNS_PORT). With
// DOMAIN_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { createServer } from 'node:http';
import { mkdirSync, mkdtempSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { fakeDns, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, DNS_PORT, WEBSITE_KEY, DOMAIN_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DNS_PORT && WEBSITE_KEY, 'environment incomplete');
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

const DEVICES = [['desktop', 1280, 800], ['tablet', 820, 1180], ['phone', 390, 844]];

/** Desktop, tablet and phone, light and dark; nothing may scroll sideways. */
async function images(page, name, caption) {
  for (const [device, width, height] of DEVICES) {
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
// The two-line code: the same hint, from the script the program serves.
await api.post('ways', { name: 'Seitenleiste', integration: 'domain', bot_protection: 'none', publish: true, field_source: 'system' });
const served = (await api.get('ways')).find((w) => w.name === 'Seitenleiste').snippet;
assert.ok(served.includes('data-newsletter-form'), served);

// ---------------------------------------------------------------- Signup page
const page = await open();
await page.goto(`${BASE}/subscribe`);
const email = page.locator('#email');
await email.fill(TYPO);
await page.locator('#einwilligung').click();
let release;
const held = new Promise((done) => { release = done; });
await page.route('**/api/subscribe', async (route) => { await held; await route.continue(); });
await page.locator('form button[type=submit]').click();
await page.locator('form button[type=submit]:disabled').waitFor();
await images(page, 'signup-waiting', 'Während der Prüfung (höchstens 2 Sekunden) ist der Knopf gesperrt.');
release();
await page.locator('#error p').filter({ hasText: HINT }).waitFor({ timeout: 30000 });
assert.equal(await email.getAttribute('aria-invalid'), 'true', 'the field is marked');
assert.equal(await email.getAttribute('aria-describedby'), 'error');
assert.equal(await focusedId(page), 'email', 'the cursor is back in the field');
assert.equal(await email.inputValue(), TYPO, 'the input stays for correcting');
await images(page, 'signup-page', 'Tippfehler in der Domain – Feld rot, Hinweis unter dem Knopf, die Eingabe bleibt stehen.');
await page.unroute('**/api/subscribe');
await email.fill('mia@nomail.example');
await page.locator('form button[type=submit]').click();
await page.locator('#error p').filter({ hasText: NO_MAIL }).waitFor({ timeout: 30000 });
await email.fill('mia@praxis.example');
await page.locator('form button[type=submit]').click();
await email.waitFor({ state: 'detached', timeout: 30000 });

// ---------------------------------------------------------------- Embed form on a foreign website
const site = createServer((request, response) => {
  response.setHeader('content-type', 'text/html; charset=utf-8');
  response.end(`<!doctype html><html lang="de"><head><meta name="viewport" content="width=device-width, initial-scale=1"><title>Beispielpraxis</title>
<style>:root{color-scheme:light dark}body{font:17px system-ui,sans-serif;max-width:26rem;margin:2rem auto;padding:0 1rem}.nl-email,.nl-submit{font:inherit;width:100%;padding:.6rem;box-sizing:border-box;margin:.4rem 0}
[aria-invalid=true]{border:2px solid #c0262d}.nl-status[role=alert]{color:#c0262d;font-weight:600}
@media (prefers-color-scheme:dark){[aria-invalid=true]{border-color:#ff8a8f}.nl-status[role=alert]{color:#ff8a8f}}</style></head><body><h1>Beispielpraxis</h1>${request.url === '/served' ? served : snippet}</body></html>`);
});
await new Promise((done) => site.listen(0, '127.0.0.1', done));
for (const path of ['', 'served']) {
  const embed = await open();
  await embed.goto(`http://localhost:${site.address().port}/${path}`);
  const field = embed.locator('.nl-email');
  await field.fill(TYPO);
  await embed.locator('input[name=consent]').check();
  await embed.locator('.nl-submit').click();
  await embed.locator('.nl-status').filter({ hasText: HINT }).waitFor({ timeout: 30000 });
  assert.equal(await field.getAttribute('aria-invalid'), 'true', `marked (${path || 'embed code'})`);
  assert.ok(await field.evaluate((e) => e === document.activeElement), 'the cursor is back in the field');
  if (!path) await images(embed, 'embed-form', 'Eingebautes Formular auf einer fremden Website: Feld rot, Hinweis unter dem Knopf.');
  await field.fill('mia@praxis.example');
  assert.equal(await field.getAttribute('aria-invalid'), null, 'the mark goes once the person types');
}

// ---------------------------------------------------------------- PHP form on a website with its own server
await api.post('ways', { name: 'Kontaktseite', integration: 'php', bot_protection: 'none', publish: true });
const phpCode = (await api.get('ways')).find((w) => w.name === 'Kontaktseite').snippet;
const root = mkdtempSync(join(tmpdir(), 'newsletter-php-'));
mkdirSync(join(root, 'public'));
symlinkSync(resolve(import.meta.dirname, '../sdk/php'), join(root, 'newsletter-sdk'));
writeFileSync(join(root, 'public', 'signup.php'), phpCode);
// A reader of its own: on loopback all pages of this script share one address and its limit per sender.
writeFileSync(join(root, 'public', 'router.php'), "<?php $_SERVER['REMOTE_ADDR'] = '198.51.100.80'; require __DIR__ . '/signup.php';");
const phpPort = Number(DNS_PORT) + 1;
const php = spawn('php', ['-S', `127.0.0.1:${phpPort}`, '-t', join(root, 'public'), join(root, 'public', 'router.php')], {
  env: { ...process.env, NEWSLETTER_WEBSITE_KEY: WEBSITE_KEY }, stdio: 'ignore',
});
try {
  const form = await open();
  for (let i = 0; i < 50; i += 1) {
    if (await form.goto(`http://127.0.0.1:${phpPort}/signup.php`).catch(() => null)) break;
    await new Promise((done) => setTimeout(done, 100));
  }
  const address = form.locator('.nl-email');
  await address.fill(TYPO);
  await form.locator('input[name=consent]').check();
  await form.locator('.nl-submit').click();
  await form.waitForLoadState();
  assert.equal(await form.locator('.nl-status').innerText(), HINT);
  assert.equal(await address.inputValue(), TYPO, 'the address stays after the page loaded again');
  assert.equal(await address.getAttribute('aria-invalid'), 'true');
  assert.ok(await form.locator('input[name=consent]').isChecked(), 'the tick stays');
  await images(form, 'php-form', 'PHP-Formular nach dem Hinweis: Adresse und Häkchen bleiben stehen.');
} finally {
  php.kill();
  rmSync(root, { recursive: true, force: true });
}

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
for (const [device, width, height] of DEVICES) {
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
