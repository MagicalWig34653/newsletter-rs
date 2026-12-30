// Browser E2E: write, check, send (card BB05585F, docs/konzept/write-send-simplify.md). Somebody who sends one
// newsletter a month goes from the overview over the draft to the test mail and to sending; every page shows only
// the next step and at most one primary button. Computer and phone, rights, empty, loading and error.
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK, DB_*).
// With WRITE_SEND_IMAGES=<folder> it also writes the images (phone, tablet and computer, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { mailJa, passkeyEinrichten, postfach, warte } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK or DB_* missing');

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const { mail } = postfach(API);
const EDITOR = 'redaktion@example.test';
const SUBJECT = 'Unsere Sprechzeiten zwischen den Jahren';
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };

const IMAGES = process.env.WRITE_SEND_IMAGES;
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP });
const p = await context.newPage();
const errors = [];
p.on('pageerror', (e) => errors.push(String(e)));
await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
const content = p.locator('#inhalt');
const heading = (name) => p.getByRole('heading', { level: 1, name, exact: true });
await heading('Übersicht').waitFor();

/** The current page at all sizes, light and dark; leaves size and colour scheme as they were. */
async function shot(name) {
  if (!IMAGES) return;
  const before = p.viewportSize();
  for (const [device, size] of [['computer', DESKTOP], ['tablet', { width: 820, height: 1180 }], ['phone', PHONE]]) {
    await p.setViewportSize(size);
    for (const scheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: scheme });
      await warte(400);
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme}.png`, animations: 'disabled' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(before);
}
/** The visible, usable primary buttons of the page content. */
const primaries = () =>
  p.evaluate(() => {
    const probe = document.body.appendChild(document.createElement('div'));
    probe.className = 'bg-primary';
    const primary = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return [...document.querySelectorAll('#inhalt button, #inhalt a[href]')]
      .filter((e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && !e.disabled && !e.closest('.sr-only'))
      .filter((e) => getComputedStyle(e).backgroundColor === primary)
      .map((e) => e.textContent.trim());
  });
/** Exactly these primary buttons; waits, since the page may still be settling. */
async function onlyPrimary(expected, page) {
  let found;
  for (let i = 0; i < 50; i++) {
    found = await primaries();
    if (JSON.stringify(found) === JSON.stringify(expected)) return;
    await warte(100);
  }
  assert.deepEqual(found, expected, `primary buttons of ${page}`);
}
const button = (name) => content.getByRole('button', { name, exact: true });
const link = (name) => content.getByRole('link', { name, exact: true });
const gone = async (locator, what) => assert.equal(await locator.filter({ visible: true }).count(), 0, what);
const write = () => content.getByRole('link', { name: 'Neuen Newsletter schreiben', exact: true });

// ---------------------------------------------------------------- Empty: the first step is explained
await write().waitFor();
await content.getByText('Noch keine Empfänger.').waitFor();
await link('Formular anlegen').waitFor();
await link('Liste importieren').waitFor();
await gone(content.getByText('Keine Hinweise'), 'a line that says there is nothing');
await p.getByTestId('tiles').waitFor();
await link('Neuen Newsletter schreiben').waitFor();
await shot('overview-empty');

for (const name of ['anna', 'ben', 'clara'])
  sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('${name}@example.test','subscribed','website',NOW(),UUID())`);

