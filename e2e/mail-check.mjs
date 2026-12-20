// Browser E2E: "Verbindung testen" on the page „Mailserver“ (card 535C313E). The program talks to a fake SMTP server
// with STARTTLS and login and to a fake DNS server, both in this script. Started by scripts/e2e.sh (own instance with
// NEWSLETTER_DNS_SERVER and NEWSLETTER_SMTP_TEST_ROOT; sets BASE, ADMIN_LINK, DNS_PORT, SMTP_PORT, SMTP_KEY,
// SMTP_CERT). With CHECK_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import dgram from 'node:dgram';
import net from 'node:net';
import tls from 'node:tls';
import { mkdirSync, readFileSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, DNS_PORT, SMTP_PORT, SMTP_KEY, SMTP_CERT, CHECK_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DNS_PORT && SMTP_PORT && SMTP_KEY && SMTP_CERT, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

// ---------------------------------------------------------------- Fake DNS
const TXT = 16;
const MX = 15;
const records = {
  'TXT example.test': ['v=spf1 mx include:spf.example.test ~all'],
  'MX example.test': ['10 mx.example.test'],
  'TXT post._domainkey.example.test': ['v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEA'],
};
const wireName = (name) => Buffer.concat([...name.split('.').filter(Boolean).map((l) => Buffer.concat([Buffer.from([l.length]), Buffer.from(l)])), Buffer.from([0])]);
const u16 = (n) => Buffer.from([n >> 8, n & 0xff]);
const dns = dgram.createSocket('udp4');
dns.on('message', (q, peer) => {
  let i = 12;
  const labels = [];
  while (q[i] !== 0) {
    labels.push(q.subarray(i + 1, i + 1 + q[i]).toString().toLowerCase());
    i += 1 + q[i];
  }
  const kind = q.readUInt16BE(i + 1);
  const name = labels.join('.');
  const answers = records[`${kind === TXT ? 'TXT' : kind === MX ? 'MX' : ''} ${name}`] ?? [];
  const exists = Object.keys(records).some((k) => k.endsWith(` ${name}`));
  const body = answers.map((value) => {
    let data;
    if (kind === MX) {
      const [preference, host] = value.split(' ');
      data = Buffer.concat([u16(Number(preference)), wireName(host)]);
    } else {
      data = Buffer.concat([Buffer.from([value.length]), Buffer.from(value)]);
    }
    return Buffer.concat([Buffer.from([0xc0, 0x0c]), u16(kind), Buffer.from([0, 1, 0, 0, 0, 0]), u16(data.length), data]);
  });
  const head = Buffer.concat([q.subarray(0, 2), Buffer.from([0x81, exists ? 0x80 : 0x83, 0, 1]), u16(answers.length), Buffer.from([0, 0, 0, 0])]);
  dns.send(Buffer.concat([head, q.subarray(12, i + 5), ...body]), peer.port, peer.address);
});
await new Promise((done) => dns.bind(Number(DNS_PORT), '127.0.0.1', done));

// ---------------------------------------------------------------- Fake SMTP with STARTTLS and login
const commands = [];
const credentials = { key: readFileSync(SMTP_KEY), cert: readFileSync(SMTP_CERT) };
function session(socket, secure) {
  let buffer = '';
  socket.on('error', () => {});
  socket.on('data', (chunk) => {
    buffer += chunk;
    let end;
    while ((end = buffer.indexOf('\r\n')) >= 0) {
      const line = buffer.slice(0, end);
      buffer = buffer.slice(end + 2);
      const verb = line.split(' ')[0].toUpperCase();
      commands.push(verb === 'AUTH' ? 'AUTH' : line);
      if (verb === 'EHLO') socket.write(secure ? '250-fake.example.test\r\n250 AUTH PLAIN\r\n' : '250-fake.example.test\r\n250 STARTTLS\r\n');
      else if (verb === 'STARTTLS') {
        socket.write('220 go ahead\r\n');
        socket.removeAllListeners('data');
        session(new tls.TLSSocket(socket, { isServer: true, ...credentials }), true);
        return;
      } else if (verb === 'AUTH') {
        const password = Buffer.from(line.split(' ')[2] ?? '', 'base64').toString().split('\0')[2];
        socket.write(password === 'geheim-4711' ? '235 ok\r\n' : '535 5.7.8 credentials invalid\r\n');
      } else if (verb === 'QUIT') socket.end('221 bye\r\n');
      else socket.write('250 OK\r\n');
    }
  });
}
const smtp = net.createServer((socket) => {
  socket.write('220 fake.example.test ESMTP\r\n');
  session(socket, false);
});
await new Promise((done) => smtp.listen(Number(SMTP_PORT), '127.0.0.1', done));

// ---------------------------------------------------------------- Browser
const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 } });
const p = await ctx.newPage();
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const dialog = p.getByRole('dialog');
const step = (id) => dialog.getByTestId(`check-step-${id}`);
const record = (id) => dialog.getByTestId(`check-record-${id}`);
const button = (scope, name) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const settled = () => dialog.locator('.appear').evaluateAll((all) => Promise.all(all.flatMap((e) => e.getAnimations().map((a) => a.finished))));

