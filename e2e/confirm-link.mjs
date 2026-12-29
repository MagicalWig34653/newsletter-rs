// Browser E2E and measurement: the confirmation link confirms by itself (card 8C22F95F). Shows with an automated
// browser what the bot protection on the confirmation page stops and what it does not (docs/entscheidungen.md).
// All cases run in Chromium, WebKit (Safari) and Firefox. Then the page on the customer's own website (PHP) and the
// way of a tag form up to the proof in the administration (card C4B59ABC).
// Started by scripts/e2e.sh (sets BASE, MAILPIT_API, PHP_PAGE, ADMIN_LINK). With CONFIRM_IMAGES=<dir> it also writes
// the images (desktop, tablet and phone, light and dark).
import { chromium, firefox, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { createServer } from 'node:http';
import { mkdirSync } from 'node:fs';
import { foto, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API, PHP_PAGE, ADMIN_LINK, CONFIRM_IMAGES: IMAGES } = process.env;
assert.ok(BASE && MAILPIT_API && PHP_PAGE && ADMIN_LINK, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const run = Date.now().toString(36);
// One sender address per signup, so that the limit per address and minute stays out of the way.
let sender = 0;
async function signupLink(name) {
  const email = `${name}-${sender + 1}-${run}@example.test`;
  const r = await fetch(`${BASE}/api/subscribe`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': `203.0.113.${++sender}` },
    body: JSON.stringify({ email, einwilligung: true, quelle: 'e2e' }),
  });
  assert.equal(r.status, 200, await r.text());
  return mailLink(email);
}
async function mailLink(email) {
  for (let i = 0; i < 100; i++) {
    const found = await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent(`to:${email}`)}`)).json();
    if (found.messages?.length) {
      const mail = await (await fetch(`${MAILPIT_API}/api/v1/message/${found.messages[0].ID}`)).json();
      const url = mail.Text.match(/https?:\/\/\S+\/confirm\?token=[\w-]+/)[0];
      return { url, token: new URL(url).searchParams.get('token') };
    }
    await new Promise((done) => setTimeout(done, 100));
  }
  throw Error(`no mail to ${email}`);
}
const confirmed = async ({ token }) => (await (await fetch(`${BASE}/api/confirm?token=${token}`)).json()).already === true;

let browser;
let PERSON_AGENT;
const hideWebdriver = () => Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false });

/** Starts an engine and reads what a person's browser says about itself there. */
async function launch(type) {
  browser = await type.launch();
  // No `HeadlessChrome`, no `navigator.webdriver`.
  const probe = await browser.newPage();
  PERSON_AGENT = (await probe.evaluate(() => navigator.userAgent)).replace('HeadlessChrome', 'Chrome');
  await probe.close();
}

async function open({ agent = true, hidden = true, ...options } = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 800 }, ...(agent && { userAgent: PERSON_AGENT }), ...options });
  if (hidden) await ctx.addInitScript(hideWebdriver);
  const page = await ctx.newPage();
  page.errors = [];
  page.on('pageerror', (e) => page.errors.push(String(e)));
  return page;
}
const heading = (page, text) => page.getByRole('heading', { level: 1, name: text, exact: true }).waitFor();
const button = (page) => page.getByRole('button', { name: 'Anmeldung bestätigen' });

/** Pictures of the waiting state take longer than the page's ten seconds of patience in some engines. */
const patient = (page) => page.addInitScript(() => {
  const set = window.setTimeout;
  window.setTimeout = (fn, ms, ...rest) => set(fn, ms === 10_000 ? 600_000 : ms, ...rest);
});

async function images(page, name, caption, focus) {
  for (const [device, width, height] of [['desktop', 1280, 800], ['tablet', 820, 1180], ['phone', 390, 844]]) {
    await page.setViewportSize({ width, height });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    // Every size wraps differently: what the caption names is brought into view again, and has to be in it.
    if (focus) {
      await focus.evaluate((element) => element.scrollIntoView({ block: 'center' }));
      const box = await focus.boundingBox();
      assert.ok(box && box.y >= 0 && box.y + box.height <= height, `${name}: the named line is out of view on ${device}`);
    }
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      // Reader pages and foreign websites follow the system alone; only the administration has its own theme class.
      if (name.startsWith('admin')) await setScreenshotColorScheme(page, mode);
      else await page.emulateMedia({ colorScheme: mode });
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone', caption: `Hier prüfen: ${caption}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize({ width: 1280, height: 800 });
}
/** The text screen readers are told about when it changes. */
const announced = (page, text) => page.getByRole('status').filter({ hasText: text }).waitFor();

/** Opens `url` with a check that never answers: what the person sees while it runs, with pictures. */
async function waiting(url, name, text, caption, also = async () => {}) {
  const page = await open();
  await patient(page);
  await page.route('**/protection/v1/challenge', () => {});
  await page.goto(url);
  await announced(page, text);
  assert.equal(await button(page).isVisible(), false, 'no button while the check runs');
  await also(page);
  await images(page, name, caption);
  await page.context().close();
}

const results = [];
const note = async (what, link) => {
  const state = (await confirmed(link)) ? 'confirmed' : 'not confirmed';
  results.push(`${what}: ${state}`);
  return state;
};

for (const [engine, type] of [['chromium', chromium], ['webkit', webkit], ['firefox', firefox]]) {
  await launch(type);
  const prefix = engine === 'chromium' ? '' : `${engine}-`;
  results.push(`--- ${engine}`);
  // 1. A scanner that only fetches the address and what the page would ask.
  {
    const link = await signupLink('fetch');
    for (let i = 0; i < 3; i++) {
      await fetch(link.url);
      await fetch(`${BASE}/api/confirm?token=${link.token}`);
    }
    assert.equal(await note('fetches the address, no JavaScript', link), 'not confirmed');
  }

  // 2. to 4. Automated browsers that do not disguise themselves get the button and confirm nobody.
  for (const [name, what, options] of [
    ['headless', 'headless Chromium as it is', { agent: false, hidden: false }],
    ['webdriver', 'browser driven by a program (navigator.webdriver), ordinary user agent', { hidden: false }],
    ['agent', 'headless user agent, navigator.webdriver hidden', { agent: false }],
  ]) {
    // Only Chromium's headless build says so in its user agent; elsewhere this case is simply a disguised browser.
    if (name === 'agent' && engine !== 'chromium') continue;
    const link = await signupLink(name);
    const page = await open(options);
    await page.goto(link.url);
    await button(page).waitFor();
    await page.waitForTimeout(4000);
    assert.equal(await note(what, link), 'not confirmed');
    await announced(page, 'mit dem Knopf');
    if (name === 'headless') await images(page, `${prefix}button`, 'Ersatz-Knopf, wenn die Sicherheitsprüfung den Browser nicht durchlässt');
    await page.context().close();
  }

  // 5. A person (here: a browser that disguises itself completely) is signed up by opening the link.
  let used;
  {
    const link = await signupLink('person');
    await waiting(link.url, `${prefix}checking`, 'wird bestätigt', 'Kurzer Moment beim Öffnen: kein Knopf, die Prüfung läuft unsichtbar');
    // Nothing intercepts this page: Playwright's WebKit cannot start the check's worker while requests are routed.
    const page = await open();
    await page.goto(link.url);
    await heading(page, 'Sie sind angemeldet');
    assert.equal(await note('automated browser disguised as a person (limit of the check)', link), 'confirmed');
    await images(page, `${prefix}confirmed`, 'Link geöffnet, ohne Klick angemeldet');
    assert.deepEqual(page.errors, []);
    used = link;
    await page.context().close();
  }

  // 6. Opening the link again, or reloading.
  {
    const page = await open();
    await page.goto(used.url);
    await heading(page, 'Sie sind schon angemeldet');
    await page.getByText('Sie müssen nichts weiter tun.').waitFor();
    await images(page, `${prefix}already`, 'Link ein zweites Mal geöffnet');
    await page.context().close();
  }

  // 7. Without JavaScript the button stays and works.
  {
    const link = await signupLink('noscript');
    const page = await open({ javaScriptEnabled: false, hidden: false });
    await page.goto(link.url);
    await button(page).waitFor();
    // Playwright's text search skips <noscript>, so the sender is read from the element.
    assert.match(await page.locator('main').textContent(), /Beispielpraxis/);
    assert.equal(await note('no JavaScript, page opened', link), 'not confirmed');
    await images(page, `${prefix}noscript`, 'Ohne JavaScript: Knopf statt leerer Seite');
    await button(page).click();
    await heading(page, 'Sie sind angemeldet');
    await images(page, `${prefix}noscript-done`, 'Antwort nach dem Knopf ohne JavaScript');
    assert.equal(await confirmed(link), true);
    await page.context().close();
  }

  // 8. The check cannot be reached: the button appears; pressing it works, for a program too.
  {
    const link = await signupLink('unreachable');
    const page = await open({ agent: false, hidden: false });
    await page.route('**/protection/api.js*', (route) => route.abort());
    await page.goto(link.url);
    await button(page).click();
    await heading(page, 'Sie sind angemeldet');
    assert.equal(await note('program that presses the button (limit: the button asks nothing)', link), 'confirmed');
    await page.context().close();
  }

  // 9. The script of the check never arrives (bad network): the button still comes, after the same patience.
  {
    const link = await signupLink('hanging');
    const page = await open();
    await page.route('**/protection/api.js*', () => {});
    await page.goto(link.url, { waitUntil: 'commit' });
    await button(page).waitFor({ timeout: 20000 });
    await announced(page, 'mit dem Knopf');
    assert.equal(await note('the check never loads', link), 'not confirmed');
    await page.context().close();
  }

  // 10. A link that does not exist.
  {
    const page = await open();
    await page.goto(`${BASE}/confirm?token=does-not-exist`);
    await heading(page, 'Dieser Link ist nicht mehr gültig');
    await images(page, `${prefix}invalid`, 'Ungültiger Link: Grund und nächster Schritt');
    await page.context().close();
  }

  // 11. The page on the customer's own website (PHP): the same check, the same button.
  {
    const at = (link) => `${PHP_PAGE}?action=confirm&token=${link.token}`;
    const link = await signupLink('website');
    await waiting(at(link), `${prefix}website-checking`, 'wird bestätigt', 'Seite auf der eigenen Website während der Prüfung', async (page) => {
      assert.equal(await page.getByText('Bitte bestätigen Sie').count(), 0, 'nothing asks for what cannot be done');
    });
    const page = await open();
    await page.goto(at(link));
    await heading(page, 'Vielen Dank');
    await images(page, `${prefix}website-confirmed`, 'Seite auf der eigenen Website: ohne Klick angemeldet');
    assert.equal(await confirmed(link), true);
    await page.goto(at(link));
    await heading(page, 'Sie sind schon angemeldet');
    await page.context().close();

    const other = await signupLink('website-blocked');
    const blocked = await open();
    await blocked.route('**/protection/api.js*', (route) => route.abort());
    await blocked.goto(at(other));
    await button(blocked).waitFor();
    await announced(blocked, 'Bitte bestätigen Sie');
    await images(blocked, `${prefix}website-button`, 'Seite auf der eigenen Website: Ersatz-Knopf');
    await button(blocked).click();
    await heading(blocked, 'Vielen Dank');
    await blocked.context().close();
  }

  // 12. An entry for a tag from a mail sent before tag forms signed up for the newsletter: the same page. The link
  // cannot be made any more, so the server's two answers are played here (the real ones: tests/tags.rs).
  {
    const link = await signupLink('entry');
    const real = await (await fetch(`${BASE}/api/confirm?token=${link.token}`)).json();
    const page = await open();
    await page.route('**/api/preregistration/confirm*', (route) => route.fulfill({ json: { ok: true, tag: 'Kurs', check: real.check } }));
    await patient(page);
    let release;
    await page.route('**/protection/v1/challenge', async (route) => {
      await new Promise((done) => (release = done));
      await route.abort();
    });
    await page.goto(`${BASE}/preregistration/confirm?token=old`);
    await announced(page, 'Ihr Eintrag wird bestätigt');
    await images(page, `${prefix}entry-checking`, 'Bestätigung eines Tag-Eintrags während der Prüfung');
    while (!release) await page.waitForTimeout(50);
    release();
    await page.getByRole('button', { name: 'Bestätigen' }).waitFor();
    await announced(page, 'Bitte bestätigen Sie Ihren Eintrag');
    await images(page, `${prefix}entry-button`, 'Bestätigung eines Tag-Eintrags: Ersatz-Knopf');
    await page.context().close();
  }
  await browser.close();
}

// The way of a tag form (card C4B59ABC): the form on a foreign website, the link in the mail, the proof and the list
// of forms in the administration.
{
  await launch(chromium);
  const admin = await open();
  await passkeyEinrichten(admin, ADMIN_LINK);
  await admin.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await admin.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
  const api = await verwaltungsApi(admin.context(), BASE);
  await api.post('tags', { name: 'Shop-Eröffnung' });
  const tag = (await api.get('tags')).find((t) => t.name === 'Shop-Eröffnung');
  await api.post('ways', { name: 'Shop', tag_id: tag.id, integration: 'domain', bot_protection: 'none', publish: true });
  const snippet = (await api.get('ways'))[0].snippet;
  const site = createServer((_, res) => {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' });
    res.end(`<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><title>Shop</title></head><body style="font-family:sans-serif"><h1>Shop-Eröffnung: Wir sagen Bescheid</h1>${snippet}</body></html>`);
  });
  await new Promise((done) => site.listen(0, '127.0.0.1', done));
  const email = `shop-${run}@example.test`;
  const form = await open();
  await form.goto(`http://localhost:${site.address().port}/`);
  await form.getByText('Ja, ich möchte den Newsletter erhalten.').waitFor();
  await form.locator('.nl-email').fill(email);
  await form.locator('input[name=consent]').check();
  await images(form, 'tag-form', 'Tag-Formular: Der Satz am Häkchen nennt den Newsletter');
  await form.locator('.nl-submit').click();
  await form.locator('.nl-status').filter({ hasText: 'Postfach' }).waitFor();
  await images(form, 'tag-sent', 'Tag-Formular nach dem Absenden: Hinweis auf das Postfach');
  const link = await mailLink(email);
  await form.goto(link.url);
  await heading(form, 'Sie sind angemeldet');
  await images(form, 'tag-confirmed', 'Link aus der Mail des Tag-Formulars: ohne Klick angemeldet');
  site.close();

  const list = await api.get('recipients');
  const person = list.empfaenger.find((e) => e.email === email);
  await admin.goto(`${BASE}/admin/recipients/${person.id}`);
  const proof = admin.getByText(/bestätigt.*nach Sicherheitsprüfung/).filter({ visible: true }).first();
  await images(admin, 'admin-proof', 'Nachweis beim Empfänger: „nach Sicherheitsprüfung“ und der Satz mit dem Newsletter', proof);
  await admin.goto(`${BASE}/admin/forms`);
  await admin.getByRole('listitem').filter({ hasText: 'Meldet zum Newsletter an und setzt den Tag' }).waitFor();
  await images(admin, 'admin-forms', 'Formularliste: Ein Tag-Formular meldet zum Newsletter an und setzt den Tag');
  await admin.getByRole('button', { name: 'Neues Formular' }).click();
  const dialog = admin.getByRole('dialog');
  await dialog.getByLabel('Tag', { exact: true }).selectOption({ label: 'Shop-Eröffnung' });
  await dialog.getByText('Wer sich einträgt, wird zum Newsletter angemeldet und bekommt diesen Tag.').waitFor();
  await images(admin, 'admin-form-tag', 'Neues Formular mit Tag: Der Hinweis nennt die Newsletter-Anmeldung');
  await browser.close();
}

console.log(`ok confirmation link:\n  ${results.join('\n  ')}`);
