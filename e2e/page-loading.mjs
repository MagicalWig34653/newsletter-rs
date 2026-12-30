// Browser E2E: no page of the administration stays in its loading state (card 360BE715). Started by scripts/e2e.sh (own
// instance; sets BASE, ADMIN_LINK). It checks for every page
//  - no answer, an answer cut off, an answer that is no JSON: after one silent repeat a plain message with
//    „Erneut versuchen“, which then loads the page,
//  - one bad answer: the silent repeat loads the page without a message,
//  - changing requests are never repeated,
//  - changing pages while loading: the page belongs to the address, and requests of the page left behind are given up.
// With PAGE_LOADING_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
import { chromium, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { createServer } from 'node:net';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, PAGE_LOADING_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };

const browser = await chromium.launch();
mailJa(browser);
const context = { locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP };
const ctx = await browser.newContext(context);
const p = await ctx.newPage();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post } = await verwaltungsApi(ctx, BASE);
const subject = 'Praxis geschlossen am Brückentag';
const draft = (await post('campaigns', { betreff: subject, text: 'Guten Tag,\n\nam Freitag ist die Praxis geschlossen.' })).id;
const storageState = await ctx.storageState();

/** A fresh, signed-in page that collects uncaught errors. */
async function signedIn(engine = browser) {
  const c = await engine.newContext({ ...context, storageState });
  const s = await c.newPage();
  s.failures = [];
  s.on('pageerror', (e) => s.failures.push(String(e)));
  return s;
}
const retry = (s) => s.getByRole('button', { name: 'Erneut versuchen' }).first();
const placeholder = (s) => s.getByTestId('platzhalter');
const api = (path) => new RegExp(`/admin/api/${path}(\\?|$)`);

// ---------------------------------------------------------------- Ways an answer can go wrong
// A server that promises more than it sends: the browser gets half of the JSON and then a closed connection.
const cutServer = createServer((socket) => {
  socket.on('error', () => {});
  socket.once('data', () =>
    socket.end(`HTTP/1.1 200 OK\r\ncontent-type: application/json\r\naccess-control-allow-origin: ${BASE}\r\naccess-control-allow-credentials: true\r\naccess-control-allow-headers: x-mandant\r\ncontent-length: 5000\r\n\r\n{"versaende":[{"id":1,"bet`),
  );
});
await new Promise((ready) => cutServer.listen(0, '127.0.0.1', ready));
const bad = {
  silent: () => {}, // never answered
  cut: (route) => route.continue({ url: `http://127.0.0.1:${cutServer.address().port}/` }),
  'no JSON': (route) => route.fulfill({ status: 200, contentType: 'text/html', body: '<html>Wartung</html>' }),
};
const MESSAGE = {
  silent: 'Der Server antwortet gerade nicht.',
  cut: 'Die Antwort des Servers kam nicht vollständig an.',
  'no JSON': 'Die Antwort des Servers kam nicht vollständig an.',
};
/** Longer than both attempts together (10 s each). */
const ENOUGH = 26_000;

/** Every page with the request it cannot do without. */
const PAGES = [
  ['/', 'overview'],
  ['/recipients', 'recipients'],
  ['/tags', 'tags'],
  ['/forms', 'ways'],
  ['/reader-mails', 'signup-mails'],
  ['/drafts', 'campaigns'],
  [`/drafts/${draft}`, `campaigns/${draft}`],
  ['/templates', 'templates'],
  ['/campaigns', 'campaigns'],
  ['/media', 'media'],
  ['/people', 'users'],
  ['/people/roles', 'roles'],
  ['/audit-log', 'audit-log'],
  ['/mail-servers', 'mail-servers'],
  ['/senders', 'senders'],
  ['/newsletter', 'customers'],
  ['/server', 'installation'],
  ['/settings', 'settings'],
  ['/domains-and-website', 'link-address/manage'],
  ['/account', 'account/sessions'],
];
/** What a page says of its own accord instead of the general sentence. */
const OWN_MESSAGE = {
  '/forms': 'Die Formulare konnten nicht geladen werden.',
  '/reader-mails': 'Die Mails und Seiten konnten nicht geladen werden.',
  '/media': 'Die Medien konnten nicht geladen werden.',
  '/tags': 'Die Tags konnten nicht geladen werden.',
};

