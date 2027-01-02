// Browser E2E of password login against the real program, MariaDB and Mailpit: invitation, new and
// remembered device, second factor, reconfirmation, „Passwort vergessen“, lockout.
// Run through scripts/e2e.sh (sets BASE, MAILPIT_API, EINLADUNG from `newsletter benutzer anlegen`, DB_CONTAINER
// and DB_NAME). With BILDER=<dir> it also writes pictures of every state (light and dark, phone and computer;
// scripts/bilder-anmeldung.sh). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, createHmac } from 'node:crypto';
import http from 'node:http';
import { mkdirSync } from 'node:fs';

const { BASE, MAILPIT_API: API, EINLADUNG, BILDER, EINLADUNG3, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && EINLADUNG && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, EINLADUNG, DB_CONTAINER oder DB_NAME fehlt');
const WER = 'mia.muster@example.test';
const warte = (ms) => new Promise((ok) => setTimeout(ok, ms));
const FEHLGESCHLAGEN = 'Anmeldung fehlgeschlagen. Bitte E-Mail und Passwort prüfen oder „Passwort vergessen“ wählen.';
if (BILDER) mkdirSync(BILDER, { recursive: true });

const browser = await chromium.launch();
const fehler = [];
const ANSICHTEN = { handy: { width: 390, height: 844 }, rechner: { width: 1280, height: 860 } };

async function neueSeite() {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport: ANSICHTEN.rechner });
  const p = await ctx.newPage();
  // Content security policy violations and script errors count as failures.
  p.on('console', (m) => {
    if (m.type() === 'error' && !/status of (4\d\d|503)/.test(m.text())) fehler.push(m.text());
  });
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

/** Picture of the current state in all four variants; no horizontal scrolling in any. */
async function bild(p, name) {
  for (const [ansicht, groesse] of Object.entries(ANSICHTEN)) {
    await p.setViewportSize(groesse);
    for (const farbe of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: farbe });
      await warte(BILDER ? 250 : 0);
      const breite = await p.evaluate(() => [document.documentElement.scrollWidth, innerWidth]);
      assert.ok(breite[0] <= breite[1], `${name} ${ansicht}: Querscrollen ${breite}`);
      if (BILDER) await p.screenshot({ path: `${BILDER}/${name}-${ansicht}-${farbe === 'light' ? 'hell' : 'dunkel'}.png`, fullPage: true });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(ANSICHTEN.rechner);
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const knopf = (p, name) => p.getByRole('button', { name, exact: true });

/** Code field in the style of the Fleet login: six boxes over the real input field, `n` of them filled. */
async function kaesten(p, n) {
  await p.locator('.code-box').nth(5).waitFor();
  assert.equal(await p.locator('.code-box').count(), 6);
  await p.waitForFunction((n) => document.querySelectorAll('.code-box.filled').length === n, n);
}
/** The step indicator „1 Anmelden – 2 Bestätigen“ is on step 2. */
const schritt2 = (p) => p.locator('[aria-label="Anmeldung, Schritt 2 von 2"]').waitFor();

/** Text of the newest mail to the address that matches the pattern. */
async function mail(muster, seit) {
  for (let i = 0; i < 100; i++) {
    const liste = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:${WER}`)}`)).json();
    for (const m of liste.messages ?? []) {
      if (Date.parse(m.Created) < seit) continue;
      const voll = await (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
      const treffer = voll.Text.match(muster);
      if (treffer) return treffer[1] ?? treffer[0];
    }
    await warte(150);
  }
  assert.fail(`keine Mail mit ${muster}`);
}

/** RFC 6238, like an authenticator app. `schritt` +1: every code is valid only once. */
function totp(base32, schritt = 0) {
  const abc = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  let bits = '';
  for (const c of base32.replace(/\s/g, '')) bits += abc.indexOf(c).toString(2).padStart(5, '0');
  const schluessel = Buffer.from(bits.match(/.{8}/g).map((b) => parseInt(b, 2)));
  const zaehler = Buffer.alloc(8);
  zaehler.writeBigUInt64BE(BigInt(Math.floor(Date.now() / 30000) + schritt));
  const h = createHmac('sha1', schluessel).update(zaehler).digest();
  const o = h[19] & 15;
  return String((h.readUInt32BE(o) & 0x7fffffff) % 1_000_000).padStart(6, '0');
}

