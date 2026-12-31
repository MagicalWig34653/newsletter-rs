// Browser E2E: each person arranges their own overview (card 09E7441E). Runs after overview.mjs in the same
// instance (its data fills the tiles); needs BASE, LAYOUT_LINK and OTHER_LINK (two people who manage everything).
// With LAYOUT_IMAGES=<dir> it also writes the pictures (computer and phone, light and dark).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, LAYOUT_LINK, OTHER_LINK, LAYOUT_IMAGES: IMAGES } = process.env;
assert.ok(BASE && LAYOUT_LINK && OTHER_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const STANDARD = ['started_draft', 'subscribed', 'pending', 'unsubscribed', 'undeliverable', 'subscribers_chart', 'changes_chart', 'last_send', 'sending_today'];

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function person(link, options = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP, ...options });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(e.message));
  await passkeyEinrichten(page, link);
  await page.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await page.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
  return { ctx, page };
}
const { ctx, page: p } = await person(LAYOUT_LINK);

const ready = async (page = p) => {
  await page.locator('[data-testid="tiles"], [data-testid="overview-empty"]').first().waitFor();
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]'));
};
const open = async (page = p) => {
  await page.goto(`${BASE}/admin/`);
  await ready(page);
};
const order = (page = p) => page.getByTestId('tile').evaluateAll((els) => els.map((e) => e.dataset.tile));
const sizeOf = (id, page = p) => page.locator(`[data-tile="${id}"]`).getAttribute('data-size');
/** The next save of the arrangement has arrived at the server. */
const saved = (action) => Promise.all([
  p.waitForResponse((r) => r.request().method() === 'POST' && r.url().includes('/overview/layout') && r.status() === 200),
  action(),
]);
const button = (name) => p.getByRole('button', { name, exact: true });
const announced = () => p.locator('p[aria-live="polite"]').innerText();
/** Really on screen: inside the window and not covered or scrolled away. */
const onScreen = (testid) => p.getByTestId(testid).evaluate((el) => {
  const box = el.getBoundingClientRect();
  const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  return box.top >= 0 && box.bottom <= window.innerHeight && el.contains(hit);
});
const toBottom = () => p.evaluate(() => {
  for (const el of [document.scrollingElement, document.querySelector('.page-scroll')]) el.scrollTop = el.scrollHeight;
});
const box = (id) => p.locator(`[data-tile="${id}"]`).boundingBox();
const help = () => p.getByText(/S klein, M mittel, L groß/);
const sideways = () => p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);

async function images(name, caption) {
  if (!IMAGES) return;
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    await p.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth, null, { timeout: 2000 }).catch(() => {});
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone', caption: caption[device] });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// ---------------------------------------------------------------- Standard until the first change
// A started newsletter, so that the tile "Angefangen" has something to show.
const { post } = await verwaltungsApi(ctx, BASE);
await post('campaigns', { betreff: 'Unsere Sprechzeiten', text: 'Neues aus der Beispielpraxis.' });
await open();
assert.deepEqual(await order(), STANDARD);
assert.equal(await button('Angemeldet entfernen').count(), 0, 'no arranging controls in the normal view');
// Everything is open on arrival (card BA80B97A): nothing has to be unfolded, and nothing stands twice.
assert.equal(await p.getByTestId('figures-toggle').count(), 0, 'figures are folded again');
for (const id of ['customize', 'range-30d', 'range-12m']) assert.ok(await p.getByTestId(id).isVisible(), `${id} is not visible`);
await p.getByTestId('chart-open-subscribers').waitFor();
await p.getByTestId('last-send').waitFor();
assert.equal(await p.getByTestId('zahl-angemeldet').count(), 1, 'the number of recipients stands twice');
assert.equal(await p.getByTestId('open-draft').count(), 1);
await p.getByTestId('open-draft').getByRole('link', { name: 'Weiterschreiben' }).waitFor();
await images('detailed', {
  desktop: 'Hier prüfen: Übersicht „Ausführlich“ (Rechner). „Angefangen“ ganz oben, Zahlen, Verläufe und letzter Versand ohne Klick.',
  phone: 'Hier prüfen: Übersicht „Ausführlich“ (Handy). Alles offen, ohne Aufklappen.',
});

