// Browser E2E: protection against automated signups (cards C613767C, 93BCF6BA). The operator sets it up on the page
// "Schutz vor Bots",
// a real browser solves the task on the signup page, a program without a solved task is turned away, one way is
// switched off, and the statistics show accepted and rejected signups. Started by scripts/e2e.sh (own instance; sets
// BASE, ADMIN_LINK). With PROTECTION_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from 'node:fs';
import { createServer as createHttpsServer } from 'node:https';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, ADMIN_LINK, NEWSLETTER_BIN, MCP_DATABASE_URL, MCP_KEY, PROTECTION_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && NEWSLETTER_BIN && MCP_DATABASE_URL && MCP_KEY, 'environment incomplete');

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
  return answer.content.map((c) => c.text).join('\n');
}
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx and 5xx are produced on purpose (the program without a task, the check that is down).
  page.on('console', (m) => m.type() === 'error' && !/status of [45]\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return [ctx, page];
}

/** Remembers every text that ever showed in a message line of the page (`window.seen`), for the question what a person saw. */
const recordMessages = (page) => page.addInitScript(() => {
  window.seen = [];
  addEventListener('DOMContentLoaded', () => new MutationObserver(() => {
    // Everything a screen reader may announce: message lines and every live region that is not switched off.
    for (const e of document.querySelectorAll('.nl-status, #error, [role=status], [role=alert], [aria-live]')) {
      if (e.getAttribute('aria-live') !== 'off' && e.textContent.trim()) window.seen.push(e.textContent.trim());
    }
  }).observe(document.body, { subtree: true, childList: true, characterData: true }));
});

/** What a person checks on each picture (images that need more context pass their own caption). */
const CAPTIONS = Object.fromEntries(Object.entries({
  'overview-off': 'Noch kein Schutz eingerichtet. Hier prüfen: Anmeldeseite „ohne Schutz“, ungenutzte Eingänge „nicht genutzt“, „Schutz einrichten“ führt weiter.',
  'website-missing': 'Gespeichert ohne Adresse der Website. Hier prüfen: Die Meldung steht direkt unter „Adressen Ihrer Website“.',
  'forms-and-pages': 'Noch keine Formulare. Hier prüfen: Die Seite sagt das und verlinkt zu den Formularen.',
  'form-choice': 'Neues Formular. Hier prüfen: Genau ein Schutz ist wählbar, die Torwache ist vorausgewählt.',
  'form-choice-turnstile': 'Neues Formular mit Turnstile. Hier prüfen: Erst jetzt erscheinen die Felder für die beiden Schlüssel.',
  'form-without-mail': 'Formular ohne Bestätigungs-Mail. Hier prüfen: „Kein Bot-Schutz“ ist gesperrt und begründet.',
  'embed-empty': 'Formular auf der Website. Hier prüfen: Von der Sicherheitsprüfung ist nichts zu sehen.',
  'embed-error': 'Formular auf der Website, Senden gescheitert. Hier prüfen: Eine Meldung in Alltagssprache unter dem Knopf.',
  'embed-success': 'Formular auf der Website, eingetragen. Hier prüfen: Der Dank steht unter dem Knopf.',
  'signup-page-solved': 'Anmeldeseite, Prüfung erledigt. Hier prüfen: Die Prüfung braucht keinen Handgriff und zeigt nichts an.',
  'signup-page-error': 'Anmeldeseite ohne Häkchen abgeschickt. Hier prüfen: Die Meldung steht unter dem Knopf.',
  'signup-page-success': 'Anmeldeseite, abgeschickt. Hier prüfen: Die Seite bittet, ins Postfach zu schauen.',
  'signup-page-check-retry': 'Anmeldeseite, Prüfung gestört. Hier prüfen: Die Meldung sagt, was man tun kann.',
  'signup-page-check-unavailable': 'Anmeldeseite, Prüfung dauerhaft gestört. Hier prüfen: Die Meldung nennt einen anderen Weg.',
  statistics: 'Überblick nach Versuchen. Hier prüfen: Je Eingang angenommen, abgewiesen, wie oft die Aufgabe schwerer war; die Gründe haben jetzt einen Pfeil.',
  reasons: 'Schutz vor Bots, „Warum abgewiesen“. Hier prüfen: Jeder Grund ist jetzt antippbar (Pfeil rechts, Satz darunter).',
  'breakdown-steps': '„Ohne gelöste Aufgabe abgeschickt“ angetippt. Hier prüfen: Unter dem Formular steht „Anmeldung abgeschickt“ (bei fremder Website: „Prüfung gestartet“).',
  'breakdown-refused': 'Erlauben abgelehnt, ganz unten in der Liste. Hier prüfen: Die Meldung steht an der angetippten Website und ist zu sehen.',
  'breakdown-zoom': 'Aufschlüsselung am Rechner bei 200 % Zoom. Hier prüfen: Nichts abgeschnitten, Titel und Schließen bleiben, die Liste scrollt.',
  'breakdown-focus': 'Bedienung mit der Tastatur. Hier prüfen: Der Ring um „Diese Website erlauben“ zeigt, wo man steht.',
  'sensitivity-error': 'Schutz vor Bots, Empfindlichkeit. Hier prüfen: Die Fehlermeldung steht direkt unter dem Feld, um das es geht.',
  sensitivity: 'Empfindlichkeit gespeichert. Hier prüfen: Je Eingang eine Stufe, eigene Werte mit Erklärung.',
  'addresses-error': 'Schutz vor Bots, IP-Adressen. Hier prüfen: Die Fehlermeldung steht direkt unter dem Feld „Gesperrte Adressen“.',
  addresses: 'IP-Adressen gespeichert. Hier prüfen: Eigene Listen links oder oben, öffentliche Listen mit Schalter.',
  'addresses-list-failed': 'Die Liste „Tor-Netzwerk“ ist nicht erreichbar. Hier prüfen: Unter dem Schalter steht, dass sie noch nicht wirkt.',
  'console-switch': 'Schutz vor Bots, „Fehlersuche“. Hier prüfen: Der Schalter für die Browser-Konsole steht an und erklärt, was er tut.',
  'status-line': 'Statuszeile. Hier prüfen: Je Stelle wählbar, und es steht dabei, dass die Wahl sofort gilt.',
  'statistics-way-off': 'Anmeldeseite ohne Schutz. Hier prüfen: Der Eingang sagt „ohne Schutz“ und zählt trotzdem weiter.',
  'overview-unprotected': 'Ein Formular ohne Schutz. Hier prüfen: Es steht als eigener Eingang „ohne Schutz“ da.',
  'forms-list': 'Zwei Formulare. Hier prüfen: Je Formular steht sein Schutz mit „Ändern“ dabei.',
  breakdown: 'Schutz vor Bots, „Von einer fremden Website“ angetippt. Hier prüfen: Je Website Formular, Schritt und Zahl; „Diese Website erlauben“.',
  'breakdown-end': 'Dieselbe Aufschlüsselung, unten. Hier prüfen: Aufrufe „ohne Adresse“ sind erklärt und nicht erlaubbar; der Hinweis, dass die Adresse fälschbar ist.',
  'breakdown-full': 'Sehr viele Websites, ganz nach unten gescrollt. Hier prüfen: „weitere“ fasst den Rest zusammen; Titel und Schließen bleiben oben.',
  'breakdown-confirm': 'Rückfrage vor dem Erlauben. Hier prüfen: Sie nennt die Website und sagt, wo man sie wieder entfernt.',
  'breakdown-allowed': 'Website erlaubt. Hier prüfen: Die Meldung bestätigt es, an der Website steht „inzwischen erlaubt“.',
  'breakdown-read-only': 'Ohne Änderungsrecht. Hier prüfen: Zahlen sichtbar, kein „Erlauben“, und es steht dabei, wer das darf.',
  'breakdown-empty': 'Abweisungen von vor dem Update. Hier prüfen: Es steht da, warum nichts aufgeschlüsselt ist.',
  'breakdown-loading': 'Aufschlüsselung lädt. Hier prüfen: Platzhalter statt leerem Fenster.',
  'breakdown-error': 'Aufschlüsselung nicht ladbar. Hier prüfen: Meldung mit „Erneut versuchen“.',
  loading: 'Seite lädt. Hier prüfen: Platzhalter statt leerer Seite.',
  'load-error': 'Laden gescheitert. Hier prüfen: Meldung mit „Erneut versuchen“.',
  'read-only': 'Ohne Änderungsrecht. Hier prüfen: Alle Felder und Auswahlen sind ausgegraut, es gibt kein „Speichern“.',
}));