async function anmeldeformular(p, passwort) {
  await p.goto(`${BASE}/admin`);
  await h1(p, 'Willkommen zurück.');
  await p.getByLabel('E-Mail-Adresse').fill(WER);
  await p.getByLabel('Passwort', { exact: true }).fill(passwort);
  await knopf(p, 'Anmelden').click();
}

// ---------------------------------------------------------------- Invitation: password or passkey
const p = await neueSeite();
await p.goto(EINLADUNG);
await h1(p, 'Willkommen, Mia Muster.');
await p.getByRole('button', { name: /^Passkey/ }).waitFor();
await bild(p, '01-einladung-wahl');
await p.getByRole('button', { name: /^Passwort/ }).click();
const neu = p.getByLabel('Neues Passwort');
await neu.fill('kurz');
await knopf(p, 'Passwort speichern').click();
await p.getByText(/mindestens 12 Zeichen/i).first().waitFor();
await bild(p, '02-einladung-passwort-zu-kurz');
await knopf(p, 'Passwort vorschlagen').click();
await p.waitForFunction(() => document.querySelector('#neues-passwort').value.length >= 12);
const passwort = await neu.inputValue();
assert.equal(await neu.getAttribute('type'), 'text', 'Vorschlag ist lesbar');
assert.equal(await p.getByText(/braucht mindestens/).count(), 0, 'alte Meldung ist weg');
await bild(p, '03-einladung-passwort-vorschlag');
await knopf(p, 'Passwort speichern').click();
await h1(p, 'Passwort gespeichert');
await bild(p, '04-einladung-fertig');

// ---------------------------------------------------------------- New device: code by mail, then remembered
const q = await neueSeite();
await q.goto(`${BASE}/admin`);
await h1(q, 'Willkommen zurück.');
await bild(q, '05-anmelden');
await anmeldeformular(q, 'falsch-aber-lang-genug');
await q.getByText(FEHLGESCHLAGEN).waitFor();
await bild(q, '06-anmelden-falsch');
let seit = Date.now() - 1000;
await anmeldeformular(q, passwort);
await h1(q, 'Neues Gerät bestätigen');
await q.getByText(/Keine E-Mail\? Schauen Sie im Spam-Ordner nach/).waitFor();
await schritt2(q);
await kaesten(q, 0);
await bild(q, '07-neues-geraet-code');
const code = await mail(/Anmelde-Code: (\d{6})/, seit);
// The mail code is not checked on its own (the tick „Gerät merken“ only comes after it), but with the button.
await q.getByLabel('Anmelde-Code').fill(code === '000000' ? '111111' : '000000');
await kaesten(q, 6);
await knopf(q, 'Bestätigen & anmelden').click();
await q.getByText(/Der Code stimmt nicht/).waitFor();
await kaesten(q, 0);
await bild(q, '08-code-falsch');
await q.getByLabel('Anmelde-Code').fill(code);
await warte(600);
await q.locator('h1').filter({ hasText: 'Neues Gerät bestätigen' }).waitFor();
await q.getByLabel('Dieses Gerät 90 Tage merken').check();
await knopf(q, 'Bestätigen & anmelden').click();
await h1(q, 'Übersicht');
// Remembered: log in again without a session, with no code at all.
await q.context().clearCookies({ name: 'nl_verwaltung' });
await anmeldeformular(q, passwort);
await h1(q, 'Übersicht');

