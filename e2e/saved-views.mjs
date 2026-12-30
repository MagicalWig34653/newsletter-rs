// Saved views of the recipient list (card 7E4452B8): filter, save under a name, come back later, rename, delete; a
// private view is nobody else's, a shared one has no „⋯“ for a person without the right. With VIEW_IMAGES=<folder>
// the states are written as pictures (desktop and phone, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { passkeyEinrichten, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MEMBER_LINK, VIEW_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && MEMBER_LINK, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
const errors = [];
async function signIn(link) {
  const context = await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 850 } });
  const page = await context.newPage();
  page.setDefaultTimeout(8000);
  page.on('pageerror', (e) => errors.push(e.message));
  await passkeyEinrichten(page, link);
  await page.getByRole('button', { name: 'Weiter zur Verwaltung', exact: true }).click();
  await page.locator('h1').first().waitFor();
  await page.goto(BASE + '/admin/recipients');
  await page.getByRole('heading', { name: 'Empfänger', exact: true }).waitFor();
  return page;
}

async function capture(page, state) {
  if (!IMAGES) return;
  for (const [device, width, height] of [['desktop', 1280, 850], ['phone', 390, 844]])
    for (const scheme of ['light', 'dark']) {
      await page.setViewportSize({ width, height });
      await page.emulateMedia({ reducedMotion: 'reduce' });
      await setScreenshotColorScheme(page, scheme);
      await page.evaluate(() => document.fonts.ready);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth), `${state}: too wide`);
      await page.screenshot({ path: `${IMAGES}/${state}-${device}-${scheme}.png`, animations: 'disabled' });
    }
  await setScreenshotColorScheme(page, 'light');
  await page.setViewportSize({ width: 1280, height: 850 });
}

const page = await signIn(ADMIN_LINK);
const button = (name) => page.getByRole('button', { name, exact: true });
const dialog = page.getByRole('dialog');
const rows = page.locator('tbody tr');
const count = () => page.locator('[role=status]').filter({ hasText: 'Empfänger' }).first();
const openViews = () => page.getByRole('button', { name: /^Ansicht:/ }).click();
const view = (name) => dialog.getByRole('button', { name: new RegExp('^' + name) });
const focused = () => page.evaluate(() => document.activeElement.id || document.activeElement.textContent.trim());
const enterChangesNothing = async () => {
  await page.waitForTimeout(300);
  const before = page.url();
  await page.keyboard.press('Enter');
  await page.waitForTimeout(300);
  assert.equal(page.url(), before);
  assert.ok(await dialog.isVisible(), 'the window closed');
};
const closeDialog = async () => {
  await page.keyboard.press('Escape');
  await dialog.waitFor({ state: 'hidden' });
};

await rows.nth(4).waitFor();
await openViews();
await dialog.getByText('Noch keine Ansichten gespeichert.').waitFor();
await dialog.getByText('Zum Speichern zuerst einen Filter setzen oder etwas suchen.').waitFor();
await capture(page, '1-no-views');
await closeDialog();

// Filter the recipients the way a person does it.
await button('Filter').click();
await button('Status').click();
await dialog.getByLabel('Angemeldet', { exact: true }).check();
await page.getByRole('button', { name: /^[\d.]+ Treffer anzeigen$/ }).click();
await button('Filter').click();
await button('Tags').click();
await dialog.getByRole('textbox', { name: 'Muss alle haben' }).fill('Patient');
await button('Patienteninfo hinzufügen').click();
await page.getByRole('button', { name: /^[\d.]+ Treffer anzeigen$/ }).click();
await count().filter({ hasText: '3 Empfänger' }).waitFor();
const filtered = await page.locator('tbody tr td a').allTextContents();