/** The current state in four versions, `at` scrolled into view; nothing may scroll sideways.
 *  The public signup page follows the media query directly, only the admin area switches a class. */
async function images(page, name, at, publicPage = false, { caption = CAPTIONS[name], prepare } = {}) {
  assert.ok(caption, `${name}: every picture says what to check`);
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      if (publicPage) await page.emulateMedia({ colorScheme: mode, reducedMotion: 'reduce' });
      else await setScreenshotColorScheme(page, mode);
      if (at) await at.evaluate((e) => e.scrollIntoView({ block: 'start' }));
      if (prepare) await prepare();
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !at, handy: device === 'phone', caption });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

/** A control on a phone is at least 28 px high (Apple's smallest hit target). */
async function assertTouchable(page, control) {
  await page.setViewportSize(PHONE);
  const { height } = await control.boundingBox();
  assert.ok(height >= 28, `${await control.innerText()}: hit area only ${height} px high`);
  await page.setViewportSize(DESKTOP);
}

/** Lines of the console output of the check (card 77D0D146). */
const recordCheck = (page) => {
  const lines = [];
  page.on('console', (m) => m.text().includes('[Torwache]') && lines.push(m.text()));
  return lines;
};
/** Every step a successful signup goes through, as the console names it. */
const STEPS = ['widget set up', 'task requested', 'task received', 'computing started', 'solution found', 'solution sent', 'check passed'];
const assertSteps = async (page, lines, steps) => {
  for (let tries = 0; tries < 100 && !steps.every((s) => lines.some((l) => l.includes(s))); tries++) await page.waitForTimeout(100);
  for (const step of steps) assert.ok(lines.some((l) => l.includes(step)), `console shows "${step}":\n${lines.join('\n')}`);
};

const [, admin] = await newPage();
await passkeyEinrichten(admin, ADMIN_LINK);
await admin.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await admin.locator('h1').filter({ hasText: 'Übersicht' }).first().waitFor();

// ---------------------------------------------------------------- Off: nothing is checked or counted
// The card is gone from the settings; the page has its own entry in the menu.
await admin.goto(`${BASE}/admin/settings`);
await admin.locator('h1').filter({ hasText: 'Einstellungen' }).first().waitFor();
await admin.getByRole('button', { name: /speichern/i }).first().waitFor();
assert.equal(await admin.getByText('Schutz vor automatischen Anmeldungen').count(), 0, 'no card left in the settings');
await admin.getByRole('link', { name: 'Schutz vor Bots' }).first().click();
await admin.getByText('Noch keine Zahlen').waitFor();
const tab = (name) => admin.getByRole('tab', { name });
const entry = (way) => admin.getByTestId(`protection-way-${way}`);
const save = () => admin.getByRole('button', { name: 'Speichern' }).click();
const saved = () => admin.getByText('Gespeichert. Gilt ab sofort').waitFor();
await assertStatus(admin, entry('system'), 'error', 'ohne Schutz');
await assertStatus(admin, entry('domain'), 'neutral', 'noch nicht eingerichtet');
await assertStatus(admin, entry('turnstile'), 'neutral', 'nicht genutzt');
await statusPictures(admin, 'bot-schutz-aus', 'Die Systemadresse ist ohne Schutz. Bei der eigenen Domain steht, dass sie noch nicht eingerichtet ist.', entry('system'));
await images(admin, 'overview-off', null);
// The tabs follow the tab pattern: arrow keys move between them, the panel is named by the open one.
await tab('Überblick').focus();
await admin.keyboard.press('ArrowRight');
assert.equal(await tab('Formulare und Seiten').getAttribute('aria-selected'), 'true');
await admin.getByRole('tabpanel', { name: 'Formulare und Seiten' }).waitFor();
await admin.keyboard.press('ArrowLeft');
await admin.getByRole('button', { name: 'Schutz einrichten' }).click();
assert.equal(await tab('Formulare und Seiten').getAttribute('aria-selected'), 'true', 'the empty state leads to the setup');

// ---------------------------------------------------------------- Switch on: the website is needed for its forms
await tab('Formulare und Seiten').click();
const systemSwitch = admin.getByRole('switch', { name: 'Anmeldeseite unter der Systemadresse' });
assert.equal(await systemSwitch.getAttribute('aria-checked'), 'false');
await systemSwitch.click();
// Without an own domain the domain switch cannot be on and says why.
const domainSwitch = admin.getByRole('switch', { name: 'Anmeldeseite unter Ihrer Domain' });
assert.equal(await domainSwitch.getAttribute('aria-checked'), 'false');
assert.ok(await domainSwitch.isDisabled());
await admin.getByText('Noch nicht eingerichtet', { exact: true }).waitFor();
await admin.getByLabel('Schutz für die PHP-Bibliothek ohne Formular').selectOption('torwache');
await save();
// The message stands at the field it is about, not below the cards (card 91DB21BA).
await admin.locator('#hosts-fehler').getByText('fehlt die Adresse Ihrer Website').waitFor();
assert.equal(await admin.getByRole('alert').count(), 1, 'the message shows exactly once');
assert.equal(await admin.getByLabel('Adressen Ihrer Website').getAttribute('aria-invalid'), 'true');
await images(admin, 'website-missing', null);
await admin.getByLabel('Adressen Ihrer Website').fill('www.example.test');
await save();
await saved();
await images(admin, 'forms-and-pages', null);