// ---------------------------------------------------------------- Connect assistants with a password
const assistent = http.createServer((_, antwort) => antwort.end('verbunden'));
await new Promise((ok) => assistent.listen(0, '127.0.0.1', ok));
const RUECK = `http://localhost:${assistent.address().port}/callback`;
const reg = await (
  await fetch(`${BASE}/oauth/register`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ client_name: 'Beispiel-Assistent', redirect_uris: [RUECK] }),
  })
).json();
const anfrageOauth = new URLSearchParams({
  response_type: 'code',
  client_id: reg.client_id,
  redirect_uri: RUECK,
  code_challenge: createHash('sha256').update('v'.repeat(50)).digest('base64url'),
  code_challenge_method: 'S256',
  resource: `${BASE}/mcp`,
  state: 'anmeldung-e2e',
});
const o = await neueSeite();
await o.goto(`${BASE}/oauth/authorize?${anfrageOauth}`);
await o.getByText('Beispiel-Assistent').first().waitFor();
await bild(o, '09-assistent-verbinden');
await o.getByLabel('E-Mail-Adresse').fill(WER);
await o.getByLabel('Passwort', { exact: true }).fill(passwort);
seit = Date.now() - 1000;
await knopf(o, 'Anmelden und verbinden').click();
await o.getByLabel('Code aus der E-Mail').waitFor();
await kaesten(o, 0);
await bild(o, '10-assistent-code');
await o.getByLabel('Code aus der E-Mail').fill(await mail(/Anmelde-Code: (\d{6})/, seit));
await kaesten(o, 6);
await knopf(o, 'Anmelden und verbinden').click();
await o.waitForURL(/\/callback\?.*code=/);

/** Redeems the code of the answer and returns the access token. */
async function redeem(page) {
  const answer = await fetch(`${BASE}/oauth/token`, {
    method: 'POST',
    body: new URLSearchParams({
      grant_type: 'authorization_code',
      code: new URL(page.url()).searchParams.get('code'),
      redirect_uri: RUECK,
      client_id: reg.client_id,
      code_verifier: 'v'.repeat(50),
      resource: `${BASE}/mcp`,
    }),
  });
  assert.equal(answer.status, 200);
  return (await answer.json()).access_token;
}
/** Status of a tool list over /mcp. */
const mcpStatus = async (access) =>
  (
    await fetch(`${BASE}/mcp`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', Authorization: `Bearer ${access}` },
      body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/list' }),
    })
  ).status;
let access = await redeem(o);
assert.equal(await mcpStatus(access), 200);

// ---------------------------------------------------------------- Account: devices, second factor
await q.goto(`${BASE}/admin/account`);
await h1(q, 'Mein Konto');
const gemerkt = q.getByRole('list', { name: 'Gemerkte Geräte' });
await gemerkt.getByRole('button', { name: /entfernen/ }).first().waitFor();
const assistants = q.getByRole('list', { name: 'Verbundene Assistenten' });
await assistants.getByText('Beispiel-Assistent').waitFor();
await bild(q, '11-konto');

// Only the assistant is connected besides this device: the button is there and disconnects it too.
const devices = q.getByRole('list', { name: 'Angemeldete Geräte' });
for (let n = await devices.getByRole('listitem').count(); n > 1; n--) {
  await devices.getByRole('button', { name: /abmelden$/ }).first().click();
  await q.waitForFunction((n) => document.querySelectorAll('ul[aria-label="Angemeldete Geräte"] li').length === n, n - 1);
}
await knopf(q, 'Überall außer hier abmelden').click();
await q.getByText('Alle anderen Geräte sind abgemeldet, verbundene Assistenten sind getrennt.').waitFor();
await q.getByText('Sie sind nur auf diesem Gerät angemeldet, kein Assistent ist verbunden.').waitFor();
assert.equal(await assistants.count(), 0);
assert.equal(await mcpStatus(access), 401);
await bild(q, '23-konto-ueberall-abgemeldet');

