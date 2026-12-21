// Browser E2E: every object stays editable later (card D3F4F627): rights group, newsletter name, paused campaign,
// sent campaign. Started by scripts/e2e.sh (own instance; sets BASE, MAILPIT_API, ADMIN_LINK, MEMBER_LINK). With
// EDIT_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, ADMIN_LINK, MEMBER_LINK, EDIT_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const { mail, bekannte } = postfach(API);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx/500 are produced on purpose in the error cases.
  page.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return [ctx, page];
}
const [ctx, p] = await newPage();

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const linkTo = (name) => p.getByRole('link', { name, exact: true }).filter({ visible: true }).first();
const message = (text, page = p) => page.getByText(text).filter({ visible: true }).first().waitFor();

/** The current state in four versions; also checks that nothing scrolls sideways. `at` is scrolled into view. */
async function images(name, at, page = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await page.getByRole('dialog').count()) > 0;
    // Overview pages fit a laptop window (card CF59EC27); "Einstellungen" is a long form and scrolls.
    if (device === 'desktop' && !open && !name.startsWith('newsletter-'))
      await page.waitForFunction(() => document.documentElement.scrollHeight <= window.innerHeight, null, { timeout: 5000 })
        .catch(() => assert.fail(`${name} needs vertical scrolling at 1280x800`));
    // Nothing is still loading; a preview that stays on its placeholder fails here.
    await page.waitForFunction(() => ![...document.querySelectorAll('[data-testid="platzhalter"]')].some((e) => e.checkVisibility()), null, { timeout: 10000 });
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(page, mode);
      if (at) await at.evaluate((e) => e.scrollIntoView({ block: 'center' }));
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open && !at, handy: device === 'phone' });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const rows = ['anna.beispiel', 'ben.beispiel', 'cem.beispiel'].map((n) => `${n}@example.test`).join('\n');
await post('import', { ausfuehren: true, dateien: [{ art: 'angemeldet', name: 'x.csv', inhalt: `Email Address\n${rows}\n` }] });

