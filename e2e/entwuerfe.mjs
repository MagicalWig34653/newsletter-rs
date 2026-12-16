// Browser-E2E: Entwürfe und Versände getrennt, Vorschau neben dem Text (Rechner) bzw. mit einem Tipp (Handy).
// Aufruf über scripts/e2e.sh (frische Datenbank, eigene Instanz; setzt BASE, MAILPIT_API, VERWALTER_LINK).
// Nur Adressen unter example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mailJa } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK } = process.env;
assert.ok(BASE && API && VERWALTER_LINK, 'BASE, MAILPIT_API oder VERWALTER_LINK fehlt');
const REDAKTION = 'redaktion@example.test';
const tag = Date.now().toString(36);
const RECHNER = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };

const browser = await chromium.launch();
mailJa(browser);
const fehler = [];

async function neueSeite() {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport: RECHNER });
  const p = await ctx.newPage();
  p.on('console', (m) => {
    if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
    if (/Blocked script execution in .*\/verwaltung\/vorschau\/.*sandboxed/.test(m.text())) return;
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

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
/** Umschalter oben auf dem Handy (Schreiben bzw. Bericht / Vorschau). */
const umschalter = (p, name) => p.getByRole('group', { name: 'Ansicht' }).getByRole('button', { name, exact: true });

async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

async function geraet(p) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
}

const p = await neueSeite();
await geraet(p);
await p.goto(VERWALTER_LINK);
await p.getByRole('button', { name: 'Passkey einrichten' }).click();
await p.getByRole('heading', { name: 'Passkey eingerichtet' }).click();
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
// Noch kein Versand: der Leertext hat zwischen den Sätzen ein Leerzeichen (Svelte kappt es am Rand von {#if}).
await p.getByText(/Noch kein Newsletter freigegeben\. Geschrieben und freigegeben wird unter Entwürfe\./).waitFor();

// Ein angemeldeter Empfänger, damit die Freigabe jemanden erreicht.
await nav(p, 'Empfänger');
const leserAdresse = `entwuerfe-leser-${tag}@example.test`;
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(leserAdresse);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${leserAdresse} ist eingetragen`).waitFor();
const bestaetigung = (await mail(leserAdresse, 'Bitte bestätigen Sie')).match(/https?:\/\/\S+\/bestaetigen\?token=[A-Za-z0-9_%-]+/)[0];
const leser = await neueSeite();
await leser.goto(bestaetigung);
await leser.click('button[type=submit]');
await h1(leser, 'Sie sind angemeldet');
await leser.context().close();

// ---------------------------------------------------------------- Zwei Punkte in der Leiste, leere Listen
const leiste = p.getByRole('navigation', { name: 'Hauptnavigation' });
assert.equal(await leiste.getByRole('link', { name: 'Entwürfe', exact: true }).count(), 1, 'Punkt „Entwürfe“ fehlt in der Leiste');
assert.equal(await leiste.getByRole('link', { name: 'Versände', exact: true }).count(), 1, 'Punkt „Versände“ fehlt in der Leiste');

await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
assert.match(new URL(p.url()).pathname, /^\/verwaltung\/drafts$/);
await p.getByText('Noch keine Entwürfe.').waitFor();
// Sätze mit Leerzeichen dazwischen (kein „Entwürfe.Mit“).
assert.match(await p.getByText('Noch keine Entwürfe.').innerText(), /Entwürfe\. Mit „Neuer Entwurf“ beginnt der nächste Newsletter\. Schon/);
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().waitFor();

await nav(p, 'Versände');
await h1(p, 'Versände');
assert.match(new URL(p.url()).pathname, /^\/verwaltung\/campaigns$/);
await p.getByText('Noch nichts verschickt.').waitFor();
assert.equal(await p.getByRole('link', { name: 'Neuer Entwurf' }).count(), 0, 'Knopf „Neuer Entwurf“ steht auch unter Versände');

// ---------------------------------------------------------------- Neuer Entwurf: Rechner 1280×800
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().click();
await h1(p, 'Neuer Entwurf');
const vorschau = p.getByRole('region', { name: 'Vorschau' });
const textfeld = p.getByLabel('Text', { exact: true });
await vorschau.waitFor();
{
  const t = await textfeld.boundingBox();
  const v = await vorschau.boundingBox();
  assert.ok(v.x >= t.x + t.width - 1, `Vorschau steht nicht rechts neben dem Text (Text ${JSON.stringify(t)}, Vorschau ${JSON.stringify(v)})`);
  assert.ok(v.y >= 0 && v.y < RECHNER.height / 2, `Vorschau beginnt nicht oben (y=${v.y})`);
}
assert.equal(await umschalter(p, 'Vorschau').isVisible(), false, 'Umschalter Schreiben/Vorschau auf dem Rechner sichtbar');

const betreff = `Neuigkeiten ${tag}`;
await p.getByLabel('Betreff').fill(betreff);
await textfeld.fill('Guten Tag,\n\nhier sind die Neuigkeiten aus der Beispielpraxis.');
await vorschau.getByText(betreff).waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, betreff);
await p.waitForURL(/\/verwaltung\/drafts\/\d+$/);
const entwurfNr = p.url().match(/drafts\/(\d+)$/)[1];
await p.getByRole('link', { name: 'Alle Entwürfe' }).waitFor();

// Beim Scrollen bleibt die Vorschau im Bild („Test und Freigabe“ steht darunter im linken Teil).
{
  await vorschau.locator('iframe, pre').first().waitFor(); // erst messen, wenn die Vorschau geladen ist
  const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
  assert.ok(hoehe > RECHNER.height + 200, `Seite zu kurz zum Scrollen (${hoehe})`);
  await p.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await p.waitForTimeout(200);
  const v = await vorschau.boundingBox();
  // Die Kopfleiste ist 60 px hoch und klebt oben: die Vorschau darf nicht darunter verschwinden.
  assert.ok(v.y >= 60 && v.y < RECHNER.height - 100, `Vorschau beim Scrollen nicht sichtbar oder unter der Kopfleiste (y=${v.y})`);
  // Bei 1280×800 steht die ganze Vorschau im Bild, unten nichts abgeschnitten und kein eigenes Scrollen darin.
  assert.ok(v.y + v.height <= RECHNER.height, `Vorschau unten abgeschnitten (unten=${v.y + v.height}, y=${v.y}, h=${v.height}, iframe=${await vorschau.locator('iframe').count()}, pre=${await vorschau.locator('pre').count()})`);
  const eigenesScrollen = await vorschau.evaluate((el) => el.parentElement.scrollHeight - el.parentElement.clientHeight);
  assert.ok(eigenesScrollen <= 1, `Vorschau scrollt in sich (${eigenesScrollen} px zu hoch)`);
  await p.getByRole('button', { name: 'Test-Mail an mich' }).waitFor();
  await p.evaluate(() => window.scrollTo(0, 0));
}

// ---------------------------------------------------------------- Handy 390×844: oben umschalten
await p.setViewportSize(HANDY);
{
  const schreiben = umschalter(p, 'Schreiben');
  const vorschauTab = umschalter(p, 'Vorschau');
  await schreiben.waitFor();
  assert.equal(await schreiben.getAttribute('aria-pressed'), 'true');
  assert.equal(await vorschau.isVisible(), false, 'Vorschau steht unter „Schreiben“ schon da');
  assert.ok((await vorschauTab.boundingBox()).y < HANDY.height / 2, 'Umschalter nicht oben');
  await vorschauTab.click();
  await vorschau.waitFor();
  const v = await vorschau.boundingBox();
  assert.ok(v.y < HANDY.height - 100, `Vorschau nach einem Tipp nicht im Bild (y=${v.y})`);
  assert.equal(await p.getByLabel('Betreff').isVisible(), false, 'Schreibfelder bleiben unter „Vorschau“ stehen');
  assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= 390), 'Seite läuft auf dem Handy quer');
  await schreiben.click();
  await p.getByLabel('Betreff').waitFor();
}
// Auch bei „Neuer Entwurf“ auf dem Handy.
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().click();
await h1(p, 'Neuer Entwurf');
await umschalter(p, 'Vorschau').click();
await vorschau.waitFor();
assert.ok((await vorschau.boundingBox()).y < HANDY.height - 100, 'Vorschau bei „Neuer Entwurf“ nicht mit einem Tipp erreichbar');
await p.setViewportSize(RECHNER);

// Ein zweiter Entwurf bleibt Entwurf (für die Umleitungen unten).
await p.getByLabel('Betreff').fill(`Zweiter Entwurf ${tag}`);
await textfeld.fill('Noch nicht fertig.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/verwaltung\/drafts\/\d+$/);
const zweiterNr = p.url().match(/drafts\/(\d+)$/)[1];

// ---------------------------------------------------------------- Entwurf nur unter Entwürfe
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: betreff }).waitFor();
await nav(p, 'Versände');
await h1(p, 'Versände');
await p.getByText('Noch nichts verschickt.').waitFor();
assert.equal(await p.getByText(betreff).count(), 0, 'Entwurf steht unter Versände');

// Alter Link auf einen Entwurf führt zu den Entwürfen.
await p.goto(`${BASE}/verwaltung/versaende/${entwurfNr}`);
await p.waitForURL(new RegExp(`/verwaltung/drafts/${entwurfNr}$`));
await h1(p, betreff);
// Falsche Liste: Entwurf unter /campaigns/<id> geht zu /drafts/<id>.
await p.goto(`${BASE}/verwaltung/campaigns/${zweiterNr}`);
await p.waitForURL(new RegExp(`/verwaltung/drafts/${zweiterNr}$`));

// ---------------------------------------------------------------- Test-Mail und Freigabe, danach unter Versände
// Wie die Person: über die Liste in den Entwurf, damit der Verlauf stimmt (Liste → Entwurf).
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: new RegExp(betreff) }).first().click();
await p.waitForURL(new RegExp(`/verwaltung/drafts/${entwurfNr}$`));
await h1(p, betreff);
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(`Test-Mail an ${REDAKTION} verschickt.`).waitFor();
const code = (await mail(REDAKTION, betreff)).match(/\b(\d{6})\b/)?.[1];
assert.ok(code, 'kein Code in der Test-Mail');
await p.getByLabel('Code aus der Test-Mail').fill(code);
await p.getByRole('button', { name: /Freigeben und versenden|freigeben und versenden/ }).click();
// Die Person landet bei den Versänden und sieht den Fortschritt.
await p.waitForURL(new RegExp(`/verwaltung/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
await p.getByText(/Freigegeben\. \d+ Mails? werden? nach und nach verschickt\./).waitFor();
await p.getByRole('link', { name: 'Alle Versände' }).waitFor();
// Ein Schritt zurück führt zur Liste, nicht auf den Entwurf, der gleich wieder zum Versand weiterleitet.
await p.goBack();
await p.waitForURL(/\/verwaltung\/drafts$/);
await h1(p, 'Entwürfe');
await p.goForward();
await p.waitForURL(new RegExp(`/verwaltung/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
// Der Zustand steht nur einmal unter dem Titel (nicht „freigegeben, … · freigegeben …“).
assert.doesNotMatch(await p.getByRole('heading', { level: 1 }).locator('xpath=following-sibling::p[1]').innerText(), /freigegeben.*freigegeben/);
assert.doesNotMatch(await p.getByRole('heading', { level: 1 }).locator('xpath=following-sibling::p[1]').innerText(), /fertig.*fertig/, '„fertig“ steht doppelt unter dem Titel');
await p.getByRole('button', { name: /Anhalten|Fortsetzen/ }).or(p.getByText('fertig verschickt')).first().waitFor();
// Rechner: Vorschau neben dem Bericht.
{
  const v = await p.getByRole('region', { name: 'Vorschau' }).boundingBox();
  const b = await p.getByRole('region', { name: 'Fortschritt' }).boundingBox();
  assert.ok(v.x >= b.x + b.width - 1, 'Vorschau steht beim Versand nicht neben dem Bericht');
}
// Handy: Umschalter Bericht/Vorschau.
await p.setViewportSize(HANDY);
await umschalter(p, 'Bericht').waitFor();
await umschalter(p, 'Vorschau').click();
await p.getByRole('region', { name: 'Vorschau' }).waitFor();
assert.ok((await p.getByRole('region', { name: 'Vorschau' }).boundingBox()).y < HANDY.height - 100, 'Vorschau beim Versand nicht mit einem Tipp erreichbar');
await p.setViewportSize(RECHNER);

// ---------------------------------------------------------------- Freigegeben: nur noch unter Versände
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: `Zweiter Entwurf ${tag}` }).waitFor();
assert.equal(await p.getByRole('link', { name: betreff, exact: true }).count(), 0, 'Freigegebener Entwurf steht noch unter Entwürfe');
await nav(p, 'Versände');
await h1(p, 'Versände');
const zeile = p.getByRole('link', { name: new RegExp(betreff) });
await zeile.waitFor();
const zeilenText = await zeile.innerText();
assert.match(zeilenText, /1 Empfänger/, zeilenText);
assert.match(zeilenText, /zugestellt/, zeilenText);
assert.match(zeilenText, /gescheitert/, zeilenText);
assert.equal(await p.getByRole('link', { name: `Zweiter Entwurf ${tag}` }).count(), 0, 'Entwurf steht unter Versände');
assert.equal(await p.getByRole('link', { name: 'Neuer Entwurf' }).count(), 0, 'Knopf „Neuer Entwurf“ steht unter Versände');
// Die Übersicht verweist auf den neuen Pfad, nicht auf den alten.
await nav(p, 'Übersicht');
assert.equal(await p.getByRole('link', { name: 'Bericht ansehen' }).getAttribute('href'), `/verwaltung/campaigns/${entwurfNr}`);
await nav(p, 'Versände');
await zeile.click();
await p.waitForURL(new RegExp(`/verwaltung/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();

// Alte Links: /versaende/<id> geht für den freigegebenen Versand zum Bericht, /versaende zur Liste.
await p.goto(`${BASE}/verwaltung/versaende/${entwurfNr}`);
await p.waitForURL(new RegExp(`/verwaltung/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
await p.goto(`${BASE}/verwaltung/versaende`);
await p.waitForURL(/\/verwaltung\/campaigns$/);
await h1(p, 'Versände');
// Ein freigegebener Versand unter /drafts/<id> führt zum Bericht.
await p.goto(`${BASE}/verwaltung/drafts/${entwurfNr}`);
await p.waitForURL(new RegExp(`/verwaltung/campaigns/${entwurfNr}$`));

assert.deepEqual(fehler, [], `Konsolenfehler: ${fehler.join(' | ')}`);
await browser.close();
console.log('Entwürfe und Versände: grün.');
