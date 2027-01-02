import { setStatus } from './contact-filters.mjs';
// Browser E2E of the administration interface against the real program, MariaDB and Mailpit.
// Run through scripts/e2e.sh (sets BASE, MAILPIT_API, VERWALTER_LINK from `newsletter benutzer anlegen` as well as
// DB_CONTAINER and DB_NAME, to make a session age).
// Login by passkey only: Chromium gets a virtual authenticator per page (CDP WebAuthn), which answers like
// a device with a fingerprint reader. At the end an assistant connects through OAuth and calls an
// MCP tool.
// Addresses only under example.test. No test opens mailto:, tel: or sms: (the pages contain none).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import http from 'node:http';
import { readFile } from 'node:fs/promises';
import { mailView, plainVersion, mailJa } from '../scripts/browser-hilfen.mjs';
import { ansichten as sprungAnsichten, messen as sprungMessen, tabelle as sprungTabelle } from './laden-sprung.mjs';
import { fileURLToPath } from 'node:url';

const BASE = process.env.BASE;
const API = process.env.MAILPIT_API;
const VERWALTER_LINK = process.env.VERWALTER_LINK;
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER oder DB_NAME fehlt');
const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1';
const warte = (ms) => new Promise((ok) => setTimeout(ok, ms));
const FEHLGESCHLAGEN = 'Anmeldung fehlgeschlagen. Bitte Passkey prüfen oder einen Link per E-Mail anfordern.';

/** Puts the last passkey check of all sessions 10 minutes into the past (instead of waiting). */
const bestaetigungAltern = () =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
    'UPDATE sessions SET confirmed_at = confirmed_at - INTERVAL 10 MINUTE']);

// CONFIRMATION_SHOTS=<folder>: keeps screenshots of the confirmation dialog (light and dark).
const CONFIRMATION_SHOTS = process.env.CONFIRMATION_SHOTS;
const confirmDialog = (p) => p.getByRole('dialog', { name: 'Bitte bestätigen Sie, dass Sie es sind' });

async function shootConfirmation(p, name) {
  if (!CONFIRMATION_SHOTS) return;
  // The test may have pinned a theme ("Darstellung"), so switch the class the app itself uses.
  const pinned = await p.evaluate(() => document.documentElement.classList.contains('dark'));
  const show = (dark) => p.evaluate((d) => document.documentElement.classList.toggle('dark', d), dark);
  for (const scheme of ['light', 'dark']) {
    await show(scheme === 'dark');
    await p.waitForTimeout(400);
    await p.screenshot({ path: `${CONFIRMATION_SHOTS}/${name}-${scheme}.png` });
  }
  await show(pinned);
}

/** The answer to a click must be on screen where the person is: no scrolling before this check. */
async function assertOnScreen(p, locator, what) {
  await locator.waitFor();
  const box = await locator.boundingBox();
  const { height } = p.viewportSize();
  assert.ok(box.y >= 0 && box.y + box.height <= height, `${what} is off screen: y=${Math.round(box.y)}, viewport ${height}`);
}

// E2E_ZIELE_GESPERRT=1: the program is the shipped image (without test hooks, e.g. the Swarm smoke). It rejects
// Mailpit as a target (own machine or private network), as in production. Then the test checks the rejection and
// enters the mail servers it needs directly into the database.
const ZIELE_GESPERRT = !!process.env.E2E_ZIELE_GESPERRT;
const sqlAusfuehren = (sql) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', sql]);