/** Connects the assistant again from this browser (a remembered device needs no code). */
async function connectAgain() {
  const c = await q.context().newPage();
  await c.goto(`${BASE}/oauth/authorize?${anfrageOauth}`);
  await c.getByLabel('E-Mail-Adresse').fill(WER);
  await c.getByLabel('Passwort', { exact: true }).fill(passwort);
  await knopf(c, 'Anmelden und verbinden').click();
  await c.waitForURL(/\/callback\?.*code=/);
  access = await redeem(c);
  await c.close();
  assert.equal(await mcpStatus(access), 200);
}
await connectAgain();
await knopf(q, 'Zweite Stufe einschalten').click();
const dialog = q.getByRole('dialog');
await dialog.getByRole('img', { name: 'QR-Code für die Authenticator-App' }).waitFor();
const geheimnis = (await dialog.getByTestId('geheimnis').innerText()).replace(/\s/g, '');
await kaesten(q, 0);
await bild(q, '12-zweite-stufe-qr');
await dialog.getByLabel('Code aus der App').fill(totp(geheimnis));
await kaesten(q, 6);
await knopf(dialog, 'Einschalten').click();
const liste = dialog.getByRole('list', { name: 'Wiederherstellungscodes' });
await liste.waitFor();
const codes = await liste.locator('li').allInnerTexts();
assert.equal(codes.length, 10);
await bild(q, '13-wiederherstellungscodes');
await knopf(dialog, 'Codes sind gesichert').click();
await q.getByText('Die zweite Stufe ist eingeschaltet.').waitFor();
await bild(q, '14-konto-zweistufig');

// ---------------------------------------------------------------- Second factor at login
const r = await neueSeite();
await anmeldeformular(r, passwort);
await h1(r, 'Code aus der App');
await schritt2(r);
await kaesten(r, 0);
await bild(r, '15-anmelden-zweite-stufe');
await r.getByLabel('Code', { exact: true }).fill(totp(geheimnis, 1));
await h1(r, 'Übersicht');

// ---------------------------------------------------------------- Reconfirmation with password and code
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
  'UPDATE sessions SET confirmed_at = confirmed_at - INTERVAL 10 MINUTE']);
await r.goto(`${BASE}/admin/account`);
await h1(r, 'Mein Konto');
await r.getByRole('list', { name: 'Verbundene Assistenten' }).getByText('Beispiel-Assistent').waitFor();
await knopf(r, 'Passwort ändern').click();
await r.getByRole('dialog').getByText('Verbundene Assistenten werden getrennt', { exact: false }).waitFor();
await bild(r, '24-passwort-aendern');
await r.getByRole('dialog').getByLabel('Neues Passwort').fill(`${passwort}-neu`);
await knopf(r.getByRole('dialog'), 'Passwort speichern').click();
const frage = r.getByRole('dialog').filter({ hasText: 'Bitte bestätigen Sie' });
await frage.getByLabel('Passwort', { exact: true }).waitFor();
await bild(r, '16-bestaetigen-mit-passwort');
await frage.getByLabel('Passwort', { exact: true }).fill(passwort);
await frage.getByRole('button', { name: 'Wiederherstellungscode verwenden' }).click();
await frage.getByLabel('Wiederherstellungscode').fill(codes[0]);
await knopf(frage, 'Mit Passwort bestätigen').click();
await r.getByText('Passwort gespeichert. Auf anderen Geräten müssen Sie sich neu anmelden, verbundene Assistenten sind getrennt.').waitFor();
await r.getByText('kein Assistent ist verbunden', { exact: false }).waitFor();
assert.equal(await mcpStatus(access), 401);
await bild(r, '25-passwort-gespeichert');
assistent.close();

