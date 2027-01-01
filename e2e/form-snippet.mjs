// Browser E2E: the embed code of a form on a website (card 83A29B69). A visitor sees the link to the privacy page under
// the consent and, whatever goes wrong, exactly one German message under the button and no bubble of the browser; the
// administrator sets the privacy address per form. Runs the real embed code in both variants (HTML on a page of its
// own origin, PHP through the SDK), without check, with Turnstile (a stand-in for Cloudflare's script) and with the
// signup protection. The newsletter's own signup page behaves the same. Started by scripts/e2e.sh (own instance with
// a website key and a stand-in for Turnstile's server check on TURNSTILE_PORT; sets BASE, ADMIN_LINK). With FORM_IMAGES=<dir> it also writes the images.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { statusPictures } from './status-appearance.mjs';
import { execFileSync, spawn } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createServer as createHttpServer, request as httpRequest } from 'node:http';
import { createServer as createHttpsServer } from 'node:https';
import { createServer as createNetServer } from 'node:net';
import { tmpdir } from 'node:os';
import { join, resolve } from 'node:path';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, warte } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, NEWSLETTER_BIN, MCP_DATABASE_URL, MCP_KEY, WEBSITE_KEY, TURNSTILE_PORT, FORM_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && NEWSLETTER_BIN && MCP_DATABASE_URL && MCP_KEY && WEBSITE_KEY && TURNSTILE_PORT, 'environment incomplete');
const siteverify = createHttpServer((_, res) => res.writeHead(200, { 'content-type': 'application/json' }).end('{"success":true}'));
await new Promise((done) => siteverify.listen(Number(TURNSTILE_PORT), '127.0.0.1', done));

/** One tool call of the assistant (`newsletter mcp` on the same database as the running program). */
function assistant(name, args) {
  const call = (id, method, params) => JSON.stringify({ jsonrpc: '2.0', ...(id && { id }), method, params });
  const out = execFileSync(NEWSLETTER_BIN, ['mcp'], {
    encoding: 'utf8',
    env: { PATH: process.env.PATH, DATABASE_URL: MCP_DATABASE_URL, NEWSLETTER_ENCRYPTION_KEY: MCP_KEY,
      NEWSLETTER_MAILSERVER_INTERN: 'an', NEWSLETTER_PUBLIC_URL: BASE },
    input: [call(1, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'e2e', version: '1' } }),
      call(0, 'notifications/initialized', {}), call(2, 'tools/call', { name, arguments: args })].join('\n') + '\n',
  });
  const answer = out.trim().split('\n').map((l) => JSON.parse(l)).find((a) => a.id === 2).result;
  assert.ok(!answer.isError, answer.content[0].text);
  return answer;
}

const EMPTY = 'Bitte geben Sie Ihre E-Mail-Adresse ein.';
const WRONG = 'Bitte prüfen Sie Ihre E-Mail-Adresse.';
const UNCHECKED = 'Bitte setzen Sie das Häkchen.';
const RETRY = 'Das hat nicht geklappt. Bitte versuchen Sie es später noch einmal.';
const CONSENT = 'Ja, ich möchte den Newsletter erhalten. Ich kann mich jederzeit abmelden.';
const NEWSLETTER_PRIVACY = 'https://www.example.test/datenschutz';
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

assistant('tag_speichern', { name: 'Veranstaltungen' });
const form = (name, integration, turnstile) => assistant('optin_way_save', {
  name, tag: 'Veranstaltungen', integration, publish: true,
  ...(turnstile && { turnstile: true, turnstile_site_key: '0x4AAAA-beispiel', turnstile_secret_key: 'turnstile-geheim' }),
});
for (const integration of ['domain', 'php']) {
  form(`${integration} plain`, integration, false);
  form(`${integration} turnstile`, integration, true);
}
/** The current embed code of a form, as the assistant reads it. */
const snippet = (name) => {
  const way = assistant('optin_ways', {}).structuredContent.ways.find((w) => w.name === name);
  assert.ok(way, name);
  return way.snippet;
};

// ---------------------------------------------------------------- The website: its own origin, HTML pages and PHP
const site = mkdtempSync(join(tmpdir(), 'newsletter-rs-form-site-'));
mkdirSync(join(site, 'public'));
symlinkSync(resolve('sdk/php'), join(site, 'newsletter-sdk'));
execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes',
  '-keyout', join(site, 'key.pem'), '-out', join(site, 'cert.pem'), '-days', '1', '-subj', '/CN=www.example.test'], { stdio: 'ignore' });
const freePort = () => new Promise((done) => {
  const s = createNetServer().listen(0, '127.0.0.1', () => { const { port } = s.address(); s.close(() => done(port)); });
});
const phpPort = await freePort();
const php = spawn('php', ['-S', `127.0.0.1:${phpPort}`, '-t', join(site, 'public')],
  { env: { PATH: process.env.PATH, NEWSLETTER_WEBSITE_KEY: WEBSITE_KEY }, stdio: 'ignore' });
process.on('exit', () => php.kill());
for (let i = 0; ; i++) {
  assert.ok(i < 100, 'php does not start');
  if (await fetch(`http://127.0.0.1:${phpPort}/`).then(() => true, () => false)) break;
  await warte(100);
}

// A plain website around the embed code: enough style to look like a page, none that hides a mistake of the form.
const STYLE = `<style>:root{color-scheme:light dark}body{font:17px/1.5 system-ui,sans-serif;margin:0;padding:24px;max-width:34rem}
.nl-form{display:flex;flex-direction:column;gap:12px}.nl-email,.nl-submit{font:inherit;padding:10px 14px}
.nl-email[aria-invalid=true]{outline:2px solid #c0262d}@media (prefers-color-scheme:dark){.nl-email::placeholder{color:#b4b4b4}}.nl-status[role=alert]{color:#c0262d;font-weight:600}</style>`;
const pages = {}; // path -> HTML, filled per case
const headers = {}; // path -> extra response headers of the website
const server = createHttpsServer({ key: readFileSync(join(site, 'key.pem')), cert: readFileSync(join(site, 'cert.pem')) }, (req, res) => {
  const path = new URL(req.url, 'https://www.example.test').pathname;
  if (path.endsWith('.php')) {
    const forward = httpRequest({ host: '127.0.0.1', port: phpPort, path, method: req.method, headers: req.headers }, (answer) => {
      res.writeHead(answer.statusCode, answer.headers);
      answer.pipe(res);
    });
    req.pipe(forward);
    return;
  }
  const type = path.endsWith('.css') ? 'text/css' : 'text/html; charset=utf-8';
  res.writeHead(path in pages ? 200 : 404, { 'content-type': type, ...headers[path] }).end(pages[path] ?? '');
});
await new Promise((done) => server.listen(0, '127.0.0.1', done));
const SITE = `https://www.example.test:${server.address().port}`;