// ---------------------------------------------------------------- The embed code of a form carries only the protection
// Card 58A2A8A5: no script, class or site key of Cloudflare Turnstile next to it.
// A slow answer about the protection: a new form must not open before its preselection is known (card F687B460).
await admin.route('**/admin/api/signup-protection', async (route) => {
  await new Promise((resolve) => setTimeout(resolve, 1500));
  await route.continue();
}, { times: 1 });
await admin.goto(`${BASE}/admin/forms`);
await admin.getByRole('button', { name: 'Neues Formular' }).click();
const editor = admin.getByRole('dialog');
await editor.getByLabel('Name', { exact: true }).fill('Fußzeile');
// The code with all fields in it; the short one for fields from here is in form-template.mjs.
await editor.getByRole('radio', { name: /^Felder auf der Website/ }).check();
// Exactly one protection per form; the newsletter's default is preselected.
const choice = editor.getByRole('group', { name: 'Schutz vor Bots' });
assert.ok(await choice.getByRole('radio', { name: /^Torwache/ }).isChecked());
await choice.getByRole('radio', { name: /^Cloudflare Turnstile/ }).check();
assert.equal(await choice.getByRole('radio', { name: /^Torwache/ }).isChecked(), false);
await editor.getByRole('textbox', { name: 'Site Key' }).waitFor();
await choice.getByRole('radio', { name: /^Torwache/ }).check();
assert.equal(await editor.getByRole('textbox', { name: 'Site Key' }).count(), 0, 'the keys show only with Turnstile');
await images(admin, 'form-choice', choice);
await choice.getByRole('radio', { name: /^Cloudflare Turnstile/ }).check();
await editor.getByRole('textbox', { name: 'Site Key' }).fill('0x4AAAA-beispiel');
await images(admin, 'form-choice-turnstile', editor.getByRole('textbox', { name: 'Site Key' }));
// Without a confirmation mail every field stays, and "no protection" cannot be chosen.
await choice.getByRole('radio', { name: /^Torwache/ }).check();
const mail = editor.getByRole('switch', { name: 'Bestätigungs-Mail', exact: true });
await mail.click();
assert.equal(await mail.getAttribute('aria-checked'), 'false');
await editor.getByLabel('Tag', { exact: true }).waitFor();
assert.ok(await choice.getByRole('radio', { name: /^Kein Bot-Schutz/ }).isDisabled());
await images(admin, 'form-without-mail', mail);
await mail.click();
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Code für „Fußzeile“').waitFor();
const protectedCode = await editor.getByLabel('Code für die Website').inputValue();
assert.match(protectedCode, /<div class="nl-check" data-sitekey="[^"]+" data-action="signup" style="[^"]+"><\/div>/, 'the widget of the protection');
// No data-status of our own: the newsletter's setting decides, an own attribute of the website wins (card 4E74AE45).
assert.doesNotMatch(protectedCode, /data-status/);
assert.ok(protectedCode.includes(`<script src="${BASE}/embed/v1.js" async></script>`), 'the script that brings the protection along');
// Lino: "mit Torwache nur Torwache-Teile" – nothing named after Turnstile or Cloudflare.
assert.doesNotMatch(protectedCode, /turnstile|cloudflare/i, 'nothing of Cloudflare Turnstile');
// The protection counts by form: the identifier stands once, in the address (card 656D40E8).
const formId = protectedCode.match(/\/api\/ways\/([^"]+)"/)[1];
assert.equal(protectedCode.split(formId).length, 2);
const instructions = await editor.innerText();
assert.match(instructions, /nl-check \(Sicherheitsprüfung\)/);
assert.doesNotMatch(instructions, /turnstile|cloudflare/i);
// The picture shows the lines of the widget, where Turnstile used to be.
await images(admin, 'form-code-protected', editor.getByRole('heading', { name: 'Code für „Fußzeile“' }), false, {
  caption: 'Hier prüfen: Mit Schutz vor automatischen Anmeldungen steht nur dessen Teil im Code (Feld nl-check mit eigenem Schlüssel), nichts von Turnstile oder Cloudflare.',
  prepare: () => editor.getByLabel('Code für die Website').evaluate((el, m) => {
      // Measures the text before the marker in a hidden copy of the box, then scrolls so the lines above it are in view.
      const at = el.value.indexOf(m);
      const cs = getComputedStyle(el);
      const copy = document.createElement('div');
      for (const k of ['fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'paddingLeft', 'paddingRight',
        'paddingTop', 'tabSize', 'wordBreak', 'overflowWrap']) copy.style[k] = cs[k];
      Object.assign(copy.style, { position: 'absolute', visibility: 'hidden', whiteSpace: 'pre-wrap', boxSizing: 'border-box',
        width: `${el.clientWidth}px` });
      copy.textContent = el.value.slice(0, at);
      document.body.append(copy);
      const height = copy.scrollHeight;
      copy.remove();
      el.scrollTop = Math.max(0, height - el.clientHeight + 2 * parseFloat(cs.lineHeight));
    }, 'class="nl-submit"'),
});
await admin.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });

// The code works on the customer's website: a real browser solves the task and the entry arrives.
{
  // The customer's page comes from a small local server as https://www.example.test (throwaway certificate): page and
  // program both run on this machine, so Chrome does not block the requests into the private network, and the page is
  // a secure context like a real site (the task is solved with the browser's crypto functions).
  const dir = mkdtempSync(join(tmpdir(), 'newsletter-rs-site-'));
  execFileSync('openssl', ['req', '-x509', '-newkey', 'ec', '-pkeyopt', 'ec_paramgen_curve:prime256v1', '-nodes',
    '-keyout', join(dir, 'key.pem'), '-out', join(dir, 'cert.pem'), '-days', '1', '-subj', '/CN=www.example.test'], { stdio: 'ignore' });
  const pageWith = (code) => `<!doctype html><html lang="de"><title>Beispielpraxis</title><body>${code}</body></html>`;
  // The code as 1.2.0 gave it out, with its own script: it stands on websites and follows the settings all the same.
  const code120 = readFileSync('e2e/fixtures/embed-1.2.0-domain-check.html', 'utf8')
    .replaceAll('https://newsletter.example.test', BASE)
    .replaceAll('__WAY__', formId)
    .replaceAll('__SITEKEY__', protectedCode.match(/data-sitekey="([^"]+)"/)[1]);
  // `?own=<value>`: the website sets data-status itself.
  const server = createHttpsServer({ key: readFileSync(join(dir, 'key.pem')), cert: readFileSync(join(dir, 'cert.pem')) },
    (req, res) => {
      const query = new URL(req.url, 'https://www.example.test').searchParams;
      const own = query.get('own');
      const page = pageWith(query.has('old') ? code120 : protectedCode);
      let html = own ? page.replace('class="nl-check"', `class="nl-check" data-status="${own}"`) : page;
      // `?old`: a code from before 0.22: the box of the check in plain sight and no announcement of its own.
      if (query.has('old')) {
        html = html.replace(/(<div class="nl-check"[^>]*?) style="[^"]*"/, '$1').replace('box.append(checkDone);', '');
      }
      res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(html);
    });
  await new Promise((resolve) => server.listen(0, '127.0.0.1', resolve));
  const siteBrowser = await chromium.launch({ args: ['--host-resolver-rules=MAP www.example.test 127.0.0.1'] });
  const site = await (await siteBrowser.newContext({ locale: 'de-DE', viewport: DESKTOP, ignoreHTTPSErrors: true })).newPage();
  site.on('pageerror', (e) => errors.push(String(e)));
  await recordMessages(site);
  await site.goto(`https://www.example.test:${server.address().port}/newsletter`);
  assert.ok(await site.evaluate(() => window.isSecureContext), 'the customer page is a secure context');
  // The embed code keeps one message line under the button: it exists (and has room) before anything is said, and an
  // error of the server comes into it as an alert without moving the form (card 762A1AFE). The height is the same
  // before the first click into the field, while the check starts, with an error and after the success.
  const line = site.locator('.nl-status');
  const formBox = () => site.locator('form.nl-form').boundingBox();
  const embedHeight = (await formBox()).height;
  assert.equal(await site.getByPlaceholder('Ihre E-Mail').count(), 1, 'the placeholder of the embed code');
  assert.equal(await site.locator('div.nl-status').count(), 1, 'the message line is a div');
  await images(site, 'embed-empty', null, true);
  await site.getByLabel('E-Mail-Adresse').fill('fusszeile@example.test');
  await site.getByRole('checkbox').check();
  await site.locator('.torwache-status').waitFor({ state: 'attached' });
  assert.equal((await formBox()).height, embedHeight, 'the embed keeps its height when the check starts');
  assert.ok((await line.boundingBox()).y >= (await site.locator('.nl-submit').boundingBox()).y, 'the line is under the button');
  await site.route('**/api/ways/*', (route, request) => request.method() === 'POST'
    ? route.fulfill({ status: 422, headers: { 'access-control-allow-origin': '*' }, contentType: 'application/json',
      body: JSON.stringify({ message: 'Das hat gerade nicht geklappt. Bitte versuchen Sie es später noch einmal.' }) })
    : route.fallback(), { times: 1 });
  await site.getByRole('button', { name: 'Eintragen' }).click();
  await site.getByRole('alert').filter({ hasText: 'später noch einmal' }).waitFor();
  assert.equal(await site.locator('[role=alert]').count(), 1, 'one error element in the embed');
  assert.equal((await formBox()).height, embedHeight, 'the embed keeps its height with an error');
  await images(site, 'embed-error', null, true);
  assert.equal(await site.locator('.torwache-status').evaluate((e) => e.getBoundingClientRect().width <= 1), true, 'the check shows nothing');
  await site.getByRole('button', { name: 'Eintragen' }).click();
  await site.getByRole('status').filter({ hasText: 'Danke! Bitte schauen Sie in Ihr Postfach.' }).waitFor({ timeout: 30000 });
  assert.equal((await formBox()).height, embedHeight, 'the embed keeps its height after the success');
  await images(site, 'embed-success', null, true);
  // Sending before the check is done is no error: no one saw "Noch nicht gesendet".
  assert.deepEqual((await site.evaluate(() => window.seen)).filter((t) => /Noch nicht gesendet|Formular noch einmal/.test(t)), []);

  // ---- Status line (card 4E74AE45): the assistant switches it, the same embed code follows.
  const address = `https://www.example.test:${server.address().port}/newsletter`;
  const DONE = 'Sicherheitsprüfung abgeschlossen.';
  /** The lines a person sees with this text (the copies for screen readers are 1 px). */
  const visibleTexts = (text) => site.evaluate((text) => [...document.querySelectorAll('form span, form div')]
    .filter((e) => e.children.length === 0 && e.textContent.trim() === text)
    .filter((e) => { for (let n = e; n; n = n.parentElement) if (n.getBoundingClientRect().width <= 1) return false; return true; })
    .length, text);
  /** Opens the page, starts the check and waits until it is solved and the setting has arrived. */
  const solved = async (url = address) => {
    const told = url.includes('own=') ? null : site.waitForResponse((r) => r.url().includes('/protection/v1/status-line'));
    await site.goto(url);
    await site.getByLabel('E-Mail-Adresse').fill('fusszeile@example.test');
    await told;
    await site.locator('.torwache-status[data-state=done]').waitFor({ state: 'attached', timeout: 30000 });
  };
  await solved();
  assert.equal(await visibleTexts(DONE), 0, 'hidden unless set');
  assert.equal(await site.locator('.torwache-seal').count(), 0, 'no seal in the form button');
  await images(site, 'embed-status-line-hidden', null, true, { caption: 'Website, Formular „Fußzeile“, Statuszeile versteckt (Vorgabe). Hier prüfen: unter dem Formular steht keine Meldung zur Sicherheitsprüfung.' });
  assistant('status_line_save', { value: 'visible' });
  await solved();
  await line.getByText(DONE).waitFor();
  assert.equal(await visibleTexts(DONE), 1, 'the line shows exactly once');
  assert.equal((await formBox()).height, embedHeight, 'the form keeps its height with the status line');
  await images(site, 'embed-status-line-visible', null, true, { caption: 'Website, dasselbe Formular ohne neuen Code, nach „Statuszeile sichtbar“ im Assistenten. Hier prüfen: „Sicherheitsprüfung abgeschlossen.“ steht jetzt da.' });
  // A code from before 0.22 follows too.
  await solved(`${address}?old=1`);
  await site.waitForFunction(() => document.querySelector('.torwache-status').getBoundingClientRect().width > 1);
  assert.equal(await visibleTexts(DONE), 1, 'an older code shows the line');
  // data-status of the website wins, both ways.
  await solved(`${address}?own=screen-reader`);
  assert.equal(await visibleTexts(DONE), 0, 'the website hides it although the setting shows it');
  assistant('status_line_save', { embed: 'Fußzeile', value: 'hidden' });
  await solved();
  assert.equal(await visibleTexts(DONE), 0, 'this form is set to hidden');
  await solved(`${address}?old=1`);
  assert.equal(await visibleTexts(DONE), 0, 'an older code hides the line');
  await solved(`${address}?own=always`);
  await line.getByText(DONE).waitFor();
  assert.equal(await visibleTexts(DONE), 1, 'the website shows it although the setting hides it');
  // "hide-complete" of the website keeps the success line away, with either setting and either kind of code.
  for (const value of ['hidden', 'visible']) {
    assistant('status_line_save', { embed: 'Fußzeile', value });
    for (const query of ['own=hide-complete', 'old=1&own=hide-complete']) {
      await solved(`${address}?${query}`);
      assert.equal(await visibleTexts(DONE), 0, `hide-complete wins (${value}, ${query})`);
    }
  }
  // Errors show in any case, hidden or visible, and only once.
  await site.route('**/protection/v1/challenge', (route) => route.fulfill({ status: 500, headers: { 'access-control-allow-origin': '*' }, body: '{}' }));
  for (const value of ['hidden', 'visible']) {
    assistant('status_line_save', { embed: 'Fußzeile', value });
    const told = site.waitForResponse((r) => r.url().includes('/protection/v1/status-line'));
    await site.goto(address);
    await site.getByLabel('E-Mail-Adresse').fill('ausfall@example.test');
    await told;
    const alert = site.locator('.nl-status[role=alert]');
    await alert.filter({ hasText: 'klappt gerade nicht' }).waitFor({ timeout: 30000 });
    const text = (await alert.textContent()).trim();
    assert.equal(await visibleTexts(text), 1, `${value}: the error shows exactly once`);
    await images(site, `embed-status-line-${value}-error`, null, true, { caption: `Website, Statuszeile ${value === 'hidden' ? 'versteckt' : 'sichtbar'}, Prüfung gestört. Hier prüfen: Die Fehlermeldung steht trotzdem da, genau einmal.` });
  }
  await site.unroute('**/protection/v1/challenge');
  assistant('status_line_save', { embed: 'Fußzeile', value: 'default' });
  assistant('status_line_save', { value: 'hidden' });

  // ---- Console output (card 77D0D146): the form on the website logs its steps only while the switch is on.
  const consoleLines = recordCheck(site);
  await solved();
  await site.waitForTimeout(500);
  assert.deepEqual(consoleLines, [], 'nothing in the console without the switch');
  assistant('signup_protection_save', { debug_console: true });
  await solved();
  await assertSteps(site, consoleLines, STEPS);
  assistant('signup_protection_save', { debug_console: false });

  await siteBrowser.close();
  rmSync(dir, { recursive: true, force: true });
  server.close();
}
// ---------------------------------------------------------------- A person signs up: the browser solves the task
// With "harder from the first attempt" on, this person's task counts as a harder one (card 77D0D146).
assistant('signup_protection_save', { sensitivity: { system: { level: 'custom', bits: 14, seconds: 1.5, raise_at: 1, slow_at: 1000 } } });
const [, reader] = await newPage();
await recordMessages(reader);
await reader.goto(`${BASE}/subscribe`);
await reader.getByTestId('schutz').waitFor();
const formHeight = () => reader.locator('form').evaluate((f) => f.getBoundingClientRect().height);
const pageHeight = () => reader.evaluate(() => document.documentElement.scrollHeight);
const height0 = [await formHeight(), await pageHeight()];
// One reserved error element under the button, empty while all is well (card 762A1AFE).
const errorBox = reader.locator('form [role=alert]');
assert.equal(await reader.locator('[role=alert]').count(), 1, 'exactly one error element on the signup page');
assert.ok((await errorBox.boundingBox()).y >= (await reader.locator('button[type=submit]').boundingBox()).y, 'the error element is under the button');
assert.equal((await errorBox.innerText()).trim(), '');
await reader.fill('#email', 'erika.muster@example.test');
// The success of the check is announced to screen readers only, nothing shows (card 762A1AFE).
const checkLine = reader.getByTestId('schutz').locator('.torwache-status');
await checkLine.and(reader.locator('[data-state=done]')).waitFor({ state: 'attached', timeout: 30000 });
assert.equal((await checkLine.textContent()).trim(), 'Sicherheitsprüfung abgeschlossen.');
// Its own region is silent; a region of the page announces the success (and never "not sent yet" or "send again").
assert.equal(await checkLine.getAttribute('aria-live'), 'off');
assert.equal((await reader.getByTestId('check-done').textContent()).trim(), 'Sicherheitsprüfung abgeschlossen.');
assert.ok((await checkLine.boundingBox()).width <= 1, 'the success line is not visible');
assert.equal(await reader.locator('.torwache-seal').count(), 0, 'no seal in the button of the signup page');
await images(reader, 'signup-page-solved', null, true);
// A message of the page (consent missing) goes into the same element, the form keeps its height.
await reader.click('button[type=submit]');
await errorBox.getByText('Häkchen', { exact: false }).waitFor();
assert.equal(await reader.locator('[role=alert]').count(), 1);
assert.deepEqual([await formHeight(), await pageHeight()], height0, 'the form keeps its height with an error');
await images(reader, 'signup-page-error', null, true);
await reader.click('#einwilligung');
await checkLine.and(reader.locator('[data-state=done]')).waitFor({ state: 'attached', timeout: 30000 });
await reader.click('button[type=submit]');
await reader.getByRole('heading', { level: 1, name: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
await images(reader, 'signup-page-success', null, true);
assert.deepEqual((await reader.evaluate(() => window.seen)).filter((t) => /Noch nicht gesendet|Formular noch einmal/.test(t)), [], 'sending early shows no error');

// ---------------------------------------------------------------- The check does not work: its message is in the same line, the form keeps its height
for (const width of [390, 320]) {
  const [, down] = await newPage();
  await down.setViewportSize({ width, height: 844 });
  // The task cannot be fetched: first the "try again" text, in the end the "call us" text (the longest).
  await down.route('**/protection/v1/challenge', (route) => route.fulfill({ status: 500, body: '{}' }));
  await down.goto(`${BASE}/subscribe`);
  await down.getByTestId('schutz').waitFor();
  const idle = await down.locator('form').evaluate((f) => f.getBoundingClientRect().height);
  await down.fill('#email', 'ausfall@example.test');
  for (const text of ['klappt gerade nicht', 'nicht möglich']) {
    await down.locator('#error').getByText(text, { exact: false }).waitFor({ timeout: 40000 });
    assert.equal(await down.locator('[role=alert]').count(), 1);
    assert.equal(await down.locator('form').evaluate((f) => f.getBoundingClientRect().height), idle, `${width} px: the form keeps its height with "${text}"`);
    if (width === 390) {
      await images(down, `signup-page-check-${text === 'nicht möglich' ? 'unavailable' : 'retry'}`, null, true);
      await down.setViewportSize({ width, height: 844 });
    }
  }
  await down.context().close();
}

// ---------------------------------------------------------------- The signup page follows its own value
assistant('status_line_save', { embed: 'signup_page', value: 'visible' });
{
  const [, page] = await newPage();
  await page.goto(`${BASE}/subscribe`);
  const line = page.getByTestId('status-line').filter({ hasText: 'Sicherheitsprüfung abgeschlossen.' });
  await line.waitFor({ timeout: 30000 });
  assert.ok((await line.boundingBox()).y >= (await page.locator('button[type=submit]').boundingBox()).y, 'the status line is under the button');
  await images(page, 'signup-page-status-line-visible', null, true, { caption: 'Anmeldeseite, Statuszeile sichtbar. Hier prüfen: „Sicherheitsprüfung abgeschlossen.“ steht unter dem Knopf.' });
  await page.route('**/protection/v1/challenge', (route) => route.fulfill({ status: 500, body: '{}' }));
  await page.reload();
  await page.locator('#error').getByText('klappt gerade nicht', { exact: false }).waitFor({ timeout: 30000 });
  assert.equal(await page.getByTestId('status-line').count(), 0, 'the error takes the place of the status line');
  await page.context().close();
}
assistant('status_line_save', { embed: 'signup_page', value: 'default' });

assistant('signup_protection_save', { sensitivity: { system: { level: 'normal' } } });

// ---------------------------------------------------------------- A program without a task is turned away
const bot = await reader.evaluate(async (base) => {
  const r = await fetch(`${base}/api/subscribe`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ email: 'programm@example.test', einwilligung: true }),
  });
  return { status: r.status, body: await r.json() };
}, BASE);
assert.equal(bot.status, 422, JSON.stringify(bot));
assert.equal(bot.body.feld, 'protection');

