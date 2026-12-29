// Browser E2E (card 30C890BF): the status of a recipient is a coloured symbol. The word shows on hover, tap and
// keyboard focus and is read as „Status: …“; detail page and status filter teach the symbols.
// Run through scripts/e2e.sh (E2E_ONLY_STATUS=1; sets BASE and VERWALTER_LINK, the contacts are seeded there).
// STATUS_IMAGES=<folder> writes the images too.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { passkeyEinrichten } from '../scripts/browser-hilfen.mjs';

const BASE = process.env.BASE;
const IMAGES = process.env.STATUS_IMAGES;
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
// email, word, filter label, symbol (Lucide), colour token
const CASES = [
  ['anna@example.test', 'angemeldet', 'Angemeldet', 'circle-check', '--status-subscribed'],
  ['ben@example.test', 'unbestätigt', 'Unbestätigt', 'clock', '--status-pending'],
  ['clara@example.test', 'unzustellbar', 'Unzustellbar', 'mail-x', '--status-undeliverable'],
  ['dora@example.test', 'abgemeldet', 'Abgemeldet', 'circle-minus', '--status-inactive'],
  ['emil@example.test', 'dauerhaft ausgeschlossen', 'Dauerhaft ausgeschlossen', 'ban', '--status-inactive'],
  ['frieda@example.test', 'kein Newsletter', 'Kein Newsletter', 'tag', '--status-inactive'],
];

// Undeliverable and unsubscribed: both symbols, one word.
const BOTH = ['gina@example.test', 'unzustellbar · abgemeldet'];

const browser = await chromium.launch();
const errors = [];
const page = await browser.newPage({ locale: 'de-DE', viewport: DESKTOP, acceptDownloads: true });
page.setDefaultTimeout(6000);
page.on('pageerror', (e) => errors.push(e.message));
await passkeyEinrichten(page, process.env.VERWALTER_LINK);
await page.getByRole('button', { name: 'Weiter zur Verwaltung', exact: true }).click();
await page.getByRole('heading', { name: 'Übersicht' }).first().waitFor();

// ---------------------------------------------------------------- Loading: nothing jumps
let release;
const gate = new Promise((resolve) => (release = resolve));
await page.route('**/admin/api/recipients?*', async (route) => {
  await gate;
  await route.continue();
});
await page.goto(BASE + '/admin/recipients');
const placeholder = page.locator('[data-testid="platzhalter"][data-form="tabelle"]');
await placeholder.waitFor();
const placeholderRow = await placeholder.locator('.grid.border-t').first().evaluate((e) => e.getBoundingClientRect().height);
if (IMAGES) {
  for (const theme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme: theme });
    await page.waitForFunction((dark) => document.documentElement.classList.contains('dark') === dark, theme === 'dark');
    await page.screenshot({ path: `${IMAGES}/loading-desktop-${theme}.png`, animations: 'disabled' });
  }
  await page.emulateMedia({ colorScheme: 'light' });
}
release();
const rows = page.locator('main tbody tr');
async function themedShot(target, name) {
  if (!IMAGES) return;
  for (const theme of ['light', 'dark']) {
    await target.emulateMedia({ colorScheme: theme });
    await target.waitForFunction((dark) => document.documentElement.classList.contains('dark') === dark, theme === 'dark');
    await target.screenshot({ path: `${IMAGES}/${name}-${theme}.png`, animations: 'disabled' });
  }
  await target.emulateMedia({ colorScheme: 'light' });
}
await rows.first().waitFor();
await page.unroute('**/admin/api/recipients?*');
const rowHeights = await rows.evaluateAll((all) => all.map((e) => e.getBoundingClientRect().height));
for (const height of rowHeights) assert.ok(Math.abs(height - placeholderRow) <= 1, `row ${height} px, placeholder ${placeholderRow} px`);
/** Loading and loaded at another width; on a phone the cards are as high as their placeholders. */
async function loading(name, size) {
  let free;
  const held = new Promise((resolve) => (free = resolve));
  await page.setViewportSize(size);
  await page.route('**/admin/api/recipients?*', async (route) => {
    await held;
    await route.continue();
  });
  await page.reload();
  const bars = page.locator('[data-testid="platzhalter"][data-form="tabelle"]');
  await bars.waitFor();
  const phone = size.width < 768;
  const expected = phone ? await bars.locator('div.rounded-xl.p-3').first().evaluate((e) => e.getBoundingClientRect().height) : null;
  await themedShot(page, name);
  free();
  const loaded = page.locator(phone ? 'main ul li' : 'main tbody tr').filter({ hasText: 'emil@example.test' }); // no tags, like the placeholder
  await loaded.waitFor();
  await page.unroute('**/admin/api/recipients?*');
  if (phone) {
    const height = await loaded.evaluate((e) => e.getBoundingClientRect().height);
    assert.ok(Math.abs(height - expected) <= 1, `card ${height} px, placeholder ${expected} px`);
  }
}
await loading('loading-phone', PHONE);
await loading('loading-tablet', { width: 820, height: 1180 });
await page.setViewportSize(DESKTOP);
await rows.first().waitFor();
const column = await page.getByRole('columnheader', { name: 'Status', exact: true }).evaluate((e) => e.getBoundingClientRect().width);
assert.ok(column <= 90, `status column is ${column} px wide`);

