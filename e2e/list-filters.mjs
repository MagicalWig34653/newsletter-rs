// The filter bar of „Versände“, „Personen“, „Tags“ and „Formulare“ (card CCB3DE14): search, „+ Filter“, chips,
// sentence, number of hits, saved views and the way out of an empty result. Run through scripts/e2e.sh
// (E2E_ONLY_LIST_FILTERS=1). With LIST_FILTER_IMAGES=<folder> the states are written as pictures (desktop, tablet and
// phone, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { passkeyEinrichten, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, DB_CONTAINER, DB_ROOT_PW, LIST_FILTER_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DB_CONTAINER && DB_ROOT_PW, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 850 } });
const page = await context.newPage();
page.setDefaultTimeout(8000);
page.on('pageerror', (e) => errors.push(e.message));
await passkeyEinrichten(page, ADMIN_LINK);
await page.getByRole('button', { name: 'Weiter zur Verwaltung', exact: true }).click();
await page.locator('h1').first().waitFor();

// Forms are made as the page „Formulare“ makes them.
const made = await page.evaluate(async () => {
  const { csrf } = await (await fetch('/admin/api/session')).json();
  const results = [];
  for (const name of ['Website Startseite', 'Messestand']) {
    const answer = await fetch('/admin/api/ways', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
      body: JSON.stringify({ name, integration: 'domain', confirmation_mail: true, bot_protection: 'none', privacy_url: '' }),
    });
    results.push(answer.ok ? answer.status : await answer.text());
  }
  return results;
});
assert.deepEqual(made, [200, 200]);
// A form without the mail would need the whole bot protection set up first; the filter only reads the switch.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, 'browser_list_filters', '-e',
  "UPDATE optin_ways SET confirmation_mail=FALSE, bot_protection='torwache' WHERE name='Messestand'"]);

