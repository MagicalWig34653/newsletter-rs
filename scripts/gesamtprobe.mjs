// Gesamtprobe der ersten Stufe gegen den Compose-Stack. Aufruf nur über scripts/gesamtprobe.sh.
// Reihenfolge wie im Betrieb: erster Verwalter (Einrichtungslink + Passkey auf virtuellem Gerät), Assistent
// per OAuth verbinden, Mailchimp-Export importieren (Probelauf, dann speichern), Leser melden sich auf der
// Website an, bestätigen und melden sich ab, Newsletter über den Remote-MCP anlegen, Test-Mail, Freigabe,
// Versand in Portionen, Bericht. Nur erfundene Adressen unter example.test.
import { chromium } from './node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import http from 'node:http';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, chmodSync, rmSync } from 'node:fs';
import { join } from 'node:path';

const { BASE, MAILPIT_API: API, MAILPIT_UI: UI, IMPORT_DIR, COMPOSE_ENV, COMPOSE_DATEI, ROOT, STAND } = process.env;
const BILDER = join(ROOT, 'docs/bilder/gesamtprobe');
rmSync(BILDER, { recursive: true, force: true }); // keine Bilder älterer Läufe stehen lassen
mkdirSync(BILDER, { recursive: true });
const PRO_MINUTE = Number(process.env.GESAMTPROBE_PRO_MINUTE || 4);
const PRUEFER = 'pruefer@example.test';
const RUECKMELDUNG = 'rueckmeldung@example.test';
const CHEF = 'leitung@example.test';
const pause = (ms) => new Promise((r) => setTimeout(r, ms));
const START = Date.now();
const sek = () => Math.round((Date.now() - START) / 1000);

// ---------------------------------------------------------------- Mitschnitt
const protokoll = [
  '# Gesamtprobe erste Stufe (Mitschnitt)',
  '',
  'Erzeugt mit `scripts/gesamtprobe.sh` gegen den Stack aus `deploy/compose/compose.yaml` (Programm, MariaDB, Mailpit).',
  'Nur erfundene Adressen unter `example.test`; es geht keine Mail hinaus. Zeit in Sekunden seit Start des Laufs.',
  '',
];
const log = (...z) => {
  const t = `[+${String(sek()).padStart(4)} s] ${z.join(' ')}`;
  console.log(t);
  protokoll.push(`- ${t.replace(/^\[[^\]]*\] /, (m) => `\`${m.trim()}\` `)}`);
};
const stand = {}; // Zahlen für das Protokoll

// ---------------------------------------------------------------- Hilfen
const C = (...a) => execFileSync('docker', ['compose', '--env-file', COMPOSE_ENV, '-f', COMPOSE_DATEI, ...a], { encoding: 'utf8' });
const sql = (q) => C('exec', '-T', 'db', 'sh', '-c', `exec mariadb -N -B -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE" -e "${q}"`).trim();

async function alleMails(abfrage) {
  const r = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(abfrage)}&limit=500`)).json();
  return r.messages ?? [];
}
async function mail(to, betreff, ganz = false) {
  for (let i = 0; i < 300; i++) {
    const m = (await alleMails(`to:"${to}"`)).find((x) => x.Subject.includes(betreff));
    if (m) {
      const d = await (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
      return ganz ? d : d.Text;
    }
    await pause(200);
  }
  throw new Error(`Mail „${betreff}“ an ${to} nicht gefunden`);
}
const kopfzeilen = async (id) => (await fetch(`${API}/api/v1/message/${id}/headers`)).json();
function link(text, pfad) {
  const m = text.match(new RegExp(`https?://\\S+${pfad}\\?token=[A-Za-z0-9_%-]+`));
  assert.ok(m, `kein Link ${pfad} in:\n${text}`);
  return m[0];
}

const browser = await chromium.launch();
const fehler = [];
async function neueSeite(schema = 'light', breite = 1280, hoehe = 800) {
  const ctx = await browser.newContext({ locale: 'de-DE', colorScheme: schema, viewport: { width: breite, height: hoehe } });
  const p = await ctx.newPage();
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && fehler.push(`${p.url()}: ${m.text()}`));
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}
async function geraet(p, schluessel = []) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
  for (const credential of schluessel) await cdp.send('WebAuthn.addCredential', { authenticatorId, credential });
  return async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
}
let chefPasskey = [];
/** Neue Seite mit dem Passkey der Leitung, angemeldet (der Zähler wandert mit, sonst hielte der Server den Schlüssel für geklont). */
async function chefSeite(schema = 'light', breite = 1280, hoehe = 800) {
  const p = await neueSeite(schema, breite, hoehe);
  const schluessel = await geraet(p, chefPasskey);
  await p.goto(`${BASE}/verwaltung`);
  await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
  await p.getByRole('heading', { level: 1, name: 'Übersicht' }).waitFor();
  p.sichern = async () => (chefPasskey = await schluessel());
  return p;
}
async function bild(p, name, opt = {}) {
  await p.waitForLoadState('networkidle');
  await p.screenshot({ path: join(BILDER, `${name}.png`), ...opt });
}
async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

