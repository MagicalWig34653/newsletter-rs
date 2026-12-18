// Browser-E2E: Seite „Tags“, Filter und Empfänger-Ansichten, Vormerkung über die Mail-Links, leer/Fehler/ohne Recht.
// Aufruf über scripts/e2e.sh (eigene Instanz mit Website-Schlüssel; setzt BASE, MAILPIT_API, VERWALTER_LINK,
// WEBSITE_KEY, TURNSTILE_PORT). Mit TAGS_BILDER=<Ordner> entstehen dabei die Bilder (390 px und Rechner, hell und dunkel).
// Nur Adressen unter example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';
import { mkdirSync } from 'node:fs';
import { foto, link, mailJa, passkeyEinrichten, postfach } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, WEBSITE_KEY, TURNSTILE_PORT, TAGS_BILDER: BILDER } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && WEBSITE_KEY && TURNSTILE_PORT, 'Umgebung unvollständig');
const RECHNER = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };
const lauf = Date.now().toString(36);
const LESER = `tags-leser-${lauf}@example.test`;
if (BILDER) mkdirSync(BILDER, { recursive: true });

// Turnstile-Attrappe: jede Antwort „gut“ besteht.
const turnstile = createServer((_, res) => {
  res.setHeader('Content-Type', 'application/json');
  res.end('{"success":true}');
});
await new Promise((r) => turnstile.listen(Number(TURNSTILE_PORT), '127.0.0.1', r));

const browser = await chromium.launch();
mailJa(browser);
const { mail } = postfach(API);
const fehler = [];
async function neueSeite() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: RECHNER });
  const p = await ctx.newPage();
  // 4xx/500 werden in den Fehlerfällen absichtlich erzeugt.
  p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && fehler.push(m.text()));
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = (p) => p.getByRole('dialog');
async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