// A scrolled list: the symbol of a row passes under the column head, not over it.
const onTop = await page.locator('.page-scroll').evaluate((scroller) => {
  const before = scroller.getAttribute('style');
  scroller.style.cssText += ';height:130px;max-height:130px;flex:none;overflow:auto';
  const head = [...scroller.querySelectorAll('thead th')].find((th) => th.textContent.trim() === 'Status').getBoundingClientRect();
  const mark = () => scroller.querySelectorAll('tbody tr')[1].querySelector('button[aria-label^="Status"]').getBoundingClientRect();
  scroller.scrollTop += mark().top + mark().height / 2 - (head.top + head.height / 2);
  const box = mark();
  const hit = document.elementFromPoint(box.left + box.width / 2, box.top + box.height / 2);
  const result = { passed: Math.abs(box.top + box.height / 2 - (head.top + head.height / 2)) < 2, tag: hit.closest('th,td')?.tagName };
  scroller.scrollTop = 0;
  if (before === null) scroller.removeAttribute('style'); else scroller.setAttribute('style', before);
  return result;
});
assert.deepEqual(onTop, { passed: true, tag: 'TH' }, 'the column head covers the symbols scrolling under it');

const row = (email) => page.locator('main tbody tr').filter({ hasText: email });
const card = (email) => page.locator('main ul li').filter({ hasText: email });
const tip = (scope) => scope.getByTestId('status-word');
const mark = (scope, word) => scope.getByRole('button', { name: `Status: ${word}`, exact: true });

/** Only the symbol, in the given size; the right Lucide shape. */
async function onlySymbol(scope, [email, word, , symbol]) {
  const button = mark(scope(email), word);
  await button.waitFor();
  assert.equal(await tip(scope(email)).isVisible(), false, `${word}: word visible without asking`);
  // The status cell or, on a phone, the status line. The tags beside it may name an unsubscribed newsletter.
  const place = await button.evaluate((e) => (e.closest('td') ?? e.parentElement.parentElement).innerText);
  assert.ok(!place.includes(word), `${word}: still written in the list`);
  const box = await button.boundingBox();
  assert.deepEqual([Math.round(box.width), Math.round(box.height)], [44, 44], `${word}: target`);
  const icon = await button.locator(`svg.lucide-${symbol}`).boundingBox();
  assert.equal(Math.round(icon.width), 20, `${word}: symbol size`);
}