// ---------------------------------------------------------------- Overview → new newsletter: how to begin, nothing else
await p.reload();
await content.getByText('bekommen den Newsletter').waitFor();
await onlyPrimary(['Neuen Newsletter schreiben'], 'the overview without a started draft');
await p.getByTestId('tiles').waitFor();
await p.getByTestId('customize').waitFor();
await gone(button('Zahlen und Verlauf anzeigen'), 'the figures are folded');
await write().click();
await p.waitForURL(/\/drafts\/new$/);
await content.getByText('Womit möchten Sie beginnen?').waitFor();
await button('Aus Vorlage').waitFor();
await button('Fertige Mail einfügen').waitFor();
await onlyPrimary(['Überschrift und Text'], 'the new draft before a beginning is chosen');
await gone(button('Test-Mail an mich'), 'a test mail before there is a draft');
await gone(p.getByTestId('block-palette'), 'the eight blocks before anybody asked');
await gone(button('KI-Hilfe'), 'the AI help outside of the menu');
await shot('new-draft');
await button('Überschrift und Text').click();
// The settings of the block lie beside the sidebar, never under it (card 2E274AA8).
for (const size of [DESKTOP, { width: 1024, height: 768 }]) {
  await p.setViewportSize(size);
  const covered = await p.getByTestId('block-panel').evaluate((panel) => {
    return [...panel.querySelectorAll('button, label, input, textarea, select, summary')]
      .filter((e) => e.checkVisibility({ checkOpacity: true, checkVisibilityCSS: true }) && e.getBoundingClientRect().width > 1)
      .filter((e) => {
        e.scrollIntoView({ block: 'nearest' });
        const r = e.getBoundingClientRect();
        return !panel.contains(document.elementFromPoint(r.left + 2, r.top + r.height / 2));
      })
      .map((e) => e.textContent.trim().slice(0, 30) || e.tagName);
  });
  assert.deepEqual(covered, [], `settings of a block under something else at ${size.width} px`);
}
await p.setViewportSize(DESKTOP);
await shot('new-draft-block');
await p.getByRole('textbox', { name: 'Betreff' }).fill(SUBJECT);
await onlyPrimary(['Entwurf anlegen'], 'the new draft with a beginning');
await button('Entwurf anlegen').click();
await p.waitForURL(/\/drafts\/\d+$/);
const id = p.url().match(/drafts\/(\d+)$/)[1];

// ---------------------------------------------------------------- Draft: the mail first, only the next step
const testButton = button('Test-Mail an mich');
const codeField = p.getByLabel('Code aus der Test-Mail');
const state = p.getByTestId('save-state');
const send = p.getByRole('region', { name: 'Versand', exact: true });
await state.filter({ hasText: 'Gespeichert' }).waitFor();
await send.getByRole('heading', { name: 'An 3 Personen' }).waitFor();
await send.getByText(/^Von: /).waitFor();
await onlyPrimary(['Test-Mail an mich'], 'the draft before the test mail');
await gone(codeField, 'the code is asked for before there is one');
await gone(content.getByRole('button', { name: /Personen? senden/ }), 'sending is offered before the test mail');
await gone(content.getByRole('textbox', { name: 'Fassung ohne Gestaltung' }), 'the plain version is open');
await gone(button('Löschen'), 'deleting outside of the menu');
await gone(button('Als Vorlage speichern'), 'the template outside of the menu');
await gone(button('Vorschau'), 'the preview outside of the menu');
await button('Baustein am Ende einfügen').waitFor();
await shot('draft-before-test');

// The menu holds what left the page; nothing is gone.
const more = button('Mehr');
await more.click();
const menu = p.getByTestId('more-menu');
for (const name of ['Fassung festhalten', 'Als Vorlage speichern', 'Anderem Newsletter zuweisen', 'Frühere Fassungen', 'Löschen', 'Vorschau', 'Text ändern', 'HTML', 'Ansicht am Handy', 'Vollbild', 'KI-Hilfe'])
  await menu.getByRole('button', { name: new RegExp(`^${name}`) }).waitFor();
await menu.getByRole('link', { name: 'Im Protokoll ansehen' }).waitFor();
await p.keyboard.press('Escape');
await menu.waitFor({ state: 'hidden' });
assert.equal(await more.evaluate((e) => e === document.activeElement), true, 'the focus does not come back to the menu button');
// A view from the menu leads back to the mail.
await more.click();
await menu.getByRole('button', { name: 'Vorschau' }).click();
await p.getByRole('region', { name: 'Vorschau' }).waitFor();
// On a computer the preview takes the height of the window; it was a strip of 130 px with the greeting cut off.
const mailFrame = p.getByTitle('Vorschau der Mail (HTML)');
await mailFrame.waitFor();
const [frameBox, windowHeight] = [await mailFrame.boundingBox(), await p.evaluate(() => innerHeight)];
assert.ok(frameBox.height > windowHeight * 0.4, `the preview shows only ${Math.round(frameBox.height)} px of the mail`);
assert.ok(frameBox.y + frameBox.height <= windowHeight, 'the preview reaches out of the window');
await button('Zurück zur Mail').click();
await p.getByTestId('mail-canvas').waitFor();
// The settings of a block open where "Versand" stands, and give the place back.
await p.getByTestId('mail-block').first().click();
const settings = p.getByTestId('block-panel');
await settings.waitFor();
await gone(testButton, 'the send column stays beside the settings of a block');
await button('Fertig').click();
await testButton.waitFor();
// The technical part is one click away.
await send.getByRole('button', { name: /^Erweitert/ }).click();
await content.getByRole('textbox', { name: 'Fassung ohne Gestaltung' }).waitFor();
await send.getByText(/^Gesendet über|^Mailserver/).waitFor();
await send.getByRole('button', { name: /^Erweitert/ }).click();
// Who gets it: the list and the tags are behind one button.
await send.getByRole('button', { name: 'Ändern', exact: true }).click();
await send.getByRole('button', { name: 'Liste ansehen' }).waitFor();
await send.getByRole('button', { name: 'Fertig', exact: true }).click();