// ---------------------------------------------------------------- 0. Stack
log(`Stand: ${STAND}`);
log('Stack läuft:', C('ps', '--format', '{{.Service}}={{.Health}}').trim().split('\n').join(', '));
for (const pfad of ['/health', '/ready']) assert.equal((await fetch(`${BASE}${pfad}`)).status, 200, pfad);
const start = C('logs', 'app');
assert.ok(!start.includes('Passkeys sind aus'), 'Passkeys sind aus:\n' + start);
assert.ok(start.includes('MCP-Endpunkt'), 'MCP-Endpunkt fehlt im Log:\n' + start);
log('Programm meldet im Log den MCP-Endpunkt und keine Warnung zu Passkeys; /health und /ready 200.');

// ---------------------------------------------------------------- 1. Erster Verwalter
const ausgabe = C('exec', '-T', 'app', '/usr/local/bin/newsletter', 'benutzer', 'anlegen', '--email', CHEF, '--name', 'Leitung').trim();
const einrichtLink = ausgabe.split('\n').pop().trim();
assert.match(einrichtLink, new RegExp(`^${BASE}/verwaltung/einrichten\\?token=`), einrichtLink);
log('Erster Verwalter angelegt; Einrichtungslink ausgegeben (60 Minuten, einmalig).');
{
  const p = await neueSeite();
  const schluessel = await geraet(p);
  await p.goto(einrichtLink);
  await p.getByRole('heading', { name: /^Willkommen/ }).waitFor();
  await p.getByLabel('Name für dieses Gerät').fill('Büro-PC');
  await bild(p, '01-einrichten');
  await p.getByRole('button', { name: 'Passkey einrichten' }).click();
  await p.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await p.getByRole('heading', { level: 1, name: 'Übersicht' }).waitFor();
  chefPasskey = await schluessel();
  assert.equal(chefPasskey.length, 1);
  await p.goto(einrichtLink);
  await p.getByText('Der Link wurde schon verwendet oder ist ungültig.').waitFor();
  log('Passkey auf virtuellem Gerät eingerichtet, Verwaltung offen; zweites Öffnen des Links wird abgewiesen.');
  await p.context().close();
}
{
  // Abmelden und mit dem Passkey wieder anmelden.
  const p = await chefSeite();
  await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
  await p.getByRole('heading', { name: 'Anmelden' }).waitFor();
  await bild(p, '02-anmelden');
  await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
  await p.getByRole('heading', { level: 1, name: 'Übersicht' }).waitFor();
  await p.sichern();
  log('Abmelden und erneute Anmeldung mit dem Passkey funktionieren.');
  await p.context().close();
}

// ---------------------------------------------------------------- 2. Assistent verbindet sich (OAuth, Passkey)
let rueckruf;
const client = http.createServer((req, res) => {
  rueckruf = new URL(req.url, 'http://localhost').href;
  res.writeHead(200, { 'content-type': 'text/plain; charset=utf-8' }).end('zurück beim Assistenten');
});
await new Promise((r) => client.listen(0, '127.0.0.1', r));
const REDIRECT = `http://localhost:${client.address().port}/callback`;
const reg = await (
  await fetch(`${BASE}/oauth/register`, {
    method: 'POST',
    headers: { 'content-type': 'application/json' },
    body: JSON.stringify({ client_name: 'Assistent (Gesamtprobe)', redirect_uris: [REDIRECT] }),
  })
).json();
const verifier = 'gesamtprobe-' + 'v'.repeat(44);
const challenge = Buffer.from(await crypto.subtle.digest('SHA-256', new TextEncoder().encode(verifier))).toString('base64url');
let token;
{
  const p = await chefSeite('light', 1280, 760);
  await p.goto(`${BASE}/oauth/authorize?` + new URLSearchParams({
    response_type: 'code', client_id: reg.client_id, redirect_uri: REDIRECT, code_challenge: challenge,
    code_challenge_method: 'S256', resource: `${BASE}/mcp`, state: 'gesamtprobe',
  }));
  await p.getByText('Assistent (Gesamtprobe)').first().waitFor();
  await bild(p, '03-assistent-verbinden');
  await p.getByRole('button', { name: 'Mit Passkey anmelden und verbinden' }).click();
  await p.getByText('zurück beim Assistenten').waitFor();
  await p.sichern();
  const cb = new URL(rueckruf);
  assert.equal(cb.searchParams.get('state'), 'gesamtprobe');
  const t = await (await fetch(`${BASE}/oauth/token`, {
    method: 'POST',
    body: new URLSearchParams({ grant_type: 'authorization_code', code: cb.searchParams.get('code'), redirect_uri: REDIRECT, client_id: reg.client_id, code_verifier: verifier, resource: `${BASE}/mcp` }),
  })).json();
  token = t.access_token;
  assert.ok(token, JSON.stringify(t));
  client.close();
  await p.context().close();
}
let nr = 0;
async function rpc(method, params) {
  const r = await fetch(`${BASE}/mcp`, {
    method: 'POST',
    headers: { 'content-type': 'application/json', accept: 'application/json, text/event-stream', authorization: `Bearer ${token}` },
    body: JSON.stringify({ jsonrpc: '2.0', id: ++nr, method, params }),
  });
  assert.equal(r.status, 200, `${method}: ${r.status}`);
  return (await r.json()).result;
}
const gespraech = [];
async function werkzeug(name, args, fehlerErwartet = false) {
  const r = await rpc('tools/call', { name, arguments: args });
  const text = r.content[0].text;
  assert.equal(Boolean(r.isError), fehlerErwartet, `${name}: ${text}`);
  gespraech.push('', `\`${name}\`${r.isError ? ' (abgelehnt)' : ''}:`, '', ...text.split('\n').map((z) => `> ${z}`));
  return r.structuredContent;
}
const sagt = (satz) => gespraech.push('', `**Person:** „${satz}“`);
await rpc('initialize', { protocolVersion: '2025-06-18' });
const werkzeuge = (await rpc('tools/list', {})).tools.map((t) => t.name);
for (const n of ['entwurf_speichern', 'test_mail_senden', 'freigeben', 'anhalten', 'fortsetzen', 'newsletter_liste', 'bericht', 'import_mailchimp']) {
  assert.ok(werkzeuge.includes(n), `Werkzeug ${n} fehlt: ${werkzeuge}`);
}
log(`Assistent per OAuth verbunden (Passkey bestätigt); Werkzeuge: ${werkzeuge.join(', ')}.`);