// ---------------------------------------------------------------- Forgot password
const s = await neueSeite();
await s.goto(`${BASE}/admin`);
await h1(s, 'Willkommen zurück.');
seit = Date.now() - 1000;
await s.getByRole('button', { name: /Link per E-Mail anfordern/ }).click();
await s.getByLabel('E-Mail-Adresse').fill(WER);
await bild(s, '17-vergessen');
await knopf(s, 'Link anfordern').click();
await s.getByText(/Wenn die Adresse einen Zugang hat/).waitFor();
await bild(s, '18-vergessen-gesendet');
const link = await mail(/(http\S+\/setup\?token=\S+)/, seit);
await s.goto(link);
await h1(s, 'Willkommen, Mia Muster.');
await s.getByRole('button', { name: /^Passwort/ }).click();
await knopf(s, 'Passwort vorschlagen').click();
await s.waitForFunction(() => document.querySelector('#neues-passwort').value.length >= 12);
const zweites = await s.getByLabel('Neues Passwort').inputValue();
await bild(s, '19-vergessen-neues-passwort');
// A wrong app code is reported at the code field, not at the password.
await kaesten(s, 0);
await s.getByLabel('Code aus der App', { exact: true }).fill('000000');
await kaesten(s, 6);
await knopf(s, 'Passwort speichern').click();
await s.locator('#einrichten-code-fehler').filter({ hasText: 'Der Code stimmt nicht.' }).waitFor();
assert.equal(await s.locator('#neues-passwort').getAttribute('aria-invalid'), null);
await bild(s, '22-vergessen-code-falsch');
await s.getByRole('button', { name: 'Wiederherstellungscode verwenden' }).click();
await s.getByLabel('Wiederherstellungscode').fill(codes[1]);
await knopf(s, 'Passwort speichern').click();
await h1(s, 'Passwort gespeichert');
// The old session is ended.
await r.reload();
await h1(r, 'Willkommen zurück.');

// ---------------------------------------------------------------- Mail server broken
// Only in the picture run (scripts/bilder-anmeldung.sh): needs a second invitation and stops the test mail server.
const { EINLADUNG2, MAIL_CONTAINER } = process.env;
if (EINLADUNG2) {
  const u = await neueSeite();
  await u.goto(EINLADUNG2.match(/http\S+\/setup\?token=\S+/)[0]);
  await u.getByRole('button', { name: /^Passwort/ }).click();
  await knopf(u, 'Passwort vorschlagen').click();
  await u.waitForFunction(() => document.querySelector('#neues-passwort').value.length >= 12);
  const dritte = await u.getByLabel('Neues Passwort').inputValue();
  await knopf(u, 'Passwort speichern').click();
  await h1(u, 'Passwort gespeichert');
  execFileSync('docker', ['stop', MAIL_CONTAINER]);
  const v = await neueSeite();
  await v.goto(`${BASE}/admin`);
  await v.getByLabel('E-Mail-Adresse').fill('tom.muster@example.test');
  await v.getByLabel('Passwort', { exact: true }).fill(dritte);
  await v.getByRole('button', { name: /^Anmelden/ }).click();
  await v.getByText(/Code konnte gerade nicht verschickt werden/).waitFor();
  await bild(v, '21-mailserver-gestoert');
  execFileSync('docker', ['start', MAIL_CONTAINER]);
}

