// Run only via scripts/bilder-assistent.sh (sets BIN, DB_URL, SMTP_ADDR, MAILPIT_API, ROOT).
import { chromium } from './node_modules/playwright/index.mjs';
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:net';
import { createServer as webServer } from 'node:http';
import { mkdirSync, mkdtempSync, readFileSync, writeFileSync } from 'node:fs';
import { tmpdir } from 'node:os';
import { createInterface } from 'node:readline';
import { join } from 'node:path';

const { BIN, DB_URL, SMTP_ADDR, MAILPIT_API: API, ROOT } = process.env;
const BILDER = join(ROOT, 'docs/bilder/assistent');
mkdirSync(BILDER, { recursive: true });

const port = await new Promise((r) => {
  const s = createServer().listen(0, '127.0.0.1', () => {
    const p = s.address().port;
    s.close(() => r(p));
  });
});
const BASE = `http://127.0.0.1:${port}`;
const PRUEFER = 'pruefer@example.test';
const RUECKMELDUNG = 'rueckmeldung@example.test';
const env = {
  NEWSLETTER_EXIT_WITH_PARENT: String(process.pid),
  PATH: process.env.PATH,
  DATABASE_URL: DB_URL,
  // Fixed test key; `e2e-seed` puts mail server, sender and addresses into the database (see below).
  NEWSLETTER_ENCRYPTION_KEY: Buffer.from('0123456789abcdef'.repeat(2)).toString('base64'),
  NEWSLETTER_LISTEN: `127.0.0.1:${port}`,
  NEWSLETTER_PUBLIC_URL: BASE,
  RUST_LOG: 'warn',
};
// File store of a chat: serves the photo (CC0, phone photo with Exif and GPS, see scripts/fixtures/LIESMICH.md)
// under a download link like the ones chat platforms hand out for attachments.
const ablage = webServer((req, res) => {
  if (!req.url.startsWith('/anhang/wartebereich.jpg')) return res.writeHead(404).end();
  res.writeHead(200, { 'content-type': 'image/jpeg' }).end(readFileSync(join(ROOT, 'scripts/fixtures/foto-wartebereich.jpg')));
});
await new Promise((r) => ablage.listen(0, '127.0.0.1', r));
const ABLAGE = `http://127.0.0.1:${ablage.address().port}`;
// Mailpit speaks no TLS; plain text only in the test build (e2e-seed). Mail server, test addresses, feedback and photo
// source are afterwards in the database, the way the administration stores them.
execFileSync(BIN, ['e2e-seed', '--smtp', SMTP_ADDR, '--sender-address', 'newsletter@example.test', '--sender-name', 'Beispielpraxis',
  '--test-addresses', PRUEFER, '--report-to', RUECKMELDUNG, '--photo-sources', ABLAGE], { env, stdio: 'inherit' });
const pause = (ms) => new Promise((r) => setTimeout(r, ms));

// The program as a service; the interval between two send passes controls when it sends.
let dienst;
async function dienstStarten(pollMs) {
  if (dienst) {
    const weg = new Promise((r) => dienst.once('exit', r));
    dienst.kill();
    await weg;
  }
  dienst = spawn(BIN, [], { env: { ...env, NEWSLETTER_SEND_POLL_MS: String(pollMs) }, stdio: 'inherit' });
  for (let i = 0; i < 100; i++) {
    if (await fetch(`${BASE}/healthz`).then((r) => r.ok, () => false)) return;
    await pause(100);
  }
  throw new Error('Programm antwortet nicht');
}

const protokoll = [
  '# Flow with the assistant (recording)',
  '',
  'Generated with `scripts/bilder-assistent.sh` against its own MariaDB and Mailpit, test addresses only.',
  'The person\'s sentences are examples; the answers are verbatim those of the program (`newsletter mcp`),',
  'the assistant passes them on in its own words. Sentences and answers stay in German.',
];
const sagt = (satz) => protokoll.push('', `**Person:** „${satz}“`);

