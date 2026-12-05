// Gesamtprobe der ersten Stufe gegen den Compose-Stack. Aufruf nur über scripts/gesamtprobe.sh.
// Reihenfolge wie im Betrieb: erster Verwalter (Einrichtungslink + Passkey auf virtuellem Gerät), Assistent
// per OAuth verbinden, Mailchimp-Export importieren (Probelauf, dann speichern), Leser melden sich auf der
// Website an, bestätigen und melden sich ab, Newsletter über den Remote-MCP anlegen, Test-Mail, Freigabe,
// Versand in Portionen, Bericht. Nur erfundene Adressen unter example.test.
import { chromium } from './node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import http from 'node:http';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync, chmodSync } from 'node:fs';
import { join } from 'node:path';

const { BASE, MAILPIT_API: API, MAILPIT_UI: UI, IMPORT_DIR, COMPOSE_ENV, COMPOSE_OVERRIDE, COMPOSE_DATEI, ROOT } = process.env;
const BILDER = join(ROOT, 'docs/bilder/gesamtprobe');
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
  'Erzeugt mit `scripts/gesamtprobe.sh` gegen den Stack aus `deploy/compose.beispiel.yml` (Programm, MariaDB, Mailpit).',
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
const C = (...a) => execFileSync('docker', ['compose', '--env-file', COMPOSE_ENV, '-f', COMPOSE_DATEI, '-f', COMPOSE_OVERRIDE, ...a], { encoding: 'utf8' });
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
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

// ---------------------------------------------------------------- 0. Stack
log('Stack läuft:', C('ps', '--format', '{{.Service}}={{.Health}}').trim().split('\n').join(', '));
assert.equal((await fetch(`${BASE}/healthz`)).status, 200);
const start = C('logs', 'app');
assert.ok(!start.includes('Passkeys sind aus'), 'Passkeys sind aus:\n' + start);
assert.ok(start.includes('MCP-Endpunkt'), 'MCP-Endpunkt fehlt im Log:\n' + start);
log('Programm meldet im Log den MCP-Endpunkt und keine Warnung zu Passkeys; /healthz 200.');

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