// ---------------------------------------------------------------- Passkey offered by the autofill
// Its own person and a virtual authenticator. Chromium cannot show the suggestion list headless: with presence
// simulation on a request picks the passkey at once, with it off the request stays pending like an unused list.
// The setting counts for requests made after it is changed.
{
  const context = await neueSeite();
  await context.addInitScript(() => {
    window.passkeyRequests = [];
    const get = navigator.credentials.get.bind(navigator.credentials);
    navigator.credentials.get = (options) => {
      const entry = { mediation: options.mediation ?? 'modal', allowed: options.publicKey.allowCredentials.length, signal: options.signal };
      window.passkeyRequests.push(entry);
      return get(options);
    };
  });
  const cdp = await context.context().newCDPSession(context);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
  const presence = (enabled) => cdp.send('WebAuthn.setAutomaticPresenceSimulation', { authenticatorId, enabled });
  const requests = () => context.evaluate(() => window.passkeyRequests.map((r) => ({ mediation: r.mediation, allowed: r.allowed, aborted: r.signal?.aborted ?? false })));
  const pending = () => context.waitForFunction(() => window.passkeyRequests.at(-1)?.mediation === 'conditional' && !window.passkeyRequests.at(-1).signal.aborted);
  const signOut = async () => {
    await context.context().clearCookies();
    await context.goto(`${BASE}/admin`);
    await h1(context, 'Willkommen zurück.');
  };

  await context.goto(EINLADUNG3.match(/http\S+\/setup\?token=\S+/)[0]);
  await context.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
  await context.getByRole('button', { name: 'Passkey einrichten' }).click();
  await context.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();

  // Nothing is chosen yet: the offer waits, the field asks Safari for passkeys, the button stays.
  await presence(false);
  await signOut();
  assert.equal(await context.getByLabel('E-Mail-Adresse').getAttribute('autocomplete'), 'username webauthn');
  await pending();
  assert.deepEqual(await requests(), [{ mediation: 'conditional', allowed: 0, aborted: false }]);
  await context.getByLabel('E-Mail-Adresse').click();
  await knopf(context, 'Mit Passkey anmelden').waitFor();
  await bild(context, '24-passkey-autofill');

  // Leaving for "Passwort vergessen" ends the offer, coming back renews it.
  await context.getByRole('button', { name: /Passwort vergessen/ }).click();
  await context.waitForFunction(() => window.passkeyRequests[0].signal.aborted);
  await context.getByRole('link', { name: 'Zurück zur Anmeldung' }).click();
  await pending();

  // The button ends the pending offer and opens the ordinary passkey dialog.
  await presence(true);
  await knopf(context, 'Mit Passkey anmelden').click();
  await context.waitForFunction(() => window.passkeyRequests.at(-1).mediation === 'modal');
  assert.deepEqual((await requests()).map((r) => [r.mediation, r.aborted]), [['conditional', true], ['conditional', true], ['modal', false]]);
  const signedIn = () => context.waitForFunction(() => !document.querySelector('#anmelden-email') && !document.querySelector('h1')?.textContent.includes('Willkommen zurück'));
  await signedIn();

  // Choosing the offered passkey signs in without any click.
  await context.context().clearCookies();
  await context.goto(`${BASE}/admin`);
  // A page that has not rendered yet would pass `signedIn`: first wait until the login form made its offer.
  await context.waitForFunction(() => window.passkeyRequests.length > 0);
  await signedIn();
  assert.deepEqual((await requests()).map((r) => r.mediation), ['conditional']);
  await bild(context, '25-passkey-autofill-angemeldet');

  // Many page loads never use up the button's attempts.
  await presence(false);
  for (let i = 0; i < 12; i++) await signOut();
  await pending(); // otherwise the last offer could still start after presence is switched on
  await presence(true);
  await knopf(context, 'Mit Passkey anmelden').click();
  await signedIn();
  await context.close();
}

// ---------------------------------------------------------------- Locked
const t = await neueSeite();
for (let i = 0; i < 5; i++) {
  await anmeldeformular(t, 'falsch-aber-lang-genug');
  await t.locator('[role=alert]').first().waitFor();
}
await t.getByText(/Zu viele Versuche\. Die Anmeldung über diesen Internetanschluss ist bis \d\d:\d\d Uhr gesperrt/).waitFor();
await t.getByText(/Nutzen Sie eine Authenticator-App, geht das erst ab \d\d:\d\d Uhr/).waitFor();
assert.ok(await t.getByRole('button', { name: /^Anmelden/ }).isDisabled());
await bild(t, '20-gesperrt');
// The assistant names the same lockout, with its end.
const u = await neueSeite();
await u.goto(`${BASE}/oauth/authorize?${anfrageOauth}`);
await u.getByLabel('E-Mail-Adresse').fill(WER);
await u.getByLabel('Passwort', { exact: true }).fill(passwort);
await knopf(u, 'Anmelden und verbinden').click();
await u.getByText(/^Zu viele Versuche\. Die Anmeldung ist bis \d\d:\d\d Uhr gesperrt\.$/).waitFor();
await bild(u, '23-assistent-gesperrt');
assert.ok(zweites !== passwort);

assert.deepEqual(fehler, []);
await browser.close();
console.log('Anmeldung im Browser: grün.');