/** Both symbols, inside their own space: nothing lies on the text beside them. */
async function twoSymbols(scope) {
  const [email, word] = BOTH;
  const button = mark(scope(email), word);
  await button.locator('svg.lucide-mail-x').waitFor();
  await button.locator('svg.lucide-circle-minus').waitFor();
}

/** No status symbol of a phone card lies on text; it stands left of the address. */
async function clearOfText(scope) {
  for (const [email, word] of [...CASES, BOTH]) {
    const card = scope(email);
    const problems = await card.evaluate((li) => {
      const icons = [...li.querySelectorAll('button[aria-label^="Status:"] svg')].map((svg) => svg.getBoundingClientRect());
      const walker = document.createTreeWalker(li, NodeFilter.SHOW_TEXT);
      const texts = [];
      while (walker.nextNode()) {
        const range = document.createRange();
        range.selectNodeContents(walker.currentNode);
        if (walker.currentNode.textContent.trim()) texts.push(...range.getClientRects());
      }
      const found = [];
      for (const i of icons)
        for (const t of texts)
          if (i.left < t.right && t.left < i.right && i.top < t.bottom && t.top < i.bottom) found.push(`symbol on text at ${Math.round(t.left)}`);
      const address = li.querySelector('a').getBoundingClientRect();
      if (Math.max(...icons.map((i) => i.right)) + 4 > address.left) found.push('symbol not left of the address');
      return found;
    });
    assert.deepEqual(problems, [], word);
  }
}

/** The colour comes from the token and reaches 3:1 against what lies behind, also on a highlighted row. */
async function colours(scope, theme) {
  await page.emulateMedia({ colorScheme: theme });
  await page.waitForFunction((dark) => document.documentElement.classList.contains('dark') === dark, theme === 'dark');
  for (const [email, word, , , token] of CASES) {
    const result = await mark(scope(email), word).locator('svg').evaluate((svg, name) => {
      const context = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
      const rgb = (colour) => {
        context.clearRect(0, 0, 1, 1);
        context.fillStyle = colour;
        context.fillRect(0, 0, 1, 1);
        return [...context.getImageData(0, 0, 1, 1).data].slice(0, 3);
      };
      const probe = document.body.appendChild(document.createElement('span'));
      const resolved = (value) => ((probe.style.color = value), getComputedStyle(probe).color);
      const luminance = (c) =>
        rgb(c)
          .map((v) => v / 255)
          .map((v) => (v <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4))
          .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0);
      const colour = getComputedStyle(svg).color;
      const ratios = ['var(--paper)', 'var(--tint)'].map((back) => {
        const [a, b] = [luminance(colour), luminance(resolved(back))].sort((x, y) => y - x);
        return (a + 0.05) / (b + 0.05);
      });
      const expected = resolved(`var(${name})`);
      probe.remove();
      return { colour, expected, ratios };
    }, token);
    assert.equal(result.colour, result.expected, `${word} (${theme}): colour is not ${token}`);
    for (const ratio of result.ratios) assert.ok(ratio >= 3, `${word} (${theme}): contrast ${ratio.toFixed(2)}`);
  }
}