// ---------------------------------------------------------------- 3. Import eines Mailchimp-Beispielexports
const kopfAn = 'Email Address,First Name,Last Name,MEMBER_RATING,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,LATITUDE,LONGITUDE,GMTOFF,DSTOFF,TIMEZONE,CC,REGION,LAST_CHANGED,LEID,EUID,NOTES,TAGS';
const namen = ['anna', 'bert', 'clara', 'dieter', 'elke', 'florian', 'gerda', 'hannes'];
const zeilenAn = namen.map((n, i) => `probe-${n}@example.test,${n[0].toUpperCase()}${n.slice(1)},Beispiel,2,2024-0${(i % 9) + 1}-01 12:00:00,192.0.2.${10 + i},2024-0${(i % 9) + 1}-01 12:05:00,192.0.2.${10 + i},,,,,,DE,,2025-01-01 00:00:00,${i},x${i},,`);
zeilenAn.push(` PROBE-Anna@Example.test ,Anna,Beispiel,2,2025-01-01 00:00:00,192.0.2.30,2025-01-01 00:01:00,192.0.2.30,,,,,,DE,,2025-01-01 00:00:00,20,x20,,`); // Duplikat mit Leerzeichen und Großschreibung
zeilenAn.push('probe-ohne-bestaetigung@example.test,Otto,Beispiel,2,2024-02-01 08:00:00,192.0.2.31,,,,,,,,DE,,2025-01-01 00:00:00,21,x21,,');
const dateien = {
  'angemeldet.csv': '﻿' + [kopfAn, ...zeilenAn].join('\n') + '\n',
  'abgemeldet.csv': ['Email Address,First Name,OPTIN_TIME,OPTIN_IP,CONFIRM_TIME,CONFIRM_IP,LEID,EUID,NOTES,TAGS,UNSUB_TIME,UNSUB_CAMPAIGN_TITLE,UNSUB_CAMPAIGN_ID,UNSUB_REASON,UNSUB_REASON_OTHER',
    'probe-abgemeldet1@example.test,Dora,2023-05-01 10:00:00,,2023-05-01 10:01:00,,30,d,,,2025-02-01 10:00:00,Neuigkeiten Februar,c1,NORMAL,',
    'probe-abgemeldet2@example.test,Emil,2022-01-01 10:00:00,,2022-01-01 10:01:00,,31,e,,,2025-03-01 10:00:00,Neuigkeiten März,c2,OTHER,zu oft'].join('\n') + '\n',
  'bereinigt.csv': ['Email Address,First Name,OPTIN_TIME,CONFIRM_TIME,LEID,EUID,CLEAN_TIME,CLEAN_CAMPAIGN_TITLE,CLEAN_CAMPAIGN_ID',
    'probe-bereinigt@example.test,Frieda,2021-01-01 10:00:00,2021-01-01 10:01:00,32,f,2025-05-01 10:00:00,Neuigkeiten Mai,c4'].join('\n') + '\n',
};
for (const [n, inhalt] of Object.entries(dateien)) {
  writeFileSync(join(IMPORT_DIR, n), inhalt);
  chmodSync(join(IMPORT_DIR, n), 0o644);
}
sagt('Importiere bitte die Mailchimp-Dateien angemeldet.csv, abgemeldet.csv und bereinigt.csv (Zeitzone Europe/Berlin).');
const dateiArgs = { angemeldet: 'angemeldet.csv', abgemeldet: 'abgemeldet.csv', bereinigt: 'bereinigt.csv', zeitzone: 'Europe/Berlin' };
const probe = await werkzeug('import_mailchimp', dateiArgs);
assert.equal(sql('SELECT COUNT(*) FROM contacts'), '0', 'Probelauf speichert nichts');
const code = probe?.ausfuehren_code ?? (gespraech.join('\n').match(/Code[^\d]{0,40}(\d{4,})/) ?? [])[1];
assert.ok(code, 'kein Code im Probelauf: ' + JSON.stringify(probe));
sagt('Das passt, bitte speichern.');
await werkzeug('import_mailchimp', { ...dateiArgs, ausfuehren_code: String(code) });
stand.importiert = sql('SELECT status, COUNT(*) FROM contacts GROUP BY status ORDER BY status').replace(/\t/g, '=').split('\n').join(', ');
log('Import mit Probelauf (nichts gespeichert) und danach mit Code gespeichert. Kontakte nach Status:', stand.importiert);
assert.equal(sql("SELECT COUNT(*) FROM contacts WHERE status='subscribed'"), String(namen.length + 1), 'angemeldet: 8 + 1 ohne Bestätigungszeit (Duplikat zählt einmal)');