let mcp, zeilen, nr = 0;
async function anfrage(method, params) {
  const id = ++nr;
  mcp.stdin.write(JSON.stringify({ jsonrpc: '2.0', id, method, params }) + '\n');
  const { value } = await zeilen.next();
  return JSON.parse(value).result;
}
async function werkzeug(name, args, fehlerErwartet = false) {
  const r = await anfrage('tools/call', { name, arguments: args });
  const text = r.content[0].text;
  if (Boolean(r.isError) !== fehlerErwartet) throw new Error(`${name}: ${text}`);
  protokoll.push('', `\`${name}\`${r.isError ? ' (rejected)' : ''}:`, '', ...text.split('\n').map((z) => `> ${z}`));
  return r.structuredContent;
}

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 150; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject === subject); // newest first
    if (m) return (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
    await pause(100);
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

const esc = (s) => s.replaceAll('&', '&amp;').replaceAll('<', '&lt;');
const FOTO = '<svg xmlns="http://www.w3.org/2000/svg" width="800" height="320"><rect width="800" height="320" fill="#0054a3"/><circle cx="650" cy="90" r="50" fill="#fff" opacity=".8"/><path d="M0 320 260 130 430 260 560 180 800 320Z" fill="#fff" opacity=".55"/><text x="30" y="50" fill="#fff" font-size="28" font-family="sans-serif">Beispielfoto</text></svg>';
const browser = await chromium.launch();

// Picture of a real mail from Mailpit, with the heading "what is this, what should I check".
async function bild(m, name, titel, pruefen) {
  for (const [modus, dunkel] of [['hell', false], ['dunkel', true]]) {
    for (const [geraet, breite, faktor] of [['handy', 390, 2], ['desktop', 1280, 1]]) {
      const ctx = await browser.newContext({ viewport: { width: breite, height: 700 }, deviceScaleFactor: faktor });
      const page = await ctx.newPage();
      await page.route('https://example.test/**', (r) => r.fulfill({ contentType: 'image/svg+xml', body: FOTO }));
      const inhalt = m.HTML
        ? m.HTML.replace(/^[\s\S]*<body[^>]*>|<\/body>[\s\S]*$/gi, '')
        : `<pre style="white-space:pre-wrap;font:15px/1.5 sans-serif">${esc(m.Text)}</pre>`;
      const wo = `${titel} · ${geraet === 'handy' ? 'Handy 390 px' : 'Desktop 1280 px'} · ${dunkel ? 'dunkel (Abdunkelung eines Mailprogramms, nachgestellt)' : 'hell'}`;
      await page.setContent(`<!doctype html><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<style>body{margin:0;background:#fff;color:#111;font:16px/1.5 sans-serif}img{max-width:100%;height:auto}
header,main{max-width:640px;margin:0 auto;padding:12px 16px}header{border-bottom:2px solid #888;font-size:14px}
header b{font-size:16px}</style>
<header><b>${esc(wo)}</b><br>Hier prüfen: ${esc(pruefen)}<hr>
Von: ${esc(m.From.Name)} &lt;${esc(m.From.Address)}&gt;<br>An: ${esc(m.To[0].Address)}<br><b>${esc(m.Subject)}</b></header>
<main>${inhalt}</main>`);
      if (dunkel) {
        const cdp = await ctx.newCDPSession(page);
        await cdp.send('Emulation.setAutoDarkModeOverride', { enabled: true });
      }
      const datei = join(BILDER, `${name}-${modus}-${geraet}.png`);
      await page.screenshot({ path: datei, fullPage: true });
      console.log('  ' + datei);
      await ctx.close();
    }
  }
}

try {
  await dienstStarten(3_600_000); // first pass right away (without work), the next one only in 1 h
  mcp = spawn(BIN, ['mcp'], { env, stdio: ['pipe', 'pipe', 'inherit'] });
  zeilen = createInterface({ input: mcp.stdout })[Symbol.asyncIterator]();
  await anfrage('initialize', { protocolVersion: '2025-06-18' });

  const betreff = 'Neuigkeiten aus der Beispielpraxis';
  const text = 'Guten Tag,\n\nunsere Sprechzeiten ändern sich.\n\nHerzliche Grüße\nBeispielpraxis\n';
  const html = (satz) =>
    `<h1 style="font-size:22px;color:#0054a3">Neue Sprechzeiten</h1><p>Guten Tag,</p><p>${satz}</p>` +
    '<p><img src="https://example.test/foto.png" alt="Beispielfoto" width="600" style="max-width:100%;height:auto"></p>' +
    '<p>Herzliche Grüße<br>Beispielpraxis</p>';

  sagt('Mach daraus einen Newsletter.');
  const { id } = await werkzeug('entwurf_speichern', { betreff, text, html: html('unsere Sprechzeiten ändern sich.') });
  sagt('Schick mir eine Test-Mail.');
  protokoll.push('', 'Still without contacts:');
  await werkzeug('test_mail_senden', { id, adresse: PRUEFER });

  execFileSync(BIN, ['import', 'mailchimp', '--angemeldet', join(ROOT, 'tests/fixtures/mailchimp/angemeldet.csv'), '--ausfuehren'], { env, stdio: 'ignore' });
  // Two made-up addresses whose mailbox does not exist (Mailpit rejects them, see .sh).
  const vorlage = readFileSync(join(ROOT, 'tests/fixtures/mailchimp/angemeldet.csv'), 'utf8').split(/\r?\n/);
  const altCsv = join(mkdtempSync(join(tmpdir(), 'nl-bilder-')), 'alt.csv');
  writeFileSync(altCsv, [vorlage[0], ...['carla', 'dirk'].map((n) => vorlage[1].replace('import-anna@example.test', `${n}@alt.example.test`))].join('\n') + '\n');
  execFileSync(BIN, ['import', 'mailchimp', '--angemeldet', altCsv, '--ausfuehren'], { env, stdio: 'ignore' });
  protokoll.push('', '*(In between: contacts imported from the invented test files.)*');
  const code = async () => (await mail(PRUEFER, `[Test] ${betreff}`)).Text.match(/Freigabe-Code: (\d{6})/)[1];
  await werkzeug('test_mail_senden', { id, adresse: PRUEFER });
  const alt = await code();

  sagt('Ergänze „ab Januar“.');
  await werkzeug('entwurf_speichern', { id, betreff, text: text.replace('ändern sich', 'ändern sich ab Januar'), html: html('unsere Sprechzeiten ändern sich ab Januar.') });
  sagt(`An alle senden, Code ${alt}.`);
  await werkzeug('freigeben', { id, freigabe_code: alt }, true);
  await werkzeug('test_mail_senden', { id, adresse: PRUEFER });
  await bild(await mail(PRUEFER, `[Test] ${betreff}`), 'test-mail', 'Test-Mail im Postfach der prüfenden Person',
    'Kasten oben mit Empfängerzahl und Freigabe-Code; unten statt Abmelde-Link ein Hinweis.');

  const neu = await code();
  const vertippt = neu === '000000' ? '111111' : '000000';
  sagt(`Passt. An alle senden, Code ${vertippt}.`);
  await werkzeug('freigeben', { id, freigabe_code: vertippt }, true);
  sagt(`Vertippt, richtig ist ${neu}.`);
  await werkzeug('freigeben', { id, freigabe_code: neu });
  sagt('Halt, stopp!');
  await werkzeug('anhalten', { id });
  await werkzeug('bericht', { id });
  sagt('Doch alles richtig, weiter.');
  await werkzeug('fortsetzen', { id });
  await dienstStarten(200);

  const r = await mail(RUECKMELDUNG, `Versand abgeschlossen: ${betreff}`);
  await bild(r, 'rueckmeldung', 'Rückmeldung per Mail nach dem Versand',
    'Verstehst du ohne Erklärung, wie viele Mails raus sind, welche Adressen nicht erreichbar waren und warum? Unten „Was tun?“: derselbe Hinweis wie im Chat (Anmeldung auf der Website).');
  protokoll.push('', '*(After the send this mail arrives by itself:)*', '', ...r.Text.trimEnd().split(/\r?\n/).map((z) => `> ${z}`));

  sagt('Wie lief der Versand? (neues Gespräch, ohne Nummer)');
  await werkzeug('campaign_list', {});
  await werkzeug('bericht', { id });

  // Stage 2: photo from the chat into the next newsletter.
  sagt('Hier ist ein Foto von unserem neuen Wartebereich (Foto im Chat). Mach bitte einen Newsletter damit und schick mir eine Test-Mail.');
  protokoll.push('', '*(The photo is an attachment in the chat; the assistant passes on the download link of the attachment.)*');
  const foto = await werkzeug('foto_uebernehmen', {
    link: `${ABLAGE}/anhang/wartebereich.jpg?gueltig=5min`,
    beschreibung: 'Der neue Wartebereich mit gepolsterten Stühlen und Bildern an der Wand',
  });
  protokoll.push('', '*(Error case for comparison: a link that has expired in the meantime.)*');
  await werkzeug('foto_uebernehmen', { link: `${ABLAGE}/anhang/abgelaufen.jpg`, beschreibung: 'Wartebereich' }, true);
  const fotoBetreff = 'Unser neuer Wartebereich';
  const n = await werkzeug('entwurf_speichern', {
    betreff: fotoBetreff,
    text: 'Guten Tag,\n\nunser Wartebereich ist fertig. Wir freuen uns auf Ihren Besuch.\n\nHerzliche Grüße\nBeispielpraxis\n',
    html: '<h1 style="font-size:22px;color:#0054a3">Unser neuer Wartebereich</h1><p>Guten Tag,</p>' +
      `<p>unser Wartebereich ist fertig. Wir freuen uns auf Ihren Besuch.</p>${foto.html}` +
      '<p>Herzliche Grüße<br>Beispielpraxis</p>',
  });
  await werkzeug('test_mail_senden', { id: n.id });
  await bild(await mail(PRUEFER, `[Test] ${fotoBetreff}`), 'test-mail-foto', 'Test-Mail mit Foto aus dem Chat',
    'Das Foto aus dem Chat steht im Newsletter: richtig herum, so breit wie der Text, gut erkennbar; auf dem Handy passt es in die Breite.');

  writeFileSync(join(ROOT, 'docs/abnahme/assistent-ablauf.md'), protokoll.join('\n') + '\n');
} finally {
  mcp?.kill();
  dienst?.kill();
  ablage.close();
  await browser.close();
}