/** Opens `path` while its request goes wrong each time: message, exactly two attempts, then „Erneut versuchen“ works. */
async function pageRecovers(path, request, kind) {
  const where = `${path} (${kind})`;
  const s = await signedIn();
  let attempts = 0;
  const go = (route) => {
    attempts++;
    return bad[kind](route);
  };
  await s.route(api(request), go);
  await s.goto(`${BASE}/admin${path}`);
  await retry(s).waitFor({ timeout: ENOUGH }).catch(() => assert.fail(`${where}: no message with „Erneut versuchen“, attempts: ${attempts}`));
  const text = await s.locator('main').innerText();
  assert.ok(text.includes(OWN_MESSAGE[path] ?? MESSAGE[kind]), `${where}: message missing in:\n${text}`);
  assert.equal(attempts, 2, `${where}: attempts`);
  await s.unroute(api(request), go);
  await retry(s).click();
  await retry(s).waitFor({ state: 'detached' });
  await placeholder(s).first().waitFor({ state: 'detached' });
  assert.deepEqual(s.failures, [], where);
  await s.context().close();
}

/** The same work for many cases, a few at a time. */
async function inParallel(cases, work, lanes = 5) {
  const waiting = [...cases];
  await Promise.all(Array.from({ length: lanes }, async () => {
    for (let next = waiting.shift(); next; next = waiting.shift()) await work(...next);
  }));
}

// Every page once without an answer; the other two on the pages Lino named (the rule is the same code for all).
await inParallel(
  [
    ...PAGES.map(([path, request]) => [path, request, 'silent']),
    ...['cut', 'no JSON'].flatMap((kind) => [['/drafts', 'campaigns', kind], ['/settings', 'settings', kind]]),
  ],
  pageRecovers,
);
console.log(`  ${PAGES.length} pages say so when no answer comes, and load on „Erneut versuchen“`);

// ---------------------------------------------------------------- One bad answer: repeated once, nobody notices
for (const kind of ['cut', 'no JSON']) {
  const s = await signedIn();
  let attempts = 0;
  await s.route(api('campaigns'), (route) => (++attempts === 1 ? bad[kind](route) : route.continue()));
  await s.goto(`${BASE}/admin/drafts`);
  await s.getByText(subject).waitFor();
  assert.equal(attempts, 2, `one bad answer (${kind})`);
  assert.equal(await s.getByRole('alert').count(), 0);
  await s.context().close();
}

// An error the server itself explains is shown at once: it did answer.
{
  const s = await signedIn();
  let attempts = 0;
  await s.route(api('campaigns'), (route) => (attempts++, route.fulfill({ status: 503, json: { fehler: 'stoerung' } })));
  await s.goto(`${BASE}/admin/drafts`);
  await retry(s).waitFor();
  assert.equal(attempts, 1, 'answered error repeated');
  await s.context().close();
}

// ---------------------------------------------------------------- Changing requests are never repeated
for (const kind of ['cut', 'no JSON']) {
  const s = await signedIn();
  let attempts = 0;
  await s.route(api('settings'), (route) => (route.request().method() === 'POST' ? (attempts++, bad['no JSON'](route)) : route.continue()));
  if (kind === 'cut') {
    await s.unrouteAll();
    await s.route(api('settings'), (route) => (route.request().method() === 'POST' ? (attempts++, route.abort()) : route.continue()));
  }
  await s.goto(`${BASE}/admin/settings`);
  await s.getByRole('button', { name: 'Speichern', exact: true }).first().click();
  const said = kind === 'cut' ? 'Keine Verbindung zum Server.' : 'prüfen, ob die Änderung gespeichert ist';
  await s.getByRole('alert').filter({ hasText: said }).waitFor();
  await s.waitForTimeout(500);
  assert.equal(attempts, 1, `changing request sent ${attempts} times (${kind})`);
  assert.equal(await s.getByText('Gespeichert.', { exact: true }).count(), 0, 'claims to have saved');
  await s.context().close();
}

