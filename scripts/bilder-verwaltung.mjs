// Screenshots aller Seiten der Verwalter-Oberfläche (hell/dunkel, Desktop/Handy) mit Testdaten.
// Aufruf nur über scripts/bilder-verwaltung.sh (setzt BASE, MAILPIT_API, OUT, VERWALTER_LINK).
import { chromium } from './node_modules/playwright/index.mjs';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BASE = process.env.BASE;
const API = process.env.MAILPIT_API;
const OUT = process.env.OUT;
const VERWALTER_LINK = process.env.VERWALTER_LINK;
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
mkdirSync(OUT, { recursive: true });

const DESKTOP = { width: 1440, height: 900 };
const HANDY = { width: 390, height: 844 };
const CHEF = 'chef@example.test';
const browser = await chromium.launch();

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 200; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject.includes(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`));
  if (!m) throw new Error(`kein Link ${path} in:\n${text}`);
  return m[0];
}

// ---------------------------------------------------------------- Testdaten
/** Virtueller Authenticator (CDP WebAuthn) für eine Seite, wie ein Gerät mit Fingerabdruck. */
async function authenticator(p, schluessel = [], geprueft = true) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: {
      protocol: 'ctap2',
      transport: 'internal',
      hasResidentKey: true,
      hasUserVerification: true,
      isUserVerified: geprueft,
      automaticPresenceSimulation: true,
    },
  });
  for (const credential of schluessel) await cdp.send('WebAuthn.addCredential', { authenticatorId, credential });
  return async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
}

// Erster Verwalter richtet über den Link vom Server seinen Passkey ein (wie auf dem Server).
const daten = await browser.newContext();
const ersteSeite = await daten.newPage();
const chefSchluessel = await authenticator(ersteSeite);
await ersteSeite.goto(VERWALTER_LINK);
await ersteSeite.getByLabel('Name für dieses Gerät').fill('Büro-PC');
await ersteSeite.getByRole('button', { name: 'Passkey einrichten' }).click();
await ersteSeite.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
const CHEF_PASSKEY = await chefSchluessel();
const rq = daten.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
const post = async (pfad, data = {}) => {
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};

// Leser melden sich selbst an und bestätigen (eigene Absender-IP je Anmeldung wegen der Drosselung).
const leser = ['anna.beispiel', 'bernd.muster', 'carla.test', 'dirk.probe', 'erika.demo'];
for (const [i, n] of leser.entries()) {
  const email = `${n}@example.test`;
  await rq.post(`${BASE}/api/anmelden`, {
    data: { email, einwilligung: true, quelle: 'website' },
    headers: { 'X-Forwarded-For': `198.51.100.${i + 10}`, Origin: BASE },
  });
  const l = new URL(link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen'));
  await rq.post(`${BASE}/api/bestaetigen`, { data: { token: l.searchParams.get('token') }, headers: { 'X-Forwarded-For': `198.51.100.${i + 10}`, Origin: BASE } });
}
// Mailchimp-Import (angemeldet, abgemeldet, bereinigt).
const datei = (art, name) => ({ art, name, inhalt: readFileSync(join(FIXTURES, name), 'utf8') });
await post('import', {
  dateien: [datei('angemeldet', 'angemeldet.csv'), datei('abgemeldet', 'abgemeldet.csv'), datei('bereinigt', 'bereinigt.csv')],
  zeitzone: 'Europe/Berlin',
  ausfuehren: true,
});
// Von Mitarbeitern hinzugefügt (wartet auf Bestätigung) und eine Abmeldung.
await post('empfaenger', { email: 'frank.neu@example.test' });
const liste = await (await rq.get(`${BASE}/verwaltung/api/empfaenger?suche=dirk.probe`)).json();
await post(`empfaenger/${liste.empfaenger[0].id}/abmelden`);
const anna = (await (await rq.get(`${BASE}/verwaltung/api/empfaenger?suche=anna.beispiel`)).json()).empfaenger[0].id;

// Ein verschickter Newsletter und ein Entwurf.
const v1 = await post('versaende', { betreff: 'Neuigkeiten im Dezember', text: 'Guten Tag,\n\ndie Praxis ist vom 24. bis 26. Dezember geschlossen.\n\nFreundliche Grüße\nIhre Beispielpraxis' });
await post(`versaende/${v1.id}/test`);
const code = (await mail(CHEF, 'Neuigkeiten im Dezember')).match(/\b(\d{6})\b/)[1];
await post(`versaende/${v1.id}/freigeben`, { code });
for (let i = 0; i < 300; i++) {
  const d = await (await rq.get(`${BASE}/verwaltung/api/versaende/${v1.id}`)).json();
  if (d.versand.status === 'done') break;
  await new Promise((res) => setTimeout(res, 200));
}
const v2 = await post('versaende', {
  betreff: 'Sprechzeiten ab Januar',
  text: 'Guten Tag,\n\nab dem 5. Januar gelten neue Sprechzeiten:\nMontag bis Freitag 8 bis 12 Uhr,\nDienstag und Donnerstag zusätzlich 15 bis 18 Uhr.\n\nFreundliche Grüße\nIhre Beispielpraxis',
});
// Zweiter Benutzer mit offener Einladung.
await post('benutzer', { name: 'Paula Pflege', email: 'paula.pflege@example.test', gruppen: ['Adresspflege'] });
const PAULA_LINK = link(await mail('paula.pflege@example.test', 'Zugang'), '/verwaltung/einrichten');
// Zweiter Passkey des Chefs (Sicherheitsschlüssel), damit die Konto-Seite eine Liste zeigt.
const zweitSeite = await daten.newPage();
await authenticator(zweitSeite);
await zweitSeite.goto(`${BASE}/verwaltung/konto`);
await zweitSeite.getByRole('button', { name: 'Passkey hinzufügen' }).click();
await zweitSeite.getByRole('dialog').getByLabel('Name für dieses Gerät').fill('Sicherheitsschlüssel');
await zweitSeite.getByRole('dialog').getByRole('button', { name: 'Passkey anlegen' }).click();
await zweitSeite.getByText('Passkey „Sicherheitsschlüssel“ ist angelegt.').waitFor();
await zweitSeite.close();
await ersteSeite.close();
const zustand = await daten.storageState();
// Ein Assistent meldet sich an (wie Claude beim Eintragen der Connector-URL).
const client = await (
  await fetch(`${BASE}/oauth/register`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json' },
    body: JSON.stringify({ client_name: 'Claude', redirect_uris: ['https://claude.example.test/callback'] }),
  })
).json();
const ASSISTENT_URL = `${BASE}/oauth/authorize?${new URLSearchParams({
  response_type: 'code',
  client_id: client.client_id,
  redirect_uri: 'https://claude.example.test/callback',
  code_challenge: 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM',
  code_challenge_method: 'S256',
  resource: `${BASE}/mcp`,
  state: 'bild',
})}`;

// ---------------------------------------------------------------- Bilder
const geraete = { desktop: DESKTOP, handy: HANDY };
const modi = { hell: 'light', dunkel: 'dark' };
const fertig = [];

async function kontext(modus, geraet, angemeldet) {
  const ctx = await browser.newContext({
    colorScheme: modi[modus],
    viewport: geraete[geraet],
    deviceScaleFactor: geraet === 'handy' ? 2 : 1,
    isMobile: geraet === 'handy',
    hasTouch: geraet === 'handy',
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    storageState: angemeldet ? zustand : undefined,
  });
  await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), modus);
  return ctx.newPage();
}

async function bild(p, name, modus, geraet, voll = true) {
  // Warten, bis keine Ladeanzeige mehr steht (kein networkidle: Schriften und Abfragen laufen nicht ewig).
  await p.getByText('Wird geladen …').waitFor({ state: 'detached' });
  await p.waitForTimeout(150);
  await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  // Maus aus dem Bild: sonst zeigt der zuletzt geklickte Knopf seinen Hover-Zustand (wirkt im Dunkeln grau).
  if (geraet !== 'handy') { const v = p.viewportSize(); await p.mouse.move(v.width - 2, v.height - 2); }
  const file = join(OUT, `${name}-${modus}${geraet === 'handy' ? '-handy' : ''}.png`);
  await p.screenshot({ path: file, fullPage: voll, animations: 'disabled' });
  fertig.push(file);
  console.log('  ' + file);
}

const h1 = (p, t) => p.locator('h1').filter({ hasText: t }).first().waitFor();

for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const aus = await kontext(modus, geraet, false);
    // Anmelden ohne Passwort; abgebrochene Prüfung am Gerät (Fingerabdruck nicht erkannt).
    await authenticator(aus, CHEF_PASSKEY, false);
    await aus.goto(`${BASE}/verwaltung`);
    await aus.getByRole('heading', { name: 'Anmelden' }).waitFor();
    await bild(aus, 'anmelden', modus, geraet);
    await aus.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
    await aus.getByText('Der Vorgang wurde abgebrochen').waitFor();
    await bild(aus, 'anmelden-abgebrochen', modus, geraet);
    await aus.getByRole('button', { name: 'Kein Passkey zur Hand?' }).click();
    await aus.getByRole('heading', { name: 'Kein Passkey zur Hand' }).waitFor();
    await bild(aus, 'kein-passkey', modus, geraet);
    // Ohne Adresse abgeschickt: Die Seite sagt, was fehlt.
    await aus.getByRole('button', { name: 'Link anfordern' }).click();
    await aus.getByText('Bitte Ihre E-Mail-Adresse eintragen.').waitFor();
    await bild(aus, 'link-adresse-fehlt', modus, geraet);
    // Bestätigung nach „Link anfordern“: immer dieselbe Antwort, auch für unbekannte Adressen (es geht keine Mail hinaus).
    await aus.getByLabel('E-Mail-Adresse').fill('niemand@example.test');
    await aus.getByRole('button', { name: 'Link anfordern' }).click();
    await aus.getByText('Wenn die Adresse einen Zugang hat', { exact: false }).waitFor();
    await bild(aus, 'link-angefordert', modus, geraet);
    // Einladung öffnen (das Ansehen verbraucht den Link nicht) und ungültiger Link.
    await aus.goto(PAULA_LINK);
    await aus.getByRole('heading', { name: 'Willkommen, Paula Pflege' }).waitFor();
    await bild(aus, 'einrichten', modus, geraet);
    await aus.goto(`${BASE}/verwaltung/einrichten?token=abgelaufen-oder-falsch`);
    await aus.getByRole('heading', { name: 'Link nicht gültig' }).waitFor();
    await bild(aus, 'einrichten-link-ungueltig', modus, geraet);
    // Anmeldeseite des Assistenten (OAuth), ebenfalls nur per Passkey.
    await aus.goto(ASSISTENT_URL);
    await aus.getByRole('heading', { name: 'Assistent verbinden' }).waitFor();
    await bild(aus, 'assistent-verbinden', modus, geraet);
    await aus.getByRole('button', { name: 'Mit Passkey anmelden und verbinden' }).click();
    await aus.getByText('Der Vorgang wurde abgebrochen').waitFor();
    await bild(aus, 'assistent-abgebrochen', modus, geraet);
    await aus.context().close();

    const p = await kontext(modus, geraet, true);
    const seiten = [
      ['uebersicht', '/', 'Übersicht'],
      ['empfaenger', '/empfaenger', 'Empfänger'],
      ['empfaenger-einzeln', `/empfaenger/${anna}`, 'anna.beispiel@example.test'],
      ['versaende', '/versaende', 'Versände'],
      ['versand-entwurf', `/versaende/${v2.id}`, 'Sprechzeiten ab Januar'],
      ['versand-bericht', `/versaende/${v1.id}`, 'Neuigkeiten im Dezember'],
      ['import', '/import', 'Import'],
      ['personen', '/personen', 'Personen & Rechte'],
      ['gruppen', '/personen/gruppen', 'Personen & Rechte'],
      ['protokoll', '/personen/protokoll', 'Personen & Rechte'],
      ['einstellungen', '/einstellungen', 'Einstellungen'],
      ['konto', '/konto', 'Konto'],
    ];
    for (const [name, pfad, titel] of seiten) {
      await p.goto(`${BASE}/verwaltung${pfad === '/' ? '' : pfad}`);
      await h1(p, titel);
      if (name === 'import') {
        await bild(p, 'import-leer', modus, geraet);
        await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(join(FIXTURES, 'audience_export.zip'));
        await p.getByRole('button', { name: 'Probelauf' }).click();
        await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
      }
      await bild(p, name, modus, geraet);
    }
    // Import: Laden (Antwort verzögert), Fehler (fremdes CSV im ZIP) und Erfolg nach „Import ausführen“.
    await p.goto(`${BASE}/verwaltung/import`);
    await h1(p, 'Import');
    await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(join(FIXTURES, 'audience_export_unbekannt.zip'));
    await p.route('**/verwaltung/api/import', async (r) => { await new Promise((f) => setTimeout(f, 2500)); await r.continue(); });
    await p.getByRole('button', { name: 'Probelauf' }).click();
    await p.getByRole('button', { name: 'Probelauf läuft …' }).waitFor();
    await bild(p, 'import-laden', modus, geraet);
    await p.getByText('keiner Art zuzuordnen').waitFor();
    await bild(p, 'import-fehler', modus, geraet);
    await p.unroute('**/verwaltung/api/import');
    // Je Durchlauf neue erfundene Adressen, damit der Erfolg „neu angelegt“ zeigt.
    await p.reload();
    await h1(p, 'Import');
    const neue = ['eins', 'zwei', 'drei'].map((n) => `${n}-${modus}-${geraet}@example.test,2024-07-01 12:00:00`);
    await p.getByLabel('Angemeldete (subscribed)').setInputFiles({
      name: 'subscribed_email_audience_export_0a1b2c3d4e.csv',
      mimeType: 'text/csv',
      buffer: Buffer.from(['Email Address,CONFIRM_TIME', ...neue].join('\n')),
    });
    await p.getByRole('button', { name: 'Probelauf' }).click();
    await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
    await p.getByRole('button', { name: 'Import ausführen' }).click();
    await p.getByText('Import ausgeführt und gespeichert.').waitFor();
    await bild(p, 'import-erfolg', modus, geraet);
    // Dialoge und Schublade.
    await p.goto(`${BASE}/verwaltung/empfaenger`);
    await h1(p, 'Empfänger');
    await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'empfaenger-hinzufuegen', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Darstellung ändern' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'darstellung', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.goto(`${BASE}/verwaltung/konto`);
    await h1(p, 'Konto');
    await p.getByRole('button', { name: 'Passkey hinzufügen' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'passkey-hinzufuegen', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Passkey Sicherheitsschlüssel entfernen' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'passkey-entfernen', modus, geraet, false);
    await p.keyboard.press('Escape');
    if (geraet === 'handy') {
      await p.getByRole('button', { name: 'Navigation öffnen' }).click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor();
      await p.waitForTimeout(300);
      await bild(p, 'navigation', modus, geraet, false);
    }
    await p.context().close();
  }
}

// Neue Person richtet ihren Passkey ein: Erfolg und Konto mit genau einem Passkey (nicht entfernbar).
// Je Ansicht eine eigene Einladung, weil ein Link nur einmal gilt; nach den Personen-Bildern angelegt.
const neue = {
  'hell-desktop': ['Paula Pflege', 'paula.pflege@example.test', PAULA_LINK],
  'dunkel-desktop': ['Tom Theke', 'tom.theke@example.test'],
  'hell-handy': ['Lea Labor', 'lea.labor@example.test'],
  'dunkel-handy': ['Ben Empfang', 'ben.empfang@example.test'],
};
for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    let [name, email, einladung] = neue[`${modus}-${geraet}`];
    if (!einladung) {
      await post('benutzer', { name, email, gruppen: ['Adresspflege'] });
      einladung = link(await mail(email, 'Zugang'), '/verwaltung/einrichten');
    }
    const p = await kontext(modus, geraet, false);
    await authenticator(p);
    await p.goto(einladung);
    await p.getByRole('heading', { name: `Willkommen, ${name}` }).waitFor();
    await p.getByLabel('Name für dieses Gerät').fill(geraet === 'handy' ? 'iPhone' : 'Büro-PC');
    await p.getByRole('button', { name: 'Passkey einrichten' }).click();
    await p.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
    await bild(p, 'einrichten-erfolg', modus, geraet);
    await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
    await p.locator('h1').first().waitFor();
    await p.goto(`${BASE}/verwaltung/konto`);
    await h1(p, 'Konto');
    await p.getByText('Ihr einziger Passkey lässt sich nicht entfernen', { exact: false }).waitFor();
    await bild(p, 'konto-einzeln', modus, geraet);
    await p.context().close();
  }
}

await browser.close();
console.log(`${fertig.length} Bilder.`);