/** Puts the embed code of the form on the website and returns its address. */
function install(name, integration, change = (code) => code) {
  const code = change(snippet(name));
  const path = `/${name.replaceAll(' ', '-')}${integration === 'php' ? '.php' : ''}`;
  if (integration === 'php') {
    writeFileSync(join(site, 'public', path), code.replace('</head>', `${STYLE}</head>`));
  } else {
    pages[path] = `<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Veranstaltungen</title>${STYLE}</head><body><h1>Veranstaltungen der Beispielpraxis</h1><p>Wir sagen Ihnen Bescheid, wenn es neue Termine gibt.</p>
${code}
<p style="margin-top:2rem"><a href="#datenschutz_text">Zum Datenschutz</a></p>
<section id="datenschutz_text" style="margin-top:60rem"><h2>Datenschutzerklärung</h2><p>Beispieltext.</p></section></body></html>`;
  }
  return `${SITE}${path}`;
}

const browser = await chromium.launch({ args: ['--host-resolver-rules=MAP www.example.test 127.0.0.1'] });
mailJa(browser);
const errors = [];
let person = 0;
async function newPage({ turnstileScript = 'works' } = {}) {
  // Each page is another visitor behind the proxy: the signup throttle counts per address.
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP, ignoreHTTPSErrors: true,
    extraHTTPHeaders: { 'x-forwarded-for': `203.0.113.${++person}` } });
  // Never a request to Cloudflare: a stand-in that answers at once, or a script that cannot be loaded.
  await ctx.route('https://challenges.cloudflare.com/**', (route) => turnstileScript === 'works'
    ? route.fulfill({ contentType: 'text/javascript',
      // Like Cloudflare's widget it puts its answer into a field of the form.
      body: `window.turnstile??={render(box,o){box.insertAdjacentHTML('beforeend','<input type="hidden" name="cf-turnstile-response" value="passed">');setTimeout(()=>o.callback('passed'),50);return 1},reset(){}};` })
    : route.abort());
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  return page;
}

/** Exactly one message is visible in the form, it says `text`, stands under the button and no browser bubble can show. */
async function oneMessage(page, text, where) {
  const line = page.locator('.nl-status');
  await line.filter({ hasText: text }).waitFor({ timeout: 40000 });
  const seen = await page.evaluate(() => {
    const form = document.querySelector('form.nl-form');
    // Copies for screen readers are 1 px wide: a person does not see them.
    const visible = (e) => { for (let n = e; n; n = n.parentElement) if (n.getBoundingClientRect().width <= 1) return false; return true; };
    return {
      messages: [...form.querySelectorAll('[role=alert], [role=status], .nl-status, .torwache-status')]
        .filter((e) => e.textContent.trim() && visible(e)).map((e) => e.textContent.trim()),
      under: form.querySelector('.nl-status').getBoundingClientRect().top >= form.querySelector('.nl-submit').getBoundingClientRect().bottom - 1,
      noValidate: form.noValidate,
    };
  });
  assert.equal(seen.messages.length, 1, `${where}: one message, saw ${JSON.stringify(seen.messages)}`);
  assert.ok(seen.messages[0].includes(text), `${where}: ${seen.messages[0]}`);
  assert.ok(seen.under, `${where}: the message is under the button`);
  assert.ok(seen.noValidate, `${where}: the browser shows no bubble of its own`);
  assert.equal(await line.getAttribute('role'), 'alert', where);
}

/** The field a message is about: focused, marked and described by the message line. */
async function marked(page, field, where) {
  const state = await page.evaluate((field) => {
    const el = document.querySelector(`form.nl-form [name=${field}]`);
    return { focused: document.activeElement === el, invalid: el.getAttribute('aria-invalid'),
      described: el.getAttribute('aria-describedby') === document.querySelector('.nl-status').id && !!el.getAttribute('aria-describedby') };
  }, field);
  assert.deepEqual(state, { focused: true, invalid: 'true', described: true }, `${where}: ${field}`);
}

const send = (page) => page.getByRole('button', { name: 'Eintragen' }).click();
const email = (page) => page.getByLabel('E-Mail-Adresse');
const box = (page) => page.locator('form.nl-form [name=consent]');
const cleared = async (page, where) => {
  await page.waitForFunction(() => !document.querySelector('.nl-status').textContent.trim(), null, { timeout: 3000 });
  assert.equal(await page.locator('form.nl-form [aria-invalid]').count(), 0, `${where}: no field stays marked`);
};

/** The three mistakes of an entry: one message each, on the first wrong field, gone once it is put right. */
async function inputMistakes(page, where) {
  await send(page);
  await oneMessage(page, EMPTY, `${where}, empty`);
  await marked(page, 'email', `${where}, empty`);
  await email(page).pressSequentially('besuch@example.test');
  await cleared(page, `${where}, empty corrected`);
  await email(page).fill('keine-adresse');
  await send(page);
  await oneMessage(page, WRONG, `${where}, wrong address`);
  await marked(page, 'email', `${where}, wrong address`);
  await email(page).fill(`besuch@example.test`);
  await cleared(page, `${where}, address corrected`);
  await send(page);
  await oneMessage(page, UNCHECKED, `${where}, no consent`);
  await marked(page, 'consent', `${where}, no consent`);
  await box(page).check();
  await cleared(page, `${where}, consent given`);
}

/** Fills the form correctly with a fresh address. */
let visitor = 0;
async function fill(page) {
  await email(page).fill(`besuch${++visitor}@example.test`);
  await box(page).check();
}

// ---------------------------------------------------------------- HTML code, without check and with Turnstile
for (const name of ['domain plain', 'domain turnstile']) {
  const page = await newPage();
  await page.goto(install(name, 'domain'));
  assert.equal(await page.locator('.nl-privacy').count(), 0, 'no address yet, no link');
  await inputMistakes(page, name);
  // The server says no: its message, in the same line.
  await page.route('**/api/ways/*', (route) => route.fulfill({ status: 500, headers: { 'access-control-allow-origin': '*' },
    contentType: 'application/json', body: JSON.stringify({ message: 'Das Formular ist gerade nicht erreichbar.' }) }), { times: 1 });
  await send(page);
  await oneMessage(page, 'Das Formular ist gerade nicht erreichbar.', `${name}, server error`);
  // An input mistake takes its place, never a second message.
  await email(page).fill('');
  await send(page);
  await oneMessage(page, EMPTY, `${name}, empty after a server error`);
  await fill(page);
  await page.route('**/api/ways/*', (route) => route.abort(), { times: 1 });
  await send(page);
  await oneMessage(page, RETRY, `${name}, network away`);
  await page.context().close();
}

// ---------------------------------------------------------------- The check's script cannot be loaded: told at once
{
  const page = await newPage({ turnstileScript: 'fails' });
  await page.goto(install('domain turnstile', 'domain'));
  const failed = page.waitForEvent('requestfailed');
  await email(page).click(); // the first use starts the check; its script fails
  await failed;
  await fill(page);
  await page.route('**/api/ways/*', (route) => route.abort());
  const before = Date.now();
  await send(page);
  await oneMessage(page, RETRY, 'script of the check missing');
  assert.ok(Date.now() - before < 4000, `told after ${Date.now() - before} ms, not after the polling of 10 s`);
  await page.context().close();
}