/** Sets the switch „Mailserver im eigenen Netz“ on the page „Server“ and checks it after reloading. */
async function internSchalter(p, an) {
  await nav(p, 'Server');
  await h1(p, 'Server');
  const box = p.getByLabel('Mailserver mit privater Adresse erlauben');
  if ((await box.isChecked()) === an) return;
  await box.setChecked(an);
  // The confirmation itself is checked in the server section; here it is still fresh.
  sqlAusfuehren('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
  await p.getByRole('button', { name: 'Speichern' }).click();
  await p.getByText('Gespeichert. Die Änderung gilt nach wenigen Sekunden').waitFor();
  await p.reload();
  await h1(p, 'Server');
  assert.equal(await p.getByLabel('Mailserver mit privater Adresse erlauben').isChecked(), an, 'Schalter nach Neuladen');
}

const browser = await chromium.launch();
const mailFrage = mailJa(browser);
const fehler = [];
let blockierteSkripte = 0;
let abbruchErwartet = false;
let absichtlichAbgebrochen = 0; // requests the test aborts itself (preview error case)
const CHEF = 'chef@example.test';
const tag = Date.now().toString(36);

async function neueSeite(opt = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', ...opt });
  const p = await ctx.newPage();
  // Content security policy violations and script errors count as failures.
  p.on('console', (m) => {
    if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
    // The preview sandbox blocks scripts in the mail HTML and the browser reports that: proof, not an error.
    if (/Blocked script execution in .*\/admin\/preview\/.*sandboxed/.test(m.text())) return void blockierteSkripte++;
    if (m.text() === 'Failed to load resource: net::ERR_FAILED' && abbruchErwartet) return void absichtlichAbgebrochen++;
    fehler.push(m.text());
  });
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 150; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject.includes(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`));
  assert.ok(m, `kein Link ${path} in:\n${text}`);
  return m[0];
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();

/** No links that would open phone, SMS or mail program. */
async function ohneKontaktLinks(p) {
  const n = await p.locator('a[href^="mailto:"], a[href^="tel:"], a[href^="sms:"]').count();
  assert.equal(n, 0, `mailto/tel/sms-Link auf ${p.url()}`);
}

async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

/** Virtual authenticator for this page (platform authenticator with user verification). */
async function geraet(p, schluessel = []) {
  // The virtual authenticator picks an offered passkey at once, no real browser does. These steps use the button;
  // the autofill offer has its own test in anmeldung.mjs.
  await p.addInitScript(() => (window.PublicKeyCredential && (window.PublicKeyCredential.isConditionalMediationAvailable = async () => false)));
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: true,
      automaticPresenceSimulation: true,
    },
  });
  for (const credential of schluessel) await cdp.send('WebAuthn.addCredential', { authenticatorId, credential });
  return {
    cdp,
    id: authenticatorId,
    schluessel: async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials,
    weg: () => cdp.send('WebAuthn.removeVirtualAuthenticator', { authenticatorId }),
    pruefung: (an) => cdp.send('WebAuthn.setUserVerified', { authenticatorId, isUserVerified: an }),
  };
}

// The admin's passkey moves from page to page (like a synced passkey). Always the most recently used
// state, otherwise the counter would fall back and the server would take the key for cloned.
let chefPasskey = [];

async function passkeyEinrichten(p, l) {
  await p.goto(l);
  await p.getByRole('heading', { name: /^Willkommen, .+\.$/ }).waitFor();
  await p.getByText(/Sie wurden zur Newsletter-Verwaltung von .+ eingeladen\./).waitFor();
  await p.getByText(/Der Link gilt noch \d+ (Minuten|Stunden)\./).waitFor();
  // Whoever may take a password chooses first; the first person (rights over all customers) sees only the passkey.
  const wahl = p.getByRole('button', { name: /^Passkey\s*Ihr/ });
  if (await wahl.count()) await wahl.click();
  assert.equal(await p.locator('input').count(), 0, 'Passkey einrichten ohne Eingabefelder');
  await p.getByRole('button', { name: 'Passkey einrichten' }).click();
  await p.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
}

async function anmelden(p) {
  await p.goto(`${BASE}/admin`);
  await p.getByRole('heading', { name: 'Willkommen zurück.' }).waitFor();
  await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
}

/**
 * Newsletter icon (card 385C011C): the page links tab icons (16 and 32 px), phone icon and manifest; the browser
 * loads them without violating the content security policy (violations end up in `fehler`), the images have the stated
 * size, and the sign on the page (`bildSelektor`) is really loaded.
 */
async function iconPruefen(p, bildSelektor) {
  const stand = await p.evaluate(async (bildSelektor) => {
    const laden = (href) =>
      new Promise((ok) => {
        const i = new Image();
        i.onload = () => ok({ href, breit: i.naturalWidth, hoch: i.naturalHeight });
        i.onerror = () => ok({ href, fehler: true });
        i.src = href;
      });
    const bilder = [];
    for (const l of document.querySelectorAll('link[rel="icon"], link[rel="apple-touch-icon"]')) {
      bilder.push({ rel: l.rel, sizes: l.sizes.value, ...(await laden(l.href)) });
    }
    const man = document.querySelector('link[rel="manifest"]');
    const antwort = man && (await fetch(man.href));
    const manifest = antwort?.ok ? await antwort.json() : null;
    const zeichen = [...document.querySelectorAll(bildSelektor)].map((i) => ({
      geladen: i.complete && i.naturalWidth > 0,
      sichtbar: i.getBoundingClientRect().width > 0,
    }));
    return { bilder, manifestTyp: antwort?.headers.get('content-type'), manifest, zeichen };
  }, bildSelektor);
  const nach = (g) => stand.bilder.find((b) => b.sizes === `${g}x${g}` && b.rel === 'icon');
  for (const g of [16, 32]) assert.deepEqual([nach(g)?.breit, nach(g)?.hoch], [g, g], `Tab-Icon ${g}: ${JSON.stringify(stand.bilder)}`);
  const handy = stand.bilder.find((b) => b.rel === 'apple-touch-icon');
  assert.deepEqual([handy?.breit, handy?.hoch], [180, 180], `Handy-Symbol: ${JSON.stringify(handy)}`);
  assert.equal(stand.manifestTyp, 'application/manifest+json');
  assert.deepEqual(
    stand.manifest.icons.map((i) => `${i.sizes} ${i.purpose}`).sort(),
    ['192x192 any', '512x512 any', '512x512 maskable'],
  );
  // The login page draws the mark twice (large on the left, small on the phone): both loaded, one of them visible.
  assert.ok(
    stand.zeichen.length > 0 && stand.zeichen.every((z) => z.geladen) && stand.zeichen.some((z) => z.sichtbar),
    `Zeichen auf der Seite: ${JSON.stringify(stand.zeichen)}`,
  );
}

/** New page with the admin's passkey, logged in. */
async function chefSeite(opt = {}) {
  const s = await neueSeite(opt);
  const g = await geraet(s, chefPasskey);
  await anmelden(s);
  await h1(s, 'Übersicht');
  chefPasskey = await g.schluessel();
  s.chefDevice = g;
  return s;
}

// ---------------------------------------------------------------- First administrator through the link from the server
const p = await neueSeite();
const chefGeraet = await geraet(p);
await passkeyEinrichten(p, VERWALTER_LINK);
await h1(p, 'Übersicht');
const setup = p.getByRole('region', { name: 'Noch offen' });
const overviewApi = '**/admin/api/overview';
// During a rolling update, an older replica may answer without setup tasks.
await p.route(overviewApi, async (route) => {
  const response = await route.fetch();
  const overview = await response.json();
  delete overview.setup_tasks;
  await route.fulfill({ response, json: overview });
});
await p.reload();
await p.getByTestId('customize').waitFor({ timeout: 5000 });
assert.equal(await setup.count(), 0);
await p.unroute(overviewApi);
await p.reload();
await setup.getByRole('heading', { name: 'Noch offen' }).waitFor({ timeout: 5000 });
await setup.getByRole('button', { name: 'Alle anzeigen' }).click();
await setup.getByRole('link', { name: 'Mailserver für Test-Mail öffnen' }).click();
await h1(p, 'Mailserver');
// The hint about spf=pass, dkim=pass and dmarc=pass now lives on the page of a sender (checked there further down).
assert.equal(await p.getByRole('complementary', { name: 'Absender-Domain vorbereiten' }).count(), 0, 'Hinweis noch bei den Mailservern');
// The link is valid only once.
await p.goto(VERWALTER_LINK);
await p.getByText('Der Link wurde schon verwendet oder ist ungültig.').waitFor();

// Aborted check on the device: understandable message, no login.
await p.goto(`${BASE}/admin`);
await h1(p, 'Übersicht');
await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
await p.getByText('Sie sind abgemeldet.').waitFor();
// Login page in the frame of thermoctl-fleet: picture on the left, form on the right; on the phone only the form.
await p.getByRole('heading', { name: 'Willkommen zurück.' }).waitFor();
await p.getByText('Ihre Newsletter.').waitFor();
assert.equal(await p.getByText('Ein guter Eindruck.').count() + (await p.getByText('Ein klarer Überblick.').count()), 0, 'Zeilen „Ein guter Eindruck“/„Ein klarer Überblick“ stehen noch auf der Anmeldeseite');
await p.getByText('Adressen bleiben auf diesem Server.').waitFor();
await p.getByText('Geschützter Zugang').waitFor();
await iconPruefen(p, '.marke img');
// Reader pages belong to the newsletter: their own symbol, never the one of the administration.
{
  const reader = await (await fetch(`${BASE}/subscribe`)).text();
  assert.ok(reader.includes('rel="icon" href="/favicon.ico"') && !reader.includes('/admin/icon'), 'reader page without its own symbol');
}
const vorher = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
assert.equal(await p.getByText('Ihre Newsletter.').isVisible(), false, 'Bildseite auf dem Handy sichtbar');
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= 390), 'Anmeldeseite läuft quer');
await p.setViewportSize(vorher);
// „Passwort vergessen? Link per E-Mail anfordern“: the button works at once, without an address the page says what is
// missing.
await p.getByText('Lieber ohne Passwort?').waitFor();
await p.getByRole('button', { name: 'Link per E-Mail anfordern' }).click();
await p.getByRole('button', { name: 'Link anfordern' }).click();
await p.getByText('Bitte Ihre E-Mail-Adresse eintragen.').waitFor();
await p.getByLabel('E-Mail-Adresse').fill('chef@example.test');
await p.getByRole('button', { name: 'Link anfordern' }).click();
await p.getByText('Wenn die Adresse einen Zugang hat, ist eine E-Mail mit einem Link unterwegs.', { exact: false }).waitFor();
await p.getByRole('link', { name: 'Zurück zur Anmeldung' }).click();
await chefGeraet.pruefung(false);
await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
await p.getByRole('alert').filter({ hasText: FEHLGESCHLAGEN }).waitFor();
await chefGeraet.pruefung(true);
await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
await h1(p, 'Übersicht');
chefPasskey = await chefGeraet.schluessel();
await p.getByTestId('customize').waitFor();
// Top left stands the grey paper plane of the lab glass look (card E8A95BD2), on the laptop and in the phone drawer;
// the newsletter icon stays in the browser tab, on the home screen and on the sign-in pages.
{
  const tile = p.locator('aside[aria-label="Seitenleiste"]').getByTestId('app-tile');
  assert.ok(await tile.isVisible(), 'sidebar (laptop): no sign top left');
  const before = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  await p.getByRole('button', { name: /Navigation öffnen/ }).click();
  await p.waitForFunction(() => document.querySelector('#leiste').getBoundingClientRect().left === 0);
  assert.ok(await tile.isVisible(), 'sidebar (phone, open): no sign top left');
  await p.getByRole('button', { name: 'Schließen', exact: true }).click();
  await p.setViewportSize(before);
}
// The head of the sidebar names the customer, not the sender (card 046F640A). Out of the box the first customer is
// „Standard“: as long as it is alone and not renamed, only „Newsletter“ stands there.
const kopf = (s) => s.locator('aside[aria-label="Seitenleiste"] strong');
assert.equal(await kopf(p).innerText(), 'Newsletter');
assert.equal(await p.locator('aside[aria-label="Seitenleiste"]').getByText('Beispielpraxis').count(), 0, 'Absendername im Kopf');
assert.equal(await p.locator('html').getAttribute('lang'), 'de');
await ohneKontaktLinks(p);
// The session cookie is HttpOnly and SameSite=Strict.
const keks = (await p.context().cookies()).find((c) => c.name === 'nl_verwaltung');
assert.ok(keks?.httpOnly && keks.sameSite === 'Strict', JSON.stringify(keks));
// With an expiry time (not a pure session cookie): survives closing the browser, at most 24 hours.
const bis = keks.expires - Date.now() / 1000;
assert.ok(bis > 24 * 3600 - 300 && bis <= 24 * 3600, `Cookie läuft in ${Math.round(bis)} s ab: ${JSON.stringify(keks)}`);

// A session from before is bound to /verwaltung: opening /admin directly, or the start page, keeps the person signed in.
for (const start of ['/admin', '/']) {
  const old = await neueSeite();
  await old.context().addCookies([{ ...keks, path: '/verwaltung' }]);
  await old.goto(`${BASE}${start}`);
  await old.locator('aside[aria-label="Seitenleiste"]').waitFor();
  assert.deepEqual((await old.context().cookies()).filter((c) => c.name === 'nl_verwaltung').map((c) => c.path), ['/admin']);
  await old.context().close();
}

// ---------------------------------------------------------------- Account: several passkeys, the last one stays
// The account is at the bottom of the navigation under one's own name.
await p.getByRole('link', { name: 'Chef' }).first().click();
await h1(p, 'Mein Konto');
const passkeyListe = p.getByRole('list', { name: 'Ihre Passkeys' });
// The device suggests the name; renaming works here.
await passkeyListe.getByRole('button', { name: /umbenennen$/ }).click();
await p.getByRole('dialog').getByLabel('Name').fill('Büro-PC');
await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await passkeyListe.getByText('Büro-PC').waitFor();
// Like design 28: profile, passkeys, logged-in devices (rights follow after), „Passkey hinzufügen“ large below the
// list.
const kontoBreit = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
assert.deepEqual(await p.locator('section[aria-labelledby] h2').allTextContents(), ['Profil', 'Passkeys', 'Passwort', 'Zweite Stufe (freiwillig)', 'Gemerkte Geräte', 'Angemeldete Geräte', 'Rechte']);
const hinzufuegen = await p.getByRole('button', { name: 'Passkey hinzufügen' }).boundingBox();
const listenFeld = await passkeyListe.boundingBox();
assert.ok(hinzufuegen.y > listenFeld.y + listenFeld.height && hinzufuegen.width > 250, `Passkey hinzufügen: ${JSON.stringify({ hinzufuegen, listenFeld })}`);
await p.setViewportSize(kontoBreit);
// Set up and logged in: „Zuletzt benutzt“ shows a date, not „noch nie“.
await passkeyListe.getByText(/Zuletzt benutzt \d{2}\.\d{2}\.\d{4}/).waitFor();
// The hint is in the row of the passkey, where „Entfernen“ would otherwise be.
await passkeyListe.getByRole('listitem').filter({ hasText: 'Büro-PC' }).getByText('Ihr einziger Passkey lässt sich nicht entfernen').waitFor();
assert.equal(await passkeyListe.getByRole('button', { name: /entfernen/ }).count(), 0, 'letzter ohne Entfernen');
// There is already one on the same device: the browser refuses, the page says so understandably.
await p.getByRole('button', { name: 'Passkey hinzufügen' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Passkey anlegen' }).click();
await p.getByRole('dialog').getByText('Auf diesem Gerät gibt es schon einen Passkey für diesen Zugang.').waitFor();
await p.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click();
// Second device (e.g. security key): own authenticator instead of the first one.
await chefGeraet.weg();
const zweites = await geraet(p);
await p.getByRole('button', { name: 'Passkey hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('Name für dieses Gerät').fill('Schlüssel');
await p.getByRole('dialog').getByRole('button', { name: 'Passkey anlegen' }).click();
await p.getByText('Passkey „Schlüssel“ ist angelegt.').waitFor();
await passkeyListe.getByText('Schlüssel').waitFor();
// Rename.
await p.getByRole('button', { name: 'Passkey Schlüssel umbenennen' }).click();
await p.getByRole('dialog').getByLabel('Name').fill('Schlüssel am Bund');
await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await passkeyListe.getByText('Schlüssel am Bund').waitFor();
// Logging in with the second device works.
const mitSchluessel = await neueSeite();
// After the removal below the server no longer knows this key (for the lockout at the very end).
const entfernterSchluessel = await zweites.schluessel();
await geraet(mitSchluessel, entfernterSchluessel);
await anmelden(mitSchluessel);
await h1(mitSchluessel, 'Übersicht');
await mitSchluessel.context().close();
// Remove (with a confirmation question); after that the office PC is the only one again.
await p.getByRole('button', { name: 'Passkey Schlüssel am Bund entfernen' }).click();
// On the phone the title ends before the close cross.
const rechner = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
const [titelRechts, kreuzLinks] = await p.getByRole('dialog').evaluate((d) => {
  const titel = d.querySelector('[data-slot="dialog-title"]');
  const kreuz = [...d.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Schließen');
  return [titel.getBoundingClientRect().right - parseFloat(getComputedStyle(titel).paddingRight), kreuz.getBoundingClientRect().left];
});
assert.ok(titelRechts <= kreuzLinks, `Dialog-Titel reicht unter das Kreuz: ${titelRechts} > ${kreuzLinks}`);
await p.setViewportSize(rechner);
await p.getByRole('dialog').getByRole('button', { name: 'Entfernen' }).click();
await p.getByText('Passkey „Schlüssel am Bund“ ist entfernt.').waitFor();
await passkeyListe.getByRole('listitem').filter({ hasText: 'Büro-PC' }).getByText('Ihr einziger Passkey lässt sich nicht entfernen').waitFor();
await zweites.weg();
let pGeraet = await geraet(p, chefPasskey);

/** Confirms the open question of the chef page with its passkey. */
async function confirmWithPasskey(reason, shot) {
  const dialog = confirmDialog(p);
  await dialog.getByText(reason, { exact: false }).waitFor();
  const button = dialog.getByRole('button', { name: 'Mit Passkey bestätigen' });
  await button.waitFor();
  if (shot) await shootConfirmation(p, shot);
  await pGeraet.weg();
  pGeraet = await geraet(p, chefPasskey);
  await button.click();
  await dialog.waitFor({ state: 'hidden' });
  chefPasskey = await pGeraet.schluessel();
}

// ---------------------------------------------------------------- Account: logged-in devices
const iphone = await chefSeite({ userAgent: IPHONE, viewport: { width: 390, height: 844 } });
await p.reload();
await h1(p, 'Mein Konto');
const geraete = p.getByRole('list', { name: 'Angemeldete Geräte' });
await geraete.getByRole('listitem').first().getByText('Dieses Gerät').waitFor();
await geraete.getByRole('button', { name: 'iPhone abmelden' }).click();
await p.getByText('iPhone ist abgemeldet.').waitFor();
await iphone.reload();
await iphone.getByRole('heading', { name: 'Willkommen zurück.' }).waitFor();
await iphone.context().close();
await p.getByRole('button', { name: 'Überall außer hier abmelden' }).click();
await p.getByText('Alle anderen Geräte sind abgemeldet, verbundene Assistenten sind getrennt.').waitFor();
await p.getByText('Sie sind nur auf diesem Gerät angemeldet, kein Assistent ist verbunden.').waitFor();
assert.equal(await geraete.getByRole('listitem').count(), 1);

// ---------------------------------------------------------------- Recipients
await nav(p, 'Empfänger');
await h1(p, 'Empfänger');
const anna = `verw-anna-${tag}@example.test`;
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('keine-adresse');
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByRole('dialog').getByRole('alert').waitFor();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(anna);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${anna} ist eingetragen und bekommt eine Bestätigungs-Mail.`).waitFor();
// Never active directly: unconfirmed until the person confirms.
await p.getByLabel('Suche').fill(anna);
await p.locator('tr', { hasText: anna }).getByRole('button', { name: 'Status: unbestätigt' }).waitFor();
const bestaetigung = link(await mail(anna, 'Bitte bestätigen Sie'), '/confirm');
const leser = await neueSeite();
await leser.goto(bestaetigung);
await leser.click('button[type=submit]');
await h1(leser, 'Sie sind angemeldet');
await leser.context().close();
await p.reload();
await h1(p, 'Empfänger');
await p.getByLabel('Suche').fill(anna);
await p.locator('tr', { hasText: anna }).getByRole('button', { name: 'Status: angemeldet', exact: true }).waitFor();
// The filter „Abgemeldet“ does not show it (the search stays limited to its address; the DB is shared with
// browser.mjs).
await setStatus(p, 'Abgemeldet');
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
await p.getByRole('button', {name:'Status entfernen'}).click();
await p.locator('table').getByRole('link', { name: anna }).click();
await h1(p, anna);
await p.getByText('Anmeldung bestätigt').waitFor();
await p.getByText(/Von Chef hinzugefügt/).waitFor();
// Origin only once and in plain words: in the history („Von Chef hinzugefügt“), no own field beside it, no raw value.
assert.equal(await p.locator('dd', { hasText: 'Von Mitarbeitern eingetragen' }).count(), 0, 'Herkunft doppelt');
assert.ok(!/„mitarbeiter“|\bmitarbeiter\b/.test(await p.locator('main').innerText()), 'Rohwert der Herkunft sichtbar');
// The page heading names the address.
await p.locator('main h1').filter({ hasText: anna.split('@')[0] }).waitFor();
await ohneKontaktLinks(p);

// Create a second address and unsubscribe it.
const bert = `verw-bert-${tag}@example.test`;
await nav(p, 'Empfänger');
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(bert);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${bert} ist eingetragen`).waitFor();
await p.getByLabel('Suche').fill(bert);
await p.locator('table').getByRole('link', { name: bert }).click();
await p.getByRole('button', { name: 'Empfänger abmelden' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Empfänger abmelden' }).click();
await p.getByText('Abgemeldet. Die Adresse bekommt keine Newsletter mehr.').waitFor();
await p.getByText('abgemeldet', { exact: true }).first().waitFor();
// Bert has just got a confirmation mail: adding once more sends nothing (limit per recipient).
// Then there is no confirmation question „Jetzt geht eine E-Mail raus“, but the honest message at once.
mailFrage.zeigen = true;
await nav(p, 'Empfänger');
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(bert);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${bert} steht schon in der Liste. Jetzt geht keine Bestätigungs-Mail raus: Zwischen zwei Versuchen liegen mindestens 15 Minuten`, { exact: false }).waitFor();
assert.equal(await p.getByTestId('mail-rueckfrage').count(), 0, 'in der Sperrfrist keine Rückfrage');
mailFrage.zeigen = false;

// Export as CSV.
await nav(p, 'Empfänger');
const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Als Tabelle herunterladen' }).click()]);
const csv = await (await download.createReadStream()).toArray();
const csvText = Buffer.concat(csv).toString('utf8');
assert.ok(csvText.startsWith('email;status;'), csvText.slice(0, 80));
assert.ok(csvText.includes(anna));

// ------------------------------------------------- List on the phone: whole address, filter straight, „Eingetragen am“
// Long address, still unconfirmed: its date is the day of entry, not of signup.
const lang = `wilhelmine.musterfrau-hinterwaldberg.${tag}@praxis-beispielhausen.example.test`;
await nav(p, 'Empfänger');
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(lang);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${lang} ist eingetragen`).waitFor();
await p.getByLabel('Suche').fill(lang);
await p.getByText('1 Empfänger', { exact: true }).waitFor();
/** Position of search field, selection and magnifier in pixels. */
const filterzeile = async () => {
  const lage = (ort) => p.locator(ort).evaluate((e) => e.getBoundingClientRect().toJSON());
  const [suche, wahl, lupe] = [await lage('#suche'), await lage('#add-filter'), await lage('label[for="suche"] + svg')];
  return { suche, wahl, lupeDaneben: Math.round(Math.abs(lupe.y + lupe.height / 2 - (suche.y + suche.height / 2))) };
};
const zeileBreit = await filterzeile();
const spalte = (await p.locator('main table th').allTextContents()).at(-1);
const fenster = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
const karte = p.locator('main ul li').filter({ hasText: lang });
await karte.getByRole('button', { name: 'Status: unbestätigt' }).waitFor();
const zeileHandy = await filterzeile();
const adresseGanz = await karte.getByText(lang, { exact: true }).evaluate((e) => {
  const r = e.getBoundingClientRect();
  return e.scrollWidth <= e.clientWidth && r.right <= innerWidth && document.documentElement.scrollWidth <= innerWidth;
});
await karte.getByRole('link').click();
await h1(p, lang);
await p.getByRole('heading', { name: 'Verlauf' }).waitFor();
const einzeln = {
  begriffe: await p.locator('main dt').allTextContents(),
  verlauf: await p.locator('main ol li > div:first-of-type').filter({ hasText: /^Von Hand eingetragen/ }).innerText(),
};
await p.setViewportSize(fenster);
assert.deepEqual(
  {
    spalte,
    hoehen: [zeileBreit.suche.height, zeileBreit.wahl.height, zeileHandy.suche.height, zeileHandy.wahl.height],
    obenBuendig: zeileBreit.suche.y === zeileBreit.wahl.y,
    // On the phone the fields are stacked: same edges left and right.
    handyBuendig: zeileHandy.suche.x === zeileHandy.wahl.x && zeileHandy.suche.width === zeileHandy.wahl.width,
    lupeDaneben: [zeileBreit.lupeDaneben, zeileHandy.lupeDaneben],
    adresseGanz,
    einzelDatum: einzeln.begriffe[0],
    einzelVerlauf: einzeln.verlauf,
  },
  {
    spalte: 'Eingetragen am',
    hoehen: [40, 40, 40, 40],
    obenBuendig: true,
    handyBuendig: true,
    lupeDaneben: [0, 0],
    adresseGanz: true,
    einzelDatum: 'Eingetragen am',
    einzelVerlauf: 'Von Hand eingetragen',
  },
  'Empfängerliste bei 1280 und 390 px',
);
// A new address whose confirmation mail fails: a never confirmed one is added again, which may need a wait.
// The mail server itself is covered by the Rust test; here only the answer is faked to check the wording.
await p.route('**/recipients/*/address', (route) =>
  route.fulfill({ json: { ergebnis: 'versand_fehlgeschlagen', email: `verw-fail-${tag}@example.test` } }));
await p.getByRole('button', { name: 'Adresse ändern' }).click();
await p.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill(`verw-fail-${tag}@example.test`);
await p.getByRole('dialog').getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await p.getByText('unter „Empfänger hinzufügen“ noch einmal eintragen, frühestens 15 Minuten nach dem letzten Versuch', { exact: false }).waitFor();
await p.unroute('**/recipients/*/address');
// The long address shifts the column widths of the whole table; the loading placeholder cannot know that.
// Shorten it again for the „nothing jumps“ measurement further below.
sqlAusfuehren(`UPDATE contacts SET email = 'kurz-${tag}@example.test' WHERE email = '${lang}'`);
await nav(p, 'Empfänger');

// ---------------------------------------------------------------- Change a recipient's address
// Subscribed: the old address stays valid until the new one is confirmed through the confirmation mail.
const annaNeu = `verw-anna-neu-${tag}@example.test`;
await p.getByLabel('Suche').fill(anna);
await p.locator('table').getByRole('link', { name: anna }).click();
await h1(p, anna);
await p.getByRole('button', { name: 'Adresse ändern' }).click();
const wechsel = p.getByRole('dialog');
await wechsel.getByLabel('Neue E-Mail-Adresse').fill('keine-adresse');
await wechsel.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await wechsel.getByRole('alert').waitFor();
await wechsel.getByLabel('Neue E-Mail-Adresse').fill(bert);
await wechsel.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await wechsel.getByText('Diese Adresse steht schon in der Liste.').waitFor();
// The old message disappears while typing.
await wechsel.getByLabel('Neue E-Mail-Adresse').press('End');
await wechsel.getByLabel('Neue E-Mail-Adresse').press('Backspace');
await wechsel.getByRole('alert').waitFor({ state: 'detached' });
await wechsel.getByLabel('Neue E-Mail-Adresse').fill(annaNeu);
await wechsel.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await p.getByText(`Bestätigungs-Mail an ${annaNeu} verschickt.`).waitFor();
await p.getByText(`Neue Adresse ${annaNeu} wartet auf Bestätigung.`).waitFor();
await h1(p, anna);
// Take back and enter once more. Discarding sends no mail and therefore does not ask back
// (a confirmation question would stay visible here if one came).
mailFrage.zeigen = true;
await p.getByRole('button', { name: 'Neue Adresse verwerfen' }).click();
await p.getByText('Die neue Adresse ist verworfen.', { exact: false }).waitFor();
assert.equal(await p.getByTestId('mail-rueckfrage').count(), 0, 'Verwerfen fragt nicht zurück');
mailFrage.zeigen = false;
assert.equal(await p.getByText('wartet auf Bestätigung.', { exact: false }).count(), 0);
const annaDoch = `verw-anna-doch-${tag}@example.test`;
await p.getByRole('button', { name: 'Adresse ändern' }).click();
await wechsel.getByLabel('Neue E-Mail-Adresse').fill(annaDoch);
await wechsel.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await p.getByText(`Neue Adresse ${annaDoch} wartet auf Bestätigung.`).waitFor();
const wechselLeser = await neueSeite();
await wechselLeser.goto(link(await mail(annaDoch, 'Bitte bestätigen Sie'), '/confirm'));
await wechselLeser.click('button[type=submit]');
await h1(wechselLeser, 'Sie sind angemeldet');
await wechselLeser.context().close();
await p.reload();
await h1(p, annaDoch);
await p.getByText('angemeldet', { exact: true }).first().waitFor();
await p.getByText(/Von Chef neue Adresse eingetragen/).first().waitFor();
await p.getByText(`Neue Adresse bestätigt: von ${anna} auf ${annaDoch}`).waitFor();
assert.equal(await p.getByText('wartet auf Bestätigung.', { exact: false }).count(), 0);
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill(anna);
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
// Unsubscribed people get no new address.
await p.getByLabel('Suche').fill(bert);
await p.locator('table').getByRole('link', { name: bert }).click();
await h1(p, bert);
assert.equal(await p.getByRole('button', { name: 'Adresse ändern' }).count(), 0);

// ---------------------------------------------------------------- Import with trial run
await nav(p, 'Import');
await h1(p, 'Import');
await p.getByText('Zuerst eine Datei wählen.').waitFor();
await p.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
await p.getByLabel('Angemeldete', { exact: true }).setInputFiles(`${FIXTURES}angemeldet.csv`);
await p.getByLabel('Abgemeldete', { exact: true }).setInputFiles(`${FIXTURES}abgemeldet.csv`);
await p.getByLabel('Dauerhaft ausgeschlossene', { exact: true }).setInputFiles(`${FIXTURES}bereinigt.csv`);
// German file picker with the chosen name.
await p.getByText('bereinigt.csv').waitFor();
assert.ok(await p.getByRole('button', { name: 'Import ausführen' }).isDisabled(), 'erst nach Probelauf');
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
const neu = Number((await p.getByTestId('import-neu').innerText()).replace(/\D/g, ''));
assert.ok(neu > 0, 'Probelauf zählt neue Adressen');
// The report adds up: every line read is in exactly one item.
const gelesen = Number((await p.getByTestId('import-gelesen').innerText()).replace(/\D/g, ''));
const posten = await p.getByTestId('import-posten').locator('dd.text-xl').allInnerTexts();
const summe = posten.reduce((a, t) => a + Number(t.replace(/\D/g, '')), 0);
assert.equal(summe, gelesen, `Posten ${posten.join('+')} ergeben nicht ${gelesen}`);
await p.getByTestId('import-ohne-bestaetigung').waitFor();
assert.ok(!/\((un)?subscribed\)|\(cleaned\)|Europe\//.test(await p.locator('main').innerText()), 'englische Rohwerte im Import');
assert.ok(!(await p.locator('main').innerText()).includes('import-anna@example.test'), 'Adressen nur gekürzt');
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill('import-');
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
// The empty state offers the next step: with only a search it is one button, no second one doing the same.
assert.equal(await p.getByRole('button', { name: 'Suche und Filter zurücksetzen' }).count(), 0);
await p.getByRole('button', { name: 'Suche entfernen' }).click();
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor({ state: 'detached' });
assert.equal(await p.getByLabel('Suche').inputValue(), '', 'Suche geleert');
await nav(p, 'Import');
await p.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
await p.getByLabel('Angemeldete', { exact: true }).setInputFiles(`${FIXTURES}angemeldet.csv`);
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
await p.getByRole('button', { name: 'Import ausführen' }).click();
await p.getByText('Import ausgeführt und gespeichert.').waitFor();
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill('import-');
await p.locator('table').getByText('import-anna@example.test').waitFor();

// ZIP as Mailchimp delivers it: choose without unpacking.
await nav(p, 'Import');
await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(`${FIXTURES}audience_export.zip`);
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
assert.equal(await p.getByTestId('import-neu').innerText(), '5');
// Per status without expanding: in the files, new, changed.
for (const zeile of ['Angemeldet 3 3 0', 'Abgemeldet 1 1 0', 'Dauerhaft ausgeschlossen 1 1 0']) {
  await p.getByRole('row', { name: zeile }).waitFor({ timeout: 5000 });
}
assert.match(await p.getByTestId('import-ohne-bestaetigung').innerText(), /^1 /);
// The report adds up: read = sum of the items.
{
  const n = async (id) => Number((await p.getByTestId(id).innerText()).replace(/\D/g, ''));
  const summe = (await Promise.all(['import-neu', 'import-geändert', 'import-unverändert', 'import-doppelt', 'import-übersprungen'].map(n))).reduce((a, b) => a + b, 0);
  assert.equal(summe, await n('import-gelesen'), 'Posten ergeben gelesen (ZIP)');
}
await p.getByRole('heading', { name: 'Nicht übernommen', exact: true }).waitFor();
await p.getByText('nonsubscribed_email_audience_export_0a1b2c3d4e.csv').first().waitFor();
// Phone width: long file names wrap, the page does not scroll sideways.
const breite = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), 390, 'Import am Handy ohne Querscrollen');
await p.setViewportSize(breite);
await p.getByRole('button', { name: 'Import ausführen' }).click();
await p.getByText('Import ausgeführt und gespeichert.').waitFor();
// A rejected ZIP names the long CSV file inside it; the message must wrap on a phone.
const damagedZip = await readFile(`${FIXTURES}audience_export.zip`);
const directory = damagedZip.indexOf('PK\x01\x02');
for (const crcByte of [14, directory + 16]) damagedZip[crcByte] ^= 0xff;
await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles({ name: 'audience_export.zip', mimeType: 'application/zip', buffer: damagedZip });
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Prüfsumme falsch').waitFor();
await p.setViewportSize({ width: 390, height: 844 });
assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), 390, 'Import-Fehlermeldung am Handy ohne Querscrollen');
await p.setViewportSize(breite);
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill('zip-');
await p.locator('table').getByText('zip-anna@example.test').waitFor();

// ---------------------------------------------------------------- Sending: draft, test mail, release with code
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await h1(p, 'Neuer Newsletter');
const betreff = `Neuigkeiten ${tag}`;
await p.getByLabel('Betreff').fill(betreff);
await (await plainVersion(p)).fill('Guten Tag,\n\nhier sind die Neuigkeiten aus der Beispielpraxis.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, betreff);
const release = p.getByRole('button', { name: /^An .* senden$/ });
assert.equal(await release.count(), 0, 'ohne Test keine Freigabe');
// HTML preview: without an HTML version a hint; with unsaved HTML the mail in the frame without scripts.
const vorschau = p.getByRole('region', { name: 'Vorschau' });
// The preview stands beside the HTML of the mail editor (card 7B5355B7).
// In a draft the other views of the mail are in „⋯“ (card BB05585F).
const art = (name) => ({ click: () => mailView(p, name) });
await art('HTML').click();
// Text only: the preview starts on „Text“; under „HTML“ is the hint.
await vorschau.locator('pre').waitFor();
await vorschau.getByRole('button', { name: 'HTML', exact: true }).click();
await vorschau.getByText('Zu diesem Newsletter gibt es keine HTML-Fassung.').waitFor();
await p.getByLabel('HTML der Mail', { exact: true }).fill(
  '<html><head><style>h1{color:#0054a3}</style></head><body><h1>Sommerfest der Beispielpraxis</h1>' +
    '<script>document.body.setAttribute("data-gelaufen","ja")</script><a href="https://example.test/ziel">Zum Fest</a></body></html>');
const rahmen = vorschau.locator('iframe[title="Vorschau der Mail (HTML)"]');
await rahmen.waitFor();
assert.equal(await rahmen.getAttribute('sandbox'), '', 'sandbox muss leer sein (keine Skripte, Formulare, Same-Origin)');
const inhalt = rahmen.contentFrame();
await inhalt.getByRole('heading', { name: 'Sommerfest der Beispielpraxis' }).waitFor();
await inhalt.getByText('Vom Newsletter abmelden').waitFor();
assert.equal(await inhalt.locator('body').getAttribute('data-gelaufen'), null, 'Skript im Mail-HTML wurde ausgeführt');
assert.ok(blockierteSkripte >= 1, 'Die Sandbox hat das Skript im Mail-HTML nicht blockiert');
assert.equal(await inhalt.locator('h1').evaluate((e) => getComputedStyle(e).color), 'rgb(0, 84, 163)', 'eingebetteter Stil fehlt');
const breiteSchmal = (await rahmen.boundingBox()).width;
await vorschau.getByRole('button', { name: 'Rechner' }).click();
assert.ok((await rahmen.boundingBox()).width > breiteSchmal, 'Rechner-Breite nicht breiter als Handy');
// On a 390 px phone: „Handy“ fills the area, „Rechner“ stays 720 px wide and can be swiped sideways.
{
  const groesse = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  await art('Vorschau').click(); // below 1280 px one switches
  await vorschau.getByRole('button', { name: 'Handy' }).click();
  const handyBreit = (await rahmen.boundingBox()).width;
  await vorschau.getByRole('button', { name: 'Rechner' }).click();
  const rechnerBreit = (await rahmen.boundingBox()).width;
  assert.ok(handyBreit <= 390, `Handy-Ansicht breiter als das Handy (${handyBreit})`);
  assert.ok(rechnerBreit >= 700, `Rechner-Ansicht auf dem Handy nicht breit (${rechnerBreit})`);
  await vorschau.getByText('Seitlich wischen zeigt den Rest').waitFor();
  await p.setViewportSize(groesse);
  await art('HTML').click();
}
await vorschau.getByRole('button', { name: 'Text' }).click();
await vorschau.getByText('Vom Newsletter abmelden:').waitFor();
await vorschau.getByRole('button', { name: 'HTML', exact: true }).click();
// Error when fetching the preview: message with a retry button; on retry one sees that it is loading.
let vorschauKaputt = true;
const vorschauWeg = async (r) => {
  if (vorschauKaputt) return r.abort();
  await warte(1500);
  return r.continue();
};
abbruchErwartet = true;
await p.route('**/admin/api/campaigns/preview', vorschauWeg);
await p.getByLabel('HTML der Mail', { exact: true }).fill('<p>Nur ein Absatz</p>');
await vorschau.getByRole('alert').waitFor();
await vorschau.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
assert.equal(await rahmen.count(), 0, 'nach einem Fehler steht noch die alte Vorschau');
await warte(300);
assert.ok(absichtlichAbgebrochen >= 1, 'Der abgebrochene Abruf wurde nicht gemeldet');
abbruchErwartet = false;
vorschauKaputt = false;
await vorschau.getByRole('button', { name: 'Erneut versuchen' }).click();
await vorschau.getByText('Vorschau wird geladen …').waitFor();
await vorschau.locator('[data-testid="platzhalter"][data-form="vorschau"]').waitFor();
await inhalt.getByText('Nur ein Absatz').waitFor();
assert.equal(await vorschau.getByRole('alert').count(), 0, 'Fehlermeldung bleibt nach dem Wiederholen');
await p.unroute('**/admin/api/campaigns/preview', vorschauWeg);
// Leave it empty again, so that the flow below runs with text only as before.
await p.getByLabel('HTML der Mail', { exact: true }).fill('');
await vorschau.getByText('Zu diesem Newsletter gibt es keine HTML-Fassung.').waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(`Geschickt an ${CHEF}.`).waitFor();
const test = await mail(CHEF, betreff);
const code = test.match(/\b(\d{6})\b/)?.[1];
assert.ok(code, `kein Code in der Test-Mail:\n${test}`);
await p.getByLabel('Code aus der Test-Mail').fill('000000' === code ? '111111' : '000000');
await release.click();
await p.getByRole('alert').waitFor();
await p.getByLabel('Code aus der Test-Mail').fill(code);
await release.click();
await p.getByText(/Gestartet\. (1 Mail wird|(?!1 )\d+ Mails werden) nach und nach gesendet\./).waitFor();
const progress = p.getByRole('region', { name: 'Fortschritt' });
await progress.waitFor();
// Running send: the page fetches the progress anew every 5 seconds. The preview stays as it is and
// asks for nothing new as long as the mail does not change (otherwise every request would take a slot on the server).
{
  const versandNr = p.url().match(/campaigns\/(\d+)/)[1];
  let ausfall = false;
  const laufend = async (r) => {
    if (r.request().method() !== 'GET') return r.continue();
    if (ausfall) return r.abort();
    const antwort = await r.fetch();
    const daten = await antwort.json();
    daten.versand.status = 'sending';
    return r.fulfill({ response: antwort, json: daten });
  };
  await p.route(`**/admin/api/campaigns/${versandNr}`, laufend);
  let vorschauAnfragen = 0;
  let fortschrittsAbfragen = 0;
  const zaehlen = (r) => {
    if (r.method() === 'POST' && r.url().endsWith('/admin/api/campaigns/preview')) vorschauAnfragen++;
    if (r.method() === 'GET' && r.url().endsWith(`/admin/api/campaigns/${versandNr}`)) fortschrittsAbfragen++;
  };
  p.on('request', zaehlen);
  await p.reload();
  // While it is being sent, the mail is folded (card BB05585F).
  await p.getByRole('button', { name: 'Vorschau der Mail' }).click();
  await vorschau.getByRole('button', { name: 'Text' }).waitFor(); // after the release view only
  await vorschau.getByText('Vorschau wird geladen …').waitFor({ state: 'detached' });
  await warte(11500); // at least two requests 5 seconds apart
  p.off('request', zaehlen);
  // Short outage while reloading (card 6665C074): the report stays, above it a hint and „Erneut versuchen“;
  // as soon as reloading works again the hint disappears by itself.
  abbruchErwartet = true;
  ausfall = true;
  await p.getByRole('alert').filter({ hasText: 'Keine Verbindung zum Server.' }).waitFor({ timeout: 8000 });
  assert.ok(await progress.isVisible(), 'Bericht verschwindet beim kurzen Ausfall');
  await p.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
  ausfall = false;
  await p.getByRole('alert').waitFor({ state: 'detached', timeout: 20000 });
  abbruchErwartet = false;
  // Let a request that is just running be answered to the end, otherwise its `fulfill` throws („Route is already
  // handled“).
  await p.unrouteAll({ behavior: 'wait' });
  assert.ok(fortschrittsAbfragen >= 3, `Fortschritt nicht regelmäßig geholt (${fortschrittsAbfragen})`);
  assert.equal(vorschauAnfragen, 1, `Vorschau bei laufendem Versand ${vorschauAnfragen}-mal angefragt statt einmal`);
  await p.reload();
}
// The confirmed reader gets the newsletter (Mailpit), the unsubscribed one does not.
await mail(annaDoch, betreff);
await p.getByRole('button', { name: /Anhalten|Fortsetzen/ }).or(p.getByText('fertig gesendet')).first().waitFor();
await ohneKontaktLinks(p);

// -------------------------------------------------------- Loading: placeholder shaped like the content (card 23B1B90B)
{
  const platz = p.getByTestId('platzhalter');
  // Hold back answers for `adresse`, `fn` sees the loading state, then the request goes on.
  const haengt = async (adresse, fn) => {
    let frei;
    const tor = new Promise((ok) => (frei = ok));
    const halten = async (r) => {
      await tor;
      // After `unroute` Playwright may already have passed the request on itself.
      await r.continue().catch(() => {});
    };
    await p.route(adresse, halten);
    try {
      await fn();
    } finally {
      frei();
      await p.unroute(adresse, halten);
    }
  };
  const api = (pfad) => new RegExp(`/admin/api/${pfad}(\\?|$)`);
  // The loading text stays for screen readers but is not visible.
  const nurVorgelesen = async (text, wo) => {
    const t = p.getByRole('status').filter({ hasText: text });
    assert.ok((await t.count()) >= 1, `${wo}: kein Text für Vorlesegeräte`);
    for (const k of await t.all()) assert.ok((await k.boundingBox()).width <= 1, `${wo}: Ladetext ist zu sehen`);
  };

  const versandNr = await (async () => {
    await p.goto(`${BASE}/admin/campaigns`);
    return (await p.locator('main a[href*="/campaigns/"]').first().getAttribute('href')).split('/').pop();
  })();
  await p.goto(`${BASE}/admin/recipients`);
  const kontaktNr = (await p.locator('main a[href*="/recipients/"]').first().getAttribute('href')).split('/').pop();

  for (const [pfad, daten, titel, form] of [
    ['', 'overview', 'Übersicht', 'kacheln'],
    ['/recipients', 'recipients', 'Empfänger', 'tabelle'],
    [`/recipients/${kontaktNr}`, `recipients/${kontaktNr}`, 'Empfänger', 'formular'],
    ['/campaigns', 'campaigns', 'Versände', 'envelopes'],
    ['/drafts', 'campaigns', 'Entwürfe', 'tiles'],
    [`/campaigns/${versandNr}`, `campaigns/${versandNr}`, 'Versand', 'formular'],
    ['/people', 'users', 'Personen & Rechte', 'liste'],
    ['/people/roles', 'roles', 'Personen & Rechte', 'liste'],
    ['/audit-log', 'audit-log', 'Protokoll', 'liste'],
    ['/mail-servers', 'mail-servers', 'Mailserver', 'liste'],
    ['/newsletter', 'customers', 'Newsletter', 'liste'],
    ['/server', 'installation', 'Server', 'formular'],
    ['/settings', 'settings', 'Einstellungen', 'formular'],
    ['/account', 'account/passkeys', 'Mein Konto', 'liste'],
    ['/account', 'account/sessions', 'Mein Konto', 'liste'],
  ]) {
    const wo = `Laden ${pfad || '/'} (${daten})`;
    await haengt(api(daten), async () => {
      await p.goto(`${BASE}/admin${pfad}`);
      // First the page itself: the placeholder of the still loading session also has the shape „liste“, but no
      // heading; under load the check otherwise hit that one.
      await p.locator('h1').filter({ hasText: titel }).first().waitFor();
      await platz.first().waitFor();
      assert.equal(await platz.first().getAttribute('data-form'), form, `${wo}: falsche Form`);
      assert.ok(await p.getByRole('navigation', { name: 'Hauptnavigation' }).isVisible(), `${wo}: Navigation fehlt`);
      await nurVorgelesen(/wird geladen/i, wo);
    });
    await platz.first().waitFor({ state: 'detached' });
  }

  // Singular: if the 1 stands everywhere, every text fits it.
  await p.route(api('overview'), async (route) => {
    const antwort = await route.fetch();
    const d = { ...(await antwort.json()), angemeldet: 1, unbestaetigt: 1, abgemeldet: 1, heute_gesendet: 1 };
    await route.fulfill({ response: antwort, json: d });
  });
  await p.goto(`${BASE}/admin`);
  for (const text of ['bekommt den Newsletter', 'wartet auf die Bestätigung', 'bekommt nichts mehr', 'Heute gesendet: 1 Mail ·'])
    await p.getByText(text).first().waitFor({ timeout: 5000 });
  await p.unroute(api('overview'));

  // Session and the pages behind links: there too the shape instead of just text.
  for (const [pfad, daten, form, text] of [
    ['', 'session', 'liste', /wird geladen/i],
    ['/setup?token=gibtsnicht', 'setup', 'formular', /wird geprüft/],
    ['/address?token=gibtsnicht', 'address', 'formular', /wird geprüft/],
  ]) {
    await haengt(api(daten), async () => {
      await p.goto(`${BASE}/admin${pfad}`);
      await platz.first().waitFor();
      assert.equal(await platz.first().getAttribute('data-form'), form, `${daten}: falsche Form`);
      await nurVorgelesen(text, daten);
    });
    await platz.first().waitFor({ state: 'detached' });
  }

  // Only after about 200 ms; with „reduce motion“ the placeholder stands still.
  await p.goto(`${BASE}/admin/campaigns`);
  await h1(p, 'Versände');
  await haengt(api('overview'), async () => {
    await p.evaluate(() => {
      window.__start = performance.now();
      new MutationObserver((_, o) => {
        if (!document.querySelector('[data-testid="platzhalter"]')) return;
        window.__nach = performance.now() - window.__start;
        o.disconnect();
      }).observe(document.body, { childList: true, subtree: true });
    });
    await nav(p, 'Übersicht');
    await platz.first().waitFor();
    const nach = await p.evaluate(() => window.__nach);
    assert.ok(nach >= 190, `Platzhalter schon nach ${nach} ms`);
    // Bars (skeleton) or, where the placeholder consists of the real structure, the values in it.
    const balken = platz.first().locator('[data-slot="skeleton"], .laden-wert').first();
    const bewegung = () => balken.evaluate((e) => getComputedStyle(e).animationName);
    // Subtle: the placeholder flies in briefly (only a little way), the bars pulse softly but noticeably: the fill
    // changes between two shades of grey that are 6 to 14 percentage points of the text colour apart.
    const ein = () => platz.first().evaluate((e) => ({ name: getComputedStyle(e).animationName, dauer: getComputedStyle(e).animationDuration }));
    const eingeflogen = await ein();
    assert.equal(eingeflogen.name, 'platz-ein', 'Platzhalter fliegt nicht ein');
    assert.ok(parseFloat(eingeflogen.dauer) > 0 && parseFloat(eingeflogen.dauer) <= 0.5, `Einfliegen nicht dezent: ${eingeflogen.dauer}`);
    assert.equal(await bewegung(), 'platz-puls', 'Platzhalter pulsiert nicht');
    const kurven = await p.evaluate(() => {
      const aus = {};
      for (const blatt of document.styleSheets)
        for (const regel of blatt.cssRules)
          if (regel.type === CSSRule.KEYFRAMES_RULE && ['platz-ein', 'platz-puls'].includes(regel.name))
            aus[regel.name] = [...regel.cssRules].map((k) => k.style.cssText);
      return aus;
    });
    const fuellung = kurven['platz-puls']?.map((t) => Number(/background-color:[^;]*?([\d.]+)%/.exec(t)?.[1])).filter((n) => !Number.isNaN(n));
    const spanne = fuellung?.length >= 2 ? Math.max(...fuellung) - Math.min(...fuellung) : NaN;
    assert.ok(spanne >= 6 && spanne <= 14, `Pulsieren nicht leise, aber erkennbar (Spanne ${spanne}): ${JSON.stringify(kurven)}`);
    const weg = Math.max(...(kurven['platz-ein'] ?? []).map((t) => Number(/translateY\((-?[\d.]+)px\)/.exec(t)?.[1] ?? 0)));
    assert.ok(weg > 0 && weg <= 12, `Einfliegen nicht dezent (Weg ${weg}px): ${JSON.stringify(kurven)}`);
    await p.emulateMedia({ reducedMotion: 'reduce' });
    assert.equal(await bewegung(), 'none', 'Pulsieren trotz „Bewegung reduzieren“');
    assert.equal((await ein()).name, 'none', 'Einfliegen trotz „Bewegung reduzieren“');
    // Still, but visible: without the pulse every bar keeps a grey fill (also the values inside the real layout).
    const fills = await platz.first().locator('[data-slot="skeleton"], .laden-wert').evaluateAll((all) => all.map((e) => getComputedStyle(e).backgroundColor));
    assert.ok(fills.length > 0 && !fills.includes('rgba(0, 0, 0, 0)'), `Invisible placeholders with reduced motion: ${JSON.stringify(fills)}`);
    await p.emulateMedia({ reducedMotion: null });
  });
  await platz.first().waitFor({ state: 'detached' });

  // Nothing jumps noticeably when the content arrives (review 83BDF3A9, Lino 14.12.): per main view and at every
  // width from 390 to 1920 px, related blocks in placeholder and finished content are at most
  // SPRUNG_MAX pixels apart (acceptance f-c4b59d57; same limit locally and in CI).
  {
    const SPRUNG_MAX = 6;
    // A draft with an HTML version, so that the preview shows the mail's frame.
    await nav(p, 'Entwürfe');
    await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
    await h1(p, 'Neuer Newsletter');
    await p.getByLabel('Betreff').fill(`Sprung ${tag}`);
    await (await plainVersion(p)).fill('Guten Tag,\n\nein Entwurf mit HTML.');
    await art('HTML').click();
    await p.getByLabel('HTML der Mail', { exact: true }).fill('<html><body><h1>Sommerfest der Beispielpraxis</h1><p>Wir freuen uns auf Sie.</p></body></html>');
    await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
    await h1(p, `Sprung ${tag}`);
    const htmlVersandNr = p.url().match(/drafts\/(\d+)/)[1];
    // All widths from phone to large screen: line breaks depend on the width (acceptance f-c4b59d57).
    const berichte = [];
    const zuviel = [];
    for (const breite of [390, 768, 1024, 1100, 1280, 1440, 1920]) {
      const mobil = breite < 768;
      const seite = await chefSeite({ viewport: { width: breite, height: mobil ? 844 : 800 }, hasTouch: mobil, isMobile: mobil });
      for (const a of sprungAnsichten({ versandNr: htmlVersandNr })) {
        const zeilen = await sprungMessen(seite, BASE, a, !mobil);
        berichte.push(sprungTabelle(`${a.name}, ${breite} px`, zeilen));
        for (const z of zeilen) if (!a.nurMelden && (z.fehlt || z.sprung > SPRUNG_MAX)) zuviel.push(`${a.name}/${breite}/${z.name}: ${z.fehlt ? `fehlt ${z.fehlt}` : `${z.sprung} px`}`);
      }
      await seite.context().close();
    }
    console.log(`Sprung beim Eintreffen der Inhalte (Platzhalter → Inhalt, Oberkante–Unterkante in px):\n${berichte.join('\n')}`);
    assert.equal(zuviel.length, 0, `Inhalt springt beim Eintreffen mehr als ${SPRUNG_MAX} px:\n  ${zuviel.join('\n  ')}`);
  }

  // People and groups: the placeholder stands in two columns like the cards (users from 768 px, groups from 1024 px),
  // not in one (open point 1 of review 83BDF3A9).
  for (const [pfad, api, name] of [
    ['/people', /\/admin\/api\/users(\?|$)/, 'Personen'],
    ['/people/roles', /\/admin\/api\/roles(\?|$)/, 'Rollen'],
  ]) {
    let frei;
    const tor = new Promise((ok) => (frei = ok));
    const halten = async (r) => {
      await tor;
      await r.continue().catch(() => {});
    };
    await p.route(api, halten);
    try {
      await p.goto(`${BASE}/admin${pfad}`);
      const karten = p.locator('[data-testid="platzhalter"] .grid > :is(div, li)');
      await karten.nth(1).waitFor();
      // The placeholders fly in (`platz-ein`, 8 px): measure only when they stand.
      await p.evaluate(() => Promise.all(document.getAnimations().filter((x) => x.animationName === 'platz-ein').map((x) => x.finished)));
      const [a, b] = [await karten.nth(0).boundingBox(), await karten.nth(1).boundingBox()];
      assert.ok(Math.abs(a.y - b.y) < 1 && b.x > a.x + a.width - 1, `${name}: Platzhalter nicht in zwei Spalten (${JSON.stringify([a, b])})`);
    } finally {
      frei();
      await p.unroute(api, halten);
    }
    await p.locator('[data-testid="platzhalter"]').first().waitFor({ state: 'detached' });
  }

  // While refreshing, the old content stays.
  await p.goto(`${BASE}/admin/recipients`);
  const zeile = p.locator('main tbody tr').first();
  await zeile.waitFor();
  await haengt(api('recipients'), async () => {
    await p.getByLabel('Suche', {exact:true}).fill('example');
    await warte(600);
    assert.ok(await zeile.isVisible(), 'alter Inhalt verschwindet beim Aktualisieren');
    assert.equal(await platz.count(), 0, 'Platzhalter ersetzt den alten Inhalt');
  });

  // Load error (card 6665C074): a message instead of an endless placeholder; „Erneut versuchen“ fetches the page as
  // soon
  // as the server is back – on every page that loads something when opened.
  abbruchErwartet = true;
  const weg = (r) => r.abort();
  const knopf = p.getByRole('button', { name: 'Erneut versuchen' });
  const erneut = async (pfad, endpunkt, status = 200) => {
    const adresse = new RegExp(`/admin/api/${endpunkt}(\\?|$)`);
    await p.route(adresse, weg);
    await p.goto(`${BASE}/admin${pfad}`);
    // Loading the passkeys triggers a second request for the sign-in settings.
    if (endpunkt === 'account/sign-in') {
      await p.getByRole('list', { name: 'Ihre Passkeys' }).waitFor();
    }
    await p.getByRole('alert').filter({ hasText: 'Keine Verbindung zum Server.' }).first().waitFor();
    // Other sections can finish loading independently of the failed request.
    await platz.first().waitFor({ state: 'detached', timeout: 5000 });
    await p.unroute(adresse, weg);
    await Promise.all([
      p.waitForResponse((r) => adresse.test(r.url()) && r.status() === status, { timeout: 10_000 }),
      knopf.first().click({ timeout: 5000 }),
    ]);
    await knopf.waitFor({ state: 'detached' });
    await platz.first().waitFor({ state: 'detached' });
    if (status === 200) assert.equal(await p.getByRole('alert').count(), 0, `${pfad}: Fehler bleibt nach „Erneut versuchen“`);
  };
  await p.goto(`${BASE}/admin/recipients`);
  const einerNr = (await p.locator('main tbody tr a').first().getAttribute('href')).split('/').pop();
  await p.goto(`${BASE}/admin/campaigns`);
  const fertigNr = (await p.locator('main a[href*="/campaigns/"]').first().getAttribute('href')).split('/').pop();
  await p.goto(`${BASE}/admin/drafts`);
  const entwurfNr = (await p.locator('main a[href*="/drafts/"]:not([href$="/new"])').first().getAttribute('href')).split('/').pop();
  await erneut('', 'overview');
  await erneut('/recipients', 'recipients');
  await erneut(`/recipients/${einerNr}`, `recipients/${einerNr}`);
  await erneut('/drafts', 'campaigns');
  await erneut(`/drafts/${entwurfNr}`, `campaigns/${entwurfNr}`);
  await erneut('/campaigns', 'campaigns');
  await erneut(`/campaigns/${fertigNr}`, `campaigns/${fertigNr}`);
  await erneut(`/campaigns/${fertigNr}`, `campaigns/${fertigNr}`);
  await erneut('/people', 'users');
  await erneut('/people/roles', 'roles');
  await erneut('/audit-log', 'audit-log');
  await erneut('/settings', 'settings');
  await erneut('/mail-servers', 'mail-servers');
  await erneut('/newsletter', 'customers');
  await erneut('/server', 'installation');
  await erneut('/account', 'account/passkeys');
  await erneut('/account', 'account/sessions');
  await erneut('/account', 'account/sign-in');
  // Links from mails: a short outage does not make the link „ungültig“.
  await erneut('/setup?token=gibt-es-nicht', 'setup', 404);
  await p.getByText('Der Link wurde schon verwendet oder ist ungültig.').waitFor();
  await erneut('/address?token=gibt-es-nicht', 'address', 404);
  await p.getByText('Der Link wurde schon verwendet oder ist ungültig.').waitFor();
  // The session request itself: do not act as if the person were logged out.
  await erneut('', 'session');
  await h1(p, 'Übersicht');
  // What does not exist cannot be retried either.
  await p.goto(`${BASE}/admin/campaigns/999999`);
  await p.getByText('Diesen Versand gibt es nicht.').waitFor();
  assert.equal(await knopf.count(), 0, '„Erneut versuchen“ bei „gibt es nicht“');
  // If an action fails, the page stays.
  await p.goto(`${BASE}/admin/recipients?status=angemeldet`);
  const aktivNr = (await p.locator('main tbody tr a').first().getAttribute('href')).split('/').pop();
  await p.goto(`${BASE}/admin/recipients/${aktivNr}`);
  await p.getByRole('button', { name: 'Empfänger abmelden' }).waitFor();
  const titel = await p.locator('h1').innerText();
  const abmeldeAdresse = new RegExp(`/admin/api/recipients/${aktivNr}/unsubscribe$`);
  await p.route(abmeldeAdresse, weg);
  await p.getByRole('button', { name: 'Empfänger abmelden' }).click();
  await p.getByRole('dialog').getByRole('button', { name: 'Empfänger abmelden' }).click();
  await p.getByRole('alert').filter({ hasText: 'Keine Verbindung zum Server.' }).waitFor({ timeout: 5000 });
  assert.equal(await p.locator('h1').innerText(), titel, 'Seite nach gescheiterter Aktion verschwunden');
  await p.getByRole('dialog').waitFor({ state: 'detached' });
  await p.getByRole('button', { name: 'Empfänger abmelden' }).waitFor();
  await p.unroute(abmeldeAdresse, weg);
  abbruchErwartet = false;
  await nav(p, 'Übersicht');
}

// ---------------------------------------------------------------- Invite users, rights, lock
await nav(p, 'Personen & Rechte');
await h1(p, 'Personen & Rechte');
await p.getByText('Du', { exact: true }).waitFor();
const pflege = `verw-pflege-${tag}@example.test`;
await p.getByRole('button', { name: 'Person anlegen' }).click();
const dlg = p.getByRole('dialog');
await dlg.getByLabel('Name').fill('Paula Pflege');
await dlg.getByLabel('E-Mail-Adresse').fill(pflege);
// More than 5 minutes ago: before the invitation the administration asks for the passkey once more.
bestaetigungAltern();
await pGeraet.weg();
pGeraet = await geraet(p, chefPasskey);
const einladen = p.getByRole('button', { name: 'Anlegen und einladen', exact: true });
const nachfrage = p.getByRole('dialog', { name: 'Bitte bestätigen Sie, dass Sie es sind' });
await einladen.click();
await nachfrage.getByText('Sie legen eine Person an.', { exact: false }).waitFor();
await nachfrage.getByText('Die Bestätigung gilt 5 Minuten', { exact: false }).waitFor();
// Cancel: nothing saved, the input stays.
await nachfrage.getByRole('button', { name: 'Abbrechen' }).click();
await p.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.').waitFor();
assert.equal(await p.getByRole('textbox', { name: 'E-Mail-Adresse' }).inputValue(), pflege);
await einladen.click();
await nachfrage.getByRole('button', { name: 'Mit Passkey bestätigen' }).click();
await p.getByText('Paula Pflege ist angelegt').waitFor();
chefPasskey = await pGeraet.schluessel();
await p.getByText('noch nicht eingerichtet').waitFor();
const einladung = await mail(pflege, 'Zugang');
assert.ok(einladung.includes('48 Stunden') && einladung.includes('Passkey'), einladung);
const pp = await neueSeite();
await geraet(pp);
await passkeyEinrichten(pp, link(einladung, '/admin/setup'));
await h1(pp, 'Übersicht');
await p.reload();
await h1(p, 'Personen & Rechte');
assert.equal(await p.getByText('noch nicht eingerichtet').count(), 0, 'Einladung erledigt');

// Confirmation question before every mail (card C7D02F07): first the details of the mail, nothing created or sent until
// „Ja“, then exactly one mail, also on a double click. Here the page shows the question (otherwise mailJa answers it).
{
  const anzahl = async (to) => {
    const q = encodeURIComponent(`to:"${to}"`);
    return ((await (await fetch(`${API}/api/v1/search?query=${q}`)).json()).messages ?? []).length;
  };
  const warteRuhig = () => new Promise((r) => setTimeout(r, 1500));
  mailFrage.zeigen = true;
  const rueckfrage = p.getByTestId('mail-rueckfrage');
  const rita = `verw-rueckfrage-${tag}@example.test`;
  await p.getByRole('button', { name: 'Person anlegen' }).click();
  const formular = p.getByRole('dialog', { name: /anlegen/ });
  await formular.getByLabel('Name').fill('Rita Rückfrage');
  await formular.getByLabel('E-Mail-Adresse').fill(rita);
  // Form, confirmation question and success message say the same: the link leads to password or passkey.
  assert.match(await formular.innerText(), /Passwort oder einen Passkey/);
  await formular.getByRole('button', { name: 'Anlegen und einladen', exact: true }).click();
  await rueckfrage.waitFor();
  const angaben = await rueckfrage.innerText();
  for (const teil of [`Jetzt geht eine E-Mail an ${rita} raus`, 'Betreff', 'Ihr Zugang zur Newsletter-Verwaltung', 'Absender', '48 Stunden', 'Einladen und E-Mail senden', 'Zurück']) {
    assert.ok(angaben.includes(teil), `Rückfrage nennt „${teil}“ nicht:\n${angaben}`);
  }
  // Back: nothing created, nothing sent, the input stays.
  await rueckfrage.getByRole('button', { name: 'Zurück' }).click();
  await rueckfrage.waitFor({ state: 'hidden' });
  assert.equal(await formular.getByLabel('E-Mail-Adresse').inputValue(), rita, 'Eingaben nach „Zurück“');
  await warteRuhig();
  assert.equal(await anzahl(rita), 0, 'Mail vor der Bestätigung');
  // Yes, double-clicked: one person, one mail.
  await formular.getByRole('button', { name: 'Anlegen und einladen', exact: true }).click();
  await rueckfrage.waitFor();
  await rueckfrage.getByRole('button', { name: 'Einladen und E-Mail senden' }).dblclick();
  await p.getByText('Rita Rückfrage ist angelegt').waitFor();
  assert.match(await p.getByText('Rita Rückfrage ist angelegt').innerText(), /Passwort oder Passkey/);
  await mail(rita, 'Zugang');
  await warteRuhig();
  assert.equal(await anzahl(rita), 1, 'genau eine Einladung nach dem Doppelklick');
  assert.equal(await p.getByRole('listitem').filter({ hasText: 'Rita Rückfrage' }).count(), 1, 'eine Person');
  // Send link: the same confirmation question with the subject of the link mail, on the person's page.
  await p.locator('main').getByRole('link', { name: 'Rita Rückfrage', exact: true }).click();
  await h1(p, 'Rita Rückfrage');
  // Never set up yet: the button is named after what it does.
  const linkKnopf = p.getByRole('button', { name: 'Einladung per E-Mail schicken' });
  await linkKnopf.click();
  await rueckfrage.waitFor();
  const linkText = await rueckfrage.innerText();
  assert.ok(linkText.includes(`Jetzt geht eine E-Mail an ${rita} raus`) && linkText.includes('Ihr Zugang zur'), linkText);
  await rueckfrage.getByRole('button', { name: 'Zurück' }).click();
  await warteRuhig();
  assert.equal(await anzahl(rita), 1, 'nach „Zurück“ keine zweite Mail');
  await linkKnopf.click();
  await rueckfrage.getByRole('button', { name: 'Link schicken' }).dblclick();
  await p.getByText('Rita Rückfrage bekommt eine E-Mail').waitFor();
  assert.match(await p.getByText('Rita Rückfrage bekommt eine E-Mail').innerText(), /Passwort oder Passkey/);
  await warteRuhig();
  assert.equal(await anzahl(rita), 2, 'Einladung und genau ein neuer Link');
  await p.getByRole('link', { name: 'Alle Personen' }).click();
  await h1(p, 'Personen & Rechte');
  // Whoever already belongs to this customer gets no mail: no confirmation question, the server's message at once.
  await p.getByRole('button', { name: 'Person anlegen' }).click();
  await formular.getByLabel('Name').fill('Doppelt Eingeladen');
  await formular.getByLabel('E-Mail-Adresse').fill(rita);
  await formular.getByRole('button', { name: 'Anlegen und einladen', exact: true }).click();
  await formular.getByText('Diese Adresse hat schon einen Zugang.').waitFor();
  assert.equal(await rueckfrage.count(), 0, 'keine Rückfrage für eine Mail, die nicht kommt');
  await formular.getByRole('button', { name: 'Abbrechen' }).click();
  await warteRuhig();
  assert.equal(await anzahl(rita), 2, 'keine dritte Mail');
  mailFrage.zeigen = false;
}

// Without an invitation mail (card A47DE3A2): the link is shown and handed over by hand; later the access is reset.
{
  const otto = `verw-ohne-mail-${tag}@example.test`;
  const mails = async () => ((await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${otto}"`)}`)).json()).messages ?? []).length;
  await p.getByRole('button', { name: 'Person anlegen' }).click();
  const form = p.getByRole('dialog');
  await form.getByLabel('Name').fill('Otto Ohnepost');
  await form.getByLabel('E-Mail-Adresse').fill(otto);
  await form.getByLabel('Per E-Mail schicken').uncheck();
  await form.getByRole('button', { name: 'Anlegen ohne E-Mail' }).click();
  const shown = p.getByRole('dialog', { name: 'Otto Ohnepost ist angelegt' });
  const first = await shown.getByLabel('Link').inputValue();
  assert.match(first, /\/admin\/setup\?token=/);
  await p.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
  await shown.getByRole('button', { name: 'Link kopieren' }).click();
  await shown.getByRole('button', { name: 'Kopiert' }).waitFor();
  assert.equal(await p.evaluate(() => navigator.clipboard.readText()), first);
  await shown.getByRole('button', { name: 'Fertig' }).click();
  await p.locator('main').getByRole('link', { name: 'Otto Ohnepost', exact: true }).click();
  await h1(p, 'Otto Ohnepost');
  await p.getByRole('button', { name: 'Link zum Weitergeben anzeigen' }).click();
  const again = p.getByRole('dialog', { name: 'Link für Otto Ohnepost' });
  const second = await again.getByLabel('Link').inputValue();
  assert.notEqual(second, first);
  await again.getByRole('button', { name: 'Fertig' }).click();
  assert.equal(await mails(), 0, 'no mail without the invitation');
  const op = await neueSeite();
  await geraet(op);
  await passkeyEinrichten(op, second);
  await h1(op, 'Übersicht');
  await op.context().close();
  await p.reload();
  await h1(p, 'Otto Ohnepost');
  assert.equal(await p.getByRole('button', { name: 'Link zum Weitergeben anzeigen' }).count(), 0, 'link to hand over for a set up access');
  await p.getByRole('button', { name: 'Zugang zurücksetzen' }).click();
  await p.getByText('Otto Ohnepost bekommt eine E-Mail').waitFor();
  const reset = link(await mail(otto, 'Neuer Zugangslink'), '/admin/setup');
  const rp = await neueSeite();
  await geraet(rp);
  await rp.goto(reset);
  await rp.getByText('Ihr Zugang wird zurückgesetzt.', { exact: false }).waitFor();
  await rp.context().close();
  await p.getByRole('link', { name: 'Alle Personen' }).click();
  await h1(p, 'Personen & Rechte');
}
// Address maintenance: no sends in the bar, a direct call shows „Nicht freigegeben“.
const leiste = pp.getByRole('navigation', { name: 'Hauptnavigation' });
assert.equal(await leiste.getByRole('link', { name: 'Versände' }).count(), 0);
assert.equal(await leiste.getByRole('link', { name: 'Entwürfe' }).count(), 0);
assert.equal(await leiste.getByRole('link', { name: 'Personen & Rechte' }).count(), 0);
await pp.goto(`${BASE}/admin/campaigns`);
await h1(pp, 'Nicht freigegeben');

// My account: the name applies at once, the new login address only after the click in the mail.
await pp.goto(`${BASE}/admin/account`);
await h1(pp, 'Mein Konto');
await pp.getByRole('button', { name: 'Name ändern' }).click();
await pp.getByRole('dialog').getByLabel('Name').fill('Paula P. Pflege');
await pp.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await pp.getByText('Name gespeichert.').waitFor();
await pp.getByRole('main').getByText('Paula P. Pflege').waitFor();
await pp.getByRole('button', { name: 'Name ändern' }).click();
await pp.getByRole('dialog').getByLabel('Name').fill('Paula Pflege');
await pp.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await pp.getByRole('main').getByText('Paula Pflege', { exact: true }).waitFor();
const paulaNeu = `verw-paula-${tag}@example.test`;
await pp.getByRole('button', { name: 'Anmelde-Adresse ändern' }).click();
await pp.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill(paulaNeu);
await pp.getByRole('dialog').getByRole('button', { name: 'Link senden' }).click();
await pp.getByText(`Wir haben eine E-Mail an ${paulaNeu} geschickt.`, { exact: false }).waitFor();
await pp.getByRole('main').getByText(pflege).waitFor();
const adressLink = link(await mail(paulaNeu, 'neue Anmelde-Adresse'), '/admin/address');
await pp.goto(adressLink);
await pp.getByText(paulaNeu).waitFor();
await pp.getByRole('button', { name: 'Adresse bestätigen' }).click();
await pp.getByRole('heading', { name: 'Adresse geändert' }).waitFor();
await mail(pflege, 'Anmelde-Adresse wurde geändert');
await pp.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(pp, 'Übersicht');
await pp.goto(adressLink);
await pp.getByRole('heading', { name: 'Link nicht gültig' }).waitFor();

// The download of the recipient list also asks anew after 5 minutes.
await nav(p, 'Empfänger');
await h1(p, 'Empfänger');
bestaetigungAltern();
await pGeraet.weg();
pGeraet = await geraet(p, chefPasskey);
await p.getByRole('button', { name: 'Als Tabelle herunterladen' }).click();
await nachfrage.getByText('Sie laden die Empfängerliste herunter.', { exact: false }).waitFor();
const [datei] = await Promise.all([
  p.waitForEvent('download'),
  nachfrage.getByRole('button', { name: 'Mit Passkey bestätigen' }).click(),
]);
assert.equal(datei.suggestedFilename(), 'empfaenger.csv');
chefPasskey = await pGeraet.schluessel();
await nav(p, 'Personen & Rechte');
await h1(p, 'Personen & Rechte');

// On one's own page nothing about the access is offered; the sentence at the top says where to change that.
await p.locator('main').getByRole('link', { name: 'Chef', exact: true }).click();
await p.getByText('Das ist Ihr eigener Zugang.', { exact: false }).waitFor();
assert.equal(await p.getByRole('button', { name: 'Sperren', exact: true }).count(), 0, 'Sperren auf der eigenen Seite');
await p.getByRole('link', { name: 'Alle Personen' }).click();
// Lock Paula: they are logged out at once.
await p.locator('main').getByRole('link', { name: 'Paula Pflege', exact: true }).click();
await h1(p, 'Paula Pflege');
await p.getByRole('button', { name: 'Zugang zurücksetzen' }).waitFor();
await p.getByRole('button', { name: 'Sperren', exact: true }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Sperren' }).click();
await p.getByText('Paula Pflege ist gesperrt und sofort abgemeldet.').waitFor();
await p.getByRole('link', { name: 'Alle Personen' }).click();
await h1(p, 'Personen & Rechte');
await pp.goto(`${BASE}/admin/recipients`);
await pp.getByRole('heading', { name: 'Willkommen zurück.' }).waitFor();
await pp.context().close();

// Roles and audit log.
await p.getByRole('link', { name: 'Rollen' }).click();
await p.getByRole('heading', { name: 'Adresspflege', level: 3 }).waitFor();
// Rights in everyday language, grouped by area, without identifiers.
await p.getByText('Empfänger und Übersicht ansehen').first().waitFor();
await p.locator('legend', { hasText: 'Newsletter' }).first().waitFor();
assert.ok(!/kontakte\.|versand\.|benutzer\./.test(await p.locator('main').innerText()), 'technische Kennungen sichtbar');
// A role applies to every newsletter alike: no newsletter choice on the card.
assert.equal(await p.getByText('Nur diese:').count(), 0, 'role card still offers a newsletter choice');
const gKarte = p.locator('section').filter({ has: p.getByRole('heading', { name: 'Adresspflege', level: 3 }) });
const renameRight = gKarte.getByLabel('Name eines Newsletters ändern (im Chat braucht es auch das Chat-Recht zum Schreiben)');
const saveRights = gKarte.getByRole('button', { name: 'Rechte speichern' });
assert.ok(await renameRight.isChecked(), 'Adresspflege ohne „Name ändern“');
assert.ok(await saveRights.isDisabled(), 'Speichern ohne Änderung möglich');
await renameRight.uncheck();
// One confirmation, one save. Cancelling saves nothing and keeps the selection.
bestaetigungAltern();
await saveRights.click();
await confirmDialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await assertOnScreen(p, gKarte.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.'), 'cancel message');
await shootConfirmation(p, 'cancelled-role');
assert.ok(!(await renameRight.isChecked()), 'selection lost after cancelling');
const roleDesktop = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
// Roles are closed on the phone (card FF25E07D).
const openRole = () => gKarte.getByRole('button', { name: 'Adresspflege', expanded: false }).click();
await openRole();
await saveRights.click();
await confirmDialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await confirmDialog(p).waitFor({ state: 'hidden' });
await assertOnScreen(p, gKarte.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.'), 'cancel message (phone)');
await shootConfirmation(p, 'cancelled-role-phone');
await p.setViewportSize(roleDesktop);
await saveRights.click();
await confirmWithPasskey('Sie ändern die Rechte einer Rolle.', 'confirm-role');
await assertOnScreen(p, gKarte.getByText('Rechte der Rolle „Adresspflege“ gespeichert.'), 'saved message');
await shootConfirmation(p, 'saved-role');
await p.reload();
await p.getByRole('heading', { name: 'Adresspflege', level: 3 }).waitFor();
assert.ok(!(await renameRight.isChecked()), 'change not saved');
// Back to the old rights, on the phone.
await p.setViewportSize({ width: 390, height: 844 });
// The reload closed it again.
await openRole();
await renameRight.check();
sqlAusfuehren('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
await saveRights.click();
await assertOnScreen(p, gKarte.getByText('Rechte der Rolle „Adresspflege“ gespeichert.'), 'saved message (phone)');
await shootConfirmation(p, 'saved-role-phone');
await p.setViewportSize(roleDesktop);
await p.waitForTimeout(600);
await p.getByRole('link', { name: 'Protokoll' }).click();
await p.locator('li').filter({ hasText: 'Person gesperrt' }).first().waitFor();
await p.locator('li').filter({ hasText: 'Versand freigegeben' }).first().waitFor();
const logText = await p.locator('main').innerText();
assert.ok(logText.includes('Paula Pflege'), 'Protokoll nennt die gesperrte Person nicht');
assert.ok(logText.includes(betreff), 'Protokoll nennt den freigegebenen Versand nicht');
assert.ok(!logText.includes('(Nr.'), 'Protokoll mit internen Nummern');
// The account shows the same names of the rights as „Rollen“.
await p.locator('a[href="/admin/account"]').first().click();
await h1(p, 'Mein Konto');
await p.getByText('Empfänger und Übersicht ansehen').waitFor();
await p.getByText('Personen einladen, sperren, entfernen und Rollen zuweisen').waitFor();

// Settings without credentials.
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
for (const name of ['Anmeldung', 'Kontakt und Rechtliches', 'Versand']) {
  await p.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: new RegExp(`^${name}`) }).click();
  await p.getByRole('navigation', { name: 'Kategorien' }).locator('[aria-current="page"]').filter({ hasText: name }).waitFor();
  await p.locator('main [data-form="formular"]').waitFor({ state: 'detached' });
  assert.ok(!/smtp|passwort|password|mysql/i.test(await p.locator('main').innerText()), `keine Zugangsdaten unter ${name}`);
}
await p.locator('dt:text-is("Absender") + dd').getByText('Beispielpraxis').waitFor();

// ------------------------------------------------ Mail server and senders: create, test mail, choice in the newsletter
// A mail server is only the outbox; name, address and DNS records belong to the sender (card CE415332).
const sendersLesen = () => p.evaluate(async () => (await (await fetch('/admin/api/senders')).json()).senders);
const msDlg = p.getByRole('dialog');

/** Creates a sender on the page „Absender“ and lands on its page. */
async function senderAnlegen(name, adresse, server) {
  await nav(p, 'Absender');
  await h1(p, 'Absender');
  await p.getByRole('button', { name: 'Absender anlegen', exact: true }).click();
  await msDlg.locator('#sender-name').fill(name);
  await msDlg.locator('#sender-address').fill(adresse);
  await msDlg.locator('#sender-server').selectOption({ label: server });
  await msDlg.getByRole('button', { name: 'Anlegen', exact: true }).click();
  await msDlg.waitFor({ state: 'hidden' });
  await h1(p, name);
}

/** Deletes a sender on the page „Absender“ (only if it is not the default and not chosen). */
async function senderLoeschen(name) {
  await nav(p, 'Absender');
  await h1(p, 'Absender');
  await p.getByRole('button', { name: `${name} löschen` }).click();
  await msDlg.getByRole('button', { name: 'Löschen', exact: true }).click();
  await p.getByText(`„${name}“ ist gelöscht.`).waitFor();
}

await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
// Taken over from the environment on first start (label = host), with its sender as the default.
const msListe = await p.evaluate(async () => (await (await fetch('/admin/api/mail-servers')).json()).mailserver);
assert.equal(msListe.length, 1, 'genau ein übernommener Mailserver');
const { host: msHost, port: msPort } = msListe[0];
assert.ok(!JSON.stringify(msListe).includes('v1:'), 'Passwort (auch verschlüsselt) nie an die Oberfläche');
const senderListe = await sendersLesen();
assert.equal(senderListe.length, 1, 'genau ein übernommener Absender');
const { id: senderAltId, name: senderAltName, address: senderAltAdresse } = senderListe[0];
assert.ok(senderListe[0].standard, 'der übernommene Absender ist der Standard');
// The card names the sender; the default switch and the default mark no longer belong to the mail server.
await p.getByText(`Absender: ${senderAltName} <${senderAltAdresse}>`).waitFor();
assert.equal(await p.getByRole('button', { name: /zum Standard machen/ }).count(), 0, 'Standard-Knopf am Mailserver');
assert.equal(await p.getByText('Standard', { exact: true }).count(), 0, 'Standard-Markierung am Mailserver');
// Deleting the only mail server is locked as long as a sender sends through it.
assert.ok(await p.getByRole('button', { name: `${msListe[0].bezeichnung} löschen` }).isDisabled(), 'Mailserver mit Absender löschbar');
await p.getByText('Löschen nicht möglich: Absender versenden darüber:').waitFor();

// Sender name with an e-mail address (card 046F640A): such an entry from before the check stays, with a
// hint on the overview; saving only works with the name alone.
{
  sqlAusfuehren(`UPDATE senders SET name = 'Newsletter <newsletter@example.test>' WHERE id = ${senderAltId}`);
  await nav(p, 'Übersicht');
  await h1(p, 'Übersicht');
  const warnung = p.getByRole('region', { name: 'Warnungen' });
  // The warnings are one line on top; the list opens with "Ansehen".
  await warnung.getByRole('button', { name: 'Ansehen' }).click();
  await warnung.getByText(`Beim Absender „${senderAltAdresse}“ enthält der Name eine E-Mail-Adresse oder die Zeichen < >.`).waitFor();
  await warnung.getByText('Bitte unter „Absender“ nur den Namen eintragen', { exact: false }).waitFor();
  // The link leads to the senders: the name is repaired there.
  await warnung.getByRole('link', { name: 'Zu den Absendern', exact: true }).click();
  await h1(p, 'Absender');
  await p.getByText('Newsletter <newsletter@example.test>', { exact: true }).waitFor();
  // On the phone the long name line must not make the page wider: otherwise „Speichern“ in the dialog cannot be
  // hit and exactly this repair is impossible.
  const vorherBreit = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  const quer = await p.evaluate(() => document.documentElement.scrollWidth);
  assert.ok(quer <= 390, `Absender läuft am Handy quer: ${quer} px`);
  await p.setViewportSize(vorherBreit);
  await p.getByRole('button', { name: 'Newsletter <newsletter@example.test> bearbeiten' }).click();
  await msDlg.getByRole('button', { name: 'Speichern' }).click();
  const ablehnung = msDlg.getByRole('alert').filter({ hasText: 'Praxis Muster' });
  await ablehnung.waitFor();
  // The rejection is at the very bottom of the form: it must be visible without scrolling, not behind the footer.
  assert.ok(
    await ablehnung.evaluate((a) => {
      const r = a.getBoundingClientRect();
      return a.contains(document.elementFromPoint(r.x + r.width / 2, r.bottom - 4));
    }),
    'Ablehnung ist im Dialog verdeckt',
  );
  await msDlg.locator('#sender-name').fill(senderAltName);
  await msDlg.getByRole('button', { name: 'Speichern' }).click();
  await msDlg.waitFor({ state: 'hidden' });
  await p.getByText(`„${senderAltName}“ ist gespeichert.`).waitFor();
}

// In the shipped image the operator first allows mail servers in the own network (Mailpit is there); here first
// lock them again, so that the rejection is checked.
if (ZIELE_GESPERRT) {
  await internSchalter(p, false);
}
await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
await p.getByRole('button', { name: 'Mailserver anlegen' }).click();
// The dialog is longer than the screen: „Anlegen“ still stays visible without scrolling (desktop and phone).
for (const groesse of [{ width: 1280, height: 800 }, { width: 390, height: 844 }]) {
  await p.setViewportSize(groesse);
  const knopf = await msDlg.getByRole('button', { name: 'Anlegen' }).boundingBox();
  assert.ok(knopf && knopf.y >= 0 && knopf.y + knopf.height <= groesse.height, `„Anlegen“ außerhalb des Bildschirms bei ${groesse.width}: ${JSON.stringify(knopf)}`);
}
await p.setViewportSize({ width: 1280, height: 800 });
// The dialog asks only for the outbox: name, address and default are no longer there.
for (const weg of ['#ms-absender-name', '#ms-absender-adresse']) assert.equal(await msDlg.locator(weg).count(), 0, `Dialog hat noch ${weg}`);
assert.equal(await msDlg.getByLabel('E-Mail-Adresse').count(), 0, 'Absenderadresse im Mailserver-Dialog');
assert.equal(await msDlg.getByLabel('Antworten an').count(), 0, '„Antworten an“ im Mailserver-Dialog');
assert.equal(await msDlg.getByText('Standard', { exact: false }).count(), 0, 'Standard im Mailserver-Dialog');
await msDlg.getByLabel('Bezeichnung').fill('Verein');
await msDlg.getByLabel('Server-Adresse').fill(msHost);
await msDlg.getByLabel('Port').fill(String(msPort));
await msDlg.getByLabel('Verschlüsselung').selectOption('none');
await msDlg.getByRole('button', { name: 'Anlegen' }).click();
if (ZIELE_GESPERRT) {
  await msDlg.getByText('liegt im eigenen oder in einem privaten Netz').waitFor();
  await p.keyboard.press('Escape');
  await msDlg.waitFor({ state: 'hidden' });
  assert.equal((await p.evaluate(async () => (await (await fetch('/admin/api/mail-servers')).json()).mailserver)).length, 1, 'abgelehnter Mailserver angelegt');
  sqlAusfuehren(
    `INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse) VALUES ('Verein', '${msHost}', ${Number(msPort)}, 'none', '', '')`,
  );
  await p.reload();
  await h1(p, 'Mailserver');
} else {
  await msDlg.waitFor({ state: 'hidden' });
}
// Only the path through the dialog shows the message; the locked-down variant reloaded the page.
if (!ZIELE_GESPERRT) await p.getByText('„Verein“ ist angelegt. Legen Sie unter „Absender“ an, wer darüber verschickt.').waitFor();
const vereinKarte = p.locator('li').filter({ has: p.locator('strong').getByText('Verein', { exact: true }) });
// Without a sender there is no address for a test mail.
await vereinKarte.getByText('Noch kein Absender').waitFor();
assert.ok(await p.getByRole('button', { name: 'Test-Mail an mich (Verein)' }).isDisabled(), 'Test-Mail ohne Absender');
await vereinKarte.getByText('Eine Test-Mail geht, sobald unter „Absender“ ein Absender diesen Mailserver nutzt.', { exact: false }).waitFor();
await senderAnlegen('Verein am Beispielweg', 'verein@example.test', 'Verein');
// The test with a real mail is on the sender's page.
{
  const probe = p.getByTestId('signature-probe');
  await probe.getByRole('button', { name: 'Test-Mail an mich senden' }).waitFor({ timeout: 5000 });
  await probe.getByText(/Original anzeigen.*Nachrichtenquelle/).waitFor({ timeout: 5000 });
  // The domain's records are on its card, with type, name and value to copy; the sender links there.
  assert.equal(await p.locator('[data-testid^="dns-record-"]').count(), 0, 'a second list of DNS entries');
  await p.getByRole('link', { name: 'DNS-Einträge unter „Domains & Website“' }).click();
  // This sender is not the newsletter's: the page offers to add its domain.
  const added = p.getByRole('dialog').getByRole('button', { name: 'DNS-Einträge zeigen' });
  const domainCard = p.locator('[data-testid="domain-card"][data-domain="example.test"]');
  const spf = domainCard.getByTestId('domain-entry-spf');
  await added.or(spf).first().waitFor({ timeout: 20000 });
  if (await added.isVisible()) await added.click();
  for (const id of ['spf', 'dkim', 'dmarc', 'mx']) await domainCard.getByTestId(`domain-entry-${id}`).first().waitFor({ timeout: 20000 });
  // An entry that is not needed offers nothing to copy (the program's answer for SPF is faked here).
  await p.route('**/admin/api/domains/check', async (route) => {
    const r = await route.fetch();
    const body = await r.json();
    Object.assign(body.domain.entries.find((x) => x.id === 'spf'), { state: 'not_needed', optional: true });
    await route.fulfill({ response: r, json: body });
  });
  await domainCard.getByRole('button', { name: 'Jetzt prüfen' }).click();
  await spf.getByText('nicht nötig').filter({ visible: true }).first().waitFor();
  assert.equal(await spf.getByRole('button', { name: /kopieren/i }).count(), 0, 'copy buttons on an entry that is not needed');
  await p.unroute('**/admin/api/domains/check');
}
await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
await vereinKarte.getByText('Absender: Verein am Beispielweg <verein@example.test>').waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich (Verein)' }).click();
if (ZIELE_GESPERRT) {
  // An already saved internal target gets no test mail either.
  await p.getByText('liegt im eigenen oder in einem privaten Netz').first().waitFor();
  const msMail = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${CHEF}" from:"verein@example.test"`)}`)).json();
  assert.equal(msMail.messages?.length ?? 0, 0, 'Test-Mail an ein internes Ziel verschickt');
  // The operator allows it (page „Server“): the mail server in the own network works at once, create and send.
  await internSchalter(p, true);
  await nav(p, 'Mailserver');
  await h1(p, 'Mailserver');
  await p.getByRole('button', { name: 'Mailserver anlegen' }).click();
  await msDlg.getByLabel('Bezeichnung').fill('Freigabe');
  await msDlg.getByLabel('Server-Adresse').fill(msHost);
  await msDlg.getByLabel('Port').fill(String(msPort));
  await msDlg.getByLabel('Verschlüsselung').selectOption('none');
  await msDlg.getByRole('button', { name: 'Anlegen' }).click();
  await msDlg.waitFor({ state: 'hidden' });
  await senderAnlegen('Freigabe am Beispielweg', 'freigabe@example.test', 'Freigabe');
  await nav(p, 'Mailserver');
  await h1(p, 'Mailserver');
  await p.getByRole('button', { name: 'Test-Mail an mich (Freigabe)' }).click();
  await p.getByText('Die Test-Mail über „Freigabe“ ist an').waitFor();
  const frei = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${CHEF}" from:"freigabe@example.test"`)}`)).json();
  assert.ok(frei.messages?.length >= 1, 'Test-Mail nach der Freigabe nicht in Mailpit');
  // With the sender the mail server is locked; delete the sender first, then the mail server.
  assert.ok(await p.getByRole('button', { name: 'Freigabe löschen' }).isDisabled(), 'Mailserver mit Absender löschbar');
  await senderLoeschen('Freigabe am Beispielweg');
  await nav(p, 'Mailserver');
  await h1(p, 'Mailserver');
  await p.getByRole('button', { name: 'Freigabe löschen' }).click();
  await p.getByRole('dialog').getByRole('button', { name: 'Löschen' }).click();
  await p.getByRole('button', { name: 'Freigabe löschen' }).waitFor({ state: 'detached' });
} else {
  await p.getByText('Die Test-Mail über „Verein“ ist an').waitFor();
  const msMail = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${CHEF}" from:"verein@example.test"`)}`)).json();
  assert.ok(msMail.messages?.length >= 1, 'Test-Mail über „Verein“ nicht in Mailpit');
}

// At 1280 px all buttons of a card are in one line (no single button in a second line):
// test connection, test mail to me, edit, delete.
{
  const karten = p.locator('li').filter({ has: p.getByRole('button', { name: /^Test-Mail an mich/ }) });
  const n = await karten.count();
  assert.ok(n >= 2, `Karten: ${n}`);
  for (let i = 0; i < n; i++) {
    // The action row only: the link-like button of the row „Rückläufer“ stands in the list above.
    const kn = await karten.nth(i).locator('button:not(dl button)').all();
    const ys = (await Promise.all(kn.map((b) => b.boundingBox()))).map((b) => Math.round(b.y));
    assert.ok(kn.length >= 3 && Math.max(...ys) - Math.min(...ys) <= 2, `Knöpfe der Karte ${i} nicht in einer Zeile: ${ys}`);
  }
}

// Phone: a rejected mailbox login is readable as a whole, not hidden behind the sticky button row.
{
  const before = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  await p.getByRole('button', { name: 'Rückläufer abholen einrichten (Verein)' }).click();
  await msDlg.locator('#bounce-host').fill(msHost);
  await msDlg.locator('#bounce-port').fill('1');
  await msDlg.locator('#bounce-tls').selectOption('none');
  await msDlg.locator('#bounce-username').fill('versand@example.test');
  await msDlg.locator('#bounce-password').fill('wrong');
  await msDlg.getByRole('button', { name: 'Prüfen und speichern' }).click();
  const rejected = msDlg.getByRole('alert');
  await rejected.waitFor();
  const bottom = await rejected.evaluate((a) => a.getBoundingClientRect().bottom);
  const footer = await msDlg.locator('[data-slot="dialog-footer"]').evaluate((f) => f.getBoundingClientRect().top);
  assert.ok(bottom <= footer, `error message is covered by the buttons: ends at ${bottom}, buttons start at ${footer}`);
  await p.keyboard.press('Escape');
  await msDlg.waitFor({ state: 'hidden' });
  await p.setViewportSize(before);
}

// Change the default directly on the sender's card; the delete lock names this way. Then back by keyboard.
await nav(p, 'Absender');
await h1(p, 'Absender');
await p.getByText('Löschen nicht möglich: Er ist der Standard. Machen Sie zuerst einen anderen zum Standard.').waitFor();
await p.getByRole('button', { name: 'Verein am Beispielweg zum Standard machen' }).click();
await p.getByText('„Verein am Beispielweg“ ist jetzt der Standard. Alle Newsletter ohne eigene Auswahl versenden damit.').waitFor();
assert.ok(await p.getByRole('button', { name: 'Verein am Beispielweg löschen' }).isDisabled(), 'neuer Standard löschbar');
// The old one has lost the default lock (for another reason, e.g. a scheduled newsletter, it can still be locked).
assert.equal(await p.getByText(/Löschen nicht möglich: Er ist der Standard\./).count(), 1, 'Standard-Sperre nur am neuen Standard');
assert.equal(await p.getByRole('button', { name: 'Verein am Beispielweg zum Standard machen' }).count(), 0, 'Knopf am Standard');
await p.getByRole('button', { name: `${senderAltName} zum Standard machen` }).focus();
await p.keyboard.press('Enter');
await p.getByText(`„${senderAltName}“ ist jetzt der Standard.`).waitFor();

// The following cases need an internal target (127.0.0.1, Mailpit); against the shipped image the
// administration rejects it (checked above), they run in the E2E build.
await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
if (!ZIELE_GESPERRT) {
// A mail server that does not answer: the test mail says understandably why; then delete it.
await p.getByRole('button', { name: 'Mailserver anlegen' }).click();
await msDlg.getByLabel('Bezeichnung').fill('Kaputt');
await msDlg.getByLabel('Server-Adresse').fill('127.0.0.1');
await msDlg.getByLabel('Port').fill('1');
await msDlg.getByLabel('Verschlüsselung').selectOption('none');
await msDlg.getByRole('button', { name: 'Anlegen' }).click();
await msDlg.waitFor({ state: 'hidden' });
await senderAnlegen('Kaputt', 'kaputt@example.test', 'Kaputt');
await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
await p.getByRole('button', { name: 'Test-Mail an mich (Kaputt)' }).click();
await p.getByRole('alert').filter({ hasText: 'Test-Mail über „Kaputt“ hat nicht geklappt: Der Mailserver ist nicht erreichbar' }).waitFor();
// The browser reports the expected 502 of this case in the console; take exactly this one out of the error list.
const erwartet502 = fehler.findIndex((t) => /status of 502/.test(t));
assert.ok(erwartet502 >= 0, `502 der Test-Mail fehlt in der Konsole: ${fehler.join('\n')}`);
fehler.splice(erwartet502, 1);
await senderLoeschen('Kaputt');
await nav(p, 'Mailserver');
await h1(p, 'Mailserver');
await p.getByRole('button', { name: 'Kaputt löschen' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Löschen' }).click();
await p.getByRole('button', { name: 'Kaputt löschen' }).waitFor({ state: 'detached' });

// Edit with a password: it is never shown again.
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
await msDlg.getByLabel('Benutzername').fill('verein');
await msDlg.getByLabel('Passwort').fill(`geheim-${tag}`);
// Credentials never in plain text: without encryption the server refuses, the dialog says why.
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.getByRole('alert').filter({ hasText: 'Ohne Verschlüsselung gingen Benutzer und Passwort lesbar' }).waitFor();
await msDlg.getByLabel('Verschlüsselung').selectOption('required');
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.waitFor({ state: 'hidden' });
await p.getByText('verein, Passwort gespeichert').waitFor();
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
assert.equal(await p.getByRole('dialog').getByLabel('Passwort').inputValue(), '', 'Passwort im Formular');
await p.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click();
assert.ok(!(await p.content()).includes(`geheim-${tag}`), 'Passwort auf der Seite');
// Mailpit needs no login: save again without a user.
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
await msDlg.getByLabel('Benutzername').fill('');
await msDlg.getByLabel('Verschlüsselung').selectOption('none');
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.waitFor({ state: 'hidden' });
}

// Saved password and changed target (runs in both modes: the host stays unchanged, so a saved internal
// mail server stays editable too). First save with login ...
const msListeLesen = () => p.evaluate(async () => (await (await fetch('/admin/api/mail-servers')).json()).mailserver);
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
await msDlg.getByLabel('Verschlüsselung').selectOption('required');
await msDlg.getByLabel('Benutzername').fill('verein');
await msDlg.getByLabel('Passwort').fill(`geheim-${tag}`);
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.waitFor({ state: 'hidden' });
await p.getByText('verein, Passwort gespeichert').waitFor();
// ... then change the user: the form says „bitte neu eingeben“ instead of „leer lassen“, no placeholder „gespeichert“.
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
await msDlg.getByText('Leer lassen, um es zu behalten.').waitFor();
assert.match((await msDlg.getByLabel('Passwort').getAttribute('placeholder')) ?? '', /gespeichert/, 'Platzhalter bei unverändertem Ziel');
await msDlg.getByLabel('Benutzername').fill('verein-neu');
await msDlg.getByText('Das gespeicherte Passwort gilt nur für das bisherige Ziel; bitte geben Sie es neu ein.').waitFor();
assert.equal(await msDlg.getByText('Leer lassen, um es zu behalten.').count(), 0, '„Leer lassen“ trotz geändertem Ziel');
assert.equal((await msDlg.getByLabel('Passwort').getAttribute('placeholder')) ?? '', '', 'Platzhalter „gespeichert“ trotz geändertem Ziel');
// Without a new password nothing is saved; the dialog says why and jumps into the password field.
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.getByRole('alert').filter({ hasText: 'Bitte geben Sie das Passwort neu ein' }).waitFor();
assert.equal(await p.evaluate(() => document.activeElement?.id), 'ms-passwort', 'Fokus nicht im Passwortfeld');
{
  const v = (await msListeLesen()).find((m) => m.bezeichnung === 'Verein');
  assert.equal(v.benutzer, 'verein', 'Benutzer trotz Sperre geändert');
  assert.equal(v.passwort_status, 'gespeichert');
}
// Back to the old target: the hint goes away again, the password stays.
await msDlg.getByLabel('Benutzername').fill('verein');
await msDlg.getByText('Leer lassen, um es zu behalten.').waitFor();
// With a new password it goes through, and the card shows it correctly.
await msDlg.getByLabel('Benutzername').fill('verein-neu');
await msDlg.getByLabel('Passwort').fill(`neu-${tag}`);
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.waitFor({ state: 'hidden' });
await p.getByText('„Verein“ ist gespeichert.').waitFor();
await p.getByText('verein-neu, Passwort gespeichert').waitFor();
// Without login again (Mailpit needs none), so that the next steps can send.
await p.getByRole('button', { name: 'Verein bearbeiten' }).click();
await msDlg.getByLabel('Benutzername').fill('');
await msDlg.getByLabel('Verschlüsselung').selectOption('none');
await msDlg.getByRole('button', { name: 'Speichern' }).click();
await msDlg.waitFor({ state: 'hidden' });

// The newsletter gets another one assigned under „Absender“; the draft sends through its mail server, the
// test mail comes from this sender. In the draft itself there is no second choice (cards 9BF35111, CE415332).
await nav(p, 'Absender');
await h1(p, 'Absender');
await p.getByLabel('Dieser Newsletter versendet als').selectOption({ label: 'Verein am Beispielweg <verein@example.test>' });
await p.getByText('Dieser Newsletter versendet jetzt als „Verein am Beispielweg“ <verein@example.test>.', { exact: false }).waitFor();
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await h1(p, 'Neuer Newsletter');
const msBetreff = `Vereinsnachrichten ${tag}`;
await p.getByLabel('Betreff').fill(msBetreff);
await (await plainVersion(p)).fill('Guten Tag,\n\nNeues aus dem Verein.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.getByText('Gesendet über „Verein“', { exact: false }).waitFor();
assert.equal(await p.getByLabel('Versenden über').count(), 0, 'zweite Mailserver-Wahl im Entwurf');
// The preview shows the assigned sender (from and footer).
const msVorschau = p.getByRole('region', { name: 'Vorschau' });
await art('HTML').click();
await msVorschau.getByText('Verein am Beispielweg <verein@example.test>').waitFor();
await msVorschau.getByRole('button', { name: 'Text' }).click();
await msVorschau.locator('pre').getByText('Newsletter vom Verein am Beispielweg abonniert', { exact: false }).waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(`Geschickt an ${CHEF}.`).waitFor();
await mail(CHEF, msBetreff);
const vonVerein = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${CHEF}" from:"verein@example.test" subject:"${msBetreff}"`)}`)).json();
assert.ok(vonVerein.messages?.length >= 1, 'Test-Mail des Newsletters nicht von „Verein am Beispielweg“');
// Back to the default for the next steps.
await nav(p, 'Absender');
await h1(p, 'Absender');
await p.getByLabel('Dieser Newsletter versendet als').selectOption({ label: `Standard („${senderAltName}“ <${senderAltAdresse}>)` });
await p.getByText(`Dieser Newsletter versendet jetzt als „${senderAltName}“ <${senderAltAdresse}>.`, { exact: false }).waitFor();

// ---------------------------------------------------------------- Several customers: create, switch, set up
// With only one customer there is no switcher.
const umschalter = (s) => s.getByRole('combobox', { name: 'Newsletter', exact: true });
assert.equal(await umschalter(p).count(), 0, 'Umschalter ohne zweiten Kunden');
await nav(p, 'Newsletter');
await h1(p, 'Newsletter');
// A renamed first customer is in the head of the sidebar at once.
for (const [alt, neu] of [['Standard', 'Beispielpraxis am Park'], ['Beispielpraxis am Park', 'Standard']]) {
  await p.getByRole('button', { name: `${alt} bearbeiten` }).click();
  await p.getByRole('dialog').getByLabel('Name', { exact: true }).fill(neu);
  bestaetigungAltern();
  await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
  await confirmWithPasskey('Sie benennen einen Newsletter um.');
  await p.getByText(`Umbenannt in ${neu}.`).waitFor();
  await kopf(p).filter({ hasText: neu === 'Standard' ? 'Newsletter' : neu }).waitFor();
}
await p.getByRole('button', { name: 'Neuer Newsletter' }).click();
await p.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Beispielverein');
bestaetigungAltern();
await p.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
await confirmWithPasskey('Sie legen einen Newsletter an.', 'confirm-customer');
await p.getByText('Beispielverein ist angelegt und versendet mit dem Standard-Absender.').waitFor();
await p.getByRole('button', { name: 'Beispielverein bearbeiten' }).click();
await p.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Beispielverein Nord');
await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await p.getByText('Umbenannt in Beispielverein Nord.').waitFor();

// The dropdown arrow has a distance to the edge like the icons of the neighbouring entries (own arrow, not the system
// one).
const feld = await umschalter(p).evaluate((e) => {
  const c = getComputedStyle(e);
  return { aussehen: c.appearance, rechts: parseFloat(c.paddingRight) };
});
assert.equal(feld.aussehen, 'none', 'Umschalter zeigt den Systempfeil dicht am Rand');
assert.ok(feld.rechts >= 28, `Umschalter lässt rechts ${feld.rechts}px für den Pfeil`);
await umschalter(p).selectOption({ label: 'Beispielverein Nord' });
await h1(p, 'Übersicht');
await kopf(p).filter({ hasText: 'Beispielverein Nord' }).waitFor();
await nav(p, 'Empfänger');
await h1(p, 'Empfänger');
await p.getByText('Noch keine Empfänger.').waitFor();
assert.ok(!(await p.locator('main').innerText()).includes(annaDoch), 'Empfänger des anderen Kunden sichtbar');
// The choice applies per tab and stays on reload.
await p.reload();
await h1(p, 'Empfänger');
assert.equal(await umschalter(p).locator('option:checked').innerText(), 'Beispielverein Nord');
// On the phone the active customer is in the top bar, without opening the drawer.
const breit = p.viewportSize();
await p.setViewportSize({ width: 390, height: 844 });
assert.ok(await p.locator('header').getByText('Beispielverein Nord').isVisible(), 'Kunde fehlt in der Handy-Kopfleiste');
await p.setViewportSize(breit);

// Another mail server with its own sender for this newsletter: created once (here through the same interface
// as under „Mailserver“ and „Absender“), then assigned to this newsletter.
const verein = ZIELE_GESPERRT
  ? (sqlAusfuehren(
      `INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse, pro_minute, pro_stunde, pro_tag) VALUES ('Postausgang Verein', '${msHost}', ${Number(msPort)}, '${msListe[0].tls}', '', '', 600, 3000, 10000)`,
    ), null)
  : await p.evaluate(
  async ([host, port, tls]) => {
    const kunde = sessionStorage.getItem('nl-kunde');
    const s = await (await fetch('/admin/api/session', { headers: { 'X-Mandant': kunde } })).json();
    const r = await fetch('/admin/api/mail-servers', {
      method: 'POST',
      headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': s.csrf, 'X-Mandant': kunde, 'X-Mail-Bestaetigt': 'ja' },
      body: JSON.stringify({
        bezeichnung: 'Postausgang Verein', host, port, tls, benutzer: '', pro_minute: 600, pro_stunde: 3000, pro_tag: 10000,
      }),
    });
    return { status: r.status, antwort: await r.text() };
  },
  [msHost, msPort, msListe[0].tls],
);
if (verein) assert.equal(verein.status, 200, verein.antwort);
await senderAnlegen('Beispielverein', 'beispielverein@example.test', 'Postausgang Verein');
await nav(p, 'Absender');
await h1(p, 'Absender');
await p.getByLabel('Dieser Newsletter versendet als').selectOption({ label: 'Beispielverein <beispielverein@example.test>' });
await p.getByText('Dieser Newsletter versendet jetzt als „Beispielverein“ <beispielverein@example.test>.', { exact: false }).waitFor();

// Color, texts, legal links and website connection under „Einstellungen“, each in its category.
const kategorie = (name) => p.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: new RegExp(`^${name}`) }).click();
const speichern = async () => {
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText('Gespeichert.', { exact: true }).waitFor();
};
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
// Invalid colour: the message is at the field.
await p.getByLabel('Akzentfarbe').fill('gruen');
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText('Akzentfarbe: bitte in der Form').first().waitFor();
assert.ok(await p.locator('#farbe-fehler').isVisible(), 'Farbfehler nicht am Feld');
// Colour also through the picker; the code beside it follows.
const wahlfeld = p.getByLabel('Farbe wählen');
await wahlfeld.fill('#aa3366');
assert.equal(await p.getByLabel('Akzentfarbe').inputValue(), '#aa3366', 'Code folgt der Auswahl nicht');
await p.getByLabel('Akzentfarbe').fill('#2e7d32');
await speichern();
await kategorie('Anmeldung');
// „Thema“ says where it appears and shows the sentence with the entered value.
await p.getByLabel('Thema').fill('Terminen');
const hilfe = await p.locator('#thema-hinweis').innerText();
assert.ok(hilfe.includes('nicht auf der Anmeldeseite') && hilfe.includes('unseren Newsletter mit Terminen.'), `Thema-Hilfe: ${hilfe}`);
await p.getByLabel('Thema').fill('');
await kategorie('Kontakt und Rechtliches');
// Privacy policy and legal notice (card 92CD8770): only whole addresses with http(s); the message is at the field.
await p.getByLabel('Link zur Datenschutzerklärung').fill('javascript:alert(1)');
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.locator('#datenschutz-fehler').filter({ hasText: 'https://' }).waitFor();
const DATENSCHUTZ = 'https://verein.example.test/datenschutz';
const IMPRESSUM = 'https://verein.example.test/impressum';
await p.getByLabel('Link zur Datenschutzerklärung').fill(DATENSCHUTZ);
await p.getByLabel('Link zum Impressum').fill(IMPRESSUM);
await speichern();
await kategorie('Anmeldung');
// Typed, not yet saved.
await p.getByLabel('Thema').fill('Sommerfesten');
// The key has one source, the generated key file; no field to type it into.
assert.equal(await p.getByLabel('Website-Schlüssel').count(), 0, 'Tippfeld für den Website-Schlüssel');
await p.getByLabel('Thema').fill('');
await nav(p, 'Domains & Website');
await h1(p, 'Domains & Website');
await p.getByRole('radio', { name: /Über Ihre Website/ }).check();
const [keyFile] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Schlüsseldatei erzeugen' }).click()]);
assert.equal(keyFile.suggestedFilename(), 'newsletter-key.txt');
const websiteKey = (await readFile(await keyFile.path(), 'utf8')).trim();
await p.getByText('Ein Schlüssel ist eingerichtet.').first().waitFor();
// Back to the system address.
await p.getByRole('radio', { name: /Adresse des Newsletter-Systems/ }).check();
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
await kategorie('Anmeldung');
// Without Turnstile the page still saves (card FB752439).
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText('Gespeichert.').waitFor();
// The Turnstile secret key belongs to each form (page "Formulare"), not to the settings.
assert.equal(await p.getByLabel('Turnstile-Geheimnis').count(), 0, 'Turnstile-Geheimnis in den Einstellungen');
// Secrets never come back; the page only says that they are stored.
await nav(p, 'Domains & Website');
await p.getByText('Ein Schlüssel ist eingerichtet.').first().waitFor();
assert.ok(!(await p.content()).includes(websiteKey), 'Schlüssel sichtbar');
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
await kategorie('Anmeldung');
const anmeldeseite = await p.getByRole('link', { name: /\/c\/beispielverein\/subscribe$/ }).getAttribute('href');

// The words of the signup page are edited on the page itself, like the other reader pages.
await p.getByRole('link', { name: 'Anmeldeseite bearbeiten' }).click();
await h1(p, 'Seite „Anmeldeseite“');
await p.getByTestId('mail-canvas').getByLabel('Titel der Seite', { exact: true }).fill('Neues vom Verein');
await p.getByTestId('mail-canvas').getByRole('button', { name: /^Text, Baustein/ }).first().click();
await p.locator('#block-text').fill('Termine und Berichte per E-Mail.');
await p.getByTestId('mail-block').filter({ hasText: 'E-Mail-Adresse' }).click();
await p.locator('#block-form-button').fill('Dabei sein');
await p.getByRole('button', { name: 'Übernehmen' }).click();
await p.getByText(/Leser sehen Ihren eigenen Text/).waitFor();
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');

// Own signup page: sender, words, colour; confirmation and unsubscribe stay with the customer.
const leserin = await neueSeite();
await leserin.goto(anmeldeseite);
await h1(leserin, 'Neues vom Verein');
await leserin.getByText('Termine und Berichte per E-Mail.').waitFor();
assert.equal(await leserin.getByTestId('marke').innerText(), 'Beispielverein');
const knopfFarbe = await leserin.getByRole('button', { name: 'Dabei sein' }).evaluate((e) => getComputedStyle(e).backgroundColor);
assert.equal(knopfFarbe, 'rgb(46, 125, 50)', 'Akzentfarbe des Kunden');
// Below the form are exactly the entered links, in a new tab (the input stays).
const rechtliches = (s) => s.getByRole('navigation', { name: 'Rechtliches' });
const linksVon = (s) => rechtliches(s).getByRole('link').evaluateAll((a) => a.map((x) => [x.textContent.trim(), x.getAttribute('href'), x.target]));
await rechtliches(leserin).waitFor();
assert.deepEqual(await linksVon(leserin), [['Impressum', IMPRESSUM, '_blank'], ['Datenschutz', DATENSCHUTZ, '_blank']]);
const unterDemFormular = (await rechtliches(leserin).boundingBox()).y > (await leserin.locator('form').boundingBox()).y;
assert.ok(unterDemFormular, 'Links stehen nicht unter dem Formular');
// The first customer has entered nothing: no links there, not even empty ones.
await leserin.goto(`${BASE}/subscribe`);
await leserin.locator('form').waitFor();
assert.equal(await rechtliches(leserin).count(), 0, 'Links des anderen Kunden');
assert.equal(await leserin.locator('main a').count(), 0, 'Link ohne Eintrag');
await leserin.goto(anmeldeseite);
await rechtliches(leserin).waitFor();
const mitglied = `mitglied-${tag}@example.test`;
await leserin.getByLabel('E-Mail-Adresse').fill(mitglied);
await leserin.getByRole('checkbox').check();
await leserin.getByRole('button', { name: 'Dabei sein' }).click();
await h1(leserin, 'Bitte prüfen Sie Ihr Postfach');
const bitte = await mail(mitglied, 'Bitte bestätigen');
await leserin.goto(link(bitte, '/c/beispielverein/confirm'));
await leserin.getByRole('button', { name: /bestätigen/i }).click();
await h1(leserin, 'Sie sind angemeldet');
const willkommen = await mail(mitglied, 'Willkommen');
await leserin.goto(link(willkommen, '/c/beispielverein/unsubscribe'));
await leserin.getByRole('button', { name: 'Abmelden', exact: true }).click();
await h1(leserin, 'Sie sind abgemeldet');
// After the form too (confirm, unsubscribe) the links stay reachable.
assert.equal((await linksVon(leserin)).length, 2);
// Only one entered: only this link. Both empty: the line disappears.
await nav(p, 'Einstellungen');
await kategorie('Kontakt und Rechtliches');
for (const [datenschutz, erwartet] of [['', [['Impressum', IMPRESSUM, '_blank']]], [null, []]]) {
  await p.getByLabel(datenschutz === null ? 'Link zum Impressum' : 'Link zur Datenschutzerklärung').fill('');
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText('Gespeichert.').waitFor();
  const s = await neueSeite();
  await s.goto(anmeldeseite);
  await s.locator('form').waitFor();
  assert.deepEqual(await linksVon(s), erwartet);
  assert.equal(await rechtliches(s).count(), erwartet.length ? 1 : 0, 'leere Zeile');
  await s.context().close();
}
// The page "Abgemeldet" comes from "Mails an Leser" with the customer's address (card 336C5489).
assert.equal(
  new URL(await leserin.getByRole('link', { name: 'neu anmelden' }).or(leserin.getByRole('link', { name: 'Zur Anmeldung' })).first().getAttribute('href'), BASE).pathname,
  '/c/beispielverein/subscribe',
);
await leserin.context().close();
await nav(p, 'Empfänger');
await p.getByText(mitglied).first().waitFor();

// Invite an administrator for this customer only: no switcher, no customer administration, only its data.
await nav(p, 'Personen & Rechte');
await h1(p, 'Personen & Rechte');
const vorstand = `vorstand-${tag}@example.test`;
await p.getByRole('button', { name: 'Person anlegen' }).click();
assert.ok((await p.getByRole('dialog').innerText()).includes('Beispielverein Nord'), 'Einladen-Dialog nennt den Kunden nicht');
assert.match(await p.getByRole('dialog').innerText(), /Beispielverein Nord\. Die Person/, 'Sätze im Einladen-Dialog kleben zusammen');
await p.getByRole('dialog').getByLabel('Name').fill('Vera Vorstand');
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(vorstand);
await p.getByRole('dialog').getByLabel('Verwaltung').check();
await p.getByRole('dialog').getByRole('button', { name: 'Anlegen und einladen' }).click();
await p.getByText('Vera Vorstand ist angelegt').waitFor();
const vp = await neueSeite();
await geraet(vp);
await passkeyEinrichten(vp, link(await mail(vorstand, 'Zugang'), '/admin/setup'));
await h1(vp, 'Übersicht');
assert.equal(await umschalter(vp).count(), 0, 'Umschalter trotz nur eines Kunden');
await nav(vp, 'Empfänger');
await vp.getByText(mitglied).first().waitFor();
assert.ok(!(await vp.locator('main').innerText()).includes(annaDoch), 'fremde Empfänger sichtbar');
// „Verwaltung“ includes the right to edit: the page „Newsletter“ lists only their one, to rename only.
await nav(vp, 'Newsletter');
await vp.getByRole('button', { name: 'Beispielverein Nord umbenennen' }).waitFor();
assert.equal(await vp.getByRole('button', { name: / umbenennen$/ }).count(), 1, 'fremde Newsletter gelistet');
assert.equal(await vp.getByRole('button', { name: /Neuer Newsletter|Neue Gruppe|stilllegen|löschen/i }).count(), 0);
await vp.context().close();

// Creating a second person with the same account means: further access, no new link.
await umschalter(p).selectOption({ label: 'Standard' });
await h1(p, 'Übersicht');
// With several customers the name counts, also „Standard“: that is what it is called in the switcher.
await kopf(p).filter({ hasText: 'Standard' }).waitFor();
await nav(p, 'Personen & Rechte');
await p.getByRole('button', { name: 'Person anlegen' }).click();
await p.getByRole('dialog').getByLabel('Name').fill('Vera Vorstand');
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(vorstand);
await p.getByRole('dialog').getByRole('button', { name: 'Anlegen und einladen' }).click();
await p.getByText('hatte schon ein Konto').waitFor();
await nav(p, 'Empfänger');
await p.getByText(annaDoch).first().waitFor();
assert.ok(!(await p.locator('main').innerText()).includes(mitglied));

// -------------------------------------------------------------- Chosen customer after logging in again (card 6665C074)
// Header, switcher and the customer sent with every request must agree (checked without reloading).
{
  const nora = `verw-nora-${tag}@example.test`;
  let noraLink;
  for (const kunde of ['Standard', 'Beispielverein Nord']) {
    await umschalter(p).selectOption({ label: kunde });
    await h1(p, 'Übersicht');
    await nav(p, 'Personen & Rechte');
    await p.getByRole('button', { name: 'Person anlegen' }).click();
    await p.getByRole('dialog').getByLabel('Name').fill('Nora Nord');
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(nora);
    await p.getByRole('dialog').getByLabel('Verwaltung').check();
    await p.getByRole('dialog').getByRole('button', { name: 'Anlegen und einladen' }).click();
    await p.getByText(kunde === 'Standard' ? 'Nora Nord ist angelegt' : 'hatte schon ein Konto').waitFor();
    // Read the link at once: the second mail („auch Zugang“) has none.
    noraLink ??= link(await mail(nora, 'Zugang'), '/admin/setup');
  }
  await umschalter(p).selectOption({ label: 'Standard' });
  await h1(p, 'Übersicht');

  const k = await neueSeite();
  const kg = await geraet(k, chefPasskey);
  const stimmt = async (name, wann) => {
    await nav(k, 'Übersicht');
    await h1(k, 'Übersicht');
    const [antwort] = await Promise.all([
      k.waitForResponse((r) => /\/admin\/api\/recipients(\?|$)/.test(r.url())),
      nav(k, 'Empfänger'),
    ]);
    assert.equal(await kopf(k).innerText(), name, `${wann}: Kopfzeile`);
    assert.equal(await umschalter(k).locator('option:checked').innerText(), name, `${wann}: Umschalter`);
    assert.equal(antwort.request().headers()['x-mandant'], await umschalter(k).inputValue(), `${wann}: Anfrage geht an einen anderen Kunden`);
  };
  const neuAnmelden = async () => {
    await k.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
    await k.getByRole('button', { name: 'Abmelden', exact: true }).waitFor();
    chefPasskey = await kg.schluessel();
  };
  await anmelden(k);
  await h1(k, 'Übersicht');
  chefPasskey = await kg.schluessel();
  await umschalter(k).selectOption({ label: 'Beispielverein Nord' });
  await h1(k, 'Übersicht');
  await stimmt('Beispielverein Nord', 'nach dem Umschalten');

  // Session expired (cookie gone), log in again in the same tab: the choice still applies, in the header too.
  await k.context().clearCookies();
  await nav(k, 'Übersicht');
  await k.getByText('Die Sitzung ist abgelaufen. Bitte neu anmelden.').waitFor();
  await neuAnmelden();
  await stimmt('Beispielverein Nord', 'nach abgelaufener Sitzung');

  // Logging out forgets the choice.
  await k.getByRole('button', { name: 'Abmelden', exact: true }).click();
  await k.getByText('Sie sind abgemeldet.').waitFor();
  assert.equal(await k.evaluate(() => sessionStorage.getItem('nl-kunde')), null, 'Abmelden vergisst den Kunden nicht');
  await neuAnmelden();
  await stimmt('Standard', 'nach dem Abmelden');

  // Set up in the same tab: a second person with the same two customers opens their link.
  await umschalter(k).selectOption({ label: 'Beispielverein Nord' });
  await h1(k, 'Übersicht');
  await passkeyEinrichten(k, noraLink);
  await h1(k, 'Übersicht');
  await stimmt('Beispielverein Nord', 'nach dem Einrichten');
  await k.context().close();
}

// ---------------------------------------------------------------- Theme, phone, keyboard
await p.getByRole('button', { name: 'Darstellung ändern' }).click();
await p.getByRole('button', { name: 'Dunkel' }).click();
assert.ok(await p.locator('html').evaluate((e) => e.classList.contains('dark')));
await p.keyboard.press('Escape');
await p.reload();
assert.ok(await p.locator('html').evaluate((e) => e.classList.contains('dark')), 'Wahl bleibt nach Neuladen');

const handy = await chefSeite({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
const oeffnen = handy.getByRole('button', { name: 'Navigation öffnen' });
await oeffnen.click();
await handy.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Empfänger' }).waitFor();
// Visible close button in the drawer.
await handy.getByRole('complementary').getByRole('button', { name: 'Schließen' }).click();
await handy.getByRole('button', { name: 'Navigation öffnen' }).waitFor();
await oeffnen.click();
await handy.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Empfänger' }).waitFor();
await handy.keyboard.press('Escape');
await handy.getByRole('button', { name: 'Navigation öffnen' }).waitFor();
await nav(handy, 'Empfänger');
await h1(handy, 'Empfänger');
assert.equal(await handy.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), true, 'kein waagrechtes Scrollen');

// The skip link „Zum Inhalt“ is the first tab stop.
const tasten = await chefSeite();
await tasten.keyboard.press('Tab');
assert.equal(await tasten.evaluate(() => document.activeElement?.textContent?.trim()), 'Zum Inhalt');

// E2E_OHNE_MCP=1: without the assistant part (needs https and `e2e-seed --mcp-http`), e.g. against a local instance.
if (!process.env.E2E_OHNE_MCP) {
// ---------------------------------------------------------------- Assistant through OAuth: from passkey to MCP call
// The client registers itself (like Claude when the connector URL is entered). The redirect address
// is a small server of our own: page.route does not apply to the target of a redirect.
let rueckruf = null;
const assistent = http.createServer((req, res) => {
  rueckruf = new URL(req.url, 'http://localhost').href;
  res.writeHead(200, { 'Content-Type': 'text/plain; charset=utf-8' });
  res.end('zurück beim Assistenten');
});
await new Promise((ok) => assistent.listen(0, '127.0.0.1', ok));
const RUECK = `http://localhost:${assistent.address().port}/callback`;
const reg = await (
  await fetch(`${BASE}/oauth/register`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ client_name: 'Browser-Assistent', redirect_uris: [RUECK] }),
  })
).json();
const verifier = 'e2e-verifier-' + 'x'.repeat(40) + tag;
const challenge = Buffer.from(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier))).toString('base64url');
const oauth = await chefSeite();
const q = new URLSearchParams({
  response_type: 'code',
  client_id: reg.client_id,
  redirect_uri: RUECK,
  code_challenge: challenge,
  code_challenge_method: 'S256',
  resource: `${BASE}/mcp`,
  state: 'browser-e2e',
});
await oauth.goto(`${BASE}/oauth/authorize?${q}`);
await oauth.getByText('Browser-Assistent').first().waitFor();
await oauth.getByLabel('Passwort', { exact: true }).waitFor(); // besides the passkey (e2e/anmeldung.mjs)
const verlauf = [];
oauth.on('console', (m) => verlauf.push(`Konsole: ${m.text()}`));
oauth.on('requestfailed', (r) => verlauf.push(`fehlgeschlagen: ${r.url()} ${r.failure()?.errorText}`));
oauth.on('response', (r) => verlauf.push(`${r.status()} ${r.request().method()} ${r.url()}`));
await oauth.getByRole('button', { name: 'Mit Passkey anmelden und verbinden' }).click();
await oauth
  .getByText('zurück beim Assistenten')
  .waitFor()
  .catch((e) => {
    console.error(verlauf.join('\n'));
    throw e;
  });
