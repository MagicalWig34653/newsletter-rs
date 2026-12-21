// Browser E2E: protection against automated signups (card C613767C). The operator switches it on under "Einstellungen",
// a real browser solves the task on the signup page, a program without a solved task is turned away, one way is
// switched off, and the statistics show accepted and rejected signups. Started by scripts/e2e.sh (own instance; sets
// BASE, ADMIN_LINK). With PROTECTION_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, PROTECTION_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx are produced on purpose (the program without a task).
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return [ctx, page];
}

/** The current state in four versions, `at` scrolled into view; nothing may scroll sideways.
 *  The public signup page follows the media query directly, only the admin area switches a class. */
async function images(page, name, at, publicPage = false) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      if (publicPage) await page.emulateMedia({ colorScheme: mode, reducedMotion: 'reduce' });
      else await setScreenshotColorScheme(page, mode);
      if (at) await at.evaluate((e) => e.scrollIntoView({ block: 'start' }));
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !at, handy: device === 'phone' });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

const [, admin] = await newPage();
await passkeyEinrichten(admin, ADMIN_LINK);
await admin.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await admin.locator('h1').filter({ hasText: 'Übersicht' }).first().waitFor();

// ---------------------------------------------------------------- Off: nothing is checked or counted
await admin.goto(`${BASE}/verwaltung/einstellungen`);
const card = admin.getByRole('region', { name: 'Schutz vor automatischen Anmeldungen' });
await card.waitFor();
const main = card.getByRole('switch', { name: 'Schutz einschalten' });
await main.waitFor();
assert.equal(await main.getAttribute('aria-checked'), 'false');
await card.getByText('Noch keine Zahlen').waitFor();
await images(admin, 'settings-off', card);

// ---------------------------------------------------------------- Switch on: the website is needed for forms
await main.click();
await card.getByRole('switch', { name: 'Anmeldeseite unter der Systemadresse' }).waitFor();
assert.equal(await card.getByRole('switch', { name: 'Formulare auf Ihrer Website' }).getAttribute('aria-checked'), 'true');
// Without an own domain the domain switch cannot be on and says why.
const domainSwitch = card.getByRole('switch', { name: 'Anmeldeseite unter Ihrer Domain' });
assert.equal(await domainSwitch.getAttribute('aria-checked'), 'false');
assert.ok(await domainSwitch.isDisabled());
await card.getByText('Noch nicht eingerichtet', { exact: true }).waitFor();
await card.getByRole('button', { name: 'Schutz speichern' }).click();
await card.getByRole('alert').getByText('fehlt die Adresse Ihrer Website').waitFor();
// The message must be in the picture on the phone too: start at the switch for the forms.
await images(admin, 'settings-website-missing', card.getByRole('switch', { name: 'Formulare auf Ihrer Website' }));
await card.getByLabel('Adressen Ihrer Website').fill('www.example.test');
await card.getByRole('button', { name: 'Schutz speichern' }).click();
await card.getByText('Gespeichert. Der Schutz gilt ab sofort').waitFor();
await images(admin, 'settings-on', card);

// ---------------------------------------------------------------- The embed code of a form carries only the protection
// Card 58A2A8A5: no script, class or site key of Cloudflare Turnstile next to it.
await admin.goto(`${BASE}/verwaltung/formulare`);
await admin.getByRole('button', { name: 'Neues Formular' }).click();
const editor = admin.getByRole('dialog');
await editor.getByLabel('Name', { exact: true }).fill('Fußzeile');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Code für „Fußzeile“').waitFor();
const protectedCode = await editor.getByLabel('Code für die Website').inputValue();
assert.match(protectedCode, /<div class="nl-check" data-sitekey="[^"]+" data-action="signup"><\/div>/, 'the widget of the protection');
assert.ok(protectedCode.includes(`${BASE}/protection/api.js`), 'the script of the protection');
assert.doesNotMatch(protectedCode, /nl-turnstile|cloudflare/i, 'nothing of Cloudflare Turnstile');
const instructions = await editor.innerText();
assert.match(instructions, /nl-check \(Sicherheitsprüfung\)/);
assert.doesNotMatch(instructions, /turnstile|cloudflare/i);
await images(admin, 'form-code-protected', editor.getByLabel('Code für die Website'));
await admin.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await admin.goto(`${BASE}/verwaltung/einstellungen`);
await card.waitFor();

// ---------------------------------------------------------------- A person signs up: the browser solves the task
const [, reader] = await newPage();
await reader.goto(`${BASE}/anmelden`);
await reader.getByTestId('schutz').waitFor();
await reader.fill('#email', 'erika.muster@example.test');
await reader.click('#einwilligung');
await reader.getByTestId('schutz').getByText('Sicherheitsprüfung abgeschlossen.').waitFor({ timeout: 30000 });
await images(reader, 'signup-page-solved', null, true);
await reader.click('button[type=submit]');
await reader.getByRole('heading', { level: 1, name: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();

// ---------------------------------------------------------------- A program without a task is turned away
const bot = await reader.evaluate(async (base) => {
  const r = await fetch(`${base}/api/anmelden`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email: 'programm@example.test', einwilligung: true }),
  });
  return { status: r.status, body: await r.json() };
}, BASE);
assert.equal(bot.status, 422, JSON.stringify(bot));
assert.equal(bot.body.feld, 'protection');

// ---------------------------------------------------------------- The statistics show both
await admin.reload();
await card.waitFor();
const system = card.getByTestId('protection-way-system');
await system.getByText('geschützt').waitFor();
assert.match(await system.innerText(), /1\s*angenommen\s*·\s*1\s*abgewiesen/);
await system.getByText('Zahlen je Tag').click();
await system.getByRole('table').waitFor();
await images(admin, 'statistics', card.getByRole('heading', { name: 'Anmeldungen der letzten 30 Tage' }));

// ---------------------------------------------------------------- One way off: no task there, still counted
await card.getByRole('switch', { name: 'Anmeldeseite unter der Systemadresse' }).click();
await card.getByRole('button', { name: 'Schutz speichern' }).click();
await card.getByText('Gespeichert. Der Schutz gilt ab sofort').waitFor();
await reader.goto(`${BASE}/anmelden`);
await reader.fill('#email', 'max.muster@example.test');
await reader.click('#einwilligung');
assert.equal(await reader.getByTestId('schutz').count(), 0, 'no task on a way that is off');
await reader.click('button[type=submit]');
await reader.getByRole('heading', { level: 1, name: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
await admin.reload();
await card.waitFor();
await system.getByText('aus', { exact: true }).waitFor();
assert.match(await system.innerText(), /2\s*angenommen\s*·\s*1\s*abgewiesen/);
await images(admin, 'statistics-way-off', card.getByRole('heading', { name: 'Anmeldungen der letzten 30 Tage' }));

assert.deepEqual(errors, [], 'no errors in the browser');
await browser.close();
console.log('Signup protection: green.');