/** Aktueller Zustand in vier Fassungen; prüft dabei, dass am Handy nichts quer läuft. */
async function bilder(p, name) {
  for (const [geraet, vp] of [['rechner', RECHNER], ['handy', HANDY]]) {
    await p.setViewportSize(vp);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} läuft auf ${geraet} quer`);
    if (!BILDER) continue;
    for (const modus of ['hell', 'dunkel']) {
      await p.emulateMedia({ colorScheme: modus === 'dunkel' ? 'dark' : 'light' });
      const offen = await dialog(p).isVisible();
      await p.waitForTimeout(400); // Farbübergänge (Dialog) zu Ende
      await foto(p, `${BILDER}/${name}-${geraet}-${modus}.png`, { voll: !offen, handy: geraet === 'handy' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(RECHNER);
}

/** Signierte Vormerkung, wie sie die PHP-Bibliothek der Website schickt. */
async function vormerken(tag, email, leser_ip = '198.51.100.7') {
  const body = JSON.stringify({
    email, einwilligung: true, tag, einwilligung_version: 'Stand Dezember 2026',
    einwilligung_text: 'Ich möchte per E-Mail an diese Termine erinnert werden.', quelle: 'website', leser_ip, turnstile: 'gut',
  });
  const zeit = Math.floor(Date.now() / 1000);
  const signatur = 'v1=' + createHmac('sha256', WEBSITE_KEY).update(`v1\n${zeit}\n`).update(body).digest('hex');
  const r = await fetch(`${BASE}/api/website/interesse`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Newsletter-Zeit': String(zeit), 'X-Newsletter-Signatur': signatur },
    body,
  });
  assert.equal(r.status, 200, `Vormerkung: ${r.status} ${await r.text()}`);
}

const p = await neueSeite();
await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');

// ---------------------------------------------------------------- Leiste, Laden, Fehler, leer
const leiste = p.getByRole('navigation', { name: 'Hauptnavigation' });
const punkte = (await leiste.getByRole('link').allInnerTexts()).map((t) => t.trim());
assert.equal(punkte.indexOf('Tags'), punkte.indexOf('Empfänger') + 1, `„Tags“ steht nicht unter „Empfänger“: ${punkte}`);

const liste = (url) => url.pathname.endsWith('/api/tags');
let loslassen;
const gehalten = new Promise((r) => (loslassen = r));
await p.route(liste, async (route) => {
  await gehalten;
  await route.fulfill({ status: 500, json: {} });
});
await nav(p, 'Tags');
await h1(p, 'Tags');
await p.getByTestId('platzhalter').waitFor();
await bilder(p, 'tags-laden');
loslassen();
const meldung = p.getByRole('alert').filter({ hasText: 'Die Tags konnten nicht geladen werden.' });
await meldung.waitFor();
assert.doesNotMatch(await meldung.innerText(), /nicht geklappt/, 'Fehler doppelt gesagt');
await bilder(p, 'tags-fehler');
await p.unroute(liste);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch keine Tags.').waitFor();
await p.getByText('Legen Sie einen an, zum Beispiel „Kartenverkauf“.').waitFor();
assert.equal(await p.getByRole('button', { name: 'Neuer Tag' }).count(), 1, 'Knopf „Neuer Tag“ nicht genau einmal');
await bilder(p, 'tags-leer');

// ---------------------------------------------------------------- Anlegen, doppelter Name
async function anlegen(name) {
  await p.getByRole('button', { name: 'Neuer Tag' }).click();
  await dialog(p).getByLabel('Name').fill(name);
  await dialog(p).getByRole('button', { name: 'Anlegen' }).click();
}
for (const name of ['Kartenverkauf', 'Sommerfest', 'Adventsmarkt']) {
  await anlegen(name);
  await dialog(p).waitFor({ state: 'hidden' });
  await p.getByRole('row', { name: new RegExp(name) }).waitFor();
}
await anlegen('Kartenverkauf');
await dialog(p).getByText('Diesen Tag gibt es schon.').waitFor();
await bilder(p, 'tag-doppelt');
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();
const zeile = (name) => p.getByRole('row', { name: new RegExp(name) });
assert.match(await zeile('Kartenverkauf').innerText(), /0 Personen/);

// ---------------------------------------------------------------- Bearbeiten: Kennung zum Kopieren, Mail-Text
await p.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
await zeile('Kartenverkauf').getByRole('button', { name: /bearbeiten/i }).click();
const fuerWebsite = dialog(p).getByLabel('Für die Website');
assert.equal(await fuerWebsite.inputValue(), 'kartenverkauf');
assert.equal(await fuerWebsite.getAttribute('readonly'), '');
await dialog(p).getByRole('button', { name: 'Kopieren' }).click();
await dialog(p).getByRole('button', { name: 'Kopiert' }).waitFor();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), 'kartenverkauf');
assert.doesNotMatch(await dialog(p).innerText(), /Token|Slug|Kennung/);
await bilder(p, 'tag-bearbeiten');
await dialog(p).getByLabel('Betreff der Bestätigungs-Mail').fill('Bitte bestätigen: {{tag}} bei {{kunde}}');
await dialog(p).getByRole('button', { name: 'Speichern' }).click();
await dialog(p).waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- Vormerken, Mail-Link: bestätigen
await vormerken('kartenverkauf', LESER);
const text = await mail(LESER, 'Bitte bestätigen: Kartenverkauf');
const jaLink = link(text, '/vormerkung/bestaetigen');
const neinLink = link(text, '/vormerkung/abmelden');
const leser = await neueSeite();
await leser.goto(jaLink);
await h1(leser, 'Eintrag bestätigen');
await leser.getByText('Kartenverkauf', { exact: true }).waitFor();
await bilder(leser, 'link-bestaetigen');
assert.equal(await leser.locator('input, textarea, select').count(), 0, 'Auf der Link-Seite steht ein Formularfeld');
await leser.getByRole('button', { name: 'Bestätigen' }).click();
await h1(leser, 'Ihr Eintrag ist bestätigt.');
await bilder(leser, 'link-bestaetigt');

// ---------------------------------------------------------------- Zahl und gefilterte Liste
await nav(p, 'Übersicht');
await nav(p, 'Tags');
await zeile('Kartenverkauf').getByRole('link', { name: '1 Person' }).click();
await h1(p, 'Empfänger');
assert.match(new URL(p.url()).search, /tag=\d+/);
const filter = p.getByLabel('Tag', { exact: true });
assert.equal(await filter.locator('option:checked').innerText(), 'Kartenverkauf');
const empfZeile = p.getByRole('row', { name: new RegExp(LESER) });
await empfZeile.waitFor();
assert.match(await empfZeile.innerText(), /kein newsletter/);
assert.match(await empfZeile.innerText(), /Kartenverkauf/);
await bilder(p, 'empfaenger-tag');
// Am Handy: Tag-Marke auf der Karte.
await p.setViewportSize(HANDY);
await p.getByRole('listitem').filter({ hasText: LESER }).getByText('Kartenverkauf').waitFor();
await p.setViewportSize(RECHNER);
// Der Export folgt dem Filter; der Statusfilter kennt „kein newsletter“.
const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Als Tabelle herunterladen' }).click()]);
assert.match(download.url(), /tag=\d+/);
await p.getByLabel('Status').selectOption({ label: 'Kein Newsletter' });
await p.getByText('1 Empfänger').waitFor();
await p.getByLabel('Status').selectOption({ label: 'Alle' });
await filter.selectOption({ label: 'Adventsmarkt' });
await p.getByText('Niemand hat diesen Tag.').waitFor();
await bilder(p, 'empfaenger-tag-leer');
await p.getByRole('button', { name: 'Suche und Filter zurücksetzen' }).click();
assert.equal(await filter.locator('option:checked').innerText(), 'Alle');

// ---------------------------------------------------------------- Empfänger einzeln
await p.getByRole('link', { name: LESER }).first().click();
await h1(p, LESER);
const tags = p.getByRole('region', { name: 'Tags' });
const vormerkungen = p.getByRole('region', { name: 'Vormerkungen' });
await tags.getByText('Kartenverkauf', { exact: true }).waitFor();
await vormerkungen.getByText(/bestätigt am/).waitFor();
await vormerkungen.getByText(/Stand Dezember 2026/).waitFor();
await vormerkungen.getByText(/Ich möchte per E-Mail an diese Termine erinnert werden./).waitFor();
assert.equal(await p.getByRole('button', { name: 'Adresse ändern' }).count(), 0);
assert.equal(await p.getByRole('button', { name: 'Empfänger abmelden' }).count(), 0);
await tags.getByLabel('Tag hinzufügen').selectOption({ label: 'Sommerfest' });
await tags.getByText('„Sommerfest“ wurde von Hand gesetzt, ohne eigene Bestätigung.').waitFor();
await bilder(p, 'einzeln');
await tags.getByRole('button', { name: 'Tag „Sommerfest“ entfernen' }).click();
await tags.getByText('Sommerfest', { exact: true }).filter({ hasNot: p.locator('option') }).first().waitFor({ state: 'hidden' });
assert.equal(await tags.getByRole('button', { name: /Sommerfest/ }).count(), 0);

// Laden die wählbaren Tags nicht, bietet die Karte „Erneut versuchen“ an.
await p.route(liste, (route) => route.fulfill({ status: 500, json: {} }));
await p.reload();
await h1(p, LESER);
// Die Marken stehen noch da: die Meldung meint nur die Auswahl zum Hinzufügen.
const auswahlFehlt = tags.getByRole('alert').filter({ hasText: 'Die Tags zum Hinzufügen konnten nicht geladen werden.' });
await auswahlFehlt.waitFor();
assert.doesNotMatch(await auswahlFehlt.innerText(), /nicht geklappt/, 'Fehler doppelt gesagt');
await bilder(p, 'einzeln-fehler');
await p.unroute(liste);
await tags.getByRole('button', { name: 'Erneut versuchen' }).click();
await tags.getByLabel('Tag hinzufügen').waitFor();
assert.equal(await tags.getByRole('alert').count(), 0);
await p.route(liste, (route) => route.fulfill({ status: 500, json: {} }));
await p.goto(`${BASE}/verwaltung/empfaenger`);
await meldung.waitFor();
assert.doesNotMatch(await meldung.innerText(), /nicht geklappt/, 'Fehler doppelt gesagt');
await p.unroute(liste);
// Ein alter Link auf einen gelöschten Tag zeigt wieder alle.
await p.goto(`${BASE}/verwaltung/empfaenger?tag=999999`);
await h1(p, 'Empfänger');
await p.getByRole('row', { name: new RegExp(LESER) }).waitFor();
assert.equal(await p.getByLabel('Tag', { exact: true }).locator('option:checked').innerText(), 'Alle');
assert.equal(new URL(p.url()).search, '');
await p.getByRole('link', { name: LESER }).first().click();
await h1(p, LESER);

// Ohne Änderungsrechte: dieselben Seiten nur zum Ansehen (der Server prüft die Rechte selbst).
const sitzung = (url) => url.pathname.endsWith('/api/sitzung');
await p.route(sitzung, async (route) => {
  const antwort = await route.fetch();
  const s = await antwort.json();
  s.rechte = ['kontakte.lesen'];
  if (s.benutzer?.superadmin !== undefined) s.benutzer.superadmin = false;
  if (s.superadmin !== undefined) s.superadmin = false;
  await route.fulfill({ response: antwort, json: s });
});
await p.reload();
await h1(p, LESER);
await tags.getByText('Sie dürfen Tags ansehen, aber nicht ändern.').waitFor();
assert.equal(await tags.getByRole('button').count(), 0);
assert.equal(await tags.getByRole('combobox').count(), 0);
await bilder(p, 'einzeln-ohne-recht');
await nav(p, 'Tags');
await p.getByText('Sie dürfen Tags ansehen, aber nicht ändern.').waitFor();
await zeile('Kartenverkauf').waitFor();
assert.equal(await p.getByRole('button', { name: /Neuer Tag|bearbeiten/i }).count(), 0);
await bilder(p, 'tags-ohne-recht');
await p.unroute(sitzung);
await p.reload();

// ---------------------------------------------------------------- Mail-Link: austragen, ungültige Links
await leser.goto(neinLink);
await h1(leser, 'Austragen');
await leser.getByText('Kartenverkauf', { exact: true }).waitFor();
await bilder(leser, 'link-austragen');
await leser.getByRole('button', { name: 'Austragen' }).click();
await h1(leser, 'Sie sind ausgetragen.');
await bilder(leser, 'link-ausgetragen');
await leser.goto(`${BASE}/vormerkung/bestaetigen?token=falsch`);
await h1(leser, 'Dieser Link ist nicht mehr gültig.');
await leser.getByText('Bitte tragen Sie sich auf der Website noch einmal ein.').waitFor();
await bilder(leser, 'link-ungueltig');
await leser.goto(`${BASE}/vormerkung/abmelden?token=falsch`);
await h1(leser, 'Dieser Link ist nicht mehr gültig.');
await leser.getByText('Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.').waitFor();
assert.equal(await leser.locator('input, a[href*="/anmelden"]').count(), 0);
await bilder(leser, 'link-austragen-ungueltig');

// Störung auf der Link-Seite: ein Satz, kein Weg zur Newsletter-Anmeldung.
await leser.route('**/api/interesse/**', (route) => route.fulfill({ status: 500, json: {} }));
await leser.goto(jaLink);
await h1(leser, 'Das hat leider nicht geklappt');
assert.equal(await leser.locator('a[href*="/anmelden"]').count(), 0);
await bilder(leser, 'link-stoerung');
await leser.unroute('**/api/interesse/**');

// ---------------------------------------------------------------- Liste mit Vorgemerkten: Einzahl und Mehrzahl
for (const [tag, name, email] of [
  ['kartenverkauf', 'Kartenverkauf', 'tags-anna@example.test'],
  ['kartenverkauf', 'Kartenverkauf', 'tags-ben@example.test'],
  ['kartenverkauf', 'Kartenverkauf', 'tags-cem@example.test'],
  ['sommerfest', 'Sommerfest', 'tags-dana@example.test'],
]) {
  await vormerken(tag, email);
  const betreff = tag === 'kartenverkauf' ? 'Bitte bestätigen: Kartenverkauf' : `Bitte bestätigen: ${name}`;
  await leser.goto(link(await mail(email, betreff), '/vormerkung/bestaetigen'));
  await leser.getByRole('button', { name: 'Bestätigen' }).click();
  await h1(leser, 'Ihr Eintrag ist bestätigt.');
}
await nav(p, 'Übersicht');
await nav(p, 'Tags');
await zeile('Kartenverkauf').getByRole('link', { name: '3 Personen' }).waitFor();
await zeile('Sommerfest').getByRole('link', { name: '1 Person' }).waitFor();
await bilder(p, 'tags-liste');

// ---------------------------------------------------------------- Bestätigungs-Mail abschalten (Karte 07198739)

/** Nur der Ausschnitt (Abschnitt oder Dialog), in vier Fassungen, groß genug zum Lesen. */
async function ausschnitt(seite, ziel, name) {
  for (const [geraet, vp] of [['rechner', { width: 1280, height: 1100 }], ['handy', { width: 390, height: 1100 }]]) {
    await seite.setViewportSize(vp);
    assert.ok(await seite.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} läuft auf ${geraet} quer`);
    if (!BILDER) continue;
    for (const modus of ['hell', 'dunkel']) {
      await seite.emulateMedia({ colorScheme: modus === 'dunkel' ? 'dark' : 'light' });
      await seite.waitForTimeout(400);
      await ziel.screenshot({ path: `${BILDER}/${name}-${geraet}-${modus}.png` });
    }
  }
  await seite.emulateMedia({ colorScheme: 'light' });
  await seite.setViewportSize(RECHNER);
}