assistent.close();
const cb = new URL(rueckruf);
assert.equal(cb.pathname, '/callback');
assert.equal(cb.searchParams.get('state'), 'browser-e2e');
const tokenAntwort = await (
  await fetch(`${BASE}/oauth/token`, {
    method: 'POST',
    body: new URLSearchParams({
      grant_type: 'authorization_code',
      code: cb.searchParams.get('code'),
      redirect_uri: RUECK,
      client_id: reg.client_id,
      code_verifier: verifier,
      resource: `${BASE}/mcp`,
    }),
  })
).json();
assert.ok(tokenAntwort.access_token, JSON.stringify(tokenAntwort));
const mcp = await (
  await fetch(`${BASE}/mcp`, {
    method: 'POST',
    headers: {
      'Content-Type': 'application/json',
      Accept: 'application/json, text/event-stream',
      Authorization: `Bearer ${tokenAntwort.access_token}`,
    },
    body: JSON.stringify({ jsonrpc: '2.0', id: 1, method: 'tools/call', params: { name: 'campaign_list', arguments: { kunde: 'Standard' } } }),
  })
).json();
assert.ok(mcp.result && !mcp.result.isError, JSON.stringify(mcp));
// The consent used the passkey once more: keep its counter for later confirmations.
chefPasskey = await oauth.chefDevice.schluessel();
await oauth.context().close();

}