/** The dialog in four versions, tall enough to show the whole report; nothing may scroll sideways. */
async function images(name, { tall = true } = {}) {
  for (const [device, width, height] of [['desktop', 1280, tall ? 1750 : 800], ['phone', 390, tall ? 2300 : 844]]) {
    await p.setViewportSize({ width, height });
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    assert.ok(await dialog.evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize({ width: 1280, height: 800 });
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await p.goto(`${BASE}/verwaltung/mailserver`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });

const NAME = 'Praxis-Postfach';
await button(p, 'Ersten Mailserver anlegen').click();
await dialog.getByLabel('Bezeichnung').fill(NAME);
await dialog.locator('#ms-absender-name').fill('Beispielpraxis');
await dialog.locator('#ms-absender-adresse').fill('praxis@example.test');
await dialog.locator('#ms-host').fill('localhost');
await dialog.locator('#ms-port').fill(SMTP_PORT);
await dialog.locator('#ms-tls').selectOption('required');
await dialog.locator('#ms-benutzer').fill('praxis@example.test');
await dialog.locator('#ms-passwort').fill('geheim-4711');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });

// Hold the request while observing the loading state, then run the real SMTP and DNS checks.
let releaseCheck;
const checkGate = new Promise((resolve) => { releaseCheck = resolve; });
await p.route(/\/mailserver\/\d+\/check$/, async (route) => {
  await checkGate;
  await route.continue();
}, { times: 1 });
await button(p, `Verbindung testen (${NAME})`).click();
await dialog.locator('[data-status="pending"]').first().waitFor();
assert.equal(await dialog.locator('[data-status="pending"]').count(), 5);
await images('01-check-running', { tall: false });
releaseCheck();

for (const id of ['resolve', 'connect', 'encryption', 'login', 'sender']) {
  await step(id).waitFor({ timeout: 20000 });
  assert.equal(await step(id).getAttribute('data-status'), 'ok', `${id}: ${await step(id).innerText()}`);
}
const delays = await dialog.locator('[data-testid^="check-step-"]').evaluateAll((all) => all.map((e) => getComputedStyle(e).animationDelay));
assert.deepEqual(delays, ['0s', '0.09s', '0.18s', '0.27s', '0.36s'], 'steps do not appear one after the other');
await dialog.getByText('Verbindung in Ordnung', { exact: false }).waitFor();
// The record does not name the server's address: present, but not shown as fine.
assert.equal(await record('spf').getAttribute('data-status'), 'unknown');
// Maybe nothing is to be done: the box only says how to extend the record if needed (N1, acceptance f-57bb28c3).
await record('spf').getByText('Falls nötig, bei der Domain ergänzen', { exact: true }).waitFor();
assert.equal(await record('spf').getByText('Bei der Domain eintragen').count(), 0);
await record('dmarc').getByText('Bei der Domain eintragen', { exact: true }).waitFor();
assert.equal(await dialog.getByText('<selector>', { exact: false }).count(), 0, 'no placeholder to copy');
assert.equal(await record('dkim').getByText('Bei der Domain', { exact: false }).count(), 0);
assert.equal(await record('mx').getAttribute('data-status'), 'ok');
assert.equal(await record('dkim').getAttribute('data-status'), 'unknown');
assert.equal(await record('dmarc').getAttribute('data-status'), 'missing');
await record('dmarc').getByText('_dmarc.example.test', { exact: true }).waitFor();
await record('dmarc').getByText('v=DMARC1; p=none', { exact: true }).waitFor();
assert.ok(commands.includes('MAIL FROM:<praxis@example.test>'), commands.join('\n'));
assert.ok(!commands.some((c) => /^(RCPT|DATA)/i.test(c)), 'the check must not send');
await settled();
await images('02-check-dns-missing');