// ---------------------------------------------------------------- Computer: symbol, word on hover, click, keyboard
for (const c of CASES) await onlySymbol(row, c);
await twoSymbols(row);
// The word is a dark bubble with light text, as in the approved draft.
await mark(row('anna@example.test'), 'angemeldet').hover();
const bubble = await tip(row('anna@example.test')).locator('span').evaluate((e) => {
  const probe = document.body.appendChild(document.createElement('span'));
  const resolved = (value) => ((probe.style.color = value), getComputedStyle(probe).color);
  const result = [[getComputedStyle(e).backgroundColor, resolved('var(--ink)')], [getComputedStyle(e).color, resolved('var(--paper)')]];
  probe.remove();
  return result;
});
for (const [actual, expected] of bubble) assert.equal(actual, expected, 'bubble colour');
await page.mouse.move(0, 0);
await colours(row, 'light');
await colours(row, 'dark');
await page.emulateMedia({ colorScheme: 'light' });
for (const [email, word] of CASES) {
  await mark(row(email), word).hover();
  await tip(row(email)).getByText(word, { exact: true }).waitFor();
  const [symbol, text] = [await mark(row(email), word).locator('svg').boundingBox(), await tip(row(email)).boundingBox()];
  assert.ok(text.x >= symbol.x + symbol.width, `${word}: word not beside the symbol`);
  await page.mouse.move(0, 0);
  await tip(row(email)).waitFor({ state: 'hidden' });
}
const [anna, word] = CASES[0];
await mark(row(anna), word).click();
await page.mouse.move(0, 0);
await tip(row(anna)).waitFor();
await page.keyboard.press('Escape');
await tip(row(anna)).waitFor({ state: 'hidden' });
// Keyboard: from the address link the next tab stop is the status.
await row('ben@example.test').getByRole('link').focus();
await page.keyboard.press('Tab');
await tip(row('ben@example.test')).getByText('unbestätigt', { exact: true }).waitFor();
assert.equal(await page.evaluate(() => document.activeElement.getAttribute('aria-label')), 'Status: unbestätigt');
await page.keyboard.press('Escape');
await tip(row('ben@example.test')).waitFor({ state: 'hidden' });
await page.keyboard.press('Tab');
await page.keyboard.press('Shift+Tab');
await tip(row('ben@example.test')).waitFor();
await page.keyboard.press('Tab');
await tip(row('ben@example.test')).waitFor({ state: 'hidden' });

