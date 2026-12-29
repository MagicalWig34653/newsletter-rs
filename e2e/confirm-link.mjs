// Browser E2E and measurement: the confirmation link confirms by itself (card 8C22F95F). Shows with an automated
// browser what the bot protection on the confirmation page stops and what it does not (docs/entscheidungen.md).
// Started by scripts/e2e.sh (sets BASE, MAILPIT_API). With CONFIRM_IMAGES=<dir> it also writes the images
// (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API, CONFIRM_IMAGES: IMAGES } = process.env;
assert.ok(BASE && MAILPIT_API, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const run = Date.now().toString(36);
// One sender address per signup, so that the limit per address and minute stays out of the way.
let sender = 0;
async function signupLink(name) {
  const email = `${name}-${run}@example.test`;
  const r = await fetch(`${BASE}/api/subscribe`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', 'x-forwarded-for': `203.0.113.${++sender}` },
    body: JSON.stringify({ email, einwilligung: true, quelle: 'e2e' }),
  });
  assert.equal(r.status, 200, await r.text());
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

const browser = await chromium.launch();
// What a person's browser says about itself: no `HeadlessChrome`, no `navigator.webdriver`.
const probe = await browser.newPage();
const PERSON_AGENT = (await probe.evaluate(() => navigator.userAgent)).replace('HeadlessChrome', 'Chrome');
await probe.close();
const hideWebdriver = () => Object.defineProperty(Navigator.prototype, 'webdriver', { get: () => false });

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

async function images(page, name, caption) {
  for (const [device, width, height] of [['desktop', 1280, 800], ['phone', 390, 844]]) {
    await page.setViewportSize({ width, height });
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await page.emulateMedia({ colorScheme: mode });
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone', caption: `Hier prüfen: ${caption}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize({ width: 1280, height: 800 });
}

const results = [];
const note = async (what, link) => {
  const state = (await confirmed(link)) ? 'confirmed' : 'not confirmed';
  results.push(`${what}: ${state}`);
  return state;
};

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
  const link = await signupLink(name);
  const page = await open(options);
  await page.goto(link.url);
  await button(page).waitFor();
  await page.waitForTimeout(4000);
  assert.equal(await note(what, link), 'not confirmed');
  if (name === 'headless') await images(page, 'button', 'Ersatz-Knopf, wenn die Sicherheitsprüfung den Browser nicht durchlässt');
  await page.context().close();
}

// 5. A person (here: a browser that disguises itself completely) is signed up by opening the link.
let used;
{
  const link = await signupLink('person');
  const page = await open();
  let release;
  await page.route('**/protection/v1/challenge', async (route) => {
    await new Promise((done) => (release = done));
    await route.continue();
  });
  await page.goto(link.url);
  await page.getByText('wird bestätigt').waitFor();
  assert.equal(await button(page).count(), 0, 'no button while the check runs');
  await images(page, 'checking', 'Kurzer Moment beim Öffnen: kein Knopf, die Prüfung läuft unsichtbar');
  while (!release) await page.waitForTimeout(50);
  release();
  await heading(page, 'Sie sind angemeldet');
  assert.equal(await note('automated browser disguised as a person (limit of the check)', link), 'confirmed');
  await images(page, 'confirmed', 'Link geöffnet, ohne Klick angemeldet');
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
  await images(page, 'already', 'Link ein zweites Mal geöffnet');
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
  await images(page, 'noscript', 'Ohne JavaScript: Knopf statt leerer Seite');
  await button(page).click();
  await heading(page, 'Sie sind angemeldet');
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

await browser.close();
console.log(`ok confirmation link:\n  ${results.join('\n  ')}`);