// ---------------------------------------------------------------- The statistics show both, per entry and with the reason
await admin.goto(`${BASE}/admin/bot-protection`);
await entry('system').getByText('geschützt').waitFor();
await assertStatus(admin, entry('system'), 'success', 'geschützt');
await statusPictures(admin, 'bot-schutz', 'Die Systemadresse ist geschützt. Unter jedem Eingang steht sein eigener Zustand.', entry('system'));
assert.match(await entry('system').innerText(), /1\s*angenommen\s*·\s*1\s*abgewiesen/);
await entry('forms').getByText('geschützt').waitFor();
// The person above got a harder task (card 77D0D146).
assert.match(await entry('system').innerText(), /Schwerere Aufgabe:\s*[1-9]\d*-mal/);
await admin.getByLabel('Eingang').selectOption('system');
const reasons = admin.getByTestId('reasons');
await reasons.getByText('Ohne gelöste Aufgabe abgeschickt').waitFor();
await admin.getByText('Zahlen je Tag').click();
await admin.getByRole('table').waitFor();
await images(admin, 'statistics', null);
await assertTouchable(admin, admin.locator('summary').filter({ hasText: 'Zahlen je Tag' }));

// ---------------------------------------------------------------- Sensitivity and exceptions are saved
await tab('Empfindlichkeit').click();
await admin.getByLabel('Empfindlichkeit: Formulare auf Ihrer Website').selectOption('custom');
await admin.getByLabel('Deutlich schwerer ab').fill('5');
await admin.getByLabel(/^Schwerer ab/).fill('9');
await save();
await admin.locator('#forms-slow-fehler').getByText('mindestens so groß').waitFor();
assert.equal(await admin.getByRole('alert').count(), 1, 'the message shows exactly once');
assert.ok(await admin.locator('#forms-slow').evaluate((e) => e === document.activeElement), 'the field with the message has the focus');
await images(admin, 'sensitivity-error', admin.locator('#forms-raise'), false, { caption: 'Schutz vor Bots, Empfindlichkeit. Hier prüfen: Die Fehlermeldung steht direkt unter dem Feld, um das es geht.' });
await admin.getByText('höchstens 200 Bestätigungs-Mails je Stunde').waitFor();
await admin.getByLabel('Deutlich schwerer ab').fill('90');
await save();
await saved();
await images(admin, 'sensitivity', null);
await tab('IP-Adressen').click();
await admin.getByLabel('Gesperrte Adressen').fill('keine adresse');
await save();
await admin.locator('#blocked-fehler').getByText('ist keine Adresse').waitFor();
assert.equal(await admin.getByRole('alert').count(), 1, 'the message shows exactly once');
await images(admin, 'addresses-error', null, false, { caption: 'Schutz vor Bots, IP-Adressen. Hier prüfen: Die Fehlermeldung steht direkt unter dem Feld „Gesperrte Adressen“.' });
await admin.getByLabel('Gesperrte Adressen').fill('203.0.113.0/24');
await admin.getByLabel('Ausnahmen').fill('198.51.100.0/24');
const tor = admin.getByRole('switch', { name: 'Tor-Netzwerk' });
assert.equal(await tor.getAttribute('aria-checked'), 'false', 'public lists are off unless switched on');
await tor.click();
await save();
await saved();
await images(admin, 'addresses', null);
await admin.reload();
await tab('IP-Adressen').click();
assert.equal(await admin.getByLabel('Gesperrte Adressen').inputValue(), '203.0.113.0/24');
assert.equal(await admin.getByLabel('Ausnahmen').inputValue(), '198.51.100.0/24');
assert.equal(await tor.getAttribute('aria-checked'), 'true');
// The source of this list cannot be reached (scripts/e2e.sh): the page says so instead of "loading" for ever.
const failed = admin.getByText('Die Liste ließ sich nicht laden');
for (let tries = 0; tries < 30 && !(await failed.count()); tries++) {
  await admin.waitForTimeout(1000);
  await admin.reload();
  await tab('IP-Adressen').click();
  await tor.waitFor();
}
await failed.waitFor({ timeout: 1000 });
assert.equal(await admin.getByText('wird gerade geladen').count(), 0);
await images(admin, 'addresses-list-failed', null);
await tor.click();
await save();
await saved();

