// Browser-E2E: Seite je Person (Superadmin) – Zugang geben, Gruppen, verschieben, entfernen, letzter Kunde sperrt,
// dazu laden/Fehler/nicht gefunden/ohne Recht. Aufruf über scripts/e2e.sh (eigene Instanz; setzt BASE, MAILPIT_API,
// SMTP_ADDR, VERWALTER_LINK, EINLADUNG). Mit PERSONEN_BILDER=<Ordner> entstehen dabei die Bilder (390 px und Rechner,
// hell und dunkel). Nur Adressen unter example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, VERWALTER_LINK, PERSONEN_BILDER: BILDER } = process.env;
assert.ok(BASE && API && SMTP_ADDR && VERWALTER_LINK, 'Umgebung unvollständig');
const RECHNER = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };
const MIA = 'mia.muster@example.test';
if (BILDER) mkdirSync(BILDER, { recursive: true });

const browser = await chromium.launch();
const rueckfrage = mailJa(browser);
const { mail } = postfach(API);
const fehler = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: RECHNER });
const p = await ctx.newPage();
// 4xx/500 werden in den Fehlerfällen absichtlich erzeugt.
p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && fehler.push(m.text()));
p.on('pageerror', (e) => fehler.push(String(e)));

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const karte = (kunde) => p.getByRole('listitem', { name: kunde, exact: true });
const meldung = (text) => p.getByText(text, { exact: true }).waitFor();
const knopf = (name) => p.getByRole('button', { name, exact: true });