// ---------------------------------------------------------------- 3. Import des Mailchimp-Exports (ZIP) über die Verwaltung
// Ein erfundener Export, so aufgebaut wie der von Mailchimp: ein ZIP mit je einer CSV je Status, nicht entpackt hochgeladen.
const kopf = 'Email Address,Vorname,Nachname,Straße,Geburtstag,MEMBER_RATING,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,LATITUDE,LONGITUDE,GMTOFF,DSTOFF,TIMEZONE,CC,REGION,LAST_CHANGED';
const hinten = 'LEID,EUID,NOTES,TAGS';
const namen = ['anna', 'bert', 'clara', 'dieter', 'elke', 'florian', 'gerda', 'hannes'];
const reihe = (email, vor, opt, conf, ip, mitte = '') =>
  `${email},${vor},Beispiel,,,2,${opt},${ip},${conf},${ip},,,,,,DE,,2026-01-05 08:00:00${mitte},1,abc123,,`;
const angemeldet = namen.map((n, i) => reihe(`probe-${n}@example.test`, n[0].toUpperCase() + n.slice(1), `2024-0${(i % 9) + 1}-01 12:00:00`, `2024-0${(i % 9) + 1}-01 12:05:00`, `192.0.2.${10 + i}`));
angemeldet.push(reihe(' PROBE-Anna@Example.test ', 'Anna', '2025-01-01 00:00:00', '2025-01-01 00:01:00', '192.0.2.30')); // Duplikat mit Leerzeichen und Großschreibung
angemeldet.push(reihe('probe-ohne-bestaetigung@example.test', 'Otto', '2024-02-01 08:00:00', '', '192.0.2.31')); // Anmeldung ohne Bestätigungszeit
const exportOrdner = join(IMPORT_DIR, 'export');
mkdirSync(join(exportOrdner, 'SMS'), { recursive: true });
const exportId = 'f1e2d3c4b5';
const csv = {
  [`subscribed_email_audience_export_${exportId}.csv`]: [`${kopf},${hinten}`, ...angemeldet],
  [`unsubscribed_email_audience_export_${exportId}.csv`]: [`${kopf},UNSUB_TIME,UNSUB_CAMPAIGN_TITLE,UNSUB_CAMPAIGN_ID,UNSUB_REASON,UNSUB_REASON_OTHER,${hinten}`,
    reihe('probe-abgemeldet1@example.test', 'Dora', '2023-05-01 10:00:00', '2023-05-01 10:01:00', '192.0.2.40', ',2025-02-01 10:00:00,,,NORMAL,'),
    reihe('probe-abgemeldet2@example.test', 'Emil', '2022-01-01 10:00:00', '2022-01-01 10:01:00', '192.0.2.41', ',2025-03-01 10:00:00,,,OTHER,zu oft')],
  [`cleaned_email_audience_export_${exportId}.csv`]: [`${kopf},CLEAN_TIME,CLEAN_CAMPAIGN_TITLE,CLEAN_CAMPAIGN_ID,${hinten}`,
    reihe('probe-bereinigt@example.test', 'Frieda', '2021-01-01 10:00:00', '2021-01-01 10:01:00', '192.0.2.42', ',2025-05-01 10:00:00,,')],
  [`nonsubscribed_email_audience_export_${exportId}.csv`]: [`${kopf},${hinten}`, reihe('probe-nie@example.test', 'Nie', '', '', '192.0.2.43')],
  'SMS/sms_audience_export.csv': ['Source,SMS Phone Number'],
};
for (const [n, z] of Object.entries(csv)) writeFileSync(join(exportOrdner, n), '﻿' + z.join('\n') + '\n');
const ZIP = join(IMPORT_DIR, 'mailchimp.zip');
execFileSync('zip', ['-q', '-r', ZIP, ...Object.keys(csv)], { cwd: exportOrdner });
chmodSync(ZIP, 0o644);
const UNBEKANNT = join(ROOT, 'tests/fixtures/mailchimp/audience_export_unbekannt.zip');

