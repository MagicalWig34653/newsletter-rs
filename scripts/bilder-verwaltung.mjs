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
const PW = 'ein-langes-bilder-passwort';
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
const daten = await browser.newContext({ extraHTTPHeaders: { Origin: BASE } });
const rq = daten.request;
const token = new URL(VERWALTER_LINK).searchParams.get('token');
let r = await rq.post(`${BASE}/verwaltung/api/passwort`, { data: { token, passwort: PW } });
if (!r.ok()) throw new Error(`Passwort setzen: ${r.status()}`);
r = await rq.post(`${BASE}/verwaltung/api/anmelden`, { data: { email: CHEF, passwort: PW } });
const { csrf } = await r.json();
const post = async (pfad, data = {}) => {
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};

// Leser melden sich selbst an und bestätigen (eigene Absender-IP je Anmeldung wegen der Drosselung).
const leser = ['anna.beispiel', 'bernd.muster', 'carla.test', 'dirk.probe', 'erika.demo'];
for (const [i, n] of leser.entries()) {
  const email = `${n}@example.test`;
  await rq.post(`${BASE}/api/anmelden`, {
    data: { email, einwilligung: true, quelle: 'website' },
    headers: { 'X-Forwarded-For': `198.51.100.${i + 10}` },
  });
  const l = new URL(link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen'));
  await rq.post(`${BASE}/api/bestaetigen`, { data: { token: l.searchParams.get('token') }, headers: { 'X-Forwarded-For': `198.51.100.${i + 10}` } });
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
const zustand = await daten.storageState();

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
  const file = join(OUT, `${name}-${modus}${geraet === 'handy' ? '-handy' : ''}.png`);
  await p.screenshot({ path: file, fullPage: voll, animations: 'disabled' });
  fertig.push(file);
  console.log('  ' + file);
}

const h1 = (p, t) => p.locator('h1').filter({ hasText: t }).first().waitFor();

for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const aus = await kontext(modus, geraet, false);
    await aus.goto(`${BASE}/verwaltung`);
    await aus.getByRole('heading', { name: 'Anmelden' }).waitFor();
    await bild(aus, 'anmelden', modus, geraet);
    await aus.goto(`${BASE}/verwaltung/passwort?token=abgelaufen-oder-falsch`);
    await aus.getByRole('heading', { name: 'Link nicht gültig' }).waitFor();
    await bild(aus, 'passwort-link-ungueltig', modus, geraet);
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
        await p.getByLabel('Angemeldete (subscribed)').setInputFiles(join(FIXTURES, 'angemeldet.csv'));
        await p.getByRole('button', { name: 'Probelauf' }).click();
        await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
      }
      await bild(p, name, modus, geraet);
    }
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
    if (geraet === 'handy') {
      await p.getByRole('button', { name: 'Navigation öffnen' }).click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor();
      await p.waitForTimeout(300);
      await bild(p, 'navigation', modus, geraet, false);
    }
    await p.context().close();
  }
}

await browser.close();
console.log(`${fertig.length} Bilder.`);