// ---------------------------------------------------------------- The status line, for everything and per place
await tab('Formulare und Seiten').click();
const everywhere = admin.getByLabel('Statuszeile für den ganzen Newsletter');
const footer = admin.getByLabel('Statuszeile im Formular „Fußzeile“');
const choose = async (select, value) => {
  const answered = admin.waitForResponse((r) => r.url().includes('signup-protection/status-line'));
  await select.selectOption(value);
  assert.ok((await answered).ok());
};
await choose(everywhere, 'visible');
assert.equal(await admin.getByLabel('Statuszeile auf der Anmeldeseite').inputValue(), 'default');
await choose(footer, 'hidden');
await images(admin, 'status-line', admin.getByTestId('status-line-settings'));
await admin.reload();
await tab('Formulare und Seiten').click();
assert.equal(await everywhere.inputValue(), 'visible');
assert.equal(await footer.inputValue(), 'hidden');
await choose(footer, 'default');
await choose(everywhere, 'hidden');

// ---------------------------------------------------------------- Console output of the check (card 77D0D146)
await tab('Formulare und Seiten').click();
const debugSwitch = admin.getByRole('switch', { name: 'Schritte in der Browser-Konsole zeigen' });
assert.equal(await debugSwitch.getAttribute('aria-checked'), 'false', 'off unless switched on');
const signupOnce = async (email, prepare) => {
  const [, page] = await newPage();
  const lines = recordCheck(page);
  await prepare?.(page);
  await page.goto(`${BASE}/subscribe`);
  await page.fill('#email', email);
  await page.click('#einwilligung');
  await page.getByTestId('schutz').locator('.torwache-status[data-state=done]').waitFor({ state: 'attached', timeout: 30000 });
  return [page, lines];
};
{
  const [page, lines] = await signupOnce('ohne.konsole@example.test');
  await page.waitForTimeout(500);
  assert.deepEqual(lines, [], 'nothing in the console without the switch');
  await page.context().close();
}
const debugSaved = async () => {
  const answered = admin.waitForResponse((r) => r.url().endsWith('/admin/api/signup-protection') && r.request().method() === 'POST');
  await debugSwitch.click();
  assert.ok((await answered).ok());
};
await debugSaved();
await admin.getByText('Gespeichert. Gilt für jede Seite, die ab jetzt geöffnet wird.').waitFor();
assert.equal(await debugSwitch.getAttribute('aria-checked'), 'true');
await images(admin, 'console-switch', admin.getByTestId('console-settings'));
{
  const [page, lines] = await signupOnce('mit.konsole@example.test');
  await assertSteps(page, lines, STEPS);
  assert.ok(!lines.some((l) => /@example\.test/.test(l)), 'no address in the console');
  await page.context().close();
}
{
  // The task cannot be fetched: the failure is in the console too.
  const [, page] = await newPage();
  const lines = recordCheck(page);
  await page.route('**/protection/v1/challenge', (route) => route.fulfill({ status: 500, body: '{}' }));
  await page.goto(`${BASE}/subscribe`);
  await assertSteps(page, lines, ['task request failed', 'check failed']);
  await page.context().close();
}
await debugSaved();
assert.equal(await debugSwitch.getAttribute('aria-checked'), 'false');