async function importSeite(schema, breite, hoehe) {
  const p = await chefSeite(schema, breite, hoehe);
  await nav(p, 'Import');
  await p.getByLabel('ZIP-Datei aus Mailchimp').waitFor();
  return p;
}
async function probelauf(p) {
  await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(ZIP);
  await p.getByRole('button', { name: 'Probelauf' }).click();
  await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
  // Erst fotografieren, wenn beide Knöpfe wieder aktiv sind und der Zeiger nicht auf einem liegt (sonst wirkt
  // „Import ausführen“ auf dem Bild gesperrt).
  await p.waitForFunction(() => [...document.querySelectorAll('button')].filter((b) => /^(Probelauf|Import ausführen)$/.test(b.textContent.trim())).every((b) => !b.disabled));
  await p.mouse.move(1, 1);
  await p.waitForTimeout(400);
}
// Probelauf auf dem Handy und dunkel (speichert nichts), danach der volle Ablauf hell am Rechner.
{
  const p = await importSeite('light', 390, 844);
  await probelauf(p);
  assert.equal(await p.evaluate(() => document.documentElement.scrollWidth), 390, 'Import am Handy ohne Querscrollen');
  await bild(p, '31-import-probelauf-handy', { fullPage: true });
  await p.sichern();
  await p.context().close();
}
{
  const p = await importSeite('dark', 1280, 900);
  await probelauf(p);
  await bild(p, '31-import-probelauf-dunkel', { fullPage: true });
  await p.sichern();
  await p.context().close();
}
assert.equal(sql('SELECT COUNT(*) FROM contacts'), '0', 'Probelauf speichert nichts');
{
  const p = await importSeite('light', 1280, 900);
  await bild(p, '30-import-leer', { fullPage: true });
  await probelauf(p);
  stand.probelauf = await p.locator('main').innerText();
  await bild(p, '31-import-probelauf', { fullPage: true });
  await p.getByRole('button', { name: 'Import ausführen' }).click();
  await p.getByText('Import ausgeführt und gespeichert.').waitFor();
  // Nach dem Import ist „Import ausführen“ gesperrt; erst fotografieren, wenn der Knopf eingeschwungen ist.
  await p.getByRole('button', { name: 'Import ausführen' }).and(p.locator(':disabled')).waitFor();
  await p.mouse.move(1, 1);
  await p.waitForTimeout(1000);
  await bild(p, '32-import-erfolg', { fullPage: true });
  await p.getByLabel('ZIP-Datei aus Mailchimp').setInputFiles(UNBEKANNT);
  await p.getByRole('button', { name: 'Probelauf' }).click();
  await p.getByText('keiner Art zuzuordnen').waitFor();
  await bild(p, '33-import-fehler', { fullPage: true });
  await p.sichern();
  await p.context().close();
}
stand.importiert = sql('SELECT status, COUNT(*) FROM contacts GROUP BY status ORDER BY status').replace(/\t/g, '=').split('\n').join(', ');
assert.equal(stand.importiert, 'cleaned=1, subscribed=9, unsubscribed=2');
assert.match(stand.probelauf, /Nicht übernommen/);
assert.match(stand.probelauf, /nonsubscribed_email_audience_export_f1e2d3c4b5\.csv/);
log('Import über Verwaltung → Import (Weg A): ZIP nicht entpackt gewählt, Probelauf (nichts gespeichert, Seite zeigt je Status die Zahlen, „Nicht übernommen“ nennt nonsubscribed und SMS), danach gespeichert; ein ZIP mit unbekannter Datei bricht mit Meldung ab. Kontakte nach Status:', stand.importiert);
// Weg B auf dem Server (nur Compose): Unterkommando im Container; der zweite Probelauf nach dem Import zeigt 0 neu, 0 geändert.
const wegB = C('run', '--rm', '--no-deps', '-v', `${IMPORT_DIR}:/import:ro`, 'app', 'import', 'mailchimp', '--zip', '/import/mailchimp.zip', '--zeitzone', 'Europe/Berlin');
stand.wegB = wegB.trim();
assert.match(wegB, /Trockenlauf/);
assert.match(wegB, /Neu angelegt:\s*0\b/);
log('Weg B (`C run … app import mailchimp --zip`): zweiter Probelauf nach dem Import meldet Trockenlauf, neu angelegt 0.');

