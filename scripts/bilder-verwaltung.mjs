// Screenshots aller Seiten und der wichtigen Zustände der Verwalter-Oberfläche (hell/dunkel, Desktop/Handy)
// mit Testdaten. Aufruf nur über scripts/bilder-verwaltung.sh (setzt BASE, MAILPIT_API, OUT, VERWALTER_LINK).
// Mailpit lehnt Adressen unter alt.example.test ab (wie ein echter Mailserver), damit der Bericht Fehlschläge zeigt.
// Die Stundengrenze (NEWSLETTER_SEND_PER_HOUR=12, nach 8 Mails des ersten Versands) hält einen zweiten Versand mitten im Lauf an („läuft“).
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const BASE = process.env.BASE;
const API = process.env.MAILPIT_API;
const OUT = process.env.OUT;
const ZIPS = process.env.ZIPS;
const VERWALTER_LINK = process.env.VERWALTER_LINK;
const DB_CONTAINER = process.env.DB_CONTAINER;
const sql = (befehl) => execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', '-ptestpw', 'bilder', '-e', befehl]);
/** Die erneute Bestätigung gilt 5 Minuten: für Testdaten wieder auffrischen, für das Bild davon altern lassen. */
const bestaetigungFrisch = () => sql('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
const bestaetigungAlt = () => sql('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3) - INTERVAL 10 MINUTE');
const IPHONE =
  'Mozilla/5.0 (iPhone; CPU iPhone OS 18_0 like Mac OS X) AppleWebKit/605.1.15 (KHTML, like Gecko) Version/18.0 Mobile/15E148 Safari/604.1';
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
mkdirSync(OUT, { recursive: true });

const DESKTOP = { width: 1440, height: 900 };
const HANDY = { width: 390, height: 844 };
const CHEF = 'chef@example.test';
const PAULA = 'paula.pflege@example.test';
// Hat schon ein Konto, aber bei einem anderen Kunden (siehe unten: Rückfrage vor der Einladung).
const VERA = 'vera.vorstand@example.test';
// Deutsche Browser-Oberfläche (Dateiwähler, Datumsfelder).
const browser = await chromium.launch({ args: ['--lang=de-DE'] });
const mailFrage = mailJa(browser);
const warte = (ms) => new Promise((r) => setTimeout(r, ms));

async function mailListe(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
  return (sr.messages ?? []).filter((x) => x.Subject.includes(subject));
}

/** Neueste Mail an `to` mit `subject`; mit `nach` nur eine, die nach dieser ID kam. */
async function mail(to, subject, nach = new Set()) {
  for (let i = 0; i < 200; i++) {
    const m = (await mailListe(to, subject)).find((x) => !nach.has(x.ID));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await warte(100);
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}
const bekannte = async (to, subject) => new Set((await mailListe(to, subject)).map((x) => x.ID));

function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`));
  if (!m) throw new Error(`kein Link ${path} in:\n${text}`);
  return m[0];
}

// Mailchimp-Datei aus der Vorlage mit anderen Adressen.
function csv(vorlage, adressen, ersetze) {
  const z = readFileSync(join(FIXTURES, vorlage), 'utf8').split(/\r?\n/);
  return [z[0], ...adressen.map((a) => z[1].replace(ersetze, a))].join('\n') + '\n';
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
// Wer ein Passwort nehmen darf, wählt zuerst den Weg.
await ersteSeite.getByRole('button', { name: /^Passkey/ }).first().waitFor();
if (await ersteSeite.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await ersteSeite.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
await ersteSeite.getByRole('button', { name: 'Passkey einrichten' }).click();
await ersteSeite.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
const CHEF_PASSKEY = await chefSchluessel();
const rq = daten.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
const post = async (pfad, data = {}) => {
  bestaetigungFrisch();
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE, 'X-Mail-Bestaetigt': 'ja' } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};
// Ein Name für dasselbe: der Kunde heißt wie der Absender (Kopfzeile und Seitentexte).
await post('mandanten/1', { name: 'Beispielpraxis' });
const get = async (pfad) => (await rq.get(`${BASE}/verwaltung/api/${pfad}`)).json();
const [erster] = (await get('konto/passkeys')).passkeys;
await post(`konto/passkeys/${erster.id}/name`, { name: 'Büro-PC' });
const versand = async (id) => (await get(`versaende/${id}`)).versand;
async function bisStatus(id, ok, sek = 90) {
  for (let i = 0; i < sek * 5; i++) {
    const d = await get(`versaende/${id}`);
    if (ok(d)) return d;
    await warte(200);
  }
  throw new Error(`Versand ${id} erreicht den Zustand nicht: ${JSON.stringify((await get(`versaende/${id}`)).bericht)}`);
}
async function testCode(id, betreff) {
  const alt = await bekannte(CHEF, betreff);
  await post(`versaende/${id}/test`);
  return (await mail(CHEF, betreff, alt)).match(/\b(\d{6})\b/)[1];
}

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
// Mailchimp-Import: Testdateien, dazu zwei Adressen, deren Postfach es nicht gibt (Mailpit lehnt sie ab),
// und 50 früher Abgemeldete (die Liste hat dann mehrere Seiten, niemand davon bekommt Mails).
const datei = (art, name, inhalt) => ({ art, name, inhalt: inhalt ?? readFileSync(join(FIXTURES, name), 'utf8') });
const ehemals = Array.from({ length: 50 }, (_, i) => `ehemals.${String(i + 1).padStart(2, '0')}@example.test`);
await post('import', {
  dateien: [
    datei('angemeldet', 'angemeldet.csv'),
    datei('abgemeldet', 'abgemeldet.csv'),
    datei('bereinigt', 'bereinigt.csv'),
    datei('angemeldet', 'angemeldet-alt.csv', csv('angemeldet.csv', ['carla.alt@alt.example.test', 'dirk.alt@alt.example.test'], 'import-anna@example.test')),
    datei('abgemeldet', 'abgemeldet-ehemals.csv', csv('abgemeldet.csv', ehemals, 'import-dora@example.test')),
  ],
  zeitzone: 'Europe/Berlin',
  ausfuehren: true,
});
// Von Mitarbeitern hinzugefügt (wartet auf Bestätigung) und eine Abmeldung.
await post('empfaenger', { email: 'frank.neu@example.test' });
const suche = async (s) => (await get(`empfaenger?suche=${encodeURIComponent(s)}`)).empfaenger[0].id;
await post(`empfaenger/${await suche('dirk.probe')}/abmelden`);
const anna = await suche('anna.beispiel');

// 1) Verschickt, mit zwei Fehlschlägen (Bericht mit „Nicht zustellbar“).
const v1 = await post('versaende', { betreff: 'Neuigkeiten im Dezember', text: 'Guten Tag,\n\ndie Praxis ist vom 24. bis 26. Dezember geschlossen.\n\nFreundliche Grüße\nIhre Beispielpraxis' });
await post(`versaende/${v1.id}/freigeben`, { code: await testCode(v1.id, 'Neuigkeiten im Dezember') });
const b1 = await bisStatus(v1.id, (d) => d.versand.status === 'done', 120);
console.log(`  Versand 1: ${b1.bericht.sent} zugestellt, ${b1.bericht.failed.length} gescheitert`);
if (b1.bericht.failed.length === 0) throw new Error('Versand 1 ohne Fehlschlag: Mailpit lehnt alt.example.test nicht ab?');
// 2) Läuft: die Stundengrenze hält ihn nach wenigen Mails an (Warnung „Mengengrenze“ in der Übersicht).
const v3 = await post('versaende', { betreff: 'Grippeimpfung ab sofort', text: 'Guten Tag,\n\nab sofort impfen wir gegen Grippe, ohne Termin.\n\nFreundliche Grüße\nIhre Beispielpraxis' });
await post(`versaende/${v3.id}/freigeben`, { code: await testCode(v3.id, 'Grippeimpfung ab sofort') });
await bisStatus(v3.id, (d) => d.bericht.sent > 0);
await warte(3000);
const b3 = await get(`versaende/${v3.id}`);
console.log(`  Versand 2 (läuft): ${b3.bericht.sent} von ${b3.bericht.total}`);
if (b3.bericht.pending === 0) throw new Error('Versand 2 ist schon fertig; Stundengrenze greift nicht');
// 3) Angehalten (zuletzt freigegeben: Warnung „angehalten“ in der Übersicht).
const v4 = await post('versaende', { betreff: 'Urlaub im Februar', text: 'Guten Tag,\n\nvom 9. bis 13. Februar ist die Praxis geschlossen. Die Vertretung übernimmt die Praxis am Markt.\n\nFreundliche Grüße\nIhre Beispielpraxis' });
await post(`versaende/${v4.id}/freigeben`, { code: await testCode(v4.id, 'Urlaub im Februar') });
await post(`versaende/${v4.id}/anhalten`);
// 4) Entwurf für den Hauptablauf.
const v2 = await post('versaende', {
  betreff: 'Sprechzeiten ab Januar',
  text: 'Guten Tag,\n\nab dem 5. Januar gelten neue Sprechzeiten:\nMontag bis Freitag 8 bis 12 Uhr,\nDienstag und Donnerstag zusätzlich 15 bis 18 Uhr.\n\nFreundliche Grüße\nIhre Beispielpraxis',
});
// Entwurf mit HTML-Fassung für die Bilder der Vorschau (nur Beispieltexte).
const vSommer = await post('versaende', {
  betreff: 'Einladung zum Sommerfest',
  text: 'Guten Tag,\n\nam 12. Juli feiern wir unser Sommerfest im Garten der Beispielpraxis. Wir freuen uns auf Sie!\n\nFreundliche Grüße\nIhre Beispielpraxis',
  html: '<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><style>body{margin:0;font-family:Arial,Helvetica,sans-serif;color:#1f2933}.k{max-width:600px;margin:0 auto;padding:24px}.band{background:#0054a3;color:#fff;padding:28px 24px;border-radius:6px}.band h1{margin:0;font-size:26px}.knopf{display:inline-block;background:#0054a3;color:#fff;padding:12px 20px;border-radius:6px;text-decoration:none}.zeile{display:flex;gap:16px;margin:16px 0}.zeile>div{flex:1;border:1px solid #d5dbe1;border-radius:6px;padding:12px 16px}.zeile h2{margin:0 0 6px;font-size:16px;color:#0054a3}@media (max-width:480px){.zeile{display:block}.zeile>div{margin-bottom:12px}.band h1{font-size:22px}}</style></head><body><div class="k"><div class="band"><h1>Einladung zum Sommerfest</h1><p style="margin:8px 0 0">Samstag, 12. Juli, ab 15 Uhr</p></div><p>Guten Tag,</p><p>am 12. Juli feiern wir unser Sommerfest im Garten der Beispielpraxis. Es gibt Kaffee, Kuchen und Musik. Wir freuen uns auf Sie!</p><div class="zeile"><div><h2>15 Uhr</h2><p style="margin:0">Begrüßung, Kaffee und Kuchen im Garten</p></div><div><h2>17 Uhr</h2><p style="margin:0">Musik und Grillen bis in den Abend</p></div></div><p><a class="knopf" href="https://beispielpraxis.example.test/sommerfest">Zum Programm</a></p><p>Freundliche Grüße<br>Ihre Beispielpraxis</p></div></body></html>',
});
// Zweite Person (Adresspflege) richtet ihren Passkey in einem eigenen Kontext ein; dritte mit offener Einladung.
await post('benutzer', { name: 'Paula Pflege', email: PAULA, gruppen: ['Adresspflege'] });
const pdaten = await browser.newContext();
const paulaSeite = await pdaten.newPage();
await authenticator(paulaSeite);
await paulaSeite.goto(link(await mail(PAULA, 'Zugang'), '/verwaltung/einrichten'));
// Wer ein Passwort nehmen darf, wählt zuerst den Weg.
await paulaSeite.getByRole('button', { name: /^Passkey/ }).first().waitFor();
if (await paulaSeite.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await paulaSeite.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
await paulaSeite.getByRole('button', { name: 'Passkey einrichten' }).click();
await paulaSeite.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
await paulaSeite.close();
const zustandPaula = await pdaten.storageState();
// Das Konto bei einem anderen Kunden: ein Benutzer ohne Zugang zu diesem Kunden. Einen zweiten Kunden selbst legen wir
// nicht an, sonst bekäme jede Kopfzeile eine Kundenauswahl und alle übrigen Bilder änderten sich.
sql(`INSERT INTO users (email, name) VALUES ('${VERA}', 'Vera Vorstand')`);
await post('benutzer', { name: 'Tom Theke', email: 'tom.theke@example.test', gruppen: ['Adresspflege'] });
const TOM_LINK = link(await mail('tom.theke@example.test', 'Zugang'), '/verwaltung/einrichten');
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
// Ein zweites Gerät, damit „Angemeldete Geräte“ etwas zum Abmelden zeigt.
const iphone = await browser.newContext({ userAgent: IPHONE, extraHTTPHeaders: { 'X-Forwarded-For': '198.51.100.250' } });
const iphoneSeite = await iphone.newPage();
await authenticator(iphoneSeite, CHEF_PASSKEY);
await iphoneSeite.goto(`${BASE}/verwaltung`);
await iphoneSeite.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
await iphoneSeite.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await iphone.close();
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
    storageState: angemeldet || undefined,
  });
  await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), modus);
  return ctx.newPage();
}

async function bild(p, name, modus, geraet, voll = true, markiere = [], warteAufLaden = true) {
  // Warten, bis keine Ladeanzeige mehr steht (kein networkidle: Schriften und Abfragen laufen nicht ewig).
  if (warteAufLaden) await p.getByText('Wird geladen …').first().waitFor({ state: 'detached' });
  await p.waitForTimeout(150);
  // Markierung (roter Rahmen) um das Neue, damit man es sofort findet.
  for (const q of markiere) await p.locator(q).first().waitFor({ timeout: 10_000 }).catch(() => { throw new Error(`Markierung ${q} fehlt in ${name}-${modus}`); });
  await p.evaluate((sel) => { for (const q of sel) for (const e of document.querySelectorAll(q)) { e.style.outline = '3px solid #e11d48'; e.style.outlineOffset = '4px'; e.dataset.markiert = '1'; } }, markiere);
  // Ganzseitenbild von oben: sonst liegen Kopfzeile und Sprunglink mitten im Bild.
  if (voll) await p.evaluate(() => window.scrollTo(0, 0));
  await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  // Maus aus dem Bild: sonst zeigt der zuletzt geklickte Knopf seinen Hover-Zustand (wirkt im Dunkeln grau).
  if (geraet !== 'handy') { const v = p.viewportSize(); await p.mouse.move(v.width - 2, v.height - 2); }
  const file = join(OUT, `${name}-${modus}${geraet === 'handy' ? '-handy' : ''}.png`);
  if (voll) {
    // Ganze Seite: Fenster so hoch wie der Inhalt, damit feste Teile (Seitenleiste) bis unten reichen.
    const vp = p.viewportSize();
    const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
    if (hoehe > vp.height) await p.setViewportSize({ width: vp.width, height: hoehe });
    await p.waitForTimeout(150);
    await p.screenshot({ path: file, animations: 'disabled' });
    await p.setViewportSize(vp);
  } else {
    await p.screenshot({ path: file, animations: 'disabled' });
  }
  await p.evaluate(() => document.querySelectorAll('[data-markiert]').forEach((e) => { e.style.outline = ''; e.style.outlineOffset = ''; delete e.dataset.markiert; }));
  fertig.push(file);
  console.log('  ' + file);
}

const h1 = (p, t) => p.locator('h1').filter({ hasText: t }).first().waitFor();
const geh = async (p, pfad, titel) => {
  await p.goto(`${BASE}/verwaltung${pfad === '/' ? '' : pfad}`);
  await h1(p, titel);
};
/** Unter 1280 px (Handy) liegt die Vorschau hinter dem Umschalter oben; auf dem Rechner steht sie schon daneben. */
const vorschauZeigen = async (p) => {
  const knopf = p.getByRole('group', { name: 'Ansicht' }).getByRole('button', { name: 'Vorschau', exact: true });
  if (await knopf.isVisible()) await knopf.click();
};

for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const aus = await kontext(modus, geraet, null);
    // Anmelden ohne Passwort; abgebrochene Prüfung am Gerät (Fingerabdruck nicht erkannt).
    await authenticator(aus, CHEF_PASSKEY, false);
    await aus.goto(`${BASE}/verwaltung`);
    await aus.getByRole('heading', { name: 'Willkommen zurück.' }).waitFor();
    await bild(aus, 'anmelden', modus, geraet);
    await aus.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
    await aus.getByText('Anmeldung fehlgeschlagen.').waitFor();
    await bild(aus, 'anmelden-fehlgeschlagen', modus, geraet);
    // Sperre: die Antwort des Servers nach fünf Fehlversuchen, hier eingespielt statt fünfmal ausgelöst.
    await aus.route('**/verwaltung/api/passkey/optionen', (r) =>
      r.fulfill({ status: 429, json: { fehler: 'gesperrt', gesperrt_bis: new Date(Date.now() + 15 * 60_000).toISOString(), konto: false } }),
    );
    await aus.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
    await aus.getByText('Zu viele Versuche.').waitFor();
    await bild(aus, 'anmelden-gesperrt', modus, geraet);
    await aus.unroute('**/verwaltung/api/passkey/optionen');
    await aus.reload();
    await aus.getByRole('button', { name: 'Link per E-Mail anfordern' }).click();
    await aus.getByRole('heading', { name: 'Passwort vergessen?' }).waitFor();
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
    await aus.goto(TOM_LINK);
    await aus.getByRole('heading', { name: 'Willkommen, Tom Theke' }).waitFor();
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

    const p = await kontext(modus, geraet, zustand);
    const seiten = [
      ['uebersicht', '/', 'Übersicht'],
      ['empfaenger', '/empfaenger', 'Empfänger'],
      ['empfaenger-einzeln', `/empfaenger/${anna}`, 'anna.beispiel@example.test'],
      ['entwuerfe', '/drafts', 'Entwürfe'],
      ['versaende', '/campaigns', 'Versände'],
      ['versand-neu', '/drafts/neu', 'Neuer Entwurf'],
      ['versand-entwurf', `/drafts/${v2.id}`, 'Sprechzeiten ab Januar'],
      ['versand-laeuft', `/campaigns/${v3.id}`, 'Grippeimpfung ab sofort'],
      ['versand-angehalten', `/campaigns/${v4.id}`, 'Urlaub im Februar'],
      ['versand-bericht', `/campaigns/${v1.id}`, 'Neuigkeiten im Dezember'],
      ['import', '/import', 'Import'],
      ['personen', '/personen', 'Personen & Rechte'],
      ['gruppen', '/personen/gruppen', 'Personen & Rechte'],
      ['protokoll', '/personen/protokoll', 'Personen & Rechte'],
      ['einstellungen', '/einstellungen', 'Einstellungen'],
      ['server', '/server', 'Server'],
      ['konto', '/konto', 'Konto'],
    ];
    for (const [name, pfad, titel] of seiten) {
      await geh(p, pfad, titel);
      // Import: ein Ablauf mit demselben ZIP – leer, Laden (Antwort verzögert), Probelauf, Erfolg.
      if (name === 'import') {
        await bild(p, 'import-leer', modus, geraet);
        // Je Durchlauf eigene erfundene Adressen, damit Probelauf und Erfolg „neu“ zeigen.
        await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(join(ZIPS, `${modus}-${geraet}`, 'audience_export.zip'));
        await p.route('**/verwaltung/api/import', async (r) => { await new Promise((f) => setTimeout(f, 3000)); await r.continue(); });
        await p.getByRole('button', { name: 'Probelauf' }).click();
        await p.getByRole('button', { name: 'Probelauf läuft …' }).waitFor();
        await bild(p, 'import-laden', modus, geraet);
        await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
        await p.unroute('**/verwaltung/api/import');
        await bild(p, name, modus, geraet);
        await p.getByRole('button', { name: 'Import ausführen' }).click();
        await p.getByText('Import ausgeführt und gespeichert.').waitFor();
        await bild(p, 'import-erfolg', modus, geraet);
        await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(join(FIXTURES, 'audience_export_unbekannt.zip'));
        await p.getByRole('button', { name: 'Probelauf' }).click();
        await p.getByText('keiner Art zuzuordnen').waitFor();
        await bild(p, 'import-fehler', modus, geraet);
        continue;
      }
      if (name === 'einstellungen') { await bild(p, name, modus, geraet, true, ['[aria-labelledby=aendern]', '[aria-labelledby=adressen]']); continue; }
      if (name === 'server') { await bild(p, name, modus, geraet, true, ['form']); continue; }
      await bild(p, name, modus, geraet);
    }

    // Einstellungen: Fehler, gespeichert, Wirkung auf der Anmeldeseite (danach zurückgesetzt).
    await geh(p, '/einstellungen', 'Einstellungen');
    await p.locator('#farbe').fill('rot');
    await p.getByRole('button', { name: 'Speichern' }).click();
    await p.locator('#farbe[aria-invalid=true]').waitFor();
    await bild(p, 'einstellungen-fehler', modus, geraet, true, ['#farbe']);
    await p.locator('#farbe').fill('#0054a3');
    await p.locator('#ueberschrift').fill('Neues aus der Praxis');
    await p.locator('#rueckmeldung').fill('bericht@example.test');
    await p.getByRole('button', { name: 'Speichern' }).click();
    await p.getByText('Gespeichert.').waitFor();
    await bild(p, 'einstellungen-gespeichert', modus, geraet, true, ['#ueberschrift', '#rueckmeldung']);
    await p.goto(`${BASE}/anmelden`);
    await p.getByRole('heading', { name: 'Neues aus der Praxis' }).waitFor();
    await bild(p, 'anmeldeseite-neue-ueberschrift', modus, geraet, false, ['h1']);
    await geh(p, '/einstellungen', 'Einstellungen');
    await p.locator('#ueberschrift').fill('Newsletter');
    await p.locator('#rueckmeldung').fill('');
    await p.getByRole('button', { name: 'Speichern' }).click();
    await p.getByText('Gespeichert.').waitFor();

    // HTML-Vorschau: Handy-Breite, Rechner-Breite, Text und ein Entwurf ohne HTML-Fassung.
    const vorschauBereich = ['[aria-labelledby=vorschau-titel]'];
    await geh(p, `/drafts/${vSommer.id}`, 'Einladung zum Sommerfest');
    await vorschauZeigen(p);
    const vor = p.getByRole('region', { name: 'Vorschau' });
    await vor.locator('iframe').waitFor();
    await vor.locator('iframe').contentFrame().getByRole('heading', { name: 'Einladung zum Sommerfest' }).waitFor();
    await bild(p, 'vorschau-schmal', modus, geraet, true, vorschauBereich);
    await vor.getByRole('button', { name: 'Rechner' }).click();
    await vor.locator('iframe').contentFrame().getByRole('heading', { name: 'Einladung zum Sommerfest' }).waitFor();
    await bild(p, 'vorschau-breit', modus, geraet, true, vorschauBereich);
    await vor.getByRole('button', { name: 'Text', exact: true }).click();
    await vor.getByText('Newsletter abbestellen:').waitFor();
    await bild(p, 'vorschau-text', modus, geraet, true, vorschauBereich);
    await geh(p, `/drafts/${v2.id}`, 'Sprechzeiten ab Januar');
    await vorschauZeigen(p);
    await vor.getByText('Zu diesem Newsletter gibt es keine HTML-Fassung.').waitFor();
    await bild(p, 'vorschau-ohne-html', modus, geraet, true, vorschauBereich);
    // Nach einem Wechsel des Mailservers zeigt die Vorschau gleich den neuen Absender (Von und Fußzeile).
    sql("INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse) VALUES ('Verein', 'mail.example.test', 587, 'required', 'Verein am Beispielweg', 'verein@example.test')");
    await geh(p, `/drafts/${vSommer.id}`, 'Einladung zum Sommerfest');
    await p.getByLabel('Versenden über').selectOption({ label: 'Verein' });
    await vorschauZeigen(p);
    await vor.getByText('Verein am Beispielweg <verein@example.test>').waitFor();
    await vor.locator('iframe').contentFrame().getByText('Newsletter von Verein am Beispielweg').waitFor();
    await bild(p, 'vorschau-mailserver', modus, geraet, true, vorschauBereich);
    sql(`UPDATE campaigns SET mailserver_id = NULL WHERE id = ${vSommer.id}`);
    sql("DELETE FROM mailserver WHERE bezeichnung = 'Verein'");
    // Laden und Fehler: die Antwort wird festgehalten bzw. scheitert, damit der Zustand im Bild steht.
    let loslassen;
    const festgehalten = new Promise((ok) => (loslassen = ok));
    const halte = async (r) => { await festgehalten; await r.continue().catch(() => {}); };
    await p.route('**/verwaltung/api/versaende/vorschau', halte);
    await geh(p, `/drafts/${vSommer.id}`, 'Einladung zum Sommerfest');
    await vorschauZeigen(p);
    await vor.getByText('Vorschau wird geladen …').waitFor();
    await bild(p, 'vorschau-laedt', modus, geraet, true, vorschauBereich, false);
    loslassen();
    await p.unroute('**/verwaltung/api/versaende/vorschau', halte);
    const kaputt = (r) => r.abort();
    await p.route('**/verwaltung/api/versaende/vorschau', kaputt);
    await geh(p, `/drafts/${vSommer.id}`, 'Einladung zum Sommerfest');
    await vorschauZeigen(p);
    await vor.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
    await bild(p, 'vorschau-fehler', modus, geraet, true, vorschauBereich);
    await p.unroute('**/verwaltung/api/versaende/vorschau', kaputt);

    // Hauptablauf: nach der Test-Mail (Meldung, Code-Feld frei), dann ein falscher Code.
    await geh(p, `/drafts/${v2.id}`, 'Sprechzeiten ab Januar');
    // Rückfrage vor der Test-Mail: zeigen, nichts senden, dann mit „Ja“ weiter.
    mailFrage.zeigen = true;
    await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
    const frageTest = p.getByTestId('mail-rueckfrage');
    await frageTest.waitFor();
    await bild(p, 'mail-rueckfrage-testmail', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl']);
    await frageTest.getByRole('button', { name: 'Test-Mail senden' }).click();
    mailFrage.zeigen = false;
    await p.getByText(`Test-Mail an ${CHEF} verschickt.`).waitFor();
    await bild(p, 'versand-getestet', modus, geraet);
    await p.getByLabel('Code aus der Test-Mail').fill('000000');
    await p.getByRole('button', { name: 'Freigeben und versenden' }).click();
    await p.getByRole('alert').first().waitFor();
    await bild(p, 'versand-code-falsch', modus, geraet);

    // Empfänger: Suche ohne Treffer, zweite Seite.
    await geh(p, '/empfaenger', 'Empfänger');
    await p.getByLabel('Suche').fill('gibt-es-nicht');
    await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
    await bild(p, 'empfaenger-leer', modus, geraet);
    await geh(p, '/empfaenger?seite=2', 'Empfänger');
    await p.getByText(/Seite 2 von \d+/).waitFor();
    await bild(p, 'empfaenger-seite-2', modus, geraet);


    // Dialoge.
    await geh(p, '/empfaenger', 'Empfänger');
    await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'empfaenger-hinzufuegen', modus, geraet, false);
    await p.keyboard.press('Escape');
    await geh(p, `/empfaenger/${anna}`, 'anna.beispiel@example.test');
    await p.getByRole('button', { name: 'Empfänger abmelden' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'dialog-abmelden', modus, geraet, false);
    await p.keyboard.press('Escape');
    await geh(p, '/personen', 'Personen & Rechte');
    await p.getByRole('button', { name: 'Benutzer einladen' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'dialog-einladen', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Gruppen von Paula Pflege ändern' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'dialog-gruppen', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Paula Pflege sperren' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'dialog-sperren', modus, geraet, false);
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
    await p.getByRole('button', { name: 'Name ändern' }).click();
    await p.getByRole('dialog').waitFor();
    await bild(p, 'konto-name', modus, geraet, false);
    await p.keyboard.press('Escape');
    // Erneute Bestätigung vor einer sensiblen Änderung: über dem offenen Einladen-Dialog, dann abgebrochen.
    await geh(p, '/personen', 'Personen & Rechte');
    await p.getByRole('button', { name: 'Benutzer einladen' }).click();
    await p.getByRole('dialog').getByLabel('Name').fill('Nora Neu');
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('nora.neu@example.test');
    bestaetigungAlt();
    await p.getByRole('button', { name: 'Einladen', exact: true }).click();
    const nachfrage = p.getByRole('dialog', { name: 'Bitte bestätigen Sie, dass Sie es sind' });
    await nachfrage.waitFor();
    await bild(p, 'bestaetigen', modus, geraet, false);
    await nachfrage.getByRole('button', { name: 'Abbrechen' }).click();
    await p.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.').waitFor();
    await bild(p, 'bestaetigen-abgebrochen', modus, geraet, false);
    await p.keyboard.press('Escape');
    bestaetigungFrisch();
    // Rückfrage vor jeder Mail aus der Verwaltung (Karte C7D02F07): Einladung, Einladung an ein vorhandenes Konto,
    // erneuter Link. Es geht nichts raus, solange nicht „Ja“ gedrückt wird.
    mailFrage.zeigen = true;
    await geh(p, '/personen', 'Personen & Rechte');
    await p.getByRole('button', { name: 'Benutzer einladen' }).click();
    await p.getByRole('dialog').getByLabel('Name').fill('Nora Neu');
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('nora.neu@example.test');
    await p.getByRole('button', { name: 'Einladen', exact: true }).click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-einladung', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    await p.getByTestId('mail-rueckfrage').waitFor({ state: 'detached' });
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(VERA);
    await p.getByRole('dialog').getByLabel('Name').fill('Vera Vorstand');
    await p.getByRole('button', { name: 'Einladen', exact: true }).click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-einladung-konto', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl', '[data-testid="mail-rueckfrage"] p']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    // Gehört die Person schon zu diesem Kunden, geht keine Mail raus: keine Rückfrage, gleich die Meldung.
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(PAULA);
    await p.getByRole('dialog').getByLabel('Name').fill('Paula Pflege');
    await p.getByRole('button', { name: 'Einladen', exact: true }).click();
    await p.getByRole('dialog').getByText('Diese Adresse hat schon einen Zugang.').waitFor();
    if ((await p.getByTestId('mail-rueckfrage').count()) !== 0) throw new Error('Rückfrage für eine Einladung ohne Mail');
    await bild(p, 'mail-rueckfrage-einladung-schon-da', modus, geraet, false, ['[role="alert"]']);
    await p.keyboard.press('Escape');
    await p.getByRole('button', { name: 'Tom Theke einen neuen Einrichtungslink schicken' }).click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-link', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    // Neue Anmelde-Adresse des eigenen Kontos.
    await geh(p, '/konto', 'Konto');
    bestaetigungFrisch();
    await p.getByRole('button', { name: 'Anmelde-Adresse ändern' }).click();
    await p.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill('clara.neu@example.test');
    await p.getByRole('dialog').getByRole('button', { name: 'Link senden' }).click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-anmeldeadresse', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl', '[data-testid="mail-rueckfrage"] p']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    await p.keyboard.press('Escape');
    // Empfänger hinzufügen: neue Adresse.
    await geh(p, '/empfaenger', 'Empfänger');
    await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('gerda.neu@example.test');
    await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-empfaenger-neu', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl', '[data-testid="mail-rueckfrage"] p']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    // Schon in der Liste: die Rückfrage sagt, was die Bestätigungs-Mail hier bedeutet. Die Mail, die der Empfänger
    // zuletzt bekam, liegt mehr als 15 Minuten zurück (sonst ginge keine raus und es gäbe keine Rückfrage).
    sql("UPDATE notify_log SET sent_at = sent_at - INTERVAL 2 HOUR");
    for (const [name, adresse, wort] of [
      ['offen', 'frank.neu@example.test', 'noch nicht bestätigt'],
      ['abgemeldet', 'dirk.probe@example.test', 'abgemeldet'],
      ['bereinigt', 'import-frieda@example.test', 'bereinigt'],
    ]) {
      await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(adresse);
      await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
      await p.getByTestId('mail-rueckfrage').waitFor();
      if (!(await p.getByTestId('mail-rueckfrage').innerText()).includes(wort)) throw new Error(`Rückfrage für ${adresse} nennt nicht „${wort}“`);
      await bild(p, `mail-rueckfrage-empfaenger-${name}`, modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl', '[data-testid="mail-rueckfrage"] p']);
      await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    }
    await p.keyboard.press('Escape');
    // Gerade erst eine Bestätigungs-Mail bekommen: es geht keine zweite raus, also keine Rückfrage, sondern gleich die Meldung.
    await post('empfaenger', { email: 'hanna.eben@example.test' });
    await geh(p, '/empfaenger', 'Empfänger');
    await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('hanna.eben@example.test');
    await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
    await p.getByText('Es geht keine weitere Bestätigungs-Mail raus', { exact: false }).waitFor();
    if ((await p.getByTestId('mail-rueckfrage').count()) !== 0) throw new Error('Rückfrage in der Sperrfrist');
    await bild(p, 'mail-rueckfrage-empfaenger-sperrfrist', modus, geraet, false, ['div[role="status"]']);
    // Adresse eines Empfängers ändern: angemeldet (die alte gilt bis zur Bestätigung) und nie bestätigt (sofort ersetzt).
    for (const [name, wer, neu] of [['wechsel', anna, 'anna.neu@example.test'], ['ersetzen', await suche('frank.neu'), 'frank.richtig@example.test']]) {
      await geh(p, `/empfaenger/${wer}`, '@example.test');
      await p.getByRole('button', { name: 'Adresse ändern' }).click();
      await p.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill(neu);
      await p.getByRole('dialog').getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
      await p.getByTestId('mail-rueckfrage').waitFor();
      await bild(p, `mail-rueckfrage-adresse-${name}`, modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl', '[data-testid="mail-rueckfrage"] p']);
      await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
      await p.keyboard.press('Escape');
    }
    // Test-Mail eines Mailservers.
    await geh(p, '/mailserver', 'Mailserver');
    await p.getByRole('button', { name: /Test-Mail über .* an mich schicken/ }).first().click();
    await p.getByTestId('mail-rueckfrage').waitFor();
    await bild(p, 'mail-rueckfrage-mailserver', modus, geraet, false, ['[data-testid="mail-rueckfrage"] dl']);
    await p.getByTestId('mail-rueckfrage').getByRole('button', { name: 'Zurück' }).click();
    mailFrage.zeigen = false;
    if (geraet === 'handy') {
      await p.getByRole('button', { name: 'Navigation öffnen' }).click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor();
      await p.waitForTimeout(300);
      await bild(p, 'navigation', modus, geraet, false);
    }
    await p.context().close();

    // Eingeschränkte Rechte (Adresspflege): weniger Einträge, Direktaufruf „Nicht freigegeben“.
    const pp = await kontext(modus, geraet, zustandPaula);
    await geh(pp, '/', 'Übersicht');
    await bild(pp, 'adresspflege-uebersicht', modus, geraet);
    await geh(pp, '/campaigns', 'Nicht freigegeben');
    await bild(pp, 'nicht-freigegeben', modus, geraet);
    // Neue Anmelde-Adresse: Mail anfordern, Link öffnen (nicht bestätigen, Paula bleibt wie sie ist).
    const neueAdresse = `paula.${modus}.${geraet}@example.test`;
    await geh(pp, '/konto', 'Mein Konto');
    bestaetigungFrisch();
    await pp.getByRole('button', { name: 'Anmelde-Adresse ändern' }).click();
    await pp.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill(neueAdresse);
    await pp.getByRole('dialog').getByRole('button', { name: 'Link senden' }).click();
    await pp.getByText(`Wir haben eine E-Mail an ${neueAdresse} geschickt.`, { exact: false }).waitFor();
    await bild(pp, 'konto-adresse-gesendet', modus, geraet);
    const adressLink = link(await mail(neueAdresse, 'neue Anmelde-Adresse'), '/verwaltung/adresse');
    await pp.goto(adressLink);
    await pp.getByRole('button', { name: 'Adresse bestätigen' }).waitFor();
    await bild(pp, 'anmeldeadresse-bestaetigen', modus, geraet);
    await geh(pp, '/', 'Übersicht');
    if (geraet === 'handy') {
      await pp.getByRole('button', { name: 'Navigation öffnen' }).click();
      await pp.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor();
      await pp.waitForTimeout(300);
      await bild(pp, 'adresspflege-navigation', modus, geraet, false);
    }
    await pp.context().close();
  }
}

// Zum Schluss (damit Listen und Übersicht oben unverändert bleiben): Freigabe im Browser, je Darstellung ein
// eigener Entwurf. Die Stundengrenze ist erreicht, der Versand wartet also mit 0 verschickten Mails.
for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    // Gleicher Betreff für alle vier Bilder; bekannte() unterscheidet die Test-Mails der Durchläufe.
    const betreff = 'Praxis am 2. Januar geschlossen';
    const v = await post('versaende', { betreff, text: 'Guten Tag,\n\nam 2. Januar bleibt die Praxis geschlossen.\n\nFreundliche Grüße\nIhre Beispielpraxis' });
    const p = await kontext(modus, geraet, zustand);
    await geh(p, `/drafts/${v.id}`, betreff);
    const alt = await bekannte(CHEF, betreff);
    await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
    await p.getByText(`Test-Mail an ${CHEF} verschickt.`).waitFor();
    const code = (await mail(CHEF, betreff, alt)).match(/\b(\d{6})\b/)[1];
    await p.getByLabel('Code aus der Test-Mail').fill(code);
    await p.getByRole('button', { name: 'Freigeben und versenden' }).click();
    await p.getByText(/Freigegeben\. .* Mails werden nach und nach verschickt\./).waitFor();
    await bild(p, 'versand-freigegeben', modus, geraet);
    await p.context().close();
  }
}

// Neue Person richtet ihren Passkey ein: Erfolg und Konto mit genau einem Passkey (nicht entfernbar).
// Je Ansicht eine eigene Einladung, weil ein Link nur einmal gilt; nach den Personen-Bildern angelegt.
const neue = {
  'hell-desktop': ['Pia Post', 'pia.post@example.test'],
  'dunkel-desktop': ['Tim Tresen', 'tim.tresen@example.test'],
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
    // Wer ein Passwort nehmen darf, wählt zuerst den Weg.
    await p.getByRole('button', { name: /^Passkey/ }).first().waitFor();
    if (await p.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await p.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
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

// Adresse ändern: Dialog, Fehler am Feld, wartet, abgelaufen, nach der Bestätigung, nicht mehr erreichbar.
// Ganz zuletzt, damit die zusätzlichen Empfänger keine anderen Bilder verändern.
const bereinigt = (await get('empfaenger?status=bereinigt')).empfaenger.find((e) => !e.email.startsWith('zip-'));
const unbestaetigt = (await get('empfaenger?suche=frank.neu')).empfaenger[0];
const wechselnde = ['gerda', 'heinz', 'ines', 'jonas'];
let nr = 0;
for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const [alt, neuA] = [`${wechselnde[nr]}.alt@example.test`, `${wechselnde[nr]}.neu@example.test`];
    const kopf = { 'X-Forwarded-For': `198.51.100.${200 + nr++}`, Origin: BASE };
    await rq.post(`${BASE}/api/anmelden`, { data: { email: alt, einwilligung: true, quelle: 'website' }, headers: kopf });
    const t = (l) => new URL(l).searchParams.get('token');
    await rq.post(`${BASE}/api/bestaetigen`, { data: { token: t(link(await mail(alt, 'Bitte bestätigen Sie'), '/bestaetigen')) }, headers: kopf });
    const id = (await get(`empfaenger?suche=${encodeURIComponent(alt)}`)).empfaenger[0].id;
    const p = await kontext(modus, geraet, zustand);
    await geh(p, `/empfaenger/${id}`, alt);
    await p.getByRole('button', { name: 'Adresse ändern' }).click();
    const d = p.getByRole('dialog');
    await d.getByLabel('Neue E-Mail-Adresse').fill('anna.beispiel@example.test');
    await d.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
    await d.getByRole('alert').waitFor();
    await bild(p, 'adresse-fehler', modus, geraet, false);
    await d.getByLabel('Neue E-Mail-Adresse').fill(neuA);
    await d.getByRole('alert').waitFor({ state: 'detached' });
    await bild(p, 'adresse-dialog', modus, geraet, false);
    await d.getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
    await p.getByText(`Neue Adresse ${neuA} wartet auf Bestätigung.`).waitFor();
    await bild(p, 'adresse-wartet', modus, geraet);
    // Abgelaufener Link: dieselbe Antwort des Servers, nur das Merkmal umgestellt (sonst 7 Tage warten).
    await p.route(`**/verwaltung/api/empfaenger/${id}`, async (r) => {
      const a = await r.fetch();
      const j = await a.json();
      j.kontakt.neue_adresse_abgelaufen = true;
      await r.fulfill({ response: a, json: j });
    });
    await geh(p, `/empfaenger/${id}`, alt);
    await p.getByText('ist abgelaufen', { exact: false }).waitFor();
    await bild(p, 'adresse-abgelaufen', modus, geraet);
    await p.unroute(`**/verwaltung/api/empfaenger/${id}`);
    await rq.post(`${BASE}/api/bestaetigen`, { data: { token: t(link(await mail(neuA, 'Bitte bestätigen Sie'), '/bestaetigen')) }, headers: kopf });
    await geh(p, `/empfaenger/${id}`, neuA);
    await bild(p, 'adresse-bestaetigt', modus, geraet);
    // Protokoll mit beiden Einträgen: eine weitere Adresse eintragen und wieder verwerfen.
    await post(`empfaenger/${id}/adresse`, { email: `${wechselnde[nr - 1]}.doch@example.test` });
    // Dieselbe Adresse noch einmal gilt kurz als Doppelklick (3 s): erst danach wieder verwerfen.
    await warte(3200);
    await post(`empfaenger/${id}/adresse`, { email: neuA });
    await geh(p, '/personen/protokoll', 'Personen & Rechte');
    await p.getByText('Neue Adresse verworfen').first().waitFor();
    await p.getByText('Neue Adresse eingetragen').first().waitFor();
    await bild(p, 'adresse-protokoll', modus, geraet, false);
    await geh(p, `/empfaenger/${bereinigt.id}`, bereinigt.email);
    await bild(p, 'adresse-bereinigt', modus, geraet);
    await geh(p, `/empfaenger/${unbestaetigt.id}`, unbestaetigt.email);
    await p.getByRole('button', { name: 'Adresse ändern' }).click();
    await p.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill('frank.richtig@example.test');
    await bild(p, 'adresse-unbestaetigt', modus, geraet, false);
    await p.context().close();
  }
}

// ---------------------------------------------------------------- Rechte je Newsletter (Stufe E)
// Ein zweiter Newsletter kommt erst jetzt dazu: Mit mehreren Newslettern gelten Empfänger und Freigabe je Newsletter,
// die übrigen Bilder zeigen den Kunden mit einem Newsletter.
sql("INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'zweiter', 'Rezepte & Tipps')");
for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const p = await kontext(modus, geraet, zustand);
    await geh(p, '/personen/gruppen', 'Personen & Rechte');
    const karte = p.locator('section').filter({ has: p.getByRole('heading', { name: 'Adresspflege', level: 3 }) });
    await karte.getByText('Alle Newsletter').waitFor();
    await karte.scrollIntoViewIfNeeded();
    await bild(p, 'gruppen-newsletter-alle', modus, geraet, true, ['[data-testid^="gruppe-newsletter-"]']);
    await karte.getByLabel('Nur diese:').check();
    await karte.getByLabel('Rezepte & Tipps').check();
    await karte.getByText('Mitglieder sehen unter „Empfänger“ nur Personen, die bei Rezepte & Tipps angemeldet sind').waitFor();
    await bild(p, 'gruppen-newsletter-auswahl', modus, geraet, true, ['[data-testid^="gruppe-sichtbar-"]']);
    await karte.getByLabel('Rezepte & Tipps').uncheck();
    await karte.getByText('Bitte mindestens einen Newsletter wählen.').first().waitFor();
    await bild(p, 'gruppen-newsletter-fehler', modus, geraet, true, ['[role="alert"]']);
    await karte.getByLabel('Rezepte & Tipps').check();
    bestaetigungFrisch();
    // Speichern abwarten (Antwort des Servers), dann die neu geladene Liste: der Knopf ist wieder gesperrt.
    await Promise.all([
      p.waitForResponse((r) => /\/gruppen\/\d+\/rechte$/.test(r.url()) && r.request().method() === 'POST'),
      karte.getByRole('button', { name: 'Rechte speichern' }).click(),
    ]);
    await p.getByText('Rechte der Gruppe „Adresspflege“ gespeichert.').waitFor();
    await p.waitForTimeout(600);
    await karte.getByRole('button', { name: 'Rechte speichern' }).and(p.locator(':disabled')).waitFor();
    await bild(p, 'gruppen-newsletter-gespeichert', modus, geraet, true);
    // Zurück auf „alle“, damit der nächste Durchlauf mit demselben Stand beginnt.
    await karte.getByLabel('Alle Newsletter').check();
    bestaetigungFrisch();
    // Speichern abwarten (Antwort des Servers), dann die neu geladene Liste: der Knopf ist wieder gesperrt.
    await Promise.all([
      p.waitForResponse((r) => /\/gruppen\/\d+\/rechte$/.test(r.url()) && r.request().method() === 'POST'),
      karte.getByRole('button', { name: 'Rechte speichern' }).click(),
    ]);
    await p.getByText('Rechte der Gruppe „Adresspflege“ gespeichert.').waitFor();
    await p.waitForTimeout(600);
    await karte.getByRole('button', { name: 'Rechte speichern' }).and(p.locator(':disabled')).waitFor();
    await p.context().close();
  }
}

// Erfolgsmeldung nach dem „Ja“ (ganz am Ende, damit die eingeladene Person in keinem anderen Bild steht). Jede Fassung
// lädt dieselbe Person neu ein; die Pause liegt über der Doppelklick-Sperre.
for (const modus of Object.keys(modi)) {
  for (const geraet of Object.keys(geraete)) {
    const p = await kontext(modus, geraet, zustand);
    bestaetigungFrisch();
    await geh(p, '/personen', 'Personen & Rechte');
    await p.getByRole('button', { name: 'Benutzer einladen' }).click();
    await p.getByRole('dialog').getByLabel('Name').fill('Nora Neu');
    await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('nora.neu@example.test');
    await p.getByRole('button', { name: 'Einladen', exact: true }).click();
    // Die Rückfrage davor bestätigt mailFrage selbst.
    await p.getByText('Nora Neu ist angelegt').waitFor();
    await p.getByRole('dialog').waitFor({ state: 'detached' });
    await p.evaluate(() => window.scrollTo(0, 0));
    await bild(p, 'einladung-erfolg', modus, geraet, false, ['[role="status"]']);
    await p.context().close();
    sql("DELETE FROM users WHERE email = 'nora.neu@example.test'");
    await new Promise((ok) => setTimeout(ok, 3500));
  }
}

await browser.close();
console.log(`${fertig.length} Bilder.`);