// ---------------------------------------------------------------- One way off: no task there, still counted
await tab('Formulare und Seiten').click();
await admin.getByRole('switch', { name: 'Anmeldeseite unter der Systemadresse' }).click();
await save();
await saved();
await reader.goto(`${BASE}/subscribe`);
await reader.fill('#email', 'max.muster@example.test');
await reader.click('#einwilligung');
assert.equal(await reader.getByTestId('schutz').count(), 0, 'no task on a way that is off');
await reader.click('button[type=submit]');
await reader.getByRole('heading', { level: 1, name: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
await admin.goto(`${BASE}/admin/bot-protection`);
await entry('system').getByText('ohne Schutz', { exact: true }).waitFor();
assert.match(await entry('system').innerText(), /2\s*angenommen\s*·\s*1\s*abgewiesen/);
await images(admin, 'statistics-way-off', null);

// ---------------------------------------------------------------- A form without protection is not hidden
await admin.goto(`${BASE}/admin/forms`);
await admin.getByRole('button', { name: 'Neues Formular' }).click();
await editor.getByLabel('Name', { exact: true }).fill('Seitenleiste');
await editor.getByRole('radio', { name: /^Felder auf der Website/ }).check();
await choice.getByRole('radio', { name: /^Kein Bot-Schutz/ }).check();
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Code für „Seitenleiste“').waitFor();
const openCode = await editor.getByLabel('Code für die Website').inputValue();
const action = openCode.match(/https?:\/\/[^"' ]+\/api\/ways\/[A-Za-z0-9_-]+/)[0];
const entered = await admin.request.post(action, { data: { email: 'offen@example.test', consent: true }, headers: { Origin: 'https://www.example.test' } });
assert.ok(entered.ok(), await entered.text());
await admin.goto(`${BASE}/admin/bot-protection`);
await entry('unprotected').getByText('ohne Schutz', { exact: true }).waitFor();
assert.match(await entry('unprotected').innerText(), /1\s*angenommen\s*·\s*0\s*abgewiesen/);
await images(admin, 'overview-unprotected', null);
await entry('unprotected').getByRole('button', { name: 'Formulare ansehen' }).click();
await admin.getByRole('link', { name: 'Schutz von „Seitenleiste“ ändern' }).waitFor();
await images(admin, 'forms-list', null);

// ---------------------------------------------------------------- A reason opens into website, form and step (card 3D2D4F65)
const sitekey = protectedCode.match(/data-sitekey="([^"]+)"/)[1];
const task = (origin) => admin.request.post(`${BASE}/protection/v1/challenge`, { data: { sitekey, action: 'signup', form: formId }, headers: { Origin: origin } });
const LONG_HOST = 'eine-abgeschriebene-seite-mit-einem-sehr-langen-namen.kopie.example.test';
for (const origin of ['https://kopie.example.test', 'https://kopie.example.test', 'https://kopie.example.test', `https://${LONG_HOST}`, 'null']) {
  assert.equal((await task(origin)).status(), 403, origin);
}
await admin.request.post(`${BASE}/api/ways/${formId}`, { data: { email: 'programm2@example.test', consent: true }, headers: { Origin: 'https://kopie.example.test' } });
await admin.goto(`${BASE}/admin/bot-protection`);
const foreignReason = reasons.getByRole('button', { name: /Von einer fremden Website/ });
await reasons.getByText('Antippen zeigt, von welcher Website', { exact: false }).waitFor();
await images(admin, 'reasons', reasons);
await assertTouchable(admin, foreignReason);
const breakdown = admin.getByTestId('breakdown');
const site = (name) => breakdown.getByTestId('site').filter({ has: admin.getByText(name, { exact: true }) });
const allowButton = (name) => site(name).getByRole('button', { name: 'Diese Website erlauben' });
await foreignReason.click();
await breakdown.getByText('5 in den letzten 30 Tagen, nach Website, Formular und Schritt.').waitFor();
assert.match(await site('kopie.example.test').innerText(), /3\s*zuletzt heute\s*Fußzeile\s*Prüfung gestartet\s*3/);
assert.match(await site('ohne Adresse').innerText(), /Formular nicht bekannt|Fußzeile/);
assert.equal(await allowButton('ohne Adresse').count(), 0, 'a call without a web page cannot be allowed');
await assertTouchable(admin, allowButton('kopie.example.test'));
await images(admin, 'breakdown', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
await images(admin, 'breakdown-end', breakdown.getByText('lässt sich fälschen', { exact: false }));
// The assistant reads the same numbers.
const told = assistant('signup_protection_rejections', { reason: 'bad_origin' });
assert.match(told, /kopie\.example\.test/);
assert.match(told, /Fußzeile/);
// Allowing asks first; "Abbrechen" changes nothing.
const question = admin.getByTestId('confirm');
await allowButton('kopie.example.test').click();
await question.getByText('Formulare auf kopie.example.test werden ab sofort angenommen.', { exact: false }).waitFor();
await question.locator('strong').getByText('kopie.example.test', { exact: true }).waitFor();
await images(admin, 'breakdown-confirm', question.getByRole('heading'));
await question.getByRole('button', { name: 'Abbrechen' }).click();
await question.waitFor({ state: 'hidden' });
assert.equal((await task('https://kopie.example.test')).status(), 403, 'still foreign');
await allowButton('kopie.example.test').click();
await question.getByRole('button', { name: 'Website erlauben' }).click();
await breakdown.getByText('kopie.example.test ist jetzt erlaubt.', { exact: false }).waitFor();
await site('kopie.example.test').getByText('inzwischen erlaubt', { exact: false }).waitFor();
assert.equal(await allowButton('kopie.example.test').count(), 0);
assert.equal((await task('https://kopie.example.test')).status(), 200, 'the website is accepted now');
await images(admin, 'breakdown-allowed', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
await admin.keyboard.press('Escape');
await breakdown.waitFor({ state: 'hidden' });
await tab('Formulare und Seiten').click();
assert.equal(await admin.getByLabel('Adressen Ihrer Website').inputValue(), 'www.example.test\nkopie.example.test');
// Loading, load error with "try again", and nothing broken down yet (answers made up for the pictures).
{
  const rejections = '**/admin/api/signup-protection/rejections?*';
  let answer;
  const waiting = new Promise((resolve) => (answer = resolve));
  await admin.route(rejections, async (route) => {
    await waiting;
    await route.fulfill({ status: 500, json: {} });
  }, { times: 1 });
  await tab('Überblick').click();
  await foreignReason.click();
  await breakdown.getByLabel('Wird geladen').waitFor();
  await images(admin, 'breakdown-loading', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
  answer();
  await breakdown.getByText('Ihre Zahlen sind nicht verloren.', { exact: false }).waitFor();
  await images(admin, 'breakdown-error', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
  await breakdown.getByRole('button', { name: 'Erneut versuchen' }).click();
  await site('kopie.example.test').waitFor();
  await admin.keyboard.press('Escape');
  await breakdown.waitFor({ state: 'hidden' });
  await admin.route(rejections, (route) => route.fulfill({ json: { total: 0, sites: [] } }), { times: 1 });
  await foreignReason.click();
  await breakdown.getByText('Noch nichts aufgeschlüsselt.', { exact: false }).waitFor();
  await breakdown.getByText('Letzte 30 Tage', { exact: true }).waitFor();
  await images(admin, 'breakdown-empty', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
  await admin.keyboard.press('Escape');
  await breakdown.waitFor({ state: 'hidden' });
}

// The keyboard alone: the reason opens with Enter, focus stays in the window, is visible and returns to the reason.
{
  const focused = () => admin.evaluate(() => {
    const e = document.activeElement;
    const style = getComputedStyle(e);
    return { name: e.getAttribute('aria-label') || e.textContent.trim().replace(/\s+/g, ' '),
      inside: !!e.closest('[data-testid=breakdown]'), ring: style.boxShadow !== 'none' || style.outlineStyle !== 'none' };
  });
  await admin.reload();
  await foreignReason.waitFor();
  await admin.getByLabel('Eingang').focus();
  for (let i = 0; i < 20 && !(await foreignReason.evaluate((e) => e === document.activeElement)); i++) await admin.keyboard.press('Tab');
  assert.ok((await focused()).ring, 'the focused reason shows a ring');
  await admin.keyboard.press('Enter');
  await site(LONG_HOST).waitFor();
  const order = [];
  for (let i = 0; i < 4; i++) {
    await admin.keyboard.press('Tab');
    const now = await focused();
    assert.ok(now.inside, `focus stays in the window: ${now.name}`);
    assert.ok(now.ring, `focus is visible: ${now.name}`);
    order.push(now.name);
  }
  assert.ok(order.includes('Diese Website erlauben') && order.some((n) => n.includes('Schließen')), order.join(' → '));
  for (let i = 0; i < 4 && (await focused()).name !== 'Diese Website erlauben'; i++) await admin.keyboard.press('Tab');
  if (IMAGES) {
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(admin, mode);
      await foto(admin, `${IMAGES}/breakdown-focus-desktop-${mode}.png`, { caption: CAPTIONS['breakdown-focus'], behalten: true });
    }
    writeFileSync(`${IMAGES}/breakdown-accessibility.txt`, `Tab order: ${order.join(' → ')}\n\n${await breakdown.ariaSnapshot()}\n`);
  }
  await admin.keyboard.press('Escape');
  await breakdown.waitFor({ state: 'hidden' });
  assert.ok(await foreignReason.evaluate((e) => e === document.activeElement), 'focus returns to the reason');
}
// 200 % zoom on a laptop: half the width and height in CSS pixels, twice the pixels.
{
  const zoomed = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 640, height: 400 }, deviceScaleFactor: 2, storageState: await admin.context().storageState() });
  const page = await zoomed.newPage();
  await page.goto(`${BASE}/admin/bot-protection`);
  await page.getByTestId('reasons').getByRole('button', { name: /Von einer fremden Website/ }).click();
  const dialog = page.getByTestId('breakdown');
  await dialog.getByRole('button', { name: 'Diese Website erlauben' }).waitFor();
  const onScreen = async (element, what) => {
    const box = await element.boundingBox();
    assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= 640 && box.y + box.height <= 400, `${what} is on screen at 200 %`);
  };
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(page, mode);
    await onScreen(dialog.getByRole('heading'), 'title');
    await onScreen(dialog.getByRole('button', { name: 'Schließen' }), 'close');
    if (IMAGES) await foto(page, `${IMAGES}/breakdown-zoom-desktop-${mode}.png`, { caption: CAPTIONS['breakdown-zoom'] });
  }
  const last = dialog.getByRole('button', { name: 'Diese Website erlauben' }).last();
  await last.scrollIntoViewIfNeeded();
  await onScreen(last, 'the last button');
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'no sideways scrolling at 200 %');
  await zoomed.close();
}
// What was sent without a solved task stands under its own reason, as a sent signup and not as a started check.
await admin.reload();
await reasons.getByRole('button', { name: /Ohne gelöste Aufgabe abgeschickt/ }).click();
assert.match(await site('kopie.example.test').innerText(), /Fußzeile\s*Anmeldung abgeschickt/);
assert.equal(await breakdown.getByText('Prüfung gestartet', { exact: true }).count(), 0);
await images(admin, 'breakdown-steps', breakdown.getByRole('heading', { name: 'Ohne gelöste Aufgabe abgeschickt' }));
await admin.keyboard.press('Escape');
await breakdown.waitFor({ state: 'hidden' });
// Many websites (real rejections, over the limit of 20 names a day), and a refusal to allow one far down the list.
for (let i = 1; i <= 22; i++) assert.equal((await task(`https://seite-${i}.example.test`)).status(), 403);
const ownHosts = ['www.example.test', 'kopie.example.test'];
assistant('signup_protection_save', { form_hosts: [...ownHosts, ...Array.from({ length: 18 }, (_, i) => `filiale-${i + 1}.example.test`)] });
await admin.reload();
for (const [device, viewport] of [['phone', PHONE], ['tablet', TABLET], ['desktop', DESKTOP]]) {
  await admin.setViewportSize(viewport);
  await foreignReason.click();
  const entryOf = breakdown.getByTestId('site').filter({ has: admin.getByRole('button', { name: 'Diese Website erlauben' }) }).last();
  await entryOf.getByRole('button', { name: 'Diese Website erlauben' }).click();
  await question.getByRole('button', { name: 'Website erlauben' }).click();
  const refusal = entryOf.getByRole('alert');
  await refusal.getByText('höchstens 20 Websites', { exact: false }).waitFor();
  const box = await refusal.boundingBox();
  const list = await breakdown.getByTestId('breakdown-body').boundingBox();
  assert.ok(box.y >= list.y - 1 && box.y + box.height <= list.y + list.height + 1, `${device}: the refusal is in sight`);
  assert.ok(await refusal.evaluate((e) => e.parentElement === document.activeElement), `${device}: the refusal has the focus`);
  if (IMAGES) {
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(admin, mode);
      await foto(admin, `${IMAGES}/breakdown-refused-${device}-${mode}.png`, { handy: device === 'phone', caption: CAPTIONS['breakdown-refused'] });
    }
  }
  await admin.keyboard.press('Escape');
  await breakdown.waitFor({ state: 'hidden' });
}
await admin.setViewportSize(DESKTOP);
assistant('signup_protection_save', { form_hosts: ownHosts });
await admin.reload();
await foreignReason.click();
await site('weitere').getByText('Adressen, die an einem Tag über der Grenze von 20 lagen.').waitFor();
await images(admin, 'breakdown-full', breakdown.getByText('lässt sich fälschen', { exact: false }));
await admin.setViewportSize(PHONE);
await breakdown.getByText('lässt sich fälschen', { exact: false }).scrollIntoViewIfNeeded();
for (const fixed of [breakdown.getByRole('heading'), breakdown.getByRole('button', { name: 'Schließen' })]) {
  const box = await fixed.boundingBox();
  assert.ok(box.y >= 0 && box.y + box.height <= PHONE.height, 'title and close button stay on screen');
}
await breakdown.getByRole('button', { name: 'Schließen' }).click();
await admin.setViewportSize(DESKTOP);
await breakdown.waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- Loading, load error, and looking without the right to change
const settings = '**/admin/api/signup-protection';
let finish;
const held = new Promise((resolve) => (finish = resolve));
await admin.route(settings, async (route) => {
  await held;
  await route.fulfill({ status: 500, json: {} });
});
await admin.goto(`${BASE}/admin/bot-protection`);
await admin.getByLabel('Wird geladen').waitFor();
await images(admin, 'loading', null);
finish();
await admin.getByText('Die Seite lässt sich gerade nicht laden.').waitFor();
await images(admin, 'load-error', null);
await assertTouchable(admin, admin.getByRole('button', { name: 'Erneut versuchen' }));
await admin.unroute(settings);
await admin.getByRole('button', { name: 'Erneut versuchen' }).click();
await entry('system').waitFor();
// What a person without the right to change sees (the server refuses the change itself, tested in Rust).
await admin.route('**/admin/api/session', async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  await route.fulfill({ response, json: { ...session, superadmin: false, rechte: session.rechte.filter((r) => r !== 'kunde.verwalten') } });
});
await admin.goto(`${BASE}/admin/bot-protection`);
await tab('Formulare und Seiten').click();
await admin.getByText('Sie können alles ansehen.').waitFor();
assert.equal(await admin.getByRole('button', { name: 'Speichern' }).count(), 0);
await images(admin, 'read-only', null);
await tab('Überblick').click();
await foreignReason.click();
await site(LONG_HOST).waitFor();
assert.equal(await breakdown.getByRole('button', { name: 'Diese Website erlauben' }).count(), 0, 'nothing to allow without the right');
await breakdown.getByText('Websites erlauben darf, wer', { exact: false }).waitFor();
await images(admin, 'breakdown-read-only', breakdown.getByRole('heading', { name: 'Von einer fremden Website' }));
await admin.keyboard.press('Escape');
await admin.unroute('**/admin/api/session');