// ---------------------------------------------------------------- 4. Anmeldung, Bestätigung, Abmeldung über die Website
// Je Leser eigene Leser-IP (X-Forwarded-For vom Proxy, wie auf dem Server). Die Leserseiten werden am Rechner hell,
// am Rechner dunkel und auf dem Handy (390 px) aufgenommen.
const leser = ['lena', 'moritz', 'nora', 'oskar', 'paula'].map((n) => `web-${n}@example.test`);
const ipVon = (i) => `198.51.100.${40 + i}`;
async function anmeldenImBrowser(email, schema, breite, hoehe, name, mitAbmelden = false) {
  const p = await neueSeite(schema, breite, hoehe);
  await p.goto(`${BASE}/anmelden?quelle=gesamtprobe`);
  await p.getByRole('heading', { level: 1, name: 'Newsletter', exact: true }).waitFor();
  await p.fill('#email', email);
  await p.click('#einwilligung');
  await bild(p, `04-anmelden-ausgefuellt${name}`);
  await p.click('button[type=submit]');
  await p.locator('h1').filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await bild(p, `05-anmelden-danke${name}`);
  const l = link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen');
  assert.ok(l.startsWith(BASE), `Link zeigt nicht auf die öffentliche Adresse: ${l}`);
  await p.goto(l);
  await p.locator('h1').filter({ hasText: 'Anmeldung bestätigen' }).waitFor();
  await bild(p, `06-bestaetigen${name}`);
  await p.click('button[type=submit]');
  await p.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
  await bild(p, `07-bestaetigt${name}`);
  if (mitAbmelden) {
    await p.goto(link(await mail(email, 'Willkommen'), '/abmelden'));
    await p.locator('h1').filter({ hasText: 'Newsletter abbestellen' }).waitFor();
    await bild(p, `08-abmelden${name}`);
    await p.click('button[type=submit]');
    await p.locator('h1').filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
    await bild(p, `09-abgemeldet${name}`);
  }
  await p.context().close();
}
await anmeldenImBrowser(leser[0], 'light', 1280, 800, '');
await anmeldenImBrowser(leser[3], 'dark', 1280, 800, '-dunkel');
await anmeldenImBrowser(leser[4], 'light', 390, 844, '-handy', true);
// Weitere Leser über die Endpunkte.
for (const i of [1, 2]) {
  const email = leser[i];
  const h = { 'content-type': 'application/json', origin: BASE, 'x-forwarded-for': ipVon(i) };
  const a = await fetch(`${BASE}/api/anmelden`, { method: 'POST', headers: h, body: JSON.stringify({ email, einwilligung: true, quelle: 'gesamtprobe' }) });
  assert.equal(a.status, 200, `anmelden ${email}: ${await a.text()}`);
  const tok = new URL(link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen')).searchParams.get('token');
  const b = await fetch(`${BASE}/api/bestaetigen`, { method: 'POST', headers: h, body: JSON.stringify({ token: tok }) });
  assert.equal(b.status, 200, `bestätigen ${email}: ${await b.text()}`);
}
for (const e of leser) await mail(e, 'Willkommen');
log(`${leser.length} Leser angemeldet und bestätigt (3 über die Seite am Rechner hell, dunkel und auf dem Handy, 2 über /api/anmelden und /api/bestaetigen); Willkommens-Mails liegen in Mailpit.`);
// Leser-IP (Anleitung, Schritt 5): bei den Endpunkt-Anmeldungen steht die weitergegebene IP, nicht die des Proxys.
const ips = sql(`SELECT email, signup_ip FROM contacts WHERE email LIKE 'web-%' ORDER BY email`).split('\n').map((z) => z.split('\t'));
stand.ips = ips.map(([e, ip]) => `${e}=${ip}`).join(', ');
for (const i of [1, 2]) assert.equal(ips.find(([x]) => x === leser[i])[1], ipVon(i), `Leser-IP von ${leser[i]}`);
log('Leser-IP gespeichert wie vom Proxy gemeldet (Endpunkt-Anmeldungen); Anmeldungen ohne Proxy-Kopf tragen die Adresse des Docker-Gateways:', stand.ips);

// Abmeldung über den Link in der Willkommens-Mail (Seite) und per One-Click (RFC 8058, Kopfzeile List-Unsubscribe-Post).
{
  const p = await neueSeite();
  await p.goto(link(await mail(leser[1], 'Willkommen'), '/abmelden'));
  await p.locator('h1').filter({ hasText: 'Newsletter abbestellen' }).waitFor();
  await bild(p, '08-abmelden');
  await p.click('button[type=submit]');
  await p.locator('h1').filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
  await bild(p, '09-abgemeldet');
  await p.context().close();
}
{
  const d = await mail(leser[2], 'Willkommen', true);
  const kopf = await kopfzeilen(d.ID);
  const lu = (kopf['List-Unsubscribe'] ?? [])[0] ?? '';
  const url = lu.match(/<(https?:[^>]+)>/)?.[1];
  assert.ok(url, 'List-Unsubscribe fehlt: ' + JSON.stringify(kopf));
  assert.deepEqual(kopf['List-Unsubscribe-Post'], ['List-Unsubscribe=One-Click']);
  const r = await fetch(url, { method: 'POST', headers: { 'content-type': 'application/x-www-form-urlencoded', 'x-forwarded-for': ipVon(9) }, body: 'List-Unsubscribe=One-Click' });
  assert.equal(r.status, 200, `One-Click: ${r.status}`);
}
for (const i of [1, 2, 4]) assert.equal(sql(`SELECT status FROM contacts WHERE email='${leser[i]}'`), 'unsubscribed');
log(`Abmeldung per Link-Seite (${leser[1]}, ${leser[4]}) und per One-Click aus dem Mailkopf (${leser[2]}) wirkt.`);
const erwartet = namen.length + 1 + 2; // Import (inkl. ohne Bestätigungszeit) + 2 verbliebene Leser
assert.equal(sql("SELECT COUNT(*) FROM contacts WHERE status='subscribed'"), String(erwartet));
stand.empfaenger = erwartet;

// ---------------------------------------------------------------- 5. Newsletter über den Assistenten
const betreff = 'Neue Sprechzeiten ab Januar';
const text = 'Guten Tag,\n\nab Januar öffnen wir montags schon um 8 Uhr.\n\nHerzliche Grüße\nBeispielpraxis\n';
const html = '<h1 style="font-size:22px;color:#0054a3">Neue Sprechzeiten</h1><p>Guten Tag,</p><p>ab Januar öffnen wir montags schon um <b>8 Uhr</b>.</p><p>Herzliche Grüße<br>Beispielpraxis</p>';
sagt('Mach daraus einen Newsletter: Betreff „Neue Sprechzeiten ab Januar“, ab Januar öffnen wir montags schon um 8 Uhr.');
const { id } = await werkzeug('entwurf_speichern', { betreff, text, html });
sagt('Schick mir eine Test-Mail.');
// Freigabe ohne Test-Mail ist nicht möglich.
await werkzeug('freigeben', { id, freigabe_code: '000000' }, true);
await werkzeug('test_mail_senden', { id, adresse: PRUEFER });
const testmail = await mail(PRUEFER, `[Test] ${betreff}`, true);
const freigabe = testmail.Text.match(/Freigabe-Code: (\d{6})/)?.[1];
assert.ok(freigabe, testmail.Text);
assert.match(testmail.Text, new RegExp(`an ${stand.empfaenger} angemeldete Empfänger`), 'Empfängerzahl in der Test-Mail');
log(`Test-Mail an ${PRUEFER} in Mailpit; Freigabe-Code ${freigabe}; nennt ${stand.empfaenger} Empfänger.`);
assert.equal((await alleMails(`subject:"${betreff}"`)).filter((m) => m.Subject === betreff).length, 0, "bis hierher nichts an Abonnenten");

// Bilder der Mails und der Verwaltung vor dem Versand.
async function mailpitBild(name, schema, suche, pfad = '') {
  const p = await neueSeite(schema, 1280, 800);
  await p.goto(`${UI}${pfad}`);
  if (suche) {
    await p.getByPlaceholder(/Search/i).fill(suche);
    await p.keyboard.press('Enter');
  }
  await pause(800);
  await bild(p, name);
  await p.context().close();
}
async function mailpitNachricht(name, schema, mid) {
  const p = await neueSeite(schema, 1280, 900);
  await p.goto(`${UI}/view/${mid}`);
  await pause(1200);
  await bild(p, name);
  await p.context().close();
}
const tm = (await alleMails(`to:"${PRUEFER}"`)).find((m) => m.Subject.includes('[Test]'));
await mailpitNachricht('10-mailpit-test-mail-hell', 'light', tm.ID);

// ---------------------------------------------------------------- 6. Freigabe und Versand in Portionen
sagt(`Passt. An alle senden, Code ${freigabe}.`);
const t0 = Date.now();
await werkzeug('freigeben', { id, freigabe_code: freigabe });
const zeitpunkte = []; // [Sekunden seit Freigabe, Zahl der Mails an Abonnenten]
const alleAn = async () => (await alleMails(`subject:"${betreff}"`)).filter((m) => m.Subject === betreff);
let zwischenbild = false;
for (let i = 0; i < 400; i++) {
  const n = (await alleAn()).length;
  const s = Math.round((Date.now() - t0) / 1000);
  if (!zeitpunkte.length || zeitpunkte.at(-1)[1] !== n) zeitpunkte.push([s, n]);
  if (n >= PRO_MINUTE && n < stand.empfaenger && !zwischenbild) {
    zwischenbild = true;
    sagt('Wie weit ist der Versand?');
    await werkzeug('bericht', { id });
    const p = await chefSeite('light', 1280, 800);
    await nav(p, 'Versände');
    await p.getByText(betreff).first().click();
    await pause(1000);
    await bild(p, '11-versand-laeuft');
    await p.sichern();
    await p.context().close();
  }
  if (n >= stand.empfaenger) break;
  await pause(2000);
}
const gesendet = await alleAn();
assert.equal(gesendet.length, stand.empfaenger, 'alle Empfänger bekommen den Newsletter');
stand.portionen = zeitpunkte;
log('Versandverlauf (Sekunden nach Freigabe → Mails an Abonnenten):', zeitpunkte.map(([s, n]) => `${s} s → ${n}`).join('; '));
// Grenze je Minute: in keinem Zeitfenster von 58 s mehr als PRO_MINUTE Mails (Zeitpunkte aus Mailpit).
const zeiten = gesendet.map((m) => Date.parse(m.Created)).sort((a, b) => a - b);
let spitze = 0;
for (const [i, z] of zeiten.entries()) spitze = Math.max(spitze, zeiten.filter((x) => x >= z && x < z + 58000).length, i * 0);
stand.spitze = spitze;
assert.ok(spitze <= PRO_MINUTE, `Grenze je Minute ${PRO_MINUTE} überschritten: ${spitze}`);
log(`Grenze NEWSLETTER_SEND_PER_MINUTE=${PRO_MINUTE}: höchstens ${spitze} Mails in 58 Sekunden; Versand insgesamt ${Math.round((zeiten.at(-1) - zeiten[0]) / 1000)} s.`);
// Wer bekommt ihn, wer nicht.
const empf = new Set(gesendet.flatMap((m) => m.To.map((t) => t.Address)));
for (const n of namen) assert.ok(empf.has(`probe-${n}@example.test`), `probe-${n} fehlt`);
assert.ok(empf.has('probe-ohne-bestaetigung@example.test'));
assert.ok(empf.has(leser[0]) && empf.has(leser[3]));
for (const nein of [leser[1], leser[2], leser[4], 'probe-abgemeldet1@example.test', 'probe-abgemeldet2@example.test', 'probe-bereinigt@example.test', PRUEFER]) {
  assert.ok(!empf.has(nein), `${nein} darf den Newsletter nicht bekommen`);
}
log('Empfänger stimmen: alle Abonnenten (Import und Website) bekommen ihn, Abgemeldete, Bereinigte und die Prüfadresse nicht.');
// Jede Newsletter-Mail trägt Abmelde-Link und One-Click-Kopfzeilen.
const eine = await (await fetch(`${API}/api/v1/message/${gesendet[0].ID}`)).json();
assert.match(eine.Text, /\/abmelden\?token=/);
assert.deepEqual((await kopfzeilen(gesendet[0].ID))['List-Unsubscribe-Post'], ['List-Unsubscribe=One-Click']);

const rueck = await mail(RUECKMELDUNG, 'Versand abgeschlossen', true);
log(`Rückmeldung „${rueck.Subject}“ an ${RUECKMELDUNG} in Mailpit.`);
sagt('Wie lief der Versand?');
await werkzeug('newsletter_liste', {});
const bericht = await werkzeug('bericht', { id });
for (let i = 0; i < 30 && sql(`SELECT status FROM campaigns WHERE id=${id}`) !== 'done'; i++) await pause(1000);
assert.equal(sql(`SELECT status FROM campaigns WHERE id=${id}`), 'done');
log('Newsletter in der Datenbank im Zustand „done“; Bericht des Assistenten siehe unten.');

// Zweiter Versand an dieselben Leute wird abgelehnt (kein Doppelversand).
sagt(`Noch mal an alle, Code ${freigabe}.`);
await werkzeug('freigeben', { id, freigabe_code: freigabe }, true);
assert.equal((await alleAn()).length, stand.empfaenger, 'kein Doppelversand');
log('Zweite Freigabe derselben Fassung wird abgelehnt; keine Doppel-Mails.');

// Schutzfunktionen aus Sicht der Person in der Verwaltung: ein neuer Entwurf lässt sich ohne Test-Mail nicht freigeben,
// mit falschem Code auch nicht (nichts geht raus).
sagt('Mach noch einen Entwurf „Erinnerung Grippeimpfung“.');
const zweiter = await werkzeug('entwurf_speichern', { betreff: 'Erinnerung Grippeimpfung', text: 'Guten Tag,\n\ndie Grippeimpfung ist wieder möglich.\n\nHerzliche Grüße\nBeispielpraxis\n' });
{
  const p = await chefSeite('light', 1280, 900);
  await p.goto(`${BASE}/verwaltung/versaende/${zweiter.id}`);
  await p.getByRole('heading', { level: 1, name: 'Erinnerung Grippeimpfung' }).waitFor();
  assert.ok(await p.getByRole('button', { name: 'Freigeben und versenden' }).isDisabled(), 'ohne Test keine Freigabe');
  await bild(p, '40-schutz-ohne-test-mail', { fullPage: true });
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText(`Test-Mail an ${CHEF} verschickt.`).waitFor();
  const code = (await mail(CHEF, 'Erinnerung Grippeimpfung')).match(/\b(\d{6})\b/)?.[1];
  assert.ok(code);
  await p.getByLabel('Code aus der Test-Mail').fill(code === '000000' ? '111111' : '000000');
  await p.getByRole('button', { name: 'Freigeben und versenden' }).click();
  await p.getByRole('alert').waitFor();
  await bild(p, '41-schutz-falscher-code', { fullPage: true });
  await p.sichern();
  await p.context().close();
}
assert.equal(sql(`SELECT status FROM campaigns WHERE id=${zweiter.id}`), 'draft', 'falscher Code gibt nichts frei');
assert.equal((await alleMails('subject:"Erinnerung Grippeimpfung"')).filter((m) => m.Subject === 'Erinnerung Grippeimpfung' && !m.To.some((t) => t.Address === CHEF)).length, 0, 'nichts an Abonnenten');
log('Schutz in der Verwaltung: ohne Test-Mail ist „Freigeben und versenden“ gesperrt, mit falschem Code erscheint ein Hinweis; der Entwurf bleibt Entwurf, nichts geht an Abonnenten.');

// ---------------------------------------------------------------- 7. Bilder: Verwaltung und Mailpit
const mailpitListe = async (name, schema) => mailpitBild(name, schema, '', '/');
await mailpitListe('12-mailpit-postfach-hell', 'light');
const nl = (await alleAn())[0];
await mailpitNachricht('13-mailpit-newsletter-hell', 'light', nl.ID);
const rm = (await alleMails(`to:"${RUECKMELDUNG}"`))[0];
await mailpitNachricht('14-mailpit-rueckmeldung-hell', 'light', rm.ID);
for (const schema of ['light', 'dark']) {
  const s = schema === 'light' ? 'hell' : 'dunkel';
  const p = await chefSeite(schema, 1280, 900);
  await bild(p, `20-verwaltung-uebersicht-${s}`, { fullPage: true });
  await nav(p, 'Empfänger');
  await p.getByText(leser[0]).first().waitFor();
  await bild(p, `21-verwaltung-empfaenger-${s}`, { fullPage: true });
  await nav(p, 'Versände');
  await p.getByText(betreff).first().waitFor();
  await bild(p, `22-verwaltung-versaende-${s}`, { fullPage: true });
  await p.getByText(betreff).first().click();
  await pause(1000);
  await bild(p, `23-verwaltung-versand-bericht-${s}`, { fullPage: true });
  await nav(p, 'Personen & Rechte');
  await pause(800);
  await bild(p, `25-verwaltung-personen-${s}`, { fullPage: true });
  await nav(p, 'Einstellungen');
  await pause(800);
  await bild(p, `26-verwaltung-einstellungen-${s}`, { fullPage: true });
  await p.sichern();
  await p.context().close();
}
{
  const p = await chefSeite('light', 390, 844);
  await bild(p, '27-verwaltung-uebersicht-handy');
  await nav(p, 'Versände');
  await p.getByText(betreff).first().click();
  await pause(800);
  await bild(p, '28-verwaltung-versand-handy', { fullPage: true });
  await p.sichern();
  await p.context().close();
}
log('Bilder der Verwaltung (hell/dunkel, Desktop und Handy) und der Mailpit-Ansichten geschrieben.');

// ---------------------------------------------------------------- Ergebnis
await browser.close();
assert.deepEqual(fehler, [], `Fehler in der Konsole:\n${fehler.join('\n')}`);
const logApp = C('logs', 'app');
const warnungen = logApp.split('\n').filter((z) => /\b(ERROR|WARN)\b/.test(z));
log(`Log des Programms: ${warnungen.length} Zeilen mit WARN/ERROR.`);
protokoll.push('', '## Zahlen', '', '```json', JSON.stringify(stand, null, 2), '```');
if (warnungen.length) protokoll.push('', '## WARN/ERROR im Log des Programms', '', '```', ...warnungen.slice(0, 30), '```');
protokoll.push('', '## Gespräch mit dem Assistenten (Werkzeug-Antworten wörtlich)', ...gespraech);
writeFileSync(join(ROOT, 'docs/abnahme/gesamtprobe-ablauf.md'), protokoll.join('\n') + '\n');
console.log('Gesamtprobe grün.');