// Je Tag: Vorgabe an, mit der Tastatur aus, bleibt nach dem Neuladen.
const schalter = (ort) => ort.getByRole('switch', { name: 'Bestätigungs-Mail' });
await zeile('Adventsmarkt').getByRole('button', { name: /bearbeiten/i }).click();
assert.equal(await schalter(dialog(p)).getAttribute('aria-checked'), 'true');
await dialog(p).getByLabel('Betreff der Bestätigungs-Mail').waitFor();
await ausschnitt(p, dialog(p), 'mail-tag-an');
await schalter(dialog(p)).focus();
await p.keyboard.press('Space');
assert.equal(await schalter(dialog(p)).getAttribute('aria-checked'), 'false');
await dialog(p).getByText(/Es geht keine Mail raus, also auch kein Link zum Austragen/).waitFor();
assert.equal(await dialog(p).getByLabel('Betreff der Bestätigungs-Mail').count(), 0);
assert.match(await schalter(dialog(p)).getAttribute('aria-describedby'), /tag-mail-hinweis/);
await ausschnitt(p, dialog(p), 'mail-tag-aus');
await dialog(p).getByRole('button', { name: 'Speichern' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.reload();
await zeile('Adventsmarkt').getByText('ohne Bestätigungs-Mail').waitFor();
assert.equal(await zeile('Kartenverkauf').getByText('ohne Bestätigungs-Mail').count(), 0);
await ausschnitt(p, p.locator('main'), 'mail-tag-liste');
await zeile('Adventsmarkt').getByRole('button', { name: /bearbeiten/i }).click();
assert.equal(await schalter(dialog(p)).getAttribute('aria-checked'), 'false');
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();

// Ohne Mail: sofort eingetragen, in der Ansicht der Person als solches benannt.
const sofort = `tags-sofort-${lauf}@example.test`;
await vormerken('adventsmarkt', sofort, '198.51.100.8');
await zeile('Adventsmarkt').getByRole('link', { name: '0 Personen' }).waitFor();
await p.reload();
await zeile('Adventsmarkt').getByRole('link', { name: '1 Person' }).click();
await p.getByRole('link', { name: sofort }).first().click();
await h1(p, sofort);
await vormerkungen.getByText('ohne Bestätigungs-Mail eingetragen', { exact: false }).waitFor();
await ausschnitt(p, vormerkungen, 'mail-nachweis-tag');

// Anmeldeformular: Einstellungen, Vorgabe an, mit der Tastatur aus.
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
const form = p.getByRole('region', { name: 'Anmeldeseite ändern' });
assert.equal(await schalter(form).getAttribute('aria-checked'), 'true');
await ausschnitt(p, form, 'mail-newsletter-an');
await schalter(form).focus();
await p.keyboard.press('Space');
await form.getByText(/Wer sich anmeldet, ist sofort angemeldet/).waitFor();
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText('Gespeichert.').waitFor();
await p.reload();
await h1(p, 'Einstellungen');
assert.equal(await schalter(form).getAttribute('aria-checked'), 'false');
await ausschnitt(p, form, 'mail-newsletter-aus');

// Die Anmeldeseite sagt, dass nichts zu bestätigen ist, und es kommt keine Mail.
const gast = await neueSeite();
await gast.goto(`${BASE}/anmelden`);
const direkt = `tags-direkt-${lauf}@example.test`;
await gast.getByLabel(/E-Mail-Adresse/).fill(direkt);
await gast.getByRole('checkbox').click();
await gast.locator('form button[type=submit]').click();
await h1(gast, 'Vielen Dank!');
await gast.getByText('Ihre Anmeldung ist eingegangen.', { exact: false }).waitFor();
await bilder(gast, 'mail-seite-sofort');
await gast.context().close();
await nav(p, 'Empfänger');
await p.getByRole('link', { name: direkt }).first().click();
await h1(p, direkt);
await p.getByText('Nein, ohne Bestätigungs-Mail angemeldet').waitFor();
await ausschnitt(p, p.locator('main'), 'mail-nachweis-newsletter');
const post = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${direkt}"`)}`)).json();
assert.equal(post.messages_count, 0, 'trotz „aus“ ging eine Mail raus');
await nav(p, 'Tags');
await h1(p, 'Tags');

// ---------------------------------------------------------------- Formulare: Weg anlegen, Code, Eintrag von einer fremden Website (Karte B21060E7)
const fpunkte = (await leiste.getByRole('link').allInnerTexts()).map((t) => t.trim());
assert.equal(fpunkte.indexOf('Formulare'), fpunkte.indexOf('Tags') + 1, `„Formulare“ steht nicht unter „Tags“: ${fpunkte}`);
const wege = (url) => url.pathname.endsWith('/api/ways');
await p.route(wege, (route) => route.fulfill({ status: 500, json: {} }));
await nav(p, 'Formulare');
await h1(p, 'Formulare');
await p.getByRole('alert').filter({ hasText: 'Die Formulare konnten nicht geladen werden.' }).waitFor();
await bilder(p, 'formulare-fehler');
await p.unroute(wege);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch keine Formulare.').waitFor();
assert.equal(await p.getByRole('button', { name: 'Neues Formular' }).count(), 1, 'Knopf „Neues Formular“ nicht genau einmal');
await bilder(p, 'formulare-leer');
await p.getByRole('button', { name: 'Neues Formular' }).click();
await dialog(p).getByLabel('Name').fill('Website Kartenverkauf');
await dialog(p).getByLabel('Tag').selectOption({ label: 'Kartenverkauf' });
const ts = dialog(p).getByRole('switch', { name: /Sicherheitsprüfung/ });
await ts.click();
await dialog(p).getByRole('button', { name: 'Anlegen' }).click();
await dialog(p).getByText('Für die Sicherheitsprüfung fehlt der Websiteschlüssel von Cloudflare Turnstile.').waitFor();
await bilder(p, 'formular-turnstile-fehlt');
await ts.click();
await dialog(p).getByRole('button', { name: 'Anlegen' }).click();
// Nach dem Anlegen zeigt der Dialog gleich den Code.
await dialog(p).getByText('Code für „Website Kartenverkauf“').waitFor();
const code = await dialog(p).getByLabel('Code für die Website').inputValue();
assert.match(code, new RegExp(`${BASE}/api/ways/`));
await bilder(p, 'formular-code');
await p.keyboard.press('Escape');
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText('Setzt den Tag').waitFor();
await bilder(p, 'formulare-liste');

// Eine fremde Seite (anderer Ursprung) mit eingebautem Code.
const website = createServer((_, res) => {
  res.setHeader('Content-Type', 'text/html; charset=utf-8');
  res.end(`<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Beispielpraxis</title><style>body{font-family:system-ui;max-width:36rem;margin:2rem auto;padding:0 1rem}
label{display:block;margin:.6rem 0}button{padding:.5rem 1rem}</style></head>
<body><h1>Beispielpraxis</h1><p>Kartenverkauf: Wir sagen Bescheid, sobald es losgeht.</p>${code}</body></html>`);
});
await new Promise((r) => website.listen(0, '127.0.0.1', r));
const gastSeite = await neueSeite();
await gastSeite.goto(`http://127.0.0.1:${website.address().port}/`);
const WEG_LESER = `formular-leser-${lauf}@example.test`;
await gastSeite.getByLabel('E-Mail-Adresse').fill(WEG_LESER);
await gastSeite.getByRole('checkbox').check();
await gastSeite.getByRole('button', { name: 'Eintragen' }).click();
await gastSeite.getByText('Fast geschafft: Bitte bestätigen Sie Ihre Adresse').waitFor();
await bilder(gastSeite, 'formular-website-danke');
const wegText = await mail(WEG_LESER, 'Bitte bestätigen: Kartenverkauf');
await gastSeite.goto(link(wegText, '/vormerkung/bestaetigen'));
await gastSeite.getByRole('button', { name: 'Bestätigen' }).click();
await h1(gastSeite, 'Ihr Eintrag ist bestätigt.');
await gastSeite.context().close();
website.close();
await nav(p, 'Empfänger');
await p.getByRole('link', { name: WEG_LESER }).first().waitFor();
await nav(p, 'Tags');
await h1(p, 'Tags');

// ---------------------------------------------------------------- Löschen mit Rückfrage
await zeile('Sommerfest').getByRole('button', { name: /bearbeiten/i }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).getByText('Tag „Sommerfest“ löschen?').waitFor();
await dialog(p).getByText(/Die Adressen selbst bleiben\. Die Website kann danach niemanden mehr dafür eintragen\./).waitFor();
await bilder(p, 'tag-loeschen');
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await zeile('Sommerfest').waitFor({ state: 'hidden' });

assert.deepEqual(fehler, [], `Konsolenfehler: ${fehler.join(' | ')}`);
await browser.close();
turnstile.close();
console.log('Tags: grün.');