// ---------------------------------------------------------------- 4. Anmeldung, Bestätigung, Abmeldung über die Website
const leser = ['lena', 'moritz', 'nora', 'oskar'].map((n) => `web-${n}@example.test`);
const ipVon = (i) => `198.51.100.${40 + i}`;
{
  const p = await neueSeite();
  await p.goto(`${BASE}/anmelden?quelle=gesamtprobe`);
  await p.getByRole('heading', { level: 1, name: 'Newsletter', exact: true }).waitFor();
  await p.fill('#email', leser[0]);
  await p.click('#einwilligung');
  await bild(p, '04-anmelden-ausgefuellt');
  await p.click('button[type=submit]');
  await p.locator('h1').filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await bild(p, '05-anmelden-danke');
  const l = link(await mail(leser[0], 'Bitte bestätigen Sie'), '/bestaetigen');
  assert.ok(l.startsWith(BASE), `Link zeigt nicht auf die öffentliche Adresse: ${l}`);
  await p.goto(l);
  await p.locator('h1').filter({ hasText: 'Anmeldung bestätigen' }).waitFor();
  await bild(p, '06-bestaetigen');
  await p.click('button[type=submit]');
  await p.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
  await bild(p, '07-bestaetigt');
  await p.context().close();
}
// Weitere Leser über die Endpunkte, jeder mit eigener Leser-IP (X-Forwarded-For vom Proxy).
for (const [i, email] of leser.entries()) {
  if (i === 0) continue;
  const h = { 'content-type': 'application/json', origin: BASE, 'x-forwarded-for': ipVon(i) };
  const a = await fetch(`${BASE}/api/anmelden`, { method: 'POST', headers: h, body: JSON.stringify({ email, einwilligung: true, quelle: 'gesamtprobe' }) });
  assert.equal(a.status, 200, `anmelden ${email}: ${await a.text()}`);
  const tok = new URL(link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen')).searchParams.get('token');
  const b = await fetch(`${BASE}/api/bestaetigen`, { method: 'POST', headers: h, body: JSON.stringify({ token: tok }) });
  assert.equal(b.status, 200, `bestätigen ${email}: ${await b.text()}`);
}
for (const e of leser) await mail(e, 'Willkommen');
log(`${leser.length} Leser über /api/anmelden und /api/bestaetigen angemeldet; Willkommens-Mails liegen in Mailpit.`);
// Leser-IP (Deploy-Anleitung, Schritt 5.4): bei den Endpunkt-Anmeldungen steht die weitergegebene IP, nicht die des Proxys.
const ips = sql(`SELECT email, signup_ip FROM contacts WHERE email LIKE 'web-%' ORDER BY email`).split('\n').map((z) => z.split('\t'));
stand.ips = ips.map(([e, ip]) => `${e}=${ip}`).join(', ');
for (const [i, e] of leser.entries()) if (i > 0) assert.equal(ips.find(([x]) => x === e)[1], ipVon(i), `Leser-IP von ${e}`);
log('Leser-IP gespeichert wie vom Proxy gemeldet:', stand.ips);

// Abmeldung über den Link in der Willkommens-Mail (Seite) und per One-Click (RFC 8058, Kopfzeile List-Unsubscribe-Post).
{
  const p = await neueSeite();
  const l = link(await mail(leser[1], 'Willkommen'), '/abmelden');
  await p.goto(l);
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
assert.equal(sql(`SELECT status FROM contacts WHERE email='${leser[1]}'`), 'unsubscribed');
assert.equal(sql(`SELECT status FROM contacts WHERE email='${leser[2]}'`), 'unsubscribed');
log(`Abmeldung per Link-Seite (${leser[1]}) und per One-Click aus dem Mailkopf (${leser[2]}) wirkt.`);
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
await mailpitNachricht('10-mailpit-test-mail-dunkel', 'dark', tm.ID);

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
for (const nein of [leser[1], leser[2], 'probe-abgemeldet1@example.test', 'probe-abgemeldet2@example.test', 'probe-bereinigt@example.test', PRUEFER]) {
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

// ---------------------------------------------------------------- 7. Bilder: Verwaltung und Mailpit
const mailpitListe = async (name, schema) => mailpitBild(name, schema, '', '/');
await mailpitListe('12-mailpit-postfach-hell', 'light');
await mailpitListe('12-mailpit-postfach-dunkel', 'dark');
const nl = (await alleAn())[0];
await mailpitNachricht('13-mailpit-newsletter-hell', 'light', nl.ID);
await mailpitNachricht('13-mailpit-newsletter-dunkel', 'dark', nl.ID);
const rm = (await alleMails(`to:"${RUECKMELDUNG}"`))[0];
await mailpitNachricht('14-mailpit-rueckmeldung-hell', 'light', rm.ID);
await mailpitNachricht('14-mailpit-rueckmeldung-dunkel', 'dark', rm.ID);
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
  await nav(p, 'Import');
  await pause(500);
  await bild(p, `24-verwaltung-import-${s}`, { fullPage: true });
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