// Filtered and not yet saved: the page itself offers to save, and leads straight to the name.
await button('Als Ansicht speichern').waitFor();
await capture(page, '0-filtered');
// The search stays wide enough to read an address in it, whatever stands beside it.
const usual = page.viewportSize();
for (const width of [768, 1024, 1440]) {
  await page.setViewportSize({ width, height: 800 });
  const box = await page.getByLabel('Suche', { exact: true }).boundingBox();
  assert.ok(box.width >= 200, `the search is only ${Math.round(box.width)} px wide in a window of ${width} px`);
}
await page.setViewportSize(usual);
await button('Als Ansicht speichern').click();
await dialog.getByLabel('Aktuelle Filter als Ansicht speichern').waitFor();
assert.equal(await focused(), 'view-name');
await page.keyboard.type('Patienteninfo, angemeldet');
await dialog.getByLabel('Für alle dieses Newsletters').check();
await capture(page, '2-save');
await button('Ansicht speichern').click();
await view('Patienteninfo, angemeldet').filter({ hasText: 'für alle' }).waitFor();
// The form is gone; the focus must not land on a view, where Enter would replace the filter.
await enterChangesNothing();
await closeDialog();
assert.equal(await button('Als Ansicht speichern').count(), 0);
await button('Ansicht: Patienteninfo, angemeldet').waitFor();

// A second one, only for this person.
await page.goto(BASE + '/admin/recipients?statuses=pending');
await count().filter({ hasText: '1 Empfänger' }).waitFor();
await openViews();
await dialog.getByLabel('Aktuelle Filter als Ansicht speichern').fill('Wartet auf Bestätigung');
await button('Ansicht speichern').click();
await view('Wartet auf Bestätigung').filter({ hasText: 'nur für mich' }).waitFor();
await view('Alle Empfänger').click();
await rows.nth(4).waitFor();
await button('Ansicht: Alle Empfänger').waitFor();

// Later: a fresh page, the view brings back exactly the same list.
await page.goto(BASE + '/admin/recipients');
await rows.nth(4).waitFor();
await openViews();
await view('Patienteninfo, angemeldet').waitFor();
await capture(page, '3-menu');
await view('Patienteninfo, angemeldet').click();
await count().filter({ hasText: '3 Empfänger' }).waitFor();
assert.deepEqual(await page.locator('tbody tr td a').allTextContents(), filtered);
await button('Ansicht: Patienteninfo, angemeldet').waitFor();
await capture(page, '4-applied');

// Someone without the right to manage: sees the shared view, not the private one, and has nothing to change.
const member = await signIn(MEMBER_LINK);
await member.getByRole('button', { name: /^Ansicht:/ }).click();
const theirs = member.getByRole('dialog');
await theirs.getByRole('button', { name: /^Patienteninfo, angemeldet/ }).waitFor();
assert.equal(await theirs.getByRole('button', { name: /^Wartet auf Bestätigung/ }).count(), 0);
assert.equal(await theirs.getByRole('button', { name: /bearbeiten$/ }).count(), 0);
await capture(member, '5-others');

// Overwriting a shared view asks first, says that it is for everyone, and can be taken back.
const sharedRow = (n) => view('Patienteninfo, angemeldet').filter({ hasText: new RegExp(`Newsletters\\s*${n}\\s*$`) });
const startOverwrite = async () => {
  await button('Ansicht „Patienteninfo, angemeldet“ bearbeiten').click();
  await button('Mit den aktuellen Filtern überschreiben').click();
  await dialog.getByText('Sie ändert sich für alle.').waitFor();
};
await page.goto(BASE + '/admin/recipients?statuses=pending');
await count().filter({ hasText: '1 Empfänger' }).waitFor();
await openViews();
await sharedRow(3).waitFor();
await startOverwrite();
await capture(page, '10-overwrite');
await button('Abbrechen').click();
await sharedRow(3).waitFor();
await button('Ansicht „Patienteninfo, angemeldet“ bearbeiten').click();
await startOverwrite();
await button('Überschreiben').click();
await sharedRow(1).waitFor();
await dialog.getByText('Ansicht überschrieben.').waitFor();
await capture(page, '11-overwritten');
await button('Rückgängig').click();
await sharedRow(3).waitFor();

// With the keyboard „Löschen“ leads to the question, on the harmless answer.
await button('Ansicht „Wartet auf Bestätigung“ bearbeiten').click();
await button('Löschen').focus();
await page.keyboard.press('Enter');
await dialog.getByText('Die Empfänger bleiben, wie sie sind.').waitFor();
await page.waitForTimeout(300);
assert.equal(await focused(), 'view-cancel');
await enterChangesNothing();
await view('Wartet auf Bestätigung').waitFor();
await closeDialog();