async function capture(state) {
  if (!IMAGES) return;
  for (const [device, width, height] of [['desktop', 1280, 850], ['tablet', 820, 1180], ['phone', 390, 844]])
    for (const scheme of ['light', 'dark']) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await setScreenshotColorScheme(page, scheme);
      await page.evaluate(() => document.fonts.ready);
      await page.waitForTimeout(250);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${state}: too wide`);
      await page.screenshot({ path: `${IMAGES}/${state}-${device}-${scheme}.png`, animations: 'disabled' });
    }
  await setScreenshotColorScheme(page, 'light');
  await page.setViewportSize({ width: 1280, height: 850 });
}

const button = (name) => page.getByRole('button', { name, exact: true });
const dialog = page.getByRole('dialog');
const bar = page.getByTestId('list-filter');
const sentence = page.getByTestId('filter-sentence');
const noHits = page.getByTestId('no-hits');
const hasSentence = (text) => sentence.filter({ hasText: text }).waitFor();
const open = async (path, heading) => {
  await page.goto(BASE + '/admin' + path);
  await page.getByRole('heading', { name: heading }).first().waitFor();
  await bar.waitFor();
};
const apply = () => dialog.getByRole('button', { name: /Treffer anzeigen$/ }).click();
async function saveAndApplyView(noun, name) {
  const before = page.url();
  await page.getByRole('button', { name: /^Ansicht:/ }).click();
  await dialog.getByLabel('Aktuelle Filter als Ansicht speichern').fill(name);
  await dialog.getByRole('button', { name: 'Ansicht speichern', exact: true }).click();
  await dialog.getByRole('button', { name: new RegExp('^' + name) }).waitFor();
  await dialog.getByRole('button', { name: new RegExp(`^Alle ${noun}`) }).click();
  await sentence.waitFor({ state: 'detached' });
  await page.getByRole('button', { name: /^Ansicht:/ }).click();
  await dialog.getByRole('button', { name: new RegExp('^' + name) }).click();
  await page.waitForURL(before);
}

// Two words typed with a pause after the space stay two words.
await open('/people', 'Personen & Rechte');
const typing = bar.getByRole('searchbox');
await typing.pressSequentially('Mia ');
await page.waitForTimeout(600);
assert.equal(await typing.inputValue(), 'Mia ');
await typing.pressSequentially('Muster');
await hasSentence('1 von 3 angezeigt: Name oder E-Mail-Adresse enthält „Mia Muster“');
await capture('people-3-two-words');

// Versände: period and tag, the most important view.
const sends = page.locator('li.list-row');
await open('/campaigns', 'Versände');
await sends.nth(2).waitFor();
await button('Filter').click();
await dialog.getByRole('button', { name: 'Zeitraum', exact: true }).click();
await dialog.getByLabel('Von').fill('2026-11-01');
await apply();
await hasSentence('2 von 3 angezeigt: Ab 01.11.2026');
await button('Filter').click();
await dialog.getByRole('button', { name: 'Tag', exact: true }).click();
await dialog.getByLabel('Chor').check();
await capture('sends-1-dialog');
// The dialog says what will be applied and can be left without changing anything.
await dialog.getByTestId('dialog-sentence').filter({ hasText: 'Ab 01.11.2026, Tag „Chor“' }).waitFor();
await dialog.getByRole('button', { name: 'Abbrechen', exact: true }).click();
await dialog.waitFor({ state: 'detached' });
await hasSentence('2 von 3 angezeigt: Ab 01.11.2026');
await button('Filter').click();
await dialog.getByRole('button', { name: 'Tag', exact: true }).click();
await dialog.getByLabel('Chor').check();
await apply();
await hasSentence('1 von 3 angezeigt: Ab 01.11.2026, Tag „Chor“');
assert.equal(await sends.count(), 1);
await sends.first().getByText('Chorprobe').first().waitFor();
await capture('sends-2-filtered');
await page.reload();
await hasSentence('Ab 01.11.2026, Tag „Chor“');
await saveAndApplyView('Versände', 'Chor seit November');
await button('Zeitraum entfernen').click();
await hasSentence('1 von 3 angezeigt: Tag „Chor“');
await bar.getByRole('searchbox').fill('Herbst');
await noHits.waitFor();
await capture('sends-3-no-hits');
await noHits.getByRole('button', { name: /^Filter „Tag“ entfernen: 1 Treffer$/ }).click();
await hasSentence('1 von 3 angezeigt: Betreff enthält „Herbst“');
assert.equal(await bar.getByRole('searchbox').inputValue(), 'Herbst');

// A filtered address shows placeholders while the answer is on its way, and offers a new try without one. The chips stay.
const filteredSends = '**/admin/api/list-filter/sends?search=*';
let release;
const held = new Promise((resolve) => (release = resolve));
await page.route(filteredSends, async (route) => {
  await held;
  await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
});
await page.goto(BASE + '/admin/campaigns?search=Chor');
await bar.getByRole('searchbox').waitFor();
await page.waitForTimeout(600);
assert.equal(await sends.count(), 0, 'unfiltered entries must not show while the filter is loading');
await capture('sends-4-loading');
release();
await page.getByText('Die Versände konnten nicht geladen werden.').waitFor();
assert.equal(await bar.getByRole('searchbox').inputValue(), 'Chor');
await capture('sends-5-error');
await page.unroute(filteredSends);
await button('Erneut versuchen').click();
await hasSentence('1 von 3 angezeigt: Betreff enthält „Chor“');

// A link with a tag that is gone names it and says what happens.
await page.goto(BASE + '/admin/campaigns?tags=999999');
await bar.getByRole('button', { name: 'Tag: Gelöschter Tag', exact: true }).waitFor();
await bar.getByText('Einen Tag aus diesem Filter gibt es nicht mehr. Die Liste zeigt die Treffer ohne ihn.').waitFor();
await capture('sends-6-deleted-tag');

// The filter data fail to load while nothing is filtered: „+ Filter“ says so and offers a new try.
const unfilteredSends = /\/list-filter\/sends\??$/;
await page.route(unfilteredSends, (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{}' }));
await open('/campaigns', 'Versände');
await button('Filter').click();
await dialog.getByText('Die Filter konnten nicht geladen werden.').waitFor();
await capture('sends-7-filter-error');
await page.unroute(unfilteredSends);
await dialog.getByRole('button', { name: 'Erneut versuchen', exact: true }).click();
await dialog.getByRole('button', { name: 'Zeitraum', exact: true }).waitFor();
await page.keyboard.press('Escape');

// On the phone „+ Filter“ stands beside the search, so the first entry is near.
await page.setViewportSize({ width: 390, height: 844 });
const [searchBox, filterBox] = [await bar.getByRole('searchbox').boundingBox(), await button('Filter').boundingBox()];
assert.ok(Math.abs(searchBox.y - filterBox.y) < 8, `„+ Filter“ below the search: ${searchBox.y} / ${filterBox.y}`);
await page.setViewportSize({ width: 1280, height: 850 });

// Personen: role and state.
const people = page.locator('li.list-row');
await open('/people', 'Personen & Rechte');
await people.nth(2).waitFor();
await button('Filter').click();
await dialog.getByRole('button', { name: 'Rolle', exact: true }).click();
await dialog.getByLabel('Adresspflege').check();
await apply();
await hasSentence('Rolle „Adresspflege“');
await people.getByText('Mia Muster').waitFor();
assert.equal(await people.count(), 1);
await capture('people-1-filtered');
await saveAndApplyView('Personen', 'Adresspflege');
await button('Filter').click();
await dialog.getByRole('button', { name: 'Zustand', exact: true }).click();
await dialog.getByLabel('Gesperrt').check();
await apply();
await noHits.waitFor();
await capture('people-2-no-hits');
await noHits.getByRole('button', { name: /^Filter „Zustand“ entfernen/ }).click();
await people.getByText('Mia Muster').waitFor();

// „Aktiv“ means what the list calls active; who has not set up the access has a value of their own.
await open('/people', 'Personen & Rechte');
await button('Filter').click();
await dialog.getByRole('button', { name: 'Zustand', exact: true }).click();
await dialog.getByLabel('Aktiv', { exact: true }).check();
await apply();
await hasSentence('1 von 3 angezeigt: Zustand „Aktiv“');
await people.getByText('Clara Chef').waitFor();
assert.equal(await people.getByText('noch nicht eingerichtet').count(), 0);
await capture('people-4-active');
await page.goto(BASE + '/admin/people?states=not_set_up');
await hasSentence('2 von 3 angezeigt: Zustand „Noch nicht eingerichtet“');

// Tags: search only.
await open('/tags', 'Tags');
await assert.doesNotReject(page.locator('tbody tr').nth(1).waitFor());
assert.equal(await button('Filter').count(), 0);
await bar.getByRole('searchbox').fill('cho');
await hasSentence('1 von 2 angezeigt: Name enthält „cho“');
assert.equal(await page.locator('tbody tr').count(), 1);
await capture('tags-1-filtered');
await saveAndApplyView('Tags', 'Chor suchen');
await bar.getByRole('searchbox').fill('gibt es nicht');
await noHits.waitFor();
await capture('tags-2-no-hits');
await noHits.getByRole('button', { name: /^Suche entfernen/ }).click();
await page.locator('tbody tr').nth(1).waitFor();

// Formulare: with or without the confirmation mail.
const forms = page.locator('li.list-row');
await open('/forms', 'Formulare');
await forms.nth(1).waitFor();
await button('Filter').click();
await dialog.getByRole('button', { name: 'Bestätigungs-Mail', exact: true }).click();
await dialog.getByLabel('Ohne Bestätigungs-Mail').check();
await apply();
await hasSentence('1 von 2 angezeigt: Ohne Bestätigungs-Mail');
await forms.getByText('Messestand').waitFor();
assert.equal(await forms.count(), 1);
await capture('forms-1-filtered');
await saveAndApplyView('Formulare', 'Ohne Mail');
await bar.getByRole('searchbox').fill('Startseite');
await noHits.waitFor();
await capture('forms-2-no-hits');
await noHits.getByRole('button', { name: 'Suche und Filter zurücksetzen', exact: true }).click();
await forms.nth(1).waitFor();

// Loading and failure of the other three lists, then long entries and 200 % zoom (640 CSS px on a laptop).
for (const [list, path, heading, noun] of [['people', '/people', 'Personen & Rechte', 'Personen'], ['tags', '/tags', 'Tags', 'Tags'], ['forms', '/forms', 'Formulare', 'Formulare']]) {
  const filteredList = `**/admin/api/list-filter/${list}?search=*`;
  let free;
  const wait = new Promise((resolve) => (free = resolve));
  await page.route(filteredList, async (route) => {
    await wait;
    await route.fulfill({ status: 500, contentType: 'application/json', body: '{}' });
  });
  await page.goto(BASE + '/admin' + path + '?search=a');
  await page.getByRole('heading', { name: heading }).first().waitFor();
  await bar.getByRole('searchbox').waitFor();
  await page.waitForTimeout(600);
  await capture(`${list}-8-loading`);
  free();
  await page.getByText(`Die ${noun} konnten nicht geladen werden.`).waitFor();
  await capture(`${list}-9-error`);
  await page.unroute(filteredList);
}
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '--default-character-set=utf8mb4', '-uroot', `-p${DB_ROOT_PW}`, 'browser_list_filters', '-e',
  `INSERT INTO tags (mandant_id,kennung,name) SELECT 1, CONCAT('long', seq), CONCAT('Ankündigungen für Ehrenamtliche der Nachbarschaftshilfe ', seq) FROM seq_1_to_12;
   UPDATE users SET name='Tom Maximilian Muster-Beispielhausen von der Nachbarschaftshilfe' WHERE name='Tom Muster'`]);
await page.goto(BASE + '/admin/tags?search=Nachbarschaft');
await hasSentence('12 von 14 angezeigt');
await capture('tags-3-full');
await page.goto(BASE + '/admin/people?search=muster');
await hasSentence('2 von 3 angezeigt');
await capture('people-5-long');
if (IMAGES) {
  await page.setViewportSize({ width: 640, height: 425 });
  await page.screenshot({ path: `${IMAGES}/people-6-zoom200-desktop-light.png`, animations: 'disabled' });
  await page.setViewportSize({ width: 1280, height: 850 });
}

assert.deepEqual(errors, []);
await browser.close();
console.log('list filters: ok');