/** Aktueller Zustand in vier Fassungen; prüft dabei, dass am Handy nichts quer läuft. */
async function bilder(name) {
  for (const [geraet, vp] of [['rechner', RECHNER], ['handy', HANDY]]) {
    await p.setViewportSize(vp);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} läuft auf ${geraet} quer`);
    if (!BILDER) continue;
    for (const modus of ['hell', 'dunkel']) {
      await p.emulateMedia({ colorScheme: modus === 'dunkel' ? 'dark' : 'light' });
      const offen = (await dialog().count()) > 0;
      await p.waitForTimeout(400); // Farbübergänge (Dialog) zu Ende
      await foto(p, `${BILDER}/${name}-${geraet}-${modus}.png`, { voll: !offen, handy: geraet === 'handy' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(RECHNER);
}

await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);

// ---------------------------------------------------------------- Aus der Benutzerliste auf die Seite, ein Kunde
await p.goto(`${BASE}/verwaltung/personen`);
await h1('Personen & Rechte');
await p.getByRole('link', { name: 'Kunden von Mia Muster' }).first().waitFor();
await bilder('benutzerliste');
await p.getByRole('link', { name: 'Kunden von Mia Muster' }).first().click();
await h1('Mia Muster');
const adresse = new URL(p.url()).pathname;
await karte('Standard').getByText('hat Zugang').waitFor();
assert.equal(await knopf('Von Standard verschieben').count(), 0, 'Verschieben ohne zweiten Kunden');
await bilder('person-ein-kunde');

// Zwei weitere Kunden; der erste davon bekommt einen eigenen Mailserver, dann fragt „Zugang geben“ vor der Mail.
await post('mandanten', { name: 'Beispielverein Nord' });
await post('mandanten', { name: 'Beispielwerkstatt Süd' });
const kundeId = async (name) => (await get(adresse.replace('/verwaltung/personen/person/', 'personen/'))).kunden.find((k) => k.name === name).id;
const [host, port] = SMTP_ADDR.split(':');
await post(
  'mailserver',
  { bezeichnung: 'Nord', host, port: Number(port), tls: 'none', absender_name: 'Beispielverein Nord', absender_adresse: 'post@example.test', standard: true },
  { 'X-Mandant': String(await kundeId('Beispielverein Nord')) },
);
await p.reload();
await h1('Mia Muster');
await karte('Beispielverein Nord').getByText('kein Zugang').waitFor();
await bilder('person');

// ---------------------------------------------------------------- Gruppen
await karte('Standard').getByLabel('Adresspflege').check();
await knopf('Gruppen bei Standard speichern').click();
await meldung('Gruppen bei Standard gespeichert.');
await p.reload();
await h1('Mia Muster');
assert.ok(await karte('Standard').getByLabel('Adresspflege').isChecked(), 'Gruppe nach Neuladen weg');

// ---------------------------------------------------------------- Zugang geben, mit Rückfrage vor der Mail
await knopf('Zugang bei Beispielverein Nord geben').click();
await dialog().getByLabel('Adresspflege').check();
await bilder('dialog-zugang-geben');
rueckfrage.zeigen = true;
await dialog().getByRole('button', { name: 'Zugang geben' }).click();
await knopf('Speichern und E-Mail senden').waitFor();
await bilder('mail-rueckfrage');
await knopf('Speichern und E-Mail senden').click();
await meldung('Mia Muster hat jetzt Zugang bei Beispielverein Nord. Eine E-Mail sagt Bescheid.');
rueckfrage.zeigen = false;
await karte('Beispielverein Nord').getByText('hat Zugang').waitFor();
assert.match(await mail(MIA, 'Beispielverein Nord'), /Beispielverein Nord/);
await bilder('zugang-gegeben');

// ---------------------------------------------------------------- Verschieben
await knopf('Von Standard verschieben').click();
await dialog().getByLabel('Neuer Kunde').selectOption({ label: 'Beispielwerkstatt Süd' });
await bilder('dialog-verschieben');
await dialog().getByRole('button', { name: 'Verschieben' }).click();
await meldung('Mia Muster ist von Standard zu Beispielwerkstatt Süd verschoben. Es ging keine E-Mail raus.');
await karte('Standard').getByText('kein Zugang').waitFor();
await karte('Beispielwerkstatt Süd').getByText('hat Zugang').waitFor();
await bilder('verschoben');

// ---------------------------------------------------------------- Entfernen, dann der letzte Kunde
await knopf('Bei Beispielwerkstatt Süd entfernen').click();
await dialog().getByText('Bei Beispielwerkstatt Süd entfernen?').waitFor();
await bilder('entfernen-rueckfrage');
await dialog().getByRole('button', { name: 'Entfernen' }).click();
await meldung('Mia Muster hat keinen Zugang mehr bei Beispielwerkstatt Süd.');
await knopf('Bei Beispielverein Nord entfernen').click();
await dialog().getByText('Zugang von Mia Muster sperren?').waitFor();
await bilder('letzter-kunde-rueckfrage');
await dialog().getByRole('button', { name: 'Zugang sperren' }).click();
await p.getByText('Der Zugang ist gesperrt: Mia Muster kann sich nicht anmelden.').waitFor();
await p.getByText('gesperrt', { exact: true }).waitFor();
await bilder('gesperrt');
await knopf('Entsperren').click();
await meldung('Mia Muster ist entsperrt.');
await karte('Beispielverein Nord').getByText('hat Zugang').waitFor();

// Das Protokoll nennt die Änderungen in Worten.
await p.goto(`${BASE}/verwaltung/personen/protokoll`);
await p.getByText('Benutzer von diesem Kunden entfernt').first().waitFor();

// ---------------------------------------------------------------- Die eigene Seite: letzter Kunde bleibt
const ich = (await get('sitzung')).benutzer.id;
await p.goto(`${BASE}/verwaltung/personen/person/${ich}`);
await h1('Clara Chef');
await p.getByText('Du', { exact: true }).waitFor();
await bilder('eigene-seite');

// ---------------------------------------------------------------- Laden, Fehler, nicht gefunden, ohne Recht
const api = (url) => url.pathname.includes('/api/personen/');
let loslassen;
const gehalten = new Promise((r) => (loslassen = r));
await p.route(api, async (route) => {
  await gehalten;
  await route.fulfill({ status: 500, json: {} });
});
await p.goto(BASE + adresse);
await p.getByTestId('platzhalter').waitFor();
await bilder('laden');
loslassen();
await knopf('Erneut versuchen').waitFor();
await bilder('fehler');
await p.unroute(api);
await knopf('Erneut versuchen').click();
await h1('Mia Muster');
await p.goto(`${BASE}/verwaltung/personen/person/999999`);
await meldung('Diese Person gibt es nicht.');
await bilder('nicht-gefunden');
const sitzung = (url) => url.pathname.endsWith('/api/sitzung');
await p.route(sitzung, async (route) => {
  const antwort = await route.fetch();
  await route.fulfill({ response: antwort, json: { ...(await antwort.json()), superadmin: false } });
});
await p.goto(BASE + adresse);
await h1('Nicht freigegeben');
await bilder('ohne-recht');
await p.goto(`${BASE}/verwaltung/personen`);
await h1('Personen & Rechte');
assert.equal(await p.getByRole('link', { name: /^Kunden von/ }).count(), 0, '„Kunden“ ohne Recht');
await p.unroute(sitzung);

assert.deepEqual(fehler, [], `Konsolenfehler: ${fehler.join(' | ')}`);
await browser.close();
console.log('Personen: grün.');