// Rename and delete through „⋯“.
await openViews();
await button('Ansicht „Wartet auf Bestätigung“ bearbeiten').click();
await capture(page, '6-actions');
await button('Umbenennen').click();
await dialog.getByLabel('Neuer Name').fill('Noch nicht bestätigt');
await button('Umbenennen').click();
await view('Noch nicht bestätigt').waitFor();
await button('Ansicht „Noch nicht bestätigt“ bearbeiten').click();
await button('Löschen').click();
await dialog.getByText('Die Empfänger bleiben, wie sie sind.').waitFor();
await capture(page, '7-delete');
await button('Löschen').click();
await view('Noch nicht bestätigt').waitFor({ state: 'detached' });
await view('Patienteninfo, angemeldet').waitFor();
await enterChangesNothing();

// A name that is taken is refused in words.
await closeDialog();
await page.goto(BASE + '/admin/recipients?statuses=pending');
await count().filter({ hasText: '1 Empfänger' }).waitFor();
await openViews();
await dialog.getByLabel('Aktuelle Filter als Ansicht speichern').fill('Patienteninfo, angemeldet');
await button('Ansicht speichern').click();
await dialog.getByText('Eine Ansicht mit diesem Namen gibt es schon.').waitFor();
await capture(page, '8-name-taken');
await closeDialog();

// No answer from the server: said so, with a second try.
await page.route('**/admin/api/saved-views?*', (route) => route.fulfill({ status: 500, json: { fehler: 'x' } }));
await openViews();
await dialog.getByText('Die Ansichten konnten nicht geladen werden.').waitFor();
await capture(page, '9-error');
await page.unroute('**/admin/api/saved-views?*');
await button('Erneut versuchen').click();
await view('Patienteninfo, angemeldet').waitFor();

// A taken name while renaming, on a phone with many views: the message is at the field and on the screen.
await closeDialog();
await page.goto(BASE + '/admin/recipients?statuses=pending');
await count().filter({ hasText: '1 Empfänger' }).waitFor();
await openViews();
await dialog.getByLabel('Aktuelle Filter als Ansicht speichern').fill('Offen');
await button('Ansicht speichern').click();
await view('Offen').waitFor();
await closeDialog();
await page.route('**/admin/api/saved-views?*', async (route) => {
  const response = await route.fetch();
  const found = await response.json();
  const more = Array.from({ length: 24 }, (_, i) => ({
    id: 9000 + i, name: `Kurs ${i + 1}`, shared: false, mine: true, can_change: false, filter: { search: `k${i}` }, count: 0,
  }));
  const mine = found.views.find((v) => v.name === 'Offen');
  await route.fulfill({ response, json: { ...found, views: [...found.views.filter((v) => v !== mine), mine, ...more] } });
});
const renameToTaken = async () => {
  await openViews();
  await button('Ansicht „Offen“ bearbeiten').click();
  await button('Umbenennen').click();
  await dialog.getByLabel('Neuer Name').fill('Patienteninfo, angemeldet');
  await button('Umbenennen').click();
  const message = dialog.getByText('Eine Ansicht mit diesem Namen gibt es schon.');
  await message.waitFor();
  await page.waitForTimeout(300);
  const field = dialog.getByLabel('Neuer Name');
  assert.equal(await field.getAttribute('aria-invalid'), 'true');
  assert.equal(await field.getAttribute('aria-describedby'), 'view-error');
  const [f, m] = [await field.boundingBox(), await message.boundingBox()];
  assert.ok(m.y > f.y && m.y - (f.y + f.height) < 40, 'the message is not at the field');
  assert.ok(m.y + m.height <= page.viewportSize().height, 'the message is off the screen');
};
await page.setViewportSize({ width: 390, height: 844 });
await renameToTaken();
await capture(page, '12-rename-taken');
await page.unroute('**/admin/api/saved-views?*');
await closeDialog();

assert.deepEqual(errors, []);
await browser.close();
console.log('saved views: ok');