// ---------------------------------------------------------------- Overview and drafts with a started draft
await p.getByRole('link', { name: 'Übersicht', exact: true }).click();
await content.getByText('Angefangen').waitFor();
await content.getByRole('heading', { name: SUBJECT }).waitFor();
await onlyPrimary(['Weiterschreiben'], 'the overview with a started draft');
await shot('overview-started');
await write().waitFor();
await p.getByRole('link', { name: 'Entwürfe', exact: true }).first().click();
await write().waitFor();
await onlyPrimary(['Neuen Newsletter schreiben'], 'the drafts');
await content.getByText('Gesendete Newsletter stehen unter').waitFor();
await gone(content.getByRole('checkbox'), 'ticks before anybody wants to select');
await gone(button('Aus Vorlage'), '"Aus Vorlage" belongs to the new draft');
await shot('drafts');
await button('Auswählen').click();
await content.getByRole('checkbox', { name: 'Alle auswählen' }).check();
await button('Löschen').waitFor();
await button('Fertig').click();
await gone(content.getByRole('checkbox'), 'the ticks stay after "Fertig"');

// ---------------------------------------------------------------- Phone: the next step at the bottom, then on top
await p.setViewportSize(PHONE);
await p.goto(`${BASE}/admin/drafts/${id}`);
await testButton.waitFor();
const canvas = p.getByTestId('mail-canvas');
await canvas.waitFor();
const inWindow = async (locator, what) => {
  const box = await locator.boundingBox();
  assert.ok(box && box.y >= 0 && box.y + box.height <= PHONE.height + 1, `${what} is not on the first screen: ${JSON.stringify(box)}`);
};
await inWindow(testButton, 'the test mail button on a phone');
assert.ok((await p.getByRole('textbox', { name: 'Betreff' }).boundingBox()).y < (await canvas.boundingBox()).y);
assert.ok((await canvas.boundingBox()).y < (await send.boundingBox()).y, '"Versand" stands above the mail before the test mail');
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= 390), 'the draft scrolls sideways');
await testButton.click();
await codeField.waitFor();
await p.waitForFunction(() => {
  const code = document.querySelector('#code');
  const mail = document.querySelector('[data-testid="mail-canvas"]');
  return code && mail && code.getBoundingClientRect().top < mail.getBoundingClientRect().top;
});
await codeField.fill('123456');
await onlyPrimary(['An 3 Personen senden'], 'the draft on a phone after the test mail');
// "Versand" stands above the mail now: a view chosen under "⋯" has to come into sight (card 2E274AA8).
for (const [name, target] of [['Vorschau', p.getByRole('region', { name: 'Vorschau' })], ['HTML', p.getByLabel('HTML der Mail')]]) {
  await p.evaluate(() => scrollTo(0, 0));
  await more.click();
  await menu.getByRole('button', { name, exact: true }).click();
  await target.waitFor();
  const seen = await p.getByTestId('mail-editor').evaluate((e) => new Promise((done) => {
    const started = Date.now();
    const look = () => (e.getBoundingClientRect().top < innerHeight * 0.4 ? done(true) : Date.now() - started > 3000 ? done(false) : setTimeout(look, 50));
    look();
  }));
  assert.ok(seen, `"${name}" changes the page out of sight on a phone`);
  await button('Zurück zur Mail').click();
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Code, a wrong one first, then sent
await p.reload();
await codeField.waitFor();
assert.ok(await button('An 3 Personen senden').isDisabled(), 'sending without the code is offered');
await onlyPrimary([], 'the draft after the test mail, without the code');
await gone(testButton, 'the test mail stays the step after it was sent');
await button('Erneut senden').waitFor();
await content.getByText('Sofort').waitFor();
await content.getByText('Zur Wunschzeit').waitFor();
await shot('draft-after-test');
const code = (await mail(EDITOR, 'Unsere Sprechzeiten')).match(/\b(\d{6})\b/)[1];
await codeField.fill(code === '000000' ? '111111' : '000000');
await onlyPrimary(['An 3 Personen senden'], 'the draft with a code');
await button('An 3 Personen senden').click();
await content.getByRole('alert').filter({ hasText: /Code/ }).waitFor();
await codeField.fill(code);

// ---------------------------------------------------------------- Without the rights: what is missing is said
const session = (url) => url.pathname.endsWith('/api/session');
const withRights = async (keep) => {
  await p.unroute(session);
  await p.route(session, async (route) => {
    const response = await route.fetch();
    const s = await response.json();
    s.rechte = keep;
    s.superadmin = false;
    if (s.benutzer) s.benutzer.superadmin = false;
    await route.fulfill({ response, json: s });
  });
  await p.reload();
};
await withRights(['kontakte.lesen', 'versand.lesen']);
await content.getByText('Sie können diesen Entwurf ansehen.', { exact: false }).waitFor();
await shot('draft-no-rights');
await onlyPrimary([], 'the draft without the right to edit');
await p.goto(`${BASE}/admin/`);
await content.getByText('Einen Newsletter schreiben darf eine Person mit dem Recht „Versand bearbeiten“.').waitFor();
await gone(write(), 'writing is offered without the right');
await gone(link('Weiterschreiben'), 'writing on is offered without the right');
await p.goto(`${BASE}/admin/drafts`);
await content.getByText('Sie können die Entwürfe ansehen.', { exact: false }).waitFor();
await onlyPrimary([], 'the drafts without the right');
await withRights(['kontakte.lesen', 'versand.lesen', 'versand.bearbeiten']);
await p.goto(`${BASE}/admin/drafts/${id}`);
await content.getByText('Senden darf eine Person mit dem Recht „Versand freigeben“.').waitFor();
await gone(codeField, 'a code field without the right to send');
await p.unroute(session);

// ---------------------------------------------------------------- Loading and error: writing stays possible
const overview = (url) => url.pathname.endsWith('/api/overview');
await p.route(overview, () => {});
await p.goto(`${BASE}/admin/`);
await write().waitFor();
await onlyPrimary(['Neuen Newsletter schreiben'], 'the loading overview');
await p.getByTestId('last-send').waitFor();
// The placeholder is built from sample values: none of them may be readable, the date included.
assert.equal(await p.getByTestId('last-send').locator('.laden-wert', { hasText: '14.12.' }).count(), 1, 'the loading overview shows a sample date');
await shot('overview-loading');
await p.unroute(overview);
await p.route(overview, (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Gerade nicht erreichbar."}' }));
await p.goto(`${BASE}/admin/`);
await button('Erneut versuchen').waitFor();
await shot('overview-error');
await write().waitFor();
await p.unroute(overview);

// ---------------------------------------------------------------- Send: the report names the arrival
await p.goto(`${BASE}/admin/drafts/${id}`);
await codeField.waitFor();
await codeField.fill(code);
await button('An 3 Personen senden').click();
await p.waitForURL(new RegExp(`/campaigns/${id}$`));
for (const to of ['anna', 'ben', 'clara']) await mail(`${to}@example.test`, 'Unsere Sprechzeiten');
await content.getByText('3 von 3 zugestellt').waitFor({ timeout: 20000 });
await onlyPrimary(['Als neuen Entwurf übernehmen'], 'the report');
await shot('report');
await gone(content.getByText('Gescheitert'), 'a figure that is zero');
await more.click();
await menu.getByRole('button', { name: 'Anderem Newsletter zuweisen' }).waitFor();
await p.keyboard.press('Escape');
await p.getByRole('link', { name: 'Übersicht', exact: true }).click();
const lastSend = p.getByTestId('last-send');
await lastSend.getByText('Zugestellt', { exact: true }).waitFor();
assert.match(await lastSend.locator('dl > div', { hasText: 'Zugestellt' }).locator('dd').innerText(), /^3$/, 'the last send on the overview shows the arrival');
await link('Bericht ansehen').waitFor();
await onlyPrimary(['Neuen Newsletter schreiben'], 'the overview after sending');

assert.deepEqual(errors, []);
await browser.close();
console.log('Write and send E2E green.');