await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(BASE).origin });
await button(record('dmarc'), 'Wert kopieren: v=DMARC1; p=none').click();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), 'v=DMARC1; p=none');

// A record that forbids every server is wrong, not fine.
records['TXT example.test'] = ['v=spf1 -all'];
await button(dialog, 'Erneut prüfen').click();
await dialog.locator('[data-testid="check-record-spf"][data-status="failed"]').waitFor({ timeout: 20000 });
await record('spf').getByText('erlaubt keinem Server', { exact: false }).waitFor();
// The present record has to be changed, not a second one entered.
await record('spf').getByText('Bei der Domain ändern', { exact: true }).waitFor();
await settled();
await images('02b-check-spf-forbids');
records['TXT example.test'] = ['v=spf1 ip4:127.0.0.1 ~all'];

// The selector of the mail provider finds the DKIM key; the missing DMARC entry appears after it was entered.
records['TXT _dmarc.example.test'] = ['v=DMARC1; p=none'];
await record('dkim').getByLabel('DKIM-Selector laut Mail-Anbieter').fill('post');
await button(record('dkim'), 'Mit Selector prüfen').click();
await dialog.locator('[data-testid="check-record-dkim"][data-status="ok"]').waitFor({ timeout: 20000 });
assert.equal(await record('spf').getAttribute('data-status'), 'ok');
assert.equal(await record('dmarc').getAttribute('data-status'), 'ok');
await dialog.getByText('Alle vier sind in Ordnung.').waitFor();
await settled();
await images('03-check-all-good');
await button(dialog, 'Schließen').click();
await dialog.waitFor({ state: 'detached' });

// A wrong password: the login step fails with advice, the sender is not tried.
await button(p, `${NAME} bearbeiten`).click();
await dialog.locator('#ms-passwort').fill('falsch');
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await button(p, `Verbindung testen (${NAME})`).click();
await dialog.locator('[data-testid="check-step-login"][data-status="failed"]').waitFor({ timeout: 20000 });
assert.equal(await step('sender').getAttribute('data-status'), 'skipped');
await step('login').getByText('Was kann ich tun?').waitFor();
await dialog.getByText('Verbindung fehlgeschlagen', { exact: false }).waitFor();
// The selector entered before is kept.
assert.equal(await record('dkim').getByLabel('DKIM-Selector laut Mail-Anbieter').inputValue(), 'post');
await settled();
await images('04-check-login-refused');
await button(dialog, 'Schließen').click();
await dialog.waitFor({ state: 'detached' });

// The existing server is made shared and can still be checked right there.
await button(p, `${NAME} bearbeiten`).click();
await dialog.locator('#ms-passwort').fill('geheim-4711');
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await button(p, `${NAME} bearbeiten`).click();
await dialog.getByRole('checkbox', { name: 'Für mehrere Kunden', exact: true }).check();
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await p.getByText('Für mehrere Kunden', { exact: true }).first().waitFor();
await button(p, `Verbindung testen (${NAME})`).waitFor();
if (IMAGES) await foto(p, `${IMAGES}/05-shared-server-with-check-desktop-light.png`, { voll: false, handy: false });
await button(p, `Verbindung testen (${NAME})`).click();
await step('sender').waitFor({ timeout: 20000 });
assert.equal(await step('sender').getAttribute('data-status'), 'ok');
await dialog.getByText('Verbindung in Ordnung', { exact: false }).waitFor();
await settled();
await images('06-check-shared-server');
await button(dialog, 'Schließen').click();

await browser.close();
assert.deepEqual(errors, []);
smtp.close();
dns.close();
console.log('Browser E2E mail check green.');
process.exit(0);