// Server (superadmin only): installation switches take the same confirmation as other sensitive changes.
await nav(p, 'Server');
await h1(p, 'Server');
p.on('dialog', (d) => assert.fail(`own confirm() question on the server page: ${d.message()}`));
await p.getByLabel('Erlaubte Quellen').fill('https://chat.example.test');
bestaetigungAltern();
await p.getByRole('button', { name: 'Speichern' }).click();
await confirmDialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await p.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.').waitFor();
assert.equal(await p.getByLabel('Erlaubte Quellen').inputValue(), 'https://chat.example.test');
await p.getByRole('button', { name: 'Speichern' }).click();
if (CONFIRMATION_SHOTS) {
  const size = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  await confirmDialog(p).waitFor();
  await shootConfirmation(p, 'confirm-server-phone');
  await p.setViewportSize(size);
}
await confirmWithPasskey('Sie ändern Einstellungen der ganzen Installation.', 'confirm-server');
await p.getByText('Gespeichert. Die Änderung gilt nach wenigen Sekunden').waitFor();
await p.reload();
await h1(p, 'Server');
assert.equal(await p.getByLabel('Erlaubte Quellen').inputValue(), 'https://chat.example.test');

// Mail servers in the own network: state as prepared (image: allowed, E2E build: blocked), switching applies at once.
assert.equal(await p.getByLabel('Mailserver mit privater Adresse erlauben').isChecked(), ZIELE_GESPERRT, 'Ausgangsstand des Schalters');
await internSchalter(p, !ZIELE_GESPERRT);
await internSchalter(p, ZIELE_GESPERRT);