// ---------------------------------------------------------------- Rights group: name and description
await post('gruppen', { name: 'Aushilfen', beschreibung: 'Im Sommer', rechte: ['versand.lesen', 'einstellungen.lesen', 'gruppen.verwalten'] });
await p.goto(`${BASE}/verwaltung/personen/gruppen`);
await h1('Personen & Rechte');
const rename = (name) => p.getByRole('button', { name: `Name und Beschreibung der Gruppe ${name} ändern` });
await rename('Aushilfen').waitFor();
await images('group-card', rename('Aushilfen'));
await rename('Aushilfen').click();
await dialog().getByLabel('Name').fill('Verwaltung');
await button('Speichern', dialog()).click();
await dialog().getByRole('alert').waitFor();
await images('group-rename-taken');
await dialog().getByLabel('Name').fill('Aushilfen Herbst');
await dialog().getByLabel('Beschreibung').fill('Für das Herbstprogramm');
await images('group-rename');
await button('Speichern', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await message('Gruppe „Aushilfen Herbst“ gespeichert.');
await images('group-renamed', rename('Aushilfen Herbst'));
await p.reload();
await rename('Aushilfen Herbst').waitFor();
await message('Für das Herbstprogramm');

// ---------------------------------------------------------------- Newsletter name
await p.goto(`${BASE}/verwaltung/einstellungen`);
await h1('Einstellungen');
const nameCard = p.getByRole('region', { name: 'Name des Newsletters' });
await nameCard.waitFor();
assert.ok(await button('Umbenennen', nameCard).isDisabled(), 'save without a change');
await nameCard.getByLabel('Name').fill('Beispielpost');
await images('newsletter-name', nameCard);
await button('Umbenennen', nameCard).click();
await message('Der Newsletter heißt jetzt „Beispielpost“.');
await images('newsletter-renamed', nameCard);
await p.reload();
await nameCard.waitFor();
assert.equal(await nameCard.getByLabel('Name').inputValue(), 'Beispielpost');

// ---------------------------------------------------------------- Paused campaign: correct, test, resume
sql('UPDATE mailserver SET pro_minute = 1');
let lastTestMail = 0;
const testMail = async (id, subject) => {
  const known = await bekannte('chef@example.test', subject);
  await post(`versaende/${id}/test`);
  const text = await mail('chef@example.test', subject, known);
  lastTestMail = Date.now();
  return text.match(/\b\d{6}\b/)[0];
};
const paused = (await post('versaende', { betreff: 'Herbstangebot', text: 'Ab Montag ist geöfnet.' })).id;
await post(`versaende/${paused}/freigeben`, { code: await testMail(paused, 'Herbstangebot') });
/** Waits until the report of a campaign fulfils `done`. */
async function until(id, done) {
  for (let i = 0; i < 300; i++) {
    if (done(await get(`versaende/${id}`))) return;
    await p.waitForTimeout(100);
  }
  throw new Error(`campaign ${id} did not get there`);
}
// One person has the mail, two are still open (one mail per minute).
await until(paused, (d) => d.bericht.sent === 1);
await post(`versaende/${paused}/anhalten`);
await p.goto(`${BASE}/verwaltung/campaigns/${paused}`);
await h1('Herbstangebot');
await linkTo('Text ändern').waitFor();
await images('paused-unchanged');
await linkTo('Text ändern').click();
await h1('Herbstangebot');
await message('Noch nichts geändert.');
await images('edit-paused');
await p.getByRole('textbox', { name: 'Textfassung', exact: true }).fill('Ab Montag ist geöffnet.');
await button('Speichern').click();
await message('Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.');
const section = p.getByRole('region', { name: 'Test und Fortsetzen' });
await images('edit-paused-saved', section);
await p.goto(`${BASE}/verwaltung/campaigns/${paused}`);
await linkTo('Testen und fortsetzen').waitFor();
assert.equal(await button('Fortsetzen').count(), 0, 'resume without test mail offered');
await images('paused-changed');
await linkTo('Testen und fortsetzen').click();
await section.waitFor();
const known = await bekannte('chef@example.test', 'Herbstangebot');
// The same test mail within three seconds counts as a double click and is not sent again (src/mailfrage.rs).
await p.waitForTimeout(Math.max(0, lastTestMail + 3100 - Date.now()));
await button('Test-Mail an mich', section).click();
const code = (await mail('chef@example.test', 'Herbstangebot', known)).match(/\b\d{6}\b/)[0];
await message('Darin steht der Code zum Fortsetzen.');
const submit = section.getByRole('button', { name: /^Fortsetzen an/ });
await section.getByLabel('Code aus der Test-Mail').fill(code === '000000' ? '111111' : '000000');
await submit.click();
await section.getByText(/Code/).filter({ hasText: /stimmt nicht|falsch|passt nicht/i }).first().waitFor();
await images('edit-paused-wrong-code', section);
await section.getByLabel('Code aus der Test-Mail').fill(code);
await images('edit-paused-code', section);
// The resume button is in view without scrolling its column, also with the error of a wrong code above it.
// Also in a wide font, as on Linux.
for (const wide of [false, true]) {
  if (wide) await useWideFont(p);
  await section.evaluate((e) => { e.scrollTop = 0; });
  const cut = await submit.evaluate((b) => b.getBoundingClientRect().bottom - Math.min(b.closest('section').getBoundingClientRect().bottom, window.innerHeight));
  assert.ok(cut <= 0, `resume button cut off by ${cut}px at 1280x800${wide ? ' in a wide font' : ''}`);
}
await submit.click();
await message('Der Versand läuft mit der neuen Fassung weiter.');
await message('1 Person hatte die Mail schon in der früheren Fassung.');
await images('resumed');

// ---------------------------------------------------------------- Sent campaign: copy as a new draft
sql('UPDATE mailserver SET pro_minute = 0');
const sent = (await post('versaende', { betreff: 'Sommerpause', text: 'Wir sind im September wieder da.' })).id;
await post(`versaende/${sent}/freigeben`, { code: await testMail(sent, 'Sommerpause') });
await until(sent, (d) => d.versand.status === 'done');
await p.goto(`${BASE}/verwaltung/campaigns/${sent}`);
await h1('Sommerpause');
await button('Als neuen Entwurf übernehmen').waitFor();
await images('sent');
await p.route('**/copy', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Gerade nicht möglich. Bitte erneut versuchen."}' }));
await button('Als neuen Entwurf übernehmen').click();
await message('Gerade nicht möglich. Bitte erneut versuchen.');
await images('sent-copy-failed');
await p.unrouteAll({ behavior: 'wait' });
let release;
const gate = new Promise((done) => (release = done));
await p.route('**/copy', async (route) => {
  await gate;
  await route.continue();
});
await button('Als neuen Entwurf übernehmen').click();
assert.ok(await button('Als neuen Entwurf übernehmen').isDisabled(), 'copy twice');
await images('sent-copying');
release();
await message('Als neuer Entwurf übernommen.');
await p.unrouteAll({ behavior: 'wait' });
assert.match(new URL(p.url()).pathname, /\/drafts\/\d+$/);
assert.equal(await p.getByLabel('Betreff').inputValue(), 'Sommerpause');
// The copy is a draft like any other: it saves by itself.
await p.getByLabel('Betreff').fill('Winterpause');
await p.getByTestId('save-state').filter({ hasText: /^Gespeichert/ }).waitFor();
await images('copied-draft');
assert.equal((await get(`versaende/${sent}`)).versand.betreff, 'Sommerpause');

// ---------------------------------------------------------------- Without the rights: nothing to change is offered
const user = (await get('benutzer')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`benutzer/${user.id}/gruppen`, { gruppen: ['Aushilfen Herbst'] });
sql('UPDATE mailserver SET pro_minute = 1');
const another = (await post('versaende', { betreff: 'Winterangebot', text: 'Ab Dezember.' })).id;
await post(`versaende/${another}/freigeben`, { code: await testMail(another, 'Winterangebot') });
await post(`versaende/${another}/anhalten`);
const [, m] = await newPage();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.goto(`${BASE}/verwaltung/campaigns/${another}`);
await m.locator('h1').filter({ hasText: 'Winterangebot' }).waitFor();
assert.equal(await m.getByRole('link', { name: 'Text ändern' }).count(), 0);
assert.equal(await m.getByRole('button', { name: 'Fortsetzen' }).count(), 0);
await images('paused-no-rights', null, m);
await m.goto(`${BASE}/verwaltung/campaigns/${sent}`);
await m.locator('h1').filter({ hasText: 'Sommerpause' }).waitFor();
assert.equal(await m.getByRole('button', { name: 'Als neuen Entwurf übernehmen' }).count(), 0);
await m.goto(`${BASE}/verwaltung/einstellungen`);
await m.locator('h1').filter({ hasText: 'Einstellungen' }).waitFor();
await m.getByRole('heading', { name: 'Absender und Anmeldeseite' }).waitFor();
assert.equal(await m.getByRole('button', { name: 'Umbenennen' }).count(), 0);
await m.goto(`${BASE}/verwaltung/personen/gruppen`);
await message('Ändern kann die Gruppe nur, wer mindestens so viel darf.', m);
assert.equal(await m.getByRole('button', { name: 'Name und Beschreibung der Gruppe Verwaltung ändern' }).count(), 0);
await images('group-no-rights', m.getByRole('heading', { name: 'Verwaltung', exact: true }), m);

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E editability green.');
