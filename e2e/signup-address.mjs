// Browser E2E: the address of the signup page (card 088F4FEA): chosen when creating a newsletter, changed under
// "Bearbeiten", former ones kept, and the page reached on the newsletter's own domain. Started by scripts/e2e.sh
// (own instance; sets BASE, ADMIN_LINK). With ADDRESS_IMAGES=<dir> it also writes the images (390 px and desktop,
// light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, ADDRESS_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const HOST = 'news.beispielverein.example.test';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await ctx.newPage();
// 4xx are produced on purpose (refused addresses).
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true });
const address = () => dialog().getByLabel('Kurzname in der Adresse');
const save = () => button('Speichern', dialog()).click();
const open = (name) => button(`${name} bearbeiten`).click();
const shows = (text) => p.getByText(text).first().waitFor();

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name, check, page = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const box = page.getByRole('dialog');
    const isOpen = (await box.count()) > 0;
    // The dialog animates to its new width; measure only once it has settled.
    if (isOpen) await box.evaluate(async (d) => {
      await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
      await Promise.all(d.getAnimations({ subtree: true }).map((animation) => animation.finished));
    });
    if (isOpen) assert.ok(await box.evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (isOpen) {
      const cutOff = await box.evaluate((d) => {
        const edge = d.getBoundingClientRect().right;
        return [...d.querySelectorAll('p, span, input, button')].filter((e) => e.getBoundingClientRect().right > edge + 1).length;
      });
      assert.equal(cutOff, 0, `${name}: dialog content is cut off on ${device}`);
    }
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      // The public signup page has no theme class to wait for.
      if (page === p) await setScreenshotColorScheme(page, mode);
      else await page.emulateMedia({ colorScheme: mode });
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !isOpen, handy: device === 'phone', caption: `Hier prüfen: ${check}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await button('Weiter zur Verwaltung').click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post } = await verwaltungsApi(ctx, BASE);
await p.goto(`${BASE}/admin/newsletter`);

// ---------------------------------------------------------------- New: the address follows the name until typed
await button('Neuer Newsletter').click();
await dialog().getByLabel('Name', { exact: true }).fill('Beispielverein Süd');
assert.equal(await address().inputValue(), 'beispielverein-sued');
await shows('Vorschlag für die Anmeldeseite');
await images('new', 'Der Kurzname wird aus dem Namen vorgeschlagen, darunter die ganze Adresse.');
await address().fill('verein-sued');
await shows(`${BASE}/c/verein-sued/subscribe`);
await button('Anlegen', dialog()).click();
await shows('Beispielverein Süd ist angelegt');
await shows(`Anmeldeseite: ${BASE}/c/verein-sued/subscribe`);
await p.getByRole('link', { name: `${BASE}/c/verein-sued/subscribe` }).waitFor();

// ---------------------------------------------------------------- The first newsletter has no addition
const rows = await (await ctx.request.get(`${BASE}/admin/api/customers`)).json();
const first = rows.mandanten.find((m) => m.first);
await open(first.name);
assert.equal(await address().count(), 0, 'address field at the first newsletter');
await shows('Der erste Newsletter nutzt die Hauptadresse ohne Zusatz');
await dialog().getByText('Eine eigene Domain wie').waitFor();
await images('first', 'Der erste Newsletter hat kein Kurznamen-Feld; unten steht der Weg zur eigenen Domain.');
await button('Abbrechen', dialog()).click();

// ---------------------------------------------------------------- Refused: the message is at the field
await open('Beispielverein Süd');
await address().fill('Verein Süd');
await save();
await shows('Nur kleine Buchstaben, Ziffern und Bindestriche.');
assert.equal(await p.getByText('Kleine Buchstaben, Ziffern und Bindestriche.', { exact: true }).count(), 0, 'hint repeats the error');
await images('invalid', 'Die Meldung steht am Feld „Kurzname“, gespeichert wird nichts.');
await address().fill('');
await save();
await shows('Bitte einen Kurznamen eingeben.');
await images('empty', 'Meldung bei leerem Feld.');
await post('customers', { name: 'Zweite Praxis' });
await address().fill('zweite-praxis');
await save();
await shows('Diese Adresse ist schon vergeben.');
assert.equal(await p.getByText('Die bisherige Adresse führt weiter hierher.').count(), 0, 'no promise next to an error');
await images('taken', 'Die Adresse eines anderen Newsletters wird abgelehnt.');

// ---------------------------------------------------------------- Changed, and the former one stays
await address().fill('verein-am-weiher');
await shows('Die bisherige Adresse führt weiter hierher.');
await images('change', 'Vor dem Speichern: neue Adresse und der Satz, dass die alte weiter gilt.');
await save();
await shows(`Gespeichert. Die Anmeldeseite von Beispielverein Süd hat jetzt die Adresse ${BASE}/c/verein-am-weiher/subscribe.`);
await images('saved', 'Die Meldung oben und die Zeile in der Liste nennen dieselbe neue Adresse.');
await open('Beispielverein Süd');
await dialog().getByText(`${BASE}/c/verein-sued/subscribe`).waitFor();
await dialog().getByText('wechseln Sie zuerst zu „Beispielverein Süd“').waitFor();
await images('former', 'Die früheren Adressen stehen zum Nachlesen da.');
await button('Abbrechen', dialog()).click();
const reader = await ctx.newPage();
await reader.goto(`${BASE}/c/verein-sued/subscribe`);
await reader.waitForURL(`${BASE}/c/verein-am-weiher/subscribe`);

// ---------------------------------------------------------------- Own domain: the page is reached there
const id = (await (await ctx.request.get(`${BASE}/admin/api/customers`)).json()).mandanten.find((m) => m.name === 'Beispielverein Süd').id;
const { mail_servers: servers } = await (await ctx.request.get(`${BASE}/admin/api/senders`)).json();
const sender = await post('senders', { name: 'Beispielverein Süd', address: 'post@beispielverein.example.test', mail_server: servers[0].id });
await post('senders/assignment', { sender: sender.id }, { 'X-Mandant': String(id) });
await post('link-address', { mode: 'subdomain', host: HOST }, { 'X-Mandant': String(id) });
await p.reload();
await p.getByRole('link', { name: `https://${HOST}/subscribe` }).waitFor();
await open('Beispielverein Süd');
await shows('Dieser Newsletter hat eine eigene Domain');
await address().fill('verein-sued');
await shows('Die bisherige Adresse auf dem Newsletter-System führt weiter hierher.');
await images('own-domain', 'Oben die eigene Domain, sie gilt; der Kurzname wirkt nur auf der Adresse des Systems.');
await save();
await shows(`Die Anmeldeseite von Beispielverein Süd bleibt https://${HOST}/subscribe.`);
await images('own-domain-saved', 'Die eigene Domain bleibt nach dem Speichern unverändert.');

const FIRST_HOST = 'brief.beispielpraxis.example.test';
await post('link-address', { mode: 'subdomain', host: FIRST_HOST }, { 'X-Mandant': String(first.id) });
await p.reload();
await open(first.name);
await shows(`Der erste Newsletter hat eine eigene Domain. Seine Anmeldeseite: https://${FIRST_HOST}/subscribe`);
assert.equal(await p.getByText('nutzt die Hauptadresse').count(), 0, 'own domain called the main address');
const wordBreak = await p.getByText('Der erste Newsletter hat eine eigene Domain').evaluate((e) => getComputedStyle(e).wordBreak);
assert.equal(wordBreak, 'normal', 'the sentence about the own domain is split inside words');
await images('first-own-domain', 'Der erste Newsletter mit eigener Domain: die Adresse heißt auch so.');
await button('Abbrechen', dialog()).click();

// A browser that resolves the own domain to this instance, as DNS does in production.
const port = new URL(BASE).port;
const own = await chromium.launch({ args: [`--host-resolver-rules=MAP ${HOST} 127.0.0.1:${port}`] });
const visitor = await (await own.newContext({ locale: 'de-DE', viewport: DESKTOP })).newPage();
visitor.on('pageerror', (e) => errors.push(String(e)));
const answer = await visitor.goto(`http://${HOST}/subscribe`);
assert.equal(answer.status(), 200);
await visitor.locator('input[type=email]').waitFor();
await visitor.getByText('Beispielverein Süd', { exact: true }).waitFor();
assert.equal(new URL(visitor.url()).host, HOST);
await images('own-domain-page', `Die Anmeldeseite, aufgerufen unter ${HOST}/subscribe (eigene Domain).`, visitor);
await own.close();

// ---------------------------------------------------------------- A page on the website (answer adjusted here)
await p.route('**/admin/api/customers', async (route) => {
  if (route.request().method() !== 'GET') return route.continue();
  const response = await route.fetch();
  const body = await response.json();
  for (const m of body.mandanten) if (m.id === id) Object.assign(m, { link_mode: 'website', anmeldeseite: `${BASE}/c/${m.kennung}/subscribe` });
  await route.fulfill({ response, json: body });
});
await p.reload();
await open('Beispielverein Süd');
await shows('Links in E-Mails führen auf die Seite auf der Website.');
await images('website', 'Bei einer Seite auf der eigenen Website: Hinweis, dass E-Mail-Links dorthin führen.');

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E signup address green.');