// Log out.
await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
await p.getByText('Sie sind abgemeldet.').waitFor();

// ---------------------------------------------------------------- Lockout after 5 failures (last, it lasts 15 minutes)
// Like a foreign device behind the proxy (scripts/e2e.sh trusts 127.0.0.1): own address, own count.
const fremd = await neueSeite({ viewport: { width: 390, height: 844 }, extraHTTPHeaders: { 'x-forwarded-for': '203.0.113.7' } });
await geraet(fremd, entfernterSchluessel);
await fremd.goto(`${BASE}/admin`);
const anmeldeKnopf = fremd.getByRole('button', { name: 'Mit Passkey anmelden' });
for (let versuch = 1; versuch <= 5; versuch++) {
  const [antwort] = await Promise.all([
    fremd.waitForResponse((r) => r.url().endsWith('/api/sign-in')),
    anmeldeKnopf.click(),
  ]);
  assert.equal(antwort.status(), versuch < 5 ? 401 : 429, `Versuch ${versuch}`);
  if (versuch < 5) await fremd.getByRole('alert').filter({ hasText: FEHLGESCHLAGEN }).waitFor();
}
await fremd.getByText(/Zu viele Versuche\. Die Anmeldung über diesen Internetanschluss ist bis \d\d:\d\d Uhr gesperrt/).waitFor();
assert.ok(await fremd.getByRole('button', { name: /Mit Passkey anmelden \(gesperrt bis \d\d:\d\d Uhr\)/ }).isDisabled());
await fremd.getByText('Der Link funktioniert auch während der Sperre.', { exact: false }).waitFor();
await fremd.getByRole('button', { name: 'Link per E-Mail anfordern' }).click();
await fremd.getByLabel('E-Mail-Adresse').fill(CHEF);
await fremd.getByRole('button', { name: 'Link anfordern' }).click();
await fremd.getByText('Wenn die Adresse einen Zugang hat', { exact: false }).waitFor();
await fremd.context().close();

// The former start address (card E6D09A52): a browser lands on the English one. The installed app, whose scope is
// still /verwaltung/, stays inside it, because an iPhone app cannot leave its scope.
for (const installed of [false, true]) {
  const former = await neueSeite();
  if (installed) await former.addInitScript(() => Object.defineProperty(navigator, 'standalone', { value: true }));
  await former.goto(`${BASE}/verwaltung/`);
  await former.getByRole('button', { name: 'Mit Passkey anmelden' }).waitFor();
  assert.equal(new URL(former.url()).pathname.replace(/\/$/, ''), installed ? '/verwaltung' : '/admin');
  await former.context().close();
}

await browser.close();
assert.deepEqual(fehler, [], `Fehler in der Konsole:\n${fehler.join('\n')}`);
console.log('Verwaltung im Browser: grün.');