// ---------------------------------------------------------------- Turnstile: both keys are entered at the form
// Card 0093463C: site key and secret key are a pair per form, the secret key is never shown again.
await admin.goto(`${BASE}/admin/forms`);
await admin.getByRole('button', { name: 'Neues Formular' }).click();
await editor.getByLabel('Name', { exact: true }).fill('Kontaktseite');
await editor.getByRole('group', { name: 'Schutz vor Bots' }).getByRole('radio', { name: /^Cloudflare Turnstile/ }).check();
const siteKey = editor.getByRole('textbox', { name: 'Site Key' });
const secretKey = editor.getByLabel('Secret Key', { exact: true });
await siteKey.fill('0x4AAAA-beispiel');
await secretKey.fill('turnstile-geheim');
await images(admin, 'form-turnstile-keys', siteKey, false, {
  caption: 'Hier prüfen: Site Key und Secret Key stehen direkt am Formular, benannt wie in Cloudflare.',
});
await secretKey.fill('');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Für die Sicherheitsprüfung fehlt der Secret Key von Cloudflare Turnstile.').waitFor();
await images(admin, 'form-turnstile-secret-missing', secretKey, false, {
  caption: 'Hier prüfen: Ohne Secret Key lässt sich ein Formular mit Turnstile nicht speichern.',
});
await secretKey.fill('turnstile-geheim');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Code für „Kontaktseite“').waitFor();
await admin.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await admin.getByRole('button', { name: '„Kontaktseite“ bearbeiten' }).click();
assert.equal(await secretKey.inputValue(), '', 'the secret key is never shown');
assert.equal(await secretKey.getAttribute('placeholder'), 'hinterlegt – leer = unverändert');
await images(admin, 'form-turnstile-saved', siteKey, false, {
  caption: 'Hier prüfen: Nach dem Speichern bleibt der Secret Key verborgen; leer heißt unverändert.',
});
// Saving with the empty field keeps the saved key.
await editor.getByRole('button', { name: 'Speichern' }).click();
await editor.waitFor({ state: 'hidden' });
await admin.getByRole('button', { name: '„Kontaktseite“ bearbeiten' }).click();
assert.equal(await secretKey.getAttribute('placeholder'), 'hinterlegt – leer = unverändert');
await admin.keyboard.press('Escape');

assert.deepEqual(errors, [], 'no errors in the browser');
await browser.close();
console.log('Signup protection: green.');