if (IMAGES) {
  await p.setViewportSize({ width: 820, height: 1180 });
  await open();
  await p.getByTestId('chart-open-subscribers').waitFor();
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(p, mode);
    await foto(p, `${IMAGES}/detailed-tablet-${mode}.png`, { voll: false, caption: 'Hier prüfen: Übersicht „Ausführlich“ (Tablet). Alles offen, ohne Aufklappen.' });
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// The whole page at once, with a send and without one (for the picture only: the overview is answered without it).
if (IMAGES) {
  const overviewData = /\/admin\/api\/overview(\?|$)/;
  for (const [name, sent] of [['whole-with-send', true], ['whole-without-send', false]]) {
    if (!sent) await p.route(overviewData, async (route) => {
      const response = await route.fetch();
      await route.fulfill({ response, json: { ...(await response.json()), letzter_versand: null, warnungen: [] } });
    });
    for (const [device, viewport] of [['desktop', { width: 1280, height: 1150 }], ['phone', { width: 390, height: 1900 }]]) {
      await p.setViewportSize(viewport);
      await open();
      await p.getByTestId('chart-open-subscribers').waitFor();
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(p, mode);
        await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone', caption: `Hier prüfen: ganze Übersicht „Ausführlich“ ${sent ? 'nach einem Versand' : 'vor dem ersten Versand'}, ${device === 'phone' ? 'Handy' : 'Rechner'}. Nichts muss aufgeklappt werden.` });
      }
    }
    await p.unrouteAll({ behavior: 'wait' });
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
  await open();
}

// ---------------------------------------------------------------- Arrange: drag, keys, size, remove, add
await button('Anpassen').click();
await button('Fertig').waitFor();
// Warnings are not a tile: they stay on top and have nothing to move or remove.
assert.equal(await p.getByTestId('warnings').getByRole('button', { name: /entfernen|verschieben/ }).count(), 0);
assert.equal(await p.getByTestId('tiles').getByTestId('warnings').count(), 0);
assert.equal(await p.getByTestId('too-tall').count(), 0, 'no hint on the untouched standard');
await images('arrange', {
  desktop: 'Hier prüfen: Übersicht, „Anpassen“ (Rechner). Jede Kachel hat oben Griff, Größe und ×. Hinweise bleiben oben.',
  phone: 'Hier prüfen: Übersicht, „Anpassen“ (Handy). Verschieben mit ↑ ↓, daneben Größe und ×.',
});
// Grip, sizes and × are explained without hovering; waits, the text follows the window width a moment later.
await help().filter({ hasText: /ziehen/ }).waitFor();
// While arranging, a tile does not lead anywhere.
assert.ok(await p.locator('[data-tile="subscribed"] [inert]').count(), 'the content is not clickable');

await saved(() => p.locator('[data-tile="pending"]').dragTo(p.locator('[data-tile="subscribed"]')));
assert.deepEqual((await order()).slice(1, 3), ['pending', 'subscribed'], 'dragged in front');

await p.getByRole('button', { name: 'Abgemeldet verschieben (ziehen oder Pfeiltasten)', exact: true }).focus();
await saved(() => p.keyboard.press('ArrowLeft'));
assert.deepEqual((await order()).slice(1, 4), ['pending', 'unsubscribed', 'subscribed'], 'moved with the arrow keys');
assert.match(await announced(), /Abgemeldet steht jetzt an Stelle 3 von 9/);
await saved(() => p.keyboard.press('ArrowRight'));
assert.deepEqual((await order()).slice(1, 4), ['pending', 'subscribed', 'unsubscribed'], 'focus stays on the grip');

await saved(() => p.locator('[data-tile="subscribed"]').getByRole('button', { name: 'Mittel' }).click());
assert.equal(await sizeOf('subscribed'), 'm');

await saved(() => button('Unzustellbar entfernen').click());
assert.ok(!(await order()).includes('undeliverable'));

await button('Kachel hinzufügen').click();
const catalog = p.getByTestId('tile-catalog');
await catalog.waitFor();
assert.equal(await catalog.locator('[data-catalog]').count(), 14, 'the whole catalogue');
assert.match(await catalog.locator('[data-catalog="started_draft"]').innerText(), /Angefangen[\s\S]*Schon da/);
assert.match(await catalog.locator('[data-catalog="subscribed"]').innerText(), /Schon da/);
assert.doesNotMatch(await catalog.locator('[data-catalog="sending_today"]').innerText(), /gestern/, '"today" is not "since yesterday"');
await images('catalog', {
  desktop: 'Hier prüfen: „Kachel hinzufügen“. Sind die Namen ohne Erklärung verständlich? Vorhandene sind mit „Schon da“ markiert.',
  phone: 'Hier prüfen: „Kachel hinzufügen“ am Handy. Namen und kurze Erklärung je Kachel.',
});
await saved(() => catalog.getByRole('button', { name: 'Entwürfe in Arbeit hinzufügen' }).click());
await catalog.waitFor({ state: 'detached' });
assert.equal((await order()).at(-1), 'drafts');
await p.getByTestId('tile-drafts').getByText(/bereit zum Senden/).waitFor();
const mine = await order();

// ---------------------------------------------------------------- "Angefangen" is a tile: moved, removed, brought back
await button('Fertig').click();
await button('Anpassen').click();
await p.getByRole('button', { name: 'Angefangen verschieben (ziehen oder Pfeiltasten)', exact: true }).focus();
await saved(() => p.keyboard.press('ArrowRight'));
assert.equal((await order())[1], 'started_draft', 'moved down');
await open();
assert.equal((await order())[1], 'started_draft', 'the place stays after reloading');
await button('Anpassen').click();
await saved(() => button('Angefangen entfernen').click());
await button('Fertig').click();
await open();
assert.ok(!(await order()).includes('started_draft'), 'removed stays removed');
assert.equal(await p.getByTestId('open-draft').count(), 0);
await button('Anpassen').click();
await button('Kachel hinzufügen').click();
await saved(() => catalog.getByRole('button', { name: 'Angefangen hinzufügen' }).click());
await catalog.waitFor({ state: 'detached' });
await button('Fertig').click();
await open();
assert.equal((await order()).at(-1), 'started_draft', 'brought back, at the end');
await p.getByTestId('open-draft').getByRole('link', { name: 'Weiterschreiben' }).waitFor();
// Back to where it was for the steps below.
await button('Anpassen').click();
await button('Angefangen verschieben (ziehen oder Pfeiltasten)').focus();
for (let at = (await order()).indexOf('started_draft'); at > 0; at--) await saved(() => p.keyboard.press('ArrowLeft'));
assert.deepEqual(await order(), mine);

// ---------------------------------------------------------------- Stored per person, also after reloading
await button('Fertig').click();
await open();
assert.deepEqual(await order(), mine, 'the arrangement is stored');
assert.equal(await sizeOf('subscribed'), 'm');
const other = await person(OTHER_LINK);
await open(other.page);
assert.deepEqual(await order(other.page), STANDARD, 'another person still has the standard');
await other.ctx.close();

// ---------------------------------------------------------------- Every tile of the catalogue shows something
await button('Anpassen').click();
for (const [id, name] of [['sends_chart', 'Letzte Versände'], ['running_send', 'Laufender Versand'], ['log', 'Neueste Einträge im Protokoll'], ['domains', 'Stand der Domains'], ['undeliverable', 'Unzustellbar']]) {
  await button('Kachel hinzufügen').click();
  await saved(() => catalog.getByRole('button', { name: `${name} hinzufügen` }).click());
  await catalog.waitFor({ state: 'detached' });
  assert.equal((await order()).at(-1), id);
}
await p.getByTestId('too-tall').waitFor();
await button('Fertig').click();
await p.getByTestId('tile-running_send').getByText('Gerade wird nichts gesendet.').waitFor();
await p.getByTestId('tile-log').getByRole('listitem').first().waitFor();
await p.getByTestId('tile-domains').getByRole('link', { name: 'Zu den Absendern' }).waitFor();
await p.getByTestId('chart-sends').getByTestId('send-bar').first().waitFor();
await p.getByTestId('chart-sends').getByRole('heading', { name: 'Letzte Versände', exact: true }).waitFor(); // as in the catalogue
for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
  await p.setViewportSize(viewport);
  await useWideFont(p);
  assert.ok((await sideways()) <= 0, `${device}: scrolls sideways with all tiles`);
}
await p.setViewportSize(DESKTOP);
await open();
await p.getByTestId('tile-log').getByRole('listitem').first().waitFor();
if (IMAGES) {
  await p.getByTestId('tile-domains').scrollIntoViewIfNeeded();
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(p, mode);
    await p.setViewportSize({ width: 1280, height: 1500 });
    await foto(p, `${IMAGES}/all-tiles-desktop-${mode}.png`, { voll: false, caption: 'Hier prüfen: Übersicht mit allen Kacheln des Katalogs, die neuen stehen unten.' });
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// ---------------------------------------------------------------- Phone: arrows instead of dragging
await p.setViewportSize(PHONE);
await open();
await button('Anpassen').click();
assert.equal(await p.getByRole('button', { name: /verschieben \(ziehen/ }).count(), 0, 'no grip on the phone');
await help().waitFor();
assert.doesNotMatch(await help().innerText(), /ziehen/, 'no dragging on the phone');
const before = await order();
await saved(() => button('Angemeldet nach vorn').click());
assert.equal((await order())[1], 'subscribed');
assert.equal((await order())[2], before[1]);
await saved(() => button('Angemeldet nach hinten').click());
assert.deepEqual(await order(), before);
assert.ok((await sideways()) <= 0, 'phone while arranging: scrolls sideways');
assert.equal(await p.getByTestId('too-tall').count(), 0, 'a phone scrolls anyway');
const small = await p.locator('[data-testid="tile"] > [role="group"] button:visible').evaluateAll((els) => els.filter((e) => e.getBoundingClientRect().height < 30).length);
assert.equal(small, 0, 'buttons for arranging are big enough to tap');
// The chosen size is visible on the phone too: two small tiles side by side, a medium one takes the whole row.
const size = (id, name) => saved(() => p.locator(`[data-tile="${id}"]`).getByRole('button', { name }).click());
await size('subscribed', 'Klein');
await size('pending', 'Klein');
const half = await box('pending');
await size('subscribed', 'Mittel');
assert.ok((await box('subscribed')).width > half.width * 1.8, 'medium is twice as wide as small');
await size('unsubscribed', 'Klein');
assert.ok((await box('unsubscribed')).width < half.width * 1.2, 'small stays half a row');
assert.ok((await sideways()) <= 0, 'phone with half tiles: scrolls sideways');
// Where the size makes no difference on a phone, the tile says so.
await p.locator('[data-tile="subscribers_chart"]').getByText('Größe wirkt am Rechner.').waitFor();
await images('arrange-sizes', {
  desktop: 'Hier prüfen: S ist schmal, M doppelt so breit.',
  phone: 'Hier prüfen: Handy, „Anpassen“. M nimmt die ganze Zeile, S die halbe.',
});
await p.setViewportSize(PHONE);

// ---------------------------------------------------------------- Saving fails: the view stays, one click repeats
await p.setViewportSize(DESKTOP);
const layoutWrite = /\/admin\/api\/overview\/layout(\?|$)/;
await p.route(layoutWrite, (route) => (route.request().method() === 'POST' ? route.fulfill({ status: 500, json: { fehler: 'Nein' } }) : route.continue()));
await toBottom();
await p.locator('[data-testid="tile"] [data-control="remove"]').last().click();
await p.getByTestId('layout-save-error').getByText('Anordnung nicht gespeichert.').waitFor();
assert.ok(await onScreen('layout-save-error'), 'computer, scrolled down: the failure is on screen');
const unsaved = await order();
await images('save-error', {
  desktop: 'Hier prüfen: Speichern klappt nicht, die Seite ist gescrollt. Die Meldung mit „Erneut versuchen“ bleibt sichtbar.',
  phone: 'Hier prüfen: Speichern klappt nicht (Handy). Die Meldung bleibt sichtbar.',
});
await p.setViewportSize(PHONE);
// Making a wide window narrow slides the sidebar out for 0.2 s, over the message; a phone never sees that.
await p.locator('#leiste').waitFor({ state: 'hidden' });
await toBottom();
// The side menu still moves out of the way for a moment after the window got narrow.
for (let i = 0; i < 20 && !(await onScreen('layout-save-error')); i++) await p.waitForTimeout(100);
assert.ok(await onScreen('layout-save-error'), 'phone, scrolled down: the failure is on screen');
await p.setViewportSize(DESKTOP);
await p.unroute(layoutWrite);
await saved(() => button('Erneut versuchen').click());
await p.getByTestId('layout-save-error').waitFor({ state: 'detached' });
await open();
assert.deepEqual(await order(), unsaved, 'repeating stored the arrangement');

// ---------------------------------------------------------------- Going back to the standard fails: repeating resets
const resetWrite = /\/admin\/api\/overview\/layout\/reset$/;
await p.route(resetWrite, (route) => route.fulfill({ status: 500, json: { fehler: 'Nein' } }));
await button('Anpassen').click();
await button('Auf Standard zurücksetzen').click();
await p.getByRole('dialog').getByRole('button', { name: 'Zurücksetzen' }).click();
await p.getByTestId('layout-save-error').getByText('Zurücksetzen hat nicht geklappt.').waitFor();
assert.doesNotMatch(await announced(), /Standard/, 'no success is announced');
assert.deepEqual(await order(), unsaved);
await p.unroute(resetWrite);
await Promise.all([
  p.waitForResponse((r) => r.url().endsWith('/overview/layout/reset') && r.status() === 200),
  button('Erneut versuchen').click(),
]);
await p.getByTestId('layout-save-error').waitFor({ state: 'detached' });
await p.waitForFunction((n) => document.querySelectorAll('[data-testid="tile"]').length === n, STANDARD.length);
assert.deepEqual(await order(), STANDARD, 'repeating really resets');
assert.match(await announced(), /Standard/);
await button('Fertig').click();
await button('Anpassen').click();

// ---------------------------------------------------------------- Everything removed, then back to the standard
for (const id of await order()) await saved(() => p.locator(`[data-tile="${id}"] [data-control="remove"]`).click());
await p.getByTestId('overview-empty').waitFor();
assert.ok(await p.getByTestId('customize').or(button('Fertig')).first().isVisible(), 'the controls above stay');
await button('Fertig').click();
await open();
await p.getByTestId('overview-empty').waitFor();
assert.notEqual(await p.getByTestId('overview-empty').getByRole('button', { name: 'Kachel hinzufügen' }).evaluate((el) => getComputedStyle(el).backgroundColor),
  await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).or(button('Neuer Entwurf')).evaluate((el) => getComputedStyle(el).backgroundColor), 'one main action only');
await images('empty', {
  desktop: 'Hier prüfen: Alle Kacheln entfernt. Zwei Wege zurück, Hinweise stehen weiter oben.',
  phone: 'Hier prüfen: Alle Kacheln entfernt (Handy).',
});
await button('Auf Standard zurücksetzen').click();
await ready();
await p.getByTestId('tiles').getByTestId('tile').first().waitFor();
assert.deepEqual(await order(), STANDARD);

// Reset out of arranging asks first.
await button('Anpassen').click();
assert.ok(await button('Auf Standard zurücksetzen').isDisabled(), 'nothing to reset on the standard');
await saved(() => button('Unbestätigt entfernen').click());
await button('Auf Standard zurücksetzen').click();
await saved(() => p.getByTestId('confirm').getByRole('button', { name: 'Zurücksetzen' }).click());
await p.waitForFunction((n) => document.querySelectorAll('[data-testid="tile"]').length === n, STANDARD.length);
assert.deepEqual(await order(), STANDARD);

// ---------------------------------------------------------------- Own arrangement cannot be read: standard, no arranging
await p.route(layoutWrite, (route) => route.fulfill({ status: 500, json: { fehler: 'Nein' } }));
await p.goto(`${BASE}/admin/`);
await p.getByText('Ihre Anordnung konnte nicht geladen werden').waitFor();
assert.ok(await button('Anpassen').isDisabled());
await p.unroute(layoutWrite);
await button('Erneut versuchen').click();
await p.getByText('Ihre Anordnung konnte nicht geladen werden').waitFor({ state: 'detached' });

// ---------------------------------------------------------------- Loading the arrangement, and failing to
await button('Anpassen').click();
await saved(() => button('Unzustellbar entfernen').click());
await button('Fertig').click();
let release;
const held = new Promise((r) => (release = r));
await p.route(layoutWrite, async (route) => (await held, route.continue()));
await p.goto(`${BASE}/admin/`);
await p.locator('[data-testid="platzhalter"]').first().waitFor();
await images('loading', {
  desktop: 'Hier prüfen: Die eigene Anordnung lädt noch. Platzhalter statt leerer Seite.',
  phone: 'Hier prüfen: Laden am Handy.',
});
release();
await ready();
await p.unroute(layoutWrite);
await p.route(layoutWrite, (route) => route.fulfill({ status: 500, json: { fehler: 'Nein' } }));
await open();
await p.getByText('Ihre Anordnung konnte nicht geladen werden').waitFor();
assert.deepEqual(await order(), STANDARD);
await images('load-error', {
  desktop: 'Hier prüfen: Die eigene Anordnung lädt nicht. Hinweis mit „Erneut versuchen“, darunter der Standard.',
  phone: 'Hier prüfen: Ladefehler am Handy.',
});
await p.unroute(layoutWrite);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.waitForFunction((n) => document.querySelectorAll('[data-testid="tile"]').length === n, STANDARD.length - 1);

// ---------------------------------------------------------------- Tablet
await p.setViewportSize({ width: 820, height: 1180 });
await open();
await button('Anpassen').click();
assert.ok((await sideways()) <= 0, 'tablet while arranging: scrolls sideways');
if (IMAGES) {
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(p, mode);
    await foto(p, `${IMAGES}/arrange-tablet-${mode}.png`, { voll: false, caption: 'Hier prüfen: Tablet, „Anpassen“.' });
    await button('Kachel hinzufügen').click();
    await p.getByTestId('tile-catalog').waitFor();
    await foto(p, `${IMAGES}/catalog-tablet-${mode}.png`, { voll: false, caption: 'Hier prüfen: Tablet, „Kachel hinzufügen“.' });
    await p.keyboard.press('Escape');
    await p.getByTestId('tile-catalog').waitFor({ state: 'detached' });
  }
  await p.emulateMedia({ colorScheme: 'light' });
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- 200 % zoom: a 1280 x 800 window leaves 640 x 400
const zoomed = await browser.newContext({
  locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 640, height: 400 }, deviceScaleFactor: 2,
  storageState: await ctx.storageState(),
});
const z = await zoomed.newPage();
z.on('pageerror', (e) => errors.push(e.message));
await open(z);
await z.getByRole('button', { name: 'Anpassen', exact: true }).click();
/** Nothing is cut off at the side, and each control can be scrolled to where a click hits it. */
const usable = async (what, controls) => {
  assert.ok((await z.evaluate(() => document.documentElement.scrollWidth - window.innerWidth)) <= 0, `200 %, ${what}: scrolls sideways`);
  assert.ok((await controls.count()) > 1, `200 %, ${what}: no controls`);
  for (const control of await controls.all()) if (await control.isEnabled()) await control.click({ trial: true, timeout: 5000 });
};
await usable('arranging', z.getByRole('button', { name: /^(Fertig|Kachel hinzufügen|Auf Standard zurücksetzen)$|entfernen$|^(Klein|Mittel|Groß)$/ }));
const zoomShot = async (name, caption) => {
  if (!IMAGES) return;
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(z, mode);
    await foto(z, `${IMAGES}/${name}-zoom200-${mode}.png`, { voll: false, caption });
  }
  await z.emulateMedia({ colorScheme: 'light' });
};
await z.evaluate(() => { for (const el of [document.scrollingElement, document.querySelector('.page-scroll')]) el.scrollTop = 0; });
await zoomShot('arrange', 'Hier prüfen: „Anpassen“ bei 200 % Zoom.');
await z.getByRole('button', { name: 'Kachel hinzufügen', exact: true }).click();
const zoomCatalog = z.getByTestId('tile-catalog');
await zoomCatalog.waitFor();
await usable('catalogue', zoomCatalog.getByRole('button'));
assert.ok(await zoomCatalog.evaluate((el) => el.scrollWidth <= el.clientWidth), '200 %, catalogue: cut off at the side');
await zoomCatalog.evaluate((el) => (el.scrollTop = 0));
await zoomShot('catalog', 'Hier prüfen: „Kachel hinzufügen“ bei 200 % Zoom, weiter unten per Scrollen.');
await zoomed.close();
assert.deepEqual(errors, [], 'errors on the page');
await ctx.close();
await browser.close();
console.log('Browser E2E overview layout: green.');