const shot = async (name, target = page) => {
  if (!IMAGES) return;
  await target.evaluate(() => document.fonts.ready);
  assert.ok(await target.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
  await target.screenshot({ path: `${IMAGES}/${name}.png`, animations: 'disabled' });
};
const themes = async (name, prepare = async () => {}) => {
  for (const theme of ['light', 'dark']) {
    await page.emulateMedia({ colorScheme: theme });
    await page.waitForFunction((dark) => document.documentElement.classList.contains('dark') === dark, theme === 'dark');
    await prepare();
    await shot(`${name}-${theme}`);
  }
  await page.emulateMedia({ colorScheme: 'light' });
};
await themes('list-desktop', () => mark(row('ben@example.test'), 'unbestätigt').hover());
await page.mouse.move(0, 0);
await page.setViewportSize({ width: 820, height: 1180 });
await themes('list-tablet', () => mark(row('ben@example.test'), 'unbestätigt').hover());
await page.mouse.move(0, 0);
await page.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Filter: the same symbols before the word
await page.getByRole('button', { name: 'Filter', exact: true }).click();
await page.getByRole('button', { name: 'Status', exact: true }).click();
const dialog = page.getByRole('dialog');
for (const [, , label, symbol] of CASES) {
  const option = dialog.locator('label').filter({ hasText: new RegExp(`^\\s*${label}\\s*$`) });
  await option.locator(`svg.lucide-${symbol}`).waitFor();
  assert.ok(await option.locator('svg').evaluate((e) => e.getBoundingClientRect().right <= e.closest('label').querySelector('[data-word]').getBoundingClientRect().left), `${label}: symbol not before the word`);
  await dialog.getByLabel(label, { exact: true }).waitFor();
}
await dialog.getByRole('button', { name: /Treffer anzeigen$/ }).waitFor();
// Images only of the finished dialog: counted and nothing loading.
await dialog.locator('button:enabled').filter({ hasText: /Treffer anzeigen$/ }).waitFor();
await dialog.locator('[data-testid="platzhalter"], [data-slot="skeleton"]').first().waitFor({ state: 'detached' });
await themes('filter-desktop');
await page.setViewportSize(PHONE);
await themes('filter-phone');
await page.setViewportSize(DESKTOP);
await page.keyboard.press('Escape');
await dialog.waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- Download still carries words
const [download] = await Promise.all([page.waitForEvent('download'), page.getByRole('button', { name: 'Als Tabelle herunterladen' }).click()]);
const csv = Buffer.concat(await (await download.createReadStream()).toArray()).toString('utf8');
const csvStatus = Object.fromEntries(csv.trim().split('\n').slice(1).map((line) => line.split(';').slice(0, 3)).map(([email, status, gone]) => [email, [status, gone]]));
assert.equal(Object.keys(csvStatus).length, CASES.length + 1);
for (const [email, [status, gone]] of Object.entries(csvStatus)) assert.match(`${status};${gone}`, /^[a-z]+;[a-z]+$/, `${email}: no words in the download`);

// ---------------------------------------------------------------- Page of one address: symbol and word
for (const [email, word, , symbol] of CASES) {
  await row(email).getByRole('link').click();
  const status = page.getByTestId('status-head');
  await status.getByText(word, { exact: true }).waitFor();
  await status.locator(`svg.lucide-${symbol}`).waitFor();
  if (email === 'ben@example.test') await themes('detail-desktop');
  await page.getByRole('link', { name: 'Alle Empfänger' }).click();
  await rows.first().waitFor();
}

await row(BOTH[0]).getByRole('link').click();
await page.getByTestId('status-head').getByText(BOTH[1], { exact: true }).waitFor();
await page.getByTestId('status-head').locator('svg.lucide-circle-minus').waitFor();
for (const [name, size] of [['detail-phone', PHONE], ['detail-tablet', { width: 820, height: 1180 }]]) {
  await page.setViewportSize(size);
  await themedShot(page, name);
}
await page.setViewportSize(DESKTOP);
await page.getByRole('link', { name: 'Alle Empfänger' }).click();
await rows.first().waitFor();

// ---------------------------------------------------------------- Phone: tap shows the word, the card still opens
const phone = await browser.newContext({ locale: 'de-DE', viewport: PHONE, hasTouch: true, isMobile: true, storageState: await page.context().storageState() });
const small = await phone.newPage();
small.setDefaultTimeout(6000);
small.on('pageerror', (e) => errors.push(e.message));
await small.goto(BASE + '/admin/recipients');
const phoneCard = (email) => small.locator('main ul li').filter({ hasText: email });
await phoneCard(anna).waitFor();
for (const c of CASES) await onlySymbol(phoneCard, c);
await twoSymbols(phoneCard);
await clearOfText(phoneCard);
for (const theme of ['light', 'dark']) {
  await small.emulateMedia({ colorScheme: theme });
  await small.waitForFunction((dark) => document.documentElement.classList.contains('dark') === dark, theme === 'dark');
  await mark(phoneCard('ben@example.test'), 'unbestätigt').tap();
  await tip(phoneCard('ben@example.test')).getByText('unbestätigt', { exact: true }).waitFor();
  assert.match(small.url(), /\/admin\/recipients$/, 'tapping the symbol must not open the address');
  await shot(`list-phone-${theme}`, small);
  // A tap elsewhere closes it again.
  await small.getByRole('heading', { name: 'Empfänger' }).tap();
  await tip(phoneCard('ben@example.test')).waitFor({ state: 'hidden' });
}
// Tap a second time: the word goes away.
await mark(phoneCard(anna), word).tap();
await tip(phoneCard(anna)).waitFor();
await mark(phoneCard(anna), word).tap();
await tip(phoneCard(anna)).waitFor({ state: 'hidden' });
// The rest of the card opens the address, also beside the address itself.
const box = await phoneCard(anna).boundingBox();
await small.touchscreen.tap(box.x + box.width - 20, box.y + box.height - 12);
await small.waitForURL(/\/admin\/recipients\/\d+$/);
await phone.close();

assert.deepEqual(errors, []);
await browser.close();
console.log('status icons: ok');