// ---------------------------------------------------------------- PHP library, without check and with Turnstile
for (const name of ['php plain', 'php turnstile']) {
  const page = await newPage();
  await page.goto(install(name, 'php'));
  assert.equal(await page.locator('.nl-privacy').count(), 0);
  await inputMistakes(page, name);
  // The server says no (the browser takes `a@b`, the newsletter does not): the message of the website's server.
  await email(page).fill('a@b');
  await send(page);
  await page.waitForLoadState('load');
  const line = page.locator('.nl-status[role=alert]');
  await line.waitFor();
  const answer = (await line.textContent()).trim();
  await oneMessage(page, answer, `${name}, server error`);
  // The page loads again with what was typed; only an emptied field is an input mistake.
  assert.equal(await email(page).inputValue(), 'a@b', `${name}: the address stays after a refusal`);
  await email(page).fill('');
  await send(page);
  await oneMessage(page, EMPTY, `${name}, the input mistake replaces the server's message`);
  // The website's server cannot reach the newsletter.
  await page.goto(install(name, 'php', (code) => code.replace(`forWebsite('${BASE}'`, "forWebsite('http://127.0.0.1:1'")));
  await fill(page);
  await send(page);
  await oneMessage(page, RETRY, `${name}, network away`);
  // And the real way through.
  await page.goto(install(name, 'php'));
  await fill(page);
  await send(page);
  await page.getByRole('status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 30000 });
  await page.context().close();
}

// ---------------------------------------------------------------- The privacy link: newsletter's address, then the form's
const admin = await newPage();
await passkeyEinrichten(admin, ADMIN_LINK);
await admin.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await admin.locator('h1').filter({ hasText: 'Übersicht' }).first().waitFor();

async function images(page, name, at, caption, publicPage = false) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      if (publicPage) await page.emulateMedia({ colorScheme: mode, reducedMotion: 'reduce' });
      else await setScreenshotColorScheme(page, mode);
      if (at) await at.evaluate((e) => e.scrollIntoView({ block: 'start' }));
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone', caption });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

// Without any address the list and the code say so.
await admin.goto(`${BASE}/admin/forms`);
const row = admin.getByRole('listitem').filter({ hasText: 'domain plain' });
await row.getByText('ohne Datenschutz-Link').waitFor();
await statusPictures(admin, 'formulare-liste', 'Die Formularliste zeigt, ob ein Formular schon freigegeben ist.', row);
await images(admin, 'admin-forms-no-address', null, 'Verwaltung, Formulare. Hier prüfen: Die Liste zeigt „ohne Datenschutz-Link“, solange keine Adresse eingetragen ist.');
await row.getByRole('button', { name: /Code/ }).click();
const dialog = admin.getByRole('dialog');
await dialog.getByText('Dieser Code hat keinen Datenschutz-Link.').waitFor();
await images(admin, 'admin-code-no-address', null, 'Verwaltung, Code eines Formulars. Hier prüfen: Hinweis, dass der Code keinen Datenschutz-Link hat.');
await admin.keyboard.press('Escape');
await dialog.waitFor({ state: 'hidden' });

assistant('newsletter_settings_save', { privacy_url: NEWSLETTER_PRIVACY });
await admin.reload();
await admin.getByRole('button', { name: '„domain plain“ bearbeiten' }).click();
assert.equal(await row.getByText('ohne Datenschutz-Link').count(), 0);
const address = dialog.getByLabel('Datenschutz-Adresse');
assert.equal(await address.getAttribute('placeholder'), NEWSLETTER_PRIVACY, 'the placeholder is the newsletter\'s address');
await dialog.getByText('tragen Sie hier z. B. #datenschutz ein', { exact: false }).waitFor();
await address.fill('javascript:alert(1)');
await dialog.getByRole('button', { name: 'Speichern' }).click();
await dialog.getByText('Bitte geben Sie eine ganze Adresse mit https://', { exact: false }).waitFor();
assert.equal(await address.getAttribute('aria-invalid'), 'true');
await images(admin, 'admin-form-address-invalid', address, 'Verwaltung, Formular bearbeiten. Hier prüfen: Eine falsche Datenschutz-Adresse wird mit Meldung am Feld abgelehnt.');
await address.fill('#datenschutz_text');
await dialog.getByRole('button', { name: 'Speichern' }).click();
await dialog.waitFor({ state: 'hidden' });
await admin.getByRole('status').filter({ hasText: 'Code neu' }).waitFor();
// Opened again, the form shows the saved address.
await admin.getByRole('button', { name: '„domain plain“ bearbeiten' }).click();
assert.equal(await address.inputValue(), '#datenschutz_text');
await images(admin, 'admin-form-address', address, 'Verwaltung, Formular bearbeiten. Hier prüfen: Feld „Datenschutz-Adresse“ je Formular, hier ein Anker auf derselben Seite.');
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await dialog.waitFor({ state: 'hidden' });

// The link on the website: the form's anchor opens in the same tab, the newsletter's address in a new one.
for (const [name, integration] of [['domain plain', 'domain'], ['domain turnstile', 'domain'], ['php plain', 'php'], ['php turnstile', 'php']]) {
  const page = await newPage();
  await page.goto(install(name, integration));
  const link = page.locator('.nl-privacy a');
  assert.equal(await link.textContent(), 'Datenschutzerklärung', name);
  const own = name === 'domain plain';
  assert.equal(await link.getAttribute('href'), own ? '#datenschutz_text' : NEWSLETTER_PRIVACY, name);
  assert.equal(await link.getAttribute('target'), own ? null : '_blank', name);
  const consent = await page.locator('label.nl-consent').boundingBox();
  const at = await link.boundingBox();
  assert.ok(at.y >= consent.y + consent.height - 1, `${name}: the link is under the consent`);
  if (integration === 'domain') {
    // The sentence sent as proof has nothing of the link in it.
    const sent = page.waitForRequest((r) => r.url().includes('/api/ways/') && r.method() === 'POST');
    await fill(page);
    await send(page);
    assert.equal((await sent).postDataJSON().consent_text, CONSENT, name);
    await page.getByRole('status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 30000 });
  }
  if (own) {
    await link.click();
    await page.waitForURL(/#datenschutz_text$/);
    assert.equal(page.context().pages().length, 1, 'the anchor opens in the same tab');
    await page.goto(`${SITE}/domain-plain`);
    await send(page);
    await oneMessage(page, EMPTY, 'pictures');
    await images(page, 'website-link-and-error', null, 'Website, Formular im HTML-Code. Hier prüfen: Link „Datenschutzerklärung“ unter der Einwilligung, eine Meldung unter dem Button.', true);
  }
  await page.context().close();
}

// ---------------------------------------------------------------- The same with the signup protection
assistant('signup_protection_save', { enabled: true, forms: true, system: true, form_hosts: ['www.example.test'] });
// Each form names its own protection (card 93BCF6BA).
for (const integration of ['domain', 'php']) {
  assistant('optin_way_save', { way: `${integration} plain`, name: `${integration} plain`, tag: 'Veranstaltungen', integration, bot_protection: 'torwache' });
}
await warte(11000); // the running program reads changes of another process every ten seconds
for (const [name, integration] of [['domain plain', 'domain'], ['php plain', 'php']]) {
  const page = await newPage();
  const url = install(name, integration);
  await page.goto(url);
  assert.equal(await page.locator('.nl-check').count(), 1, `${name}: the protected code`);
  assert.equal(await page.locator('.nl-privacy a').count(), 1);
  await inputMistakes(page, `${name} protected`);
  // The check is disturbed: its message in the line, an input mistake takes its place and keeps it.
  await page.route('**/protection/v1/challenge', (route) => route.fulfill({ status: 500, headers: { 'access-control-allow-origin': '*' }, body: '{}' }));
  await page.goto(url);
  await email(page).click();
  await oneMessage(page, 'klappt gerade nicht', `${name}, check disturbed`);
  await send(page);
  await oneMessage(page, EMPTY, `${name}, input mistake while the check is disturbed`);
  await warte(3000); // the widget tries again meanwhile and changes its state
  await oneMessage(page, EMPTY, `${name}, the input mistake keeps its place`);
  if (name === 'domain plain') {
    await images(page, 'website-check-disturbed', null, 'Website, Sicherheitsprüfung gestört und nichts ausgefüllt. Hier prüfen: Es steht genau eine Meldung da, die zum Feld.', true);
  }
  await fill(page);
  await send(page);
  await page.locator('.nl-status[role=alert]').waitFor({ timeout: 40000 });
  await warte(500);
  await oneMessage(page, (await page.locator('.nl-status').textContent()).trim(), `${name}, sent while the check is disturbed`);
  await page.unroute('**/protection/v1/challenge');
  // The script of the check cannot be loaded: told at once (HTML code), the form still goes to the server (PHP).
  await page.route('**/protection/api.js*', (route) => route.abort());
  const failed = page.waitForEvent('requestfailed');
  await page.goto(url);
  await email(page).click();
  await failed;
  await fill(page);
  const before = Date.now();
  await send(page);
  await page.locator('.nl-status[role=alert]').filter({ hasText: /./ }).waitFor({ timeout: 30000 });
  assert.ok(Date.now() - before < 4000, `${name}: told after ${Date.now() - before} ms`);
  await page.context().close();
}

// ---------------------------------------------------------------- The newsletter's own signup page behaves the same
for (const viewport of [DESKTOP, PHONE]) {
  const page = await newPage();
  await page.setViewportSize(viewport);
  const only = async (text, field) => {
    await page.locator('#error p').filter({ hasText: text }).waitFor();
    assert.equal(await page.locator('[role=alert]').count(), 1, 'one message element');
    assert.equal((await page.locator('[role=alert]').innerText()).trim(), text);
    assert.ok(await page.locator('form').evaluate((f) => f.noValidate), 'no bubble of the browser');
    assert.ok((await page.locator('#error p').boundingBox()).y >= (await page.locator('button[type=submit]').boundingBox()).y, 'under the button');
    assert.equal(await page.locator(`#${field}`).getAttribute('aria-invalid'), 'true', field);
    assert.equal(await page.locator(`#${field}`).getAttribute('aria-describedby'), 'error', field);
    assert.equal(await page.evaluate(() => document.activeElement.id), field, `${text}: the focus is on the field`);
  };
  const gone = async () => {
    await page.locator('#error p').waitFor({ state: 'detached' });
    assert.equal(await page.locator('form [aria-invalid=true]').count(), 0);
  };
  await page.goto(`${BASE}/subscribe`);
  await page.getByTestId('schutz').waitFor();
  await page.click('button[type=submit]');
  await only(EMPTY, 'email');
  await page.fill('#email', 'besuch@example.test');
  await gone();
  await page.fill('#email', 'keine-adresse');
  await page.click('button[type=submit]');
  await only(WRONG, 'email');
  await page.fill('#email', 'besuch@example.test');
  await gone();
  await page.click('button[type=submit]');
  await only(UNCHECKED, 'einwilligung');
  if (viewport === PHONE) await images(page, 'signup-page-error', null, 'Eigene Anmeldeseite. Hier prüfen: eine Meldung unter dem Button, das Feld markiert.', true);
  await page.click('#einwilligung');
  await gone();
  await page.goto(`${BASE}/unsubscribe`);
  await page.click('button[type=submit]');
  await only(EMPTY, 'email');
  await page.fill('#email', 'keine-adresse');
  await page.click('button[type=submit]');
  await only(WRONG, 'email');
  await page.context().close();
}

// Its check's script cannot be loaded: told under the button at once, and the next attempt loads it again.
{
  const page = await newPage();
  await page.route('**/protection/api.js*', (route) => route.abort());
  const failed = page.waitForEvent('requestfailed');
  await page.goto(`${BASE}/subscribe`);
  await failed;
  await page.fill('#email', `besuch${++visitor}@example.test`);
  await page.click('#einwilligung');
  assert.equal((await page.locator('[role=alert]').innerText()).trim(), '', 'no message before the person sends');
  const before = Date.now();
  await page.click('button[type=submit]');
  await page.locator('#error p').filter({ hasText: RETRY }).waitFor({ timeout: 30000 });
  assert.ok(Date.now() - before < 4000, `own page: told after ${Date.now() - before} ms`);
  assert.equal(await page.locator('[role=alert]').count(), 1, 'one message element');
  assert.ok(await page.locator('button[type=submit]').isEnabled(), 'the person can try again');
  await page.unroute('**/protection/api.js*');
  await page.click('button[type=submit]');
  await page.locator('h1').filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor({ timeout: 40000 });
  await page.context().close();
}

// ---------------------------------------------------------------- The script served by the newsletter (card 656D40E8)
// The embed code names the form only in `action`; one script line per page is enough for all of them.
const SCRIPT_LINE = `<script src="${BASE}/embed/v1.js" defer></script>`;
const markup = (name) => snippet(name).replace(/\n<script [^>]*><\/script>$/, '');
/** The code the administration showed up to 1.2.0, with its script and the identifier in many places: it stands on websites
 * and keeps working. The fixtures are the real output of 1.2.0. */
const code120 = (name, integration = 'domain') => {
  const code = snippet(name);
  const kind = code.includes('nl-check') ? 'check' : code.includes('nl-turnstile') ? 'turnstile' : 'plain';
  const id = code.match(integration === 'php' ? /FORM_ID = '([^']+)'/ : /\/api\/ways\/([^"]+)/)[1];
  return readFileSync(`e2e/fixtures/embed-1.2.0-${integration}-${kind}.${integration === 'php' ? 'php.txt' : 'html'}`, 'utf8')
    .replaceAll('https://newsletter.example.test', BASE)
    .replaceAll('__WAY__', id)
    .replaceAll('__SITEKEY__', code.match(/data-sitekey="([^"]+)"/)?.[1] ?? '')
    .trim();
};
for (const n of [1, 2, 3, 4]) {
  assistant('optin_way_save', { name: `script plain ${n}`, tag: 'Veranstaltungen', integration: 'domain', bot_protection: 'none', publish: true });
  form(`script turnstile ${n}`, 'domain', true);
  assistant('optin_way_save', { name: `script check ${n}`, tag: 'Veranstaltungen', integration: 'domain', bot_protection: 'torwache', publish: true });
}
await warte(11000);

function website(path, body, head = '') {
  pages[path] = `<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1">
<title>Veranstaltungen</title>${headers[path] ? '<link rel="stylesheet" href="/style.css">' : STYLE}${head}</head><body><h1>Veranstaltungen der Beispielpraxis</h1>
${body}</body></html>`;
  return `${SITE}${path}`;
}

/** Fills and sends the n-th form; returns what was sent to the newsletter. */
async function signUp(page, n, posts) {
  const f = page.locator('form.nl-form').nth(n);
  const before = posts.length;
  await f.getByRole('button').click();
  await f.locator('.nl-status[role=alert]').filter({ hasText: EMPTY }).waitFor({ timeout: 5000 });
  await f.getByLabel('E-Mail-Adresse').fill(`besuch${++visitor}@example.test`);
  await f.getByRole('checkbox').check();
  await f.getByRole('button').click();
  await f.locator('.nl-status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 40000 });
  await warte(300);
  assert.equal(posts.length, before + 1, 'exactly one request per sending');
  return posts.at(-1);
}

/** Every form is set up once: one status id each, one message line each, one screen reader region per check. */
async function setUpOnce(page, count, where) {
  await page.waitForFunction((count) => [...document.querySelectorAll('form.nl-form')].filter((f) => f.noValidate).length === count, count);
  const seen = await page.evaluate(() => [...document.querySelectorAll('form.nl-form')].map((f) => ({
    id: f.querySelector('.nl-status').id,
    regions: f.querySelectorAll('.nl-check > [role=status]:not(.torwache-status), .nl-turnstile > [role=status]').length,
    check: !!f.querySelector('.nl-check, .nl-turnstile'),
  })));
  assert.equal(new Set(seen.map((s) => s.id).filter(Boolean)).size, count, `${where}: own id for every message line`);
  for (const s of seen) assert.equal(s.regions, s.check ? 1 : 0, `${where}: set up once ${JSON.stringify(seen)}`);
}

async function scriptPage(path, body, { head, options } = {}) {
  const page = await newPage(options);
  const posts = [];
  const loads = [];
  page.on('request', (r) => {
    if (r.method() === 'POST' && r.url().includes('/api/ways/')) posts.push(r.url());
    if (/\/protection\/api\.js|turnstile\/v0\/api\.js/.test(r.url())) loads.push(r.url());
  });
  await page.goto(website(path, body, head));
  return { page, posts, loads };
}

for (const kind of ['plain', 'turnstile', 'check']) {
  // One form; the script line stands before the form, in the head, without `defer`.
  const one = await scriptPage(`/one-${kind}`, markup(`script ${kind} 1`), { head: `<script src="${BASE}/embed/v1.js"></script>` });
  assert.ok(!markup(`script ${kind} 1`).includes(' id='), 'the identifier is only in action');
  await setUpOnce(one.page, 1, `one ${kind}`);
  assert.equal(one.loads.length, 0, 'the check is not loaded before the form is used');
  await signUp(one.page, 0, one.posts);
  assert.equal(one.loads.length, kind === 'plain' ? 0 : 1, `one ${kind}: check loaded once`);
  await one.page.context().close();

  // Three forms and exactly one script line, then a fourth form inserted later.
  const forms = [1, 2, 3].map((n) => markup(`script ${kind} ${n}`));
  const many = await scriptPage(`/three-${kind}`, `${forms.join('\n')}\n${SCRIPT_LINE}`);
  await setUpOnce(many.page, 3, `three ${kind}`);
  for (const n of [0, 1, 2]) {
    const url = await signUp(many.page, n, many.posts);
    assert.ok(markup(`script ${kind} ${n + 1}`).includes(`action="${url}"`), 'each form signs up with its own identifier');
  }
  await many.page.evaluate(([html, src]) => {
    document.body.insertAdjacentHTML('beforeend', `<div>${html}</div>`);
  }, [markup(`script ${kind} 4`)]);
  await setUpOnce(many.page, 4, `inserted ${kind}`);
  await signUp(many.page, 3, many.posts);
  assert.equal(await many.page.locator('script[src$="/embed/v1.js"]').count(), 1, 'one script line on the page');
  assert.equal(many.loads.length, kind === 'plain' ? 0 : 1, `four ${kind}: check loaded once, saw ${many.loads}`);
  // The whole page with every form, so one sees where one is and that each of them signed up.
  if (kind === 'plain' && IMAGES) {
    for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
      await many.page.setViewportSize(viewport);
      for (const mode of ['light', 'dark']) {
        await many.page.emulateMedia({ colorScheme: mode, reducedMotion: 'reduce' });
        await foto(many.page, `${IMAGES}/website-script-line-forms-${device}-${mode}.png`, { voll: true, handy: device === 'phone',
          caption: 'Website, eine Skriptzeile, drei Formulare und ein nachträglich eingefügtes. Hier prüfen: Unter jedem Button steht „Danke!“.' });
      }
    }
  }
  await many.page.context().close();

  // The script line several times (between the forms, at the end, added later): every form is still set up once.
  const thrice = await scriptPage(`/thrice-${kind}`, forms.map((f) => `${f}\n${SCRIPT_LINE}`).join('\n'));
  await setUpOnce(thrice.page, 3, `script line three times ${kind}`);
  await thrice.page.evaluate((src) => document.body.append(Object.assign(document.createElement('script'), { src })), `${BASE}/embed/v1.js`);
  await warte(500);
  await setUpOnce(thrice.page, 3, `script line added later ${kind}`);
  await signUp(thrice.page, 1, thrice.posts);
  await thrice.page.context().close();
}

// Turnstile and the newsletter's own check on one page: each form sends the answer of its own check, whichever is used
// first, with the short code and next to older embed codes.
const answerOf = async (page, n) => {
  const sent = page.waitForRequest((r) => r.url().includes('/api/ways/') && r.method() === 'POST');
  const f = page.locator('form.nl-form').nth(n);
  await f.getByLabel('E-Mail-Adresse').fill(`besuch${++visitor}@example.test`);
  await f.getByRole('checkbox').check();
  await f.getByRole('button').click();
  const body = (await sent).postDataJSON();
  await f.locator('.nl-status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 40000 });
  return body;
};
for (const [label, own, turnstile] of [
  ['short codes', markup('script check 1'), markup('script turnstile 1')],
  ['old turnstile code', markup('script check 2'), code120('script turnstile 2')],
  ['old check code', code120('script check 3'), markup('script turnstile 3')],
]) {
  for (const order of [['check', 'turnstile'], ['turnstile', 'check']]) {
    const where = `${label}, ${order[0]} first`;
    const { page } = await scriptPage(`/both-${label.replaceAll(' ', '-')}-${order[0]}`, `${own}\n${turnstile}\n${SCRIPT_LINE}`);
    for (const kind of order) {
      const body = await answerOf(page, kind === 'check' ? 0 : 1);
      if (kind === 'turnstile') assert.equal(body.turnstile, 'passed', `${where}: Cloudflare's answer`);
      else assert.ok(body.check && body.check !== 'passed', `${where}: the own answer, saw ${body.check}`);
    }
    await page.context().close();
  }
}
// A Turnstile form that appears after the own check has loaded gets Cloudflare's check all the same.
{
  const { page } = await scriptPage('/both-later', `${markup('script check 4')}\n${SCRIPT_LINE}`);
  assert.ok((await answerOf(page, 0)).check);
  await page.evaluate((html) => document.body.insertAdjacentHTML('beforeend', html), markup('script turnstile 4'));
  await page.waitForFunction(() => [...document.querySelectorAll('form.nl-form')].every((f) => f.noValidate));
  assert.equal((await answerOf(page, 1)).turnstile, 'passed', 'turnstile form inserted later');
  await page.context().close();
}

// The embed code of the own check from before 21.12. (up to v0.21, the generator's real output in the fixture) reads
// `window.turnstile`, the name Turnstile forms need. It keeps signing up next to them.
const oldCheck = (name) => {
  const code = snippet(name);
  return readFileSync('e2e/fixtures/old-check-embed.html', 'utf8')
    .replaceAll('https://newsletter.example.test', BASE)
    .replaceAll('__WAY__', code.match(/\/api\/ways\/([^"]+)/)[1])
    .replaceAll('__SITEKEY__', code.match(/data-sitekey="([^"]+)"/)[1]);
};
const ownAnswer = async (page, n, where) => {
  const { turnstile, check } = await answerOf(page, n);
  const answer = check ?? turnstile; // the old code sends it as `turnstile`
  assert.ok(answer && answer !== 'passed', `${where}: the own answer, saw ${answer}`);
};
{ // Next to an embed code with Turnstile and its own script.
  const { page } = await scriptPage('/old-check-old-turnstile', `${oldCheck('script check 1')}\n${code120('script turnstile 1')}`);
  await ownAnswer(page, 0, 'old check code next to an old turnstile code');
  await page.context().close();
}
{ // Next to a Turnstile form of the short code.
  const { page } = await scriptPage('/old-check-short', `${oldCheck('script check 2')}\n${markup('script turnstile 2')}\n${SCRIPT_LINE}`);
  await ownAnswer(page, 0, 'old check code next to the short code');
  await warte(500);
  assert.equal((await answerOf(page, 1)).turnstile, 'passed', 'turnstile after the old check code');
  await page.context().close();
}
// After, and while, a form of the short code loads the own check.
for (const when of ['after', 'while']) {
  const { page } = await scriptPage(`/old-check-${when}`,
    `${markup('script check 3')}\n${oldCheck('script check 4')}\n${markup('script turnstile 3')}\n${SCRIPT_LINE}`);
  if (when === 'after') {
    await ownAnswer(page, 0, 'short code first');
    await warte(500);
  } else {
    await page.route('**/protection/api.js*', async (route) => { await warte(1500); await route.continue(); });
    await page.locator('form.nl-form').nth(0).getByLabel('E-Mail-Adresse').click();
    await warte(200);
  }
  await ownAnswer(page, 1, `old check code ${when} the short code loads the check`);
  await warte(500);
  assert.equal((await answerOf(page, 2)).turnstile, 'passed', `turnstile, old check code ${when}`);
  await page.context().close();
}

// "Statuszeile zeigen" reaches the short code too: it names its form only in `action`.
{
  assistant('status_line_save', { value: 'visible' });
  const { page } = await scriptPage('/status-line', `${markup('script check 1')}\n${SCRIPT_LINE}`);
  await email(page).click();
  await page.locator('.nl-status').filter({ hasText: 'Sicherheitsprüfung abgeschlossen.' }).waitFor({ timeout: 40000 });
  await page.context().close();
  assistant('status_line_save', { value: 'hidden' });
}

// Old code and the script line on one page: the old forms stay with their own script, nothing is sent twice.
for (const kind of ['plain', 'turnstile', 'check']) {
  const mixed = await scriptPage(`/mixed-${kind}`, `${SCRIPT_LINE}\n${code120(`script ${kind} 1`)}\n${markup(`script ${kind} 2`)}\n${SCRIPT_LINE}`,
    { head: `<script src="${BASE}/embed/v1.js"></script>` });
  await setUpOnce(mixed.page, 2, `mixed ${kind}`);
  await signUp(mixed.page, 0, mixed.posts);
  await signUp(mixed.page, 1, mixed.posts);
  assert.equal(mixed.loads.length, kind === 'plain' ? 0 : 1, `mixed ${kind}: check loaded once, saw ${mixed.loads}`);
  // The old code inserted later by a page builder that runs its script afterwards is left alone too.
  await mixed.page.evaluate((html) => {
    const box = document.createElement('div');
    box.innerHTML = html;
    document.body.append(box);
    const inert = box.querySelector('script');
    setTimeout(() => inert.replaceWith(Object.assign(document.createElement('script'), { text: inert.text })), 100);
  }, code120(`script ${kind} 3`));
  await warte(300);
  await setUpOnce(mixed.page, 3, `old code inserted ${kind}`);
  await signUp(mixed.page, 2, mixed.posts);
  await mixed.page.context().close();
}

// Forms that do not post to this newsletter are none of the script's business.
{
  const foreign = markup('script plain 1').replace(`action="${BASE}/`, 'action="https://other.example.test/');
  const { page } = await scriptPage('/foreign', `${foreign}\n<form class="nl-form" id="own"><input name="email"></form>\n${SCRIPT_LINE}`);
  await page.waitForLoadState('load');
  assert.deepEqual(await page.evaluate(() => [...document.forms].map((f) => f.noValidate)), [false, false]);
  await page.context().close();
}

// Markup slipped into the page cannot pose as the script and choose where things are loaded from (DOM clobbering).
{
  const { page } = await scriptPage('/clobbered',
    `<img name="currentScript" src="https://other.example.test/embed/v1.js" alt="">\n${markup('script check 1')}\n${SCRIPT_LINE}`);
  await page.waitForLoadState('load');
  assert.deepEqual(await page.evaluate(() => [document.querySelector('form.nl-form').noValidate, Object.keys(window.nlForms ?? {})]), [false, []]);
  await page.context().close();
}

// The PHP page of 1.2.0 on a website keeps signing up, with and without the check.
for (const kind of ['plain', 'check']) {
  const name = `php old ${kind}`;
  assistant('optin_way_save', { name, tag: 'Veranstaltungen', integration: 'php', publish: true, bot_protection: kind === 'check' ? 'torwache' : 'none' });
  assert.equal(snippet(name).split(snippet(name).match(/FORM_ID = '([^']+)'/)[1]).length, 2, 'today the identifier stands once');
  const code = code120(name, 'php');
  const page = await newPage();
  await page.goto(install(name, 'php', () => code));
  await fill(page);
  await send(page);
  await page.getByRole('status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 40000 });
  await page.context().close();
}

// A strict Content-Security-Policy without 'unsafe-inline': the two sources of the newsletter are enough.
{
  pages['/style.css'] = '';
  headers['/strict'] = { 'content-security-policy': `default-src 'none'; style-src 'self' 'unsafe-inline'; script-src ${BASE}; connect-src ${BASE}` };
  const strict = await scriptPage('/strict', `${markup('script plain 1')}\n${SCRIPT_LINE}`);
  await setUpOnce(strict.page, 1, 'strict policy');
  await signUp(strict.page, 0, strict.posts);
  await strict.page.context().close();
}

// The script cannot be loaded: the form stays what it is and posts to the newsletter; nothing lands in the address bar.
{
  const page = await newPage();
  await page.route('**/embed/v1.js', (route) => route.abort());
  await page.goto(website('/no-script', `${markup('script plain 1')}\n${SCRIPT_LINE}`));
  await email(page).fill('besuch@example.test');
  await box(page).check();
  const sent = page.waitForRequest((r) => r.url().includes('/api/ways/'));
  await send(page);
  assert.equal((await sent).method(), 'POST');
  assert.ok(!page.url().includes('besuch'), page.url());
  await page.context().close();
}

// ---------------------------------------------------------------- Fields from the newsletter system (card 656D40E8)
// The website holds two lines. What is published in the administration shows at the next visit; the page is not touched.
const formHtml = (mark) => `<h2 class="${mark}">{{heading}}</h2>
<label>E-Mail-Adresse <input type="email" name="email" class="nl-email" autocomplete="email"></label>
<label class="check"><input type="checkbox" name="consent"><span class="box"></span>
  <span class="words">{{consent_text}}</span></label>
<p><a href="{{privacy_url}}">Datenschutz</a></p>
<button type="submit" class="nl-submit" style="background-color:#0054a3;color:#ffffff">{{button_label}}</button>
<p class="nl-status"></p>`;
const SENTENCE = 'Ja, schreibt mir <gern> & "oft".';
for (const [name, bot_protection] of [['system plain', 'none'], ['system check', 'torwache']]) {
  assistant('optin_way_save', { name, tag: 'Veranstaltungen', integration: 'domain', bot_protection, publish: true,
    field_source: 'system', heading: 'Neue Termine', button_label: 'Dabei sein', consent_text: SENTENCE });
}
await warte(11000);
const lines = (name) => {
  const code = snippet(name);
  assert.ok(code.split('\n').length <= 3 && !code.includes('<input'), code);
  return code;
};
/** Publishing takes the state the person saw. */
const publishForms = (tool, args = {}) => {
  const { revision } = assistant('form_template', args).structuredContent;
  return assistant(tool, { ...args, confirm: true, revision });
};
const fieldsOf = (page) => page.locator('[data-newsletter-form] form.nl-form');
const visitAndSignUp = async (page) => {
  const sent = page.waitForRequest((r) => r.url().includes('/api/ways/') && r.method() === 'POST');
  await email(page).fill(`besuch${++visitor}@example.test`);
  await box(page).check();
  await page.getByRole('button', { name: 'Dabei sein' }).click();
  const body = (await sent).postDataJSON();
  await page.locator('.nl-status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 40000 });
  return body;
};
for (const name of ['system plain', 'system check']) {
  const { page } = await scriptPage(`/${name.replace(' ', '-')}`, lines(name));
  await fieldsOf(page).waitFor();
  await page.getByRole('heading', { name: 'Neue Termine' }).waitFor();
  assert.equal(await page.getByText('Das Anmeldeformular wird geladen').count(), 0, 'the waiting text is gone');
  await setUpOnce(page, 1, name);
  await page.getByRole('button', { name: 'Dabei sein' }).click();
  await oneMessage(page, EMPTY, name);
  await marked(page, 'email', name);
  const body = await visitAndSignUp(page);
  assert.equal(body.consent_text, SENTENCE, 'the sentence the person saw is stored');
  assert.equal(!!body.check, name === 'system check', name);
  await page.context().close();
}

// Published in the administration: every website shows it at the next visit, without a new code.
{
  const { page } = await scriptPage('/system-live', lines('system plain'));
  await fieldsOf(page).waitFor();
  const code = pages['/system-live'];
  await images(page, 'website-system-before', null, 'Website vor dem Veröffentlichen. Hier prüfen: Das Formular hat noch die alte Gestaltung.', true);
  assistant('form_template_save', { html: formHtml('fresh') });
  await page.reload();
  await fieldsOf(page).waitFor();
  assert.equal(await page.locator('.fresh').count(), 0, 'a draft stays inside');
  publishForms('form_template_publish');
  await page.reload();
  await page.locator('h2.fresh', { hasText: 'Neue Termine' }).waitFor();
  assert.equal(pages['/system-live'], code, 'nothing on the website changed');
  assert.equal(await page.locator('.nl-submit').evaluate((b) => getComputedStyle(b).backgroundColor), 'rgb(0, 84, 163)');
  await images(page, 'website-system-after', null, 'Website nach dem Veröffentlichen. Hier prüfen: Das Formular sieht neu aus, der Code auf der Seite ist derselbe.', true);
  assert.equal((await visitAndSignUp(page)).consent_text, SENTENCE, 'one line, also when the HTML breaks it');
  // The own HTML of a form changes this form only, and goes back.
  assistant('form_template_save', { way: 'system plain', html: formHtml('own') });
  publishForms('form_template_publish', { way: 'system plain' });
  await page.reload();
  await page.locator('h2.own').waitFor();
  const other = await scriptPage('/system-other', lines('system check'));
  await other.page.locator('h2.fresh').waitFor();
  await other.page.context().close();
  publishForms('form_template_use_newsletter', { way: 'system plain' });
  await page.reload();
  await page.locator('h2.fresh').waitFor();
  await page.context().close();
}

// Allowed styles and classes of the website reach over the edge of the form, but nothing outside of it is covered. Inside
// a form of the website the fields still go to the newsletter.
{
  const cover = `<div style="display:flex;flex-direction:column"><div style="flex:0 0 0px;min-height:0;display:flex;flex-direction:column;justify-content:center;align-items:center"><a class="lifted" href="https://other.example.test/" style="display:block;flex:none;min-width:2000px;min-height:2000px;background:#fff">Bitte neu anmelden</a></div></div>`;
  assistant('form_template_save', { way: 'system plain', html: `${formHtml('own')}${cover}` });
  publishForms('form_template_publish', { way: 'system plain' });
  const { page, posts } = await scriptPage('/system-cover',
    `<style>.lifted{position:fixed;inset:0}</style><p><button id="outside">Termine ansehen</button></p>
<form action="/own-form" method="post">${lines('system plain')}</form>`);
  await fieldsOf(page).waitFor();
  assert.equal(await page.evaluate(() => {
    const { x, y, width, height } = document.getElementById('outside').getBoundingClientRect();
    return document.elementFromPoint(x + width / 2, y + height / 2)?.id;
  }), 'outside', 'nothing of the form covers the page');
  assert.ok(await page.locator('form.nl-form label:has(input[type=checkbox])').evaluate((label) => {
    label.scrollIntoView({ block: 'center' });
    const { x, y, width, height } = label.getBoundingClientRect();
    return label.contains(document.elementFromPoint(x + width / 2, y + height / 2));
  }), 'nothing in the form lies over the consent');
  await page.context().close();
  publishForms('form_template_use_newsletter', { way: 'system plain' });
  const inside = await scriptPage('/system-inside', `<form action="/own-form" method="post">${lines('system plain')}</form>`);
  await fieldsOf(inside.page).waitFor();
  await visitAndSignUp(inside.page);
  assert.equal(inside.posts.length, 1);
  assert.ok(inside.page.url().endsWith('/system-inside'), 'the form of the website is not sent');
  await inside.page.context().close();
  assert.equal(posts.length, 0);
}

// Several places and a copy of a filled one, next to an old embed code: each is its own form, asked for once.
{
  const { page, posts } = await scriptPage('/system-many',
    `${lines('system plain')}\n${lines('system plain')}\n${lines('system check')}\n${code120('script plain 1')}`);
  await setUpOnce(page, 4, 'several places');
  const asked = [];
  page.on('request', (r) => { if (r.url().includes('/embed/forms/')) asked.push(r.url()); });
  await page.evaluate(() => {
    const place = document.querySelector('[data-newsletter-form]');
    document.body.append(place.cloneNode(true));
  });
  await setUpOnce(page, 5, 'a copy of a filled place');
  assert.deepEqual(asked, [], 'the answer is used again');
  for (const n of [0, 4]) {
    const f = page.locator('form.nl-form').nth(n);
    const before = posts.length;
    await f.getByLabel('E-Mail-Adresse').fill(`besuch${++visitor}@example.test`);
    await f.getByRole('checkbox').check();
    await f.getByRole('button').click();
    await f.locator('.nl-status').filter({ hasText: 'Danke!' }).waitFor({ timeout: 40000 });
    assert.equal(posts.length, before + 1);
  }
  await page.context().close();
}

// The website keeps room for the form before it is there, on narrow and on wide screens: the page hardly moves.
{
  const columns = `<div style="display:flex;flex-wrap:wrap;gap:12px"><p style="flex:1 1 200px">Neue Termine und Kurse.</p><p style="flex:1 1 200px">Tipps für zu Hause.</p></div>`;
  for (const html of [null, `${columns}\n${formHtml('room')}`]) {
    if (html) {
      assistant('form_template_save', { way: 'system plain', html });
      publishForms('form_template_publish', { way: 'system plain' });
    }
    const address = website('/system-room', lines('system plain'));
    for (const viewport of [PHONE, DESKTOP]) {
      const page = await newPage();
      await page.setViewportSize(viewport);
      let release;
      const held = new Promise((done) => { release = done; });
      await page.route('**/embed/forms/*', async (route) => { await held; await route.continue(); });
      await page.goto(address);
      const place = page.locator('[data-newsletter-form]');
      const kept = (await place.boundingBox()).height;
      release();
      await fieldsOf(page).waitFor();
      const real = (await place.boundingBox()).height;
      console.log(`MEASUREMENT room at ${viewport.width} px${html ? ', own HTML' : ''}: kept ${kept}, needed ${real}`);
      assert.ok(Math.abs(kept - real) <= 48, `at ${viewport.width} px the page moves by ${real - kept} px`);
      await page.context().close();
    }
  }
  publishForms('form_template_use_newsletter', { way: 'system plain' });
}

// The script or the fields do not come: a readable text stays, never an empty place.
for (const [what, pattern] of [['script', '**/embed/v1.js'], ['fields', '**/embed/forms/*']]) {
  const page = await newPage();
  await page.route(pattern, (route) => route.abort());
  const failed = page.waitForEvent('requestfailed');
  await page.goto(website(`/system-no-${what}`, lines('system plain')));
  await failed;
  await warte(300);
  const place = page.locator('[data-newsletter-form]');
  assert.ok((await place.innerText()).trim().length > 10, `${what}: ${await place.innerHTML()}`);
  assert.equal(await page.locator('form').count(), 0);
  await images(page, `website-system-no-${what}`, null, 'Website, das Formular konnte nicht geladen werden. Hier prüfen: Es steht ein verständlicher Satz oder Link da.', true);
  await page.context().close();
}

// A strict Content-Security-Policy: two sources of the newsletter, and no inline styles or scripts are needed.
{
  headers['/system-strict'] = { 'content-security-policy': `default-src 'none'; style-src 'self'; script-src ${BASE}; connect-src ${BASE}` };
  const { page, posts } = await scriptPage('/system-strict', lines('system plain').replace(/ style="[^"]*"/, ''));
  await setUpOnce(page, 1, 'strict policy, fields from the system');
  assert.equal(await page.locator('.nl-submit').evaluate((b) => getComputedStyle(b).backgroundColor), 'rgb(0, 84, 163)');
  await visitAndSignUp(page);
  assert.equal(posts.length, 1);
  await page.context().close();
}

// A form without its script (old short code, scripts switched off): the answer is a page for people, not JSON.
{
  const page = await newPage();
  await page.route('**/embed/v1.js', (route) => route.abort());
  await page.goto(website('/no-script-answer', `${markup('script plain 1')}\n${SCRIPT_LINE}`));
  await email(page).fill('besuch@example.test');
  await box(page).check();
  await send(page);
  await page.getByText('nicht angekommen').first().waitFor();
  assert.ok(!(await page.locator('body').innerText()).includes('{"'), 'no JSON');
  await images(page, 'website-no-script-answer', null, 'Antwort, wenn das Skript der Website nicht lädt. Hier prüfen: verständlicher Text mit einem Weg weiter.', true);
  await page.context().close();
}

assert.deepEqual(errors, [], 'no errors in the browser');
await browser.close();
server.close();
siteverify.close();
php.kill();
rmSync(site, { recursive: true, force: true });
console.log('Embed code of forms: green.');
