// Browser E2E: each person arranges their own overview (card 09E7441E). Runs after overview.mjs in the same
// instance (its data fills the tiles); needs BASE, LAYOUT_LINK and OTHER_LINK (two people who manage everything).
// With LAYOUT_IMAGES=<dir> it also writes the pictures (computer and phone, light and dark).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, useWideFont } from '../scripts/browser-hilfen.mjs';

const { BASE, LAYOUT_LINK, OTHER_LINK, LAYOUT_IMAGES: IMAGES } = process.env;
assert.ok(BASE && LAYOUT_LINK && OTHER_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const STANDARD = ['subscribed', 'pending', 'unsubscribed', 'undeliverable', 'subscribers_chart', 'changes_chart', 'last_send', 'sending_today'];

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
await open();
assert.deepEqual(await order(), STANDARD);
assert.equal(await button('Angemeldet entfernen').count(), 0, 'no arranging controls in the normal view');

// ---------------------------------------------------------------- Arrange: drag, keys, size, remove, add
await button('Anpassen').click();
await button('Fertig').waitFor();
// Warnings are not a tile: they stay on top and have nothing to move or remove.
assert.equal(await p.getByTestId('warnings').getByRole('button', { name: /entfernen|verschieben/ }).count(), 0);
assert.equal(await p.getByTestId('tiles').getByTestId('warnings').count(), 0);
assert.equal(await p.getByTestId('too-tall').count(), 0, 'the standard fits, also while arranging');
await images('arrange', {
  desktop: 'Hier prüfen: Übersicht, „Anpassen“ (Rechner). Jede Kachel hat oben Griff, Größe und ×. Hinweise bleiben oben.',
  phone: 'Hier prüfen: Übersicht, „Anpassen“ (Handy). Verschieben mit ↑ ↓, daneben Größe und ×.',
});
// While arranging, a tile does not lead anywhere.
assert.ok(await p.locator('[data-tile="subscribed"] [inert]').count(), 'the content is not clickable');

await saved(() => p.locator('[data-tile="pending"]').dragTo(p.locator('[data-tile="subscribed"]')));
assert.deepEqual((await order()).slice(0, 2), ['pending', 'subscribed'], 'dragged in front');

await p.getByRole('button', { name: 'Abgemeldet verschieben (ziehen oder Pfeiltasten)', exact: true }).focus();
await saved(() => p.keyboard.press('ArrowLeft'));
assert.deepEqual((await order()).slice(0, 3), ['pending', 'unsubscribed', 'subscribed'], 'moved with the arrow keys');
assert.match(await announced(), /Abgemeldet steht jetzt an Stelle 2 von 8/);
await saved(() => p.keyboard.press('ArrowRight'));
assert.deepEqual((await order()).slice(0, 3), ['pending', 'subscribed', 'unsubscribed'], 'focus stays on the grip');

await saved(() => p.locator('[data-tile="subscribed"]').getByRole('button', { name: 'Mittel' }).click());
assert.equal(await sizeOf('subscribed'), 'm');

await saved(() => button('Unzustellbar entfernen').click());
assert.ok(!(await order()).includes('undeliverable'));

await button('Kachel hinzufügen').click();
const catalog = p.getByTestId('tile-catalog');
await catalog.waitFor();
assert.equal(await catalog.locator('[data-catalog]').count(), 13, 'the whole catalogue');
assert.match(await catalog.locator('[data-catalog="subscribed"]').innerText(), /Schon da/);
await images('catalog', {
  desktop: 'Hier prüfen: „Kachel hinzufügen“. Sind die Namen ohne Erklärung verständlich? Vorhandene sind mit „Schon da“ markiert.',
  phone: 'Hier prüfen: „Kachel hinzufügen“ am Handy. Namen und kurze Erklärung je Kachel.',
});
await saved(() => catalog.getByRole('button', { name: 'Entwürfe in Arbeit hinzufügen' }).click());
await catalog.waitFor({ state: 'detached' });
assert.equal((await order()).at(-1), 'drafts');
await p.getByTestId('tile-drafts').getByText(/bereit zur Freigabe/).waitFor();
const mine = await order();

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
for (const [id, name] of [['sends_chart', 'Letzte Versände'], ['running_send', 'Laufender Versand'], ['log', 'Neueste Einträge im Protokoll'], ['domains', 'Stand der Domains']]) {
  await button('Kachel hinzufügen').click();
  await saved(() => catalog.getByRole('button', { name: `${name} hinzufügen` }).click());
  await catalog.waitFor({ state: 'detached' });
  assert.equal((await order()).at(-1), id);
}
await p.getByTestId('too-tall').waitFor();
await button('Fertig').click();
await p.getByTestId('tile-running_send').getByText('Gerade wird nichts verschickt.').waitFor();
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
const before = await order();
await saved(() => button('Angemeldet nach vorn').click());
assert.equal((await order())[0], 'subscribed');
assert.equal((await order())[1], before[0]);
await saved(() => button('Angemeldet nach hinten').click());
assert.deepEqual(await order(), before);
assert.ok((await sideways()) <= 0, 'phone while arranging: scrolls sideways');
assert.equal(await p.getByTestId('too-tall').count(), 0, 'a phone scrolls anyway');
const small = await p.locator('[data-testid="tile"] > [role="group"] button:visible').evaluateAll((els) => els.filter((e) => e.getBoundingClientRect().height < 30).length);
assert.equal(small, 0, 'buttons for arranging are big enough to tap');

// ---------------------------------------------------------------- Saving fails: the view stays, one click repeats
await p.setViewportSize(DESKTOP);
const layoutWrite = /\/admin\/api\/overview\/layout(\?|$)/;
await p.route(layoutWrite, (route) => (route.request().method() === 'POST' ? route.fulfill({ status: 500, json: { fehler: 'Nein' } }) : route.continue()));
await button('Angemeldet entfernen').click();
await p.getByTestId('layout-save-error').getByText('Anordnung nicht gespeichert.').waitFor();
assert.ok(!(await order()).includes('subscribed'), 'the view stays as arranged');
await images('save-error', {
  desktop: 'Hier prüfen: Speichern klappt nicht. Die Ansicht bleibt, „Erneut versuchen“ speichert noch einmal.',
  phone: 'Hier prüfen: Speichern klappt nicht (Handy). Die Ansicht bleibt wie angeordnet.',
});
await p.unroute(layoutWrite);
await saved(() => button('Erneut versuchen').click());
await p.getByTestId('layout-save-error').waitFor({ state: 'detached' });

// ---------------------------------------------------------------- Everything removed, then back to the standard
for (const id of await order()) await saved(() => p.locator(`[data-tile="${id}"] [data-control="remove"]`).click());
await p.getByTestId('overview-empty').waitFor();
assert.ok(await p.getByTestId('warnings').or(p.getByRole('region', { name: 'Noch offen' })).count(), 'the line of warnings stays');
await button('Fertig').click();
await open();
await p.getByTestId('overview-empty').waitFor();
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

assert.deepEqual(errors, [], 'errors on the page');
await ctx.close();
await browser.close();
console.log('Browser E2E overview layout: green.');