// ---------------------------------------------------------------- Changing pages while loading
const click = (s, path) => s.evaluate((to) => document.querySelector(`nav[aria-label="Hauptnavigation"] a[href="/admin${to}"]`).click(), path);

// The page left behind gives its request up: a slow one must not hold up the pages after it.
{
  const s = await signedIn();
  const givenUp = [];
  s.on('requestfailed', (r) => givenUp.push(r.url().split('/admin/api/')[1]));
  await s.route(api('settings'), () => {});
  await s.goto(`${BASE}/admin/settings`);
  await placeholder(s).first().waitFor();
  await click(s, '/drafts');
  await s.getByText(subject).waitFor();
  assert.ok(givenUp.includes('settings'), `request of the page left behind still runs (given up: ${givenUp})`);
  await click(s, '/settings');
  await placeholder(s).first().waitFor();
  await s.unrouteAll();
  await click(s, '/drafts');
  await click(s, '/settings');
  await s.getByRole('button', { name: 'Speichern', exact: true }).first().waitFor();
  assert.deepEqual(s.failures, []);
  await s.context().close();
}

// There and straight back, also with the browser's own button: what stands there belongs to the address.
const HEADING = { '/drafts': 'Entwürfe', '/settings': 'Einstellungen', '/tags': 'Tags', '/campaigns': 'Versände' };
for (const engine of [browser, await webkit.launch()]) {
  const s = await signedIn(engine);
  await s.goto(`${BASE}/admin/drafts`);
  await s.getByText(subject).waitFor();
  const belongs = async (path, what) => {
    await s.waitForTimeout(700); // both changes are over
    assert.equal(new URL(s.url()).pathname, `/admin${path}`, what);
    assert.equal(await s.locator('main h1').innerText(), HEADING[path], `${what}: address and page differ`);
    await placeholder(s).first().waitFor({ state: 'detached' });
  };
  for (const other of ['/settings', '/tags', '/campaigns']) {
    await s.evaluate((to) => {
      for (const path of [to, '/drafts']) document.querySelector(`nav[aria-label="Hauptnavigation"] a[href="/admin${path}"]`).click();
    }, other);
    await belongs('/drafts', `drafts → ${other} → drafts`);
    await click(s, other);
    await s.evaluate(() => history.back());
    await belongs('/drafts', `${other}, then back`);
  }
  assert.deepEqual(s.failures, []);
  await s.context().close();
}
console.log('  pages and addresses belong together after quick changes');

// ---------------------------------------------------------------- Choosing a view while its page still loads
// Settings and „Personen & Rechte“ keep their page while the view changes: the page still needs its data then.
for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
  const s = await signedIn();
  await s.setViewportSize(viewport);
  let release;
  const held = new Promise((ready) => (release = ready));
  await s.route(api('settings'), async (route) => {
    await held;
    await route.continue().catch(() => {}); // given up in the meantime
  });
  await s.goto(`${BASE}/admin/settings`);
  await s.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: /^Branding/ }).click();
  await s.waitForURL('**/admin/settings/branding');
  await s.waitForTimeout(300);
  release();
  await s.locator('#logo-image').getByRole('button', { name: 'Bild wählen' }).waitFor({ timeout: 10_000 }).catch(() => assert.fail(`${device}: a category chosen while the settings load never shows its content`));
  assert.deepEqual(s.failures, []);
  await s.context().close();
}
console.log('  a view chosen while its page loads shows its content');

// ---------------------------------------------------------------- Images
if (IMAGES) {
  for (const [name, path, request] of [['drafts', '/drafts', 'campaigns'], ['settings', '/settings', 'settings']]) {
    const s = await signedIn();
    await s.route(api(request), bad.silent);
    await s.goto(`${BASE}/admin${path}`);
    await retry(s).waitFor({ timeout: ENOUGH });
    for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
      await s.setViewportSize(viewport);
      await s.waitForTimeout(300);
      assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(s, mode);
        await foto(s, `${IMAGES}/${name}-no-answer-${device}-${mode}.png`, { handy: device === 'phone' });
      }
    }
    await s.context().close();
  }
}
cutServer.close();
console.log('Page loading: green.');
process.exit(0);
