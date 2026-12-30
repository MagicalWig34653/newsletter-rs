// Browser E2E: "Verbindung testen" on the page „Mailserver“ (card 535C313E) and the DNS state at a
// sender and the entries on the domain's card (card CE415332). The program talks to a fake SMTP server
// with STARTTLS and login and to a fake DNS server, both in this script. Started by scripts/e2e.sh (own instance with
// NEWSLETTER_DNS_SERVER and NEWSLETTER_SMTP_TEST_ROOT; sets BASE, ADMIN_LINK, DNS_PORT, SMTP_PORT, SMTP_KEY,
// SMTP_CERT). With CHECK_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import net from 'node:net';
import tls from 'node:tls';
import { mkdirSync, readFileSync } from 'node:fs';
import { fakeDns, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, ADMIN_LINK, DNS_PORT, SMTP_PORT, SMTP_KEY, SMTP_CERT, CHECK_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DNS_PORT && SMTP_PORT && SMTP_KEY && SMTP_CERT, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

// ---------------------------------------------------------------- Fake DNS
// The password the fake mail server accepts; the test changes it like a provider would.
let accepted = 'geheim-4711';
const records = {
  'TXT example.test': ['v=spf1 mx include:spf.example.test ~all'],
  'MX example.test': ['10 mx.example.test'],
};
const dns = await fakeDns(DNS_PORT, records);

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
        socket.write(password === accepted ? '235 ok\r\n' : '535 5.7.8 credentials invalid\r\n');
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
const button = (scope, name) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const settled = () => dialog.locator('.appear').evaluateAll((all) => Promise.all(all.flatMap((e) => e.getAnimations().map((a) => a.finished))));

async function sameBaseline(row, titleSelector, name) {
  const [title, status] = await row.evaluate((element, heading) => {
    const word = element.querySelector('svg[data-status-tone] + span');
    return [element.querySelector(heading), word].map((text) => {
      const marker = document.createElement('span');
      marker.style.display = 'inline-block';
      text.append(marker);
      const baseline = marker.getBoundingClientRect().bottom;
      marker.remove();
      return baseline;
    });
  }, titleSelector);
  assert.ok(Math.abs(title - status) < 1, `${name}: title and status baselines differ (${title} / ${status})`);
}

/** The dialog in four versions, tall enough to show the whole report; nothing may scroll sideways. */
async function images(name, { tall = true } = {}) {
  for (const [device, width, height] of [['desktop', 1280, tall ? 1750 : 800], ['phone', 390, tall ? 2300 : 844]]) {
    await p.setViewportSize({ width, height });
    // Without a dialog the whole page is the picture (sender page).
    const opened = (await dialog.count()) > 0;
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (opened) assert.ok(await dialog.evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !opened, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize({ width: 1280, height: 800 });
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await p.goto(`${BASE}/admin/mail-servers`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });

const NAME = 'Praxis-Postfach';
await button(p, 'Ersten Mailserver anlegen').click();
await dialog.getByLabel('Bezeichnung').fill(NAME);
await dialog.locator('#ms-host').fill('localhost');
await dialog.locator('#ms-port').fill(SMTP_PORT);
await dialog.locator('#ms-tls').selectOption('required');
await dialog.locator('#ms-benutzer').fill('praxis@example.test');
await dialog.locator('#ms-passwort').fill('geheim-4711');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });

// Without a sender the connection is still fine; the last step points to „Absender“ (acceptance f-ad93cfa7 B1).
await button(p, `Verbindung testen (${NAME})`).click();
await step('sender').waitFor({ timeout: 20000 });
assert.equal(await step('sender').getAttribute('data-status'), 'skipped');
await step('sender').getByText('Unter „Absender“ einen anlegen', { exact: false }).waitFor();
await dialog.getByText('Verbindung in Ordnung', { exact: false }).waitFor();
await assertStatus(p, step('sender'), 'neutral', 'übersprungen');
assert.equal(await dialog.getByText('lehnt', { exact: false }).count(), 0, 'a sender rejection that never happened');
assert.ok(!commands.some((c) => /^MAIL FROM/i.test(c)), 'nothing to announce without a sender');
await settled();
await images('00-check-without-sender');
await button(dialog, 'Schließen').click();
await dialog.waitFor({ state: 'detached' });

// The sender that uses this server (the connection check announces its address); the program signs itself.
await p.goto(`${BASE}/admin/senders`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
await button(p, 'Ersten Absender anlegen').click();
await dialog.locator('#sender-name').fill('Beispielpraxis');
await dialog.locator('#sender-address').fill('praxis@example.test');
await dialog.locator('#sender-server').selectOption({ label: NAME });
let releaseFirstDns;
const firstDns = new Promise((resolve) => { releaseFirstDns = resolve; });
await p.route(/\/senders\/\d+\/check$/, async (route) => {
  await firstDns;
  await route.continue();
}, { times: 1 });
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });
await p.locator('h1').filter({ hasText: 'Beispielpraxis' }).waitFor();
await assertStatus(p, p.getByTestId('sender-state'), 'neutral', 'DNS-Einträge noch nicht geprüft');
await statusPictures(p, 'dns-laedt', 'Während der ersten DNS-Prüfung bleiben Absender und Zusammenfassung sichtbar.');
releaseFirstDns();
await p.getByRole('button', { name: 'Erneut prüfen' }).waitFor();
await p.goto(`${BASE}/admin/mail-servers`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });

// Hold the request while observing the loading state, then run the real SMTP and DNS checks.
let releaseCheck;
const checkGate = new Promise((resolve) => { releaseCheck = resolve; });
await p.route(/\/mail-servers\/\d+\/check$/, async (route) => {
  await checkGate;
  await route.continue();
}, { times: 1 });
await button(p, `Verbindung testen (${NAME})`).click();
await dialog.locator('[data-status="pending"]').first().waitFor();
assert.equal(await dialog.locator('[data-status="pending"]').count(), 5);
await images('01-check-running', { tall: false });
await dialog.evaluate((element) => Promise.all(element.getAnimations().map((animation) => animation.finished)));
const stepTitle = dialog.getByText('Servername auflösen', { exact: true });
const { y: titleBefore } = await stepTitle.boundingBox();
releaseCheck();

for (const id of ['resolve', 'connect', 'encryption', 'login', 'sender']) {
  await step(id).waitFor({ timeout: 20000 });
  assert.equal(await step(id).getAttribute('data-status'), 'ok', `${id}: ${await step(id).innerText()}`);
}
const delays = await dialog.locator('[data-testid^="check-step-"]').evaluateAll((all) => all.map((e) => getComputedStyle(e).animationDelay));
assert.deepEqual(delays, ['0s', '0.09s', '0.18s', '0.27s', '0.36s'], 'steps do not appear one after the other');
await dialog.getByText('Verbindung in Ordnung', { exact: false }).waitFor();
// The connection check has no DNS part any more: that lives with the sender and its domain.
assert.equal(await dialog.getByTestId('check-record-spf').count(), 0, 'DNS entries in the connection check');
assert.equal(await dialog.getByText('DKIM-Selector', { exact: false }).count(), 0, 'selector field in the connection check');
assert.ok(commands.includes('MAIL FROM:<praxis@example.test>'), commands.join('\n'));
assert.ok(!commands.some((c) => /^(RCPT|DATA)/i.test(c)), 'the check must not send');
await settled();
const { y: titleAfter } = await stepTitle.boundingBox();
assert.ok(Math.abs(titleAfter - titleBefore) < 1, `connection check shifts its first title: ${titleBefore} → ${titleAfter}`);
await sameBaseline(step('resolve'), 'p', 'Servername auflösen');
await assertStatus(p, step('login'), 'success', 'in Ordnung');
await images('02-check-connection-ok');
await button(dialog, 'Schließen').click();
await dialog.waitFor({ state: 'detached' });

// ---------------------------------------------------------------- DNS: the state at the sender, the entries at the domain
// „Absender“ shows the state and links to the card of the domain; the entries are listed there only (29.12.).
await p.goto(`${BASE}/admin/senders`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
await p.getByRole('link', { name: /DNS-Prüfung von example\.test/ }).click();
await p.locator('h1').filter({ hasText: 'Beispielpraxis' }).waitFor();
const senderPage = p.url();
const summary = p.getByTestId('sender-state');
const toCard = p.getByRole('link', { name: 'DNS-Einträge unter „Domains & Website“' });
await p.getByTestId('signature-probe').waitFor();
// The summary names what is open: SPF is "offen" (may still be right), not missing.
await summary.filter({ hasText: 'fehlt noch' }).waitFor();
await assertStatus(p, summary, 'error', 'Bei example.test fehlt noch: DKIM, DMARC. Nicht bestätigt: SPF (kann trotzdem stimmen)');
const senderTitle = p.getByRole('heading', { name: 'Beispielpraxis', exact: true });
await statusPictures(p, 'dns-eintraege', 'Die DNS-Zusammenfassung nennt fehlende Einträge und das offene SPF.', senderTitle);
await images('03-sender-dns-missing');

const domainCard = p.locator('[data-testid="domain-card"][data-domain="example.test"]');
const dnsEntry = (id) => domainCard.getByTestId(`domain-entry-${id}`);
/** The state of an entry: narrow and wide layout each have their own, one is visible. */
const mark = (id) => dnsEntry(id).locator('.laden-wert').filter({ has: p.locator('svg[data-status-tone]') }).filter({ visible: true });
const entryState = (id, state) => dnsEntry(id).and(p.locator(`[data-state="${state}"]`)).waitFor({ timeout: 20000 });
const openCard = async () => {
  await p.goto(senderPage);
  await toCard.click();
  await domainCard.waitFor();
};
const checkCard = () => button(domainCard, 'Jetzt prüfen').click();
/** The sender page checks again when it is opened. */
const senderShows = async (tone, words) => {
  await p.goto(senderPage);
  await summary.filter({ hasText: words }).waitFor({ timeout: 20000 });
  await assertStatus(p, summary, tone, words);
};

await openCard();
await entryState('spf', 'open');
// The program's own key: the name carries the sender's number, the value is the public key.
const dkimName = await dnsEntry('dkim').locator('code').first().textContent();
const dkimValue = await dnsEntry('dkim').locator('code').nth(1).textContent();
assert.match(dkimName, /^nl\d+\._domainkey\.example\.test$/);
assert.match(dkimValue, /^v=DKIM1; k=rsa; p=/);
await entryState('dkim', 'missing');
await entryState('mx', 'found');
await entryState('dmarc', 'missing');
await assertStatus(p, mark('dkim'), 'error', 'fehlt');
await assertStatus(p, mark('spf'), 'neutral', 'nicht bestätigt');
await assertStatus(p, mark('mx'), 'success', 'gefunden');
await dnsEntry('dmarc').getByText('_dmarc.example.test', { exact: true }).waitFor();
const dmarcValue = 'v=DMARC1; p=none; rua=mailto:praxis@example.test';
await dnsEntry('dmarc').getByText(dmarcValue, { exact: true }).waitFor();

await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: new URL(BASE).origin });
// A short name for screen readers, not the whole value (a DKIM key is ~400 characters).
await dnsEntry('dmarc').getByRole('button', { name: /^Wert .*kopieren$/ }).click();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), dmarcValue);

// A record that forbids every server is wrong, not fine.
records['TXT example.test'] = ['v=spf1 -all'];
const mxRecords = records['MX example.test'];
delete records['MX example.test'];
await checkCard();
await entryState('spf', 'wrong');
await dnsEntry('spf').getByText('erlaubt keinem Server', { exact: false }).first().waitFor();
await assertStatus(p, mark('mx'), 'warning', 'fehlt');
await dnsEntry('mx').getByText('freiwillig').filter({ visible: true }).first().waitFor();
// The present record has to be changed, not a second one entered.
await dnsEntry('spf').getByText('Den vorhandenen Eintrag durch diesen Wert ersetzen', { exact: false }).waitFor();
await images('04-domain-spf-forbids');
// The sender tells a wrong entry from a missing one.
await senderShows('error', 'Bei example.test fehlt noch: DKIM, DMARC. Falsch: SPF');
records['TXT example.test'] = ['v=spf1 ip4:127.0.0.1 ~all'];
records['MX example.test'] = mxRecords;

// The entries are made at the domain: the key of the program, then the DMARC entry.
records[`TXT ${dkimName}`] = [dkimValue];
records['TXT _dmarc.example.test'] = [dmarcValue];
await openCard();
await checkCard();
await entryState('dkim', 'found');
await entryState('spf', 'found');
await entryState('dmarc', 'found');
// The key is shown once, not again as "Jetzt bei der Domain".
assert.equal(await dnsEntry('dkim').getByText(dkimValue, { exact: true }).count(), 1);
await images('05-domain-all-good');
await senderShows('success', 'example.test ist eingerichtet');
await images('05-sender-all-good');
await statusPictures(p, 'dns-eingerichtet', 'Die DNS-Prüfung meldet mit grünem Haken, dass die Domain eingerichtet ist.', senderTitle);

// A warning with all other required entries in order is also a warning in the summary and sender list.
records['TXT _dmarc.example.test'] = [dmarcValue, 'v=DMARC1; p=reject'];
await openCard();
await checkCard();
await entryState('dmarc', 'warning');
await assertStatus(p, mark('dmarc'), 'warning', 'bitte prüfen');
let releaseRepeat;
await senderShows('warning', 'Bei example.test bitte prüfen: DMARC');
const repeat = new Promise((resolve) => { releaseRepeat = resolve; });
await p.route(/\/senders\/\d+\/check$/, async (route) => {
  await repeat;
  await route.continue();
}, { times: 1 });
await setScreenshotColorScheme(p, 'light');
const linkBefore = await toCard.boundingBox();
await button(p, 'Erneut prüfen').click();
await button(p, 'Prüfung läuft …').waitFor();
assert.deepEqual(await toCard.boundingBox(), linkBefore, 'the page moves while rechecking');
releaseRepeat();
await button(p, 'Erneut prüfen').waitFor();
await p.goto(`${BASE}/admin/senders`);
await assertStatus(p, p.getByTestId('sender-state'), 'warning', 'Bei example.test bitte prüfen: DMARC');
await statusPictures(p, 'absender-liste', 'Absenderliste: Die gelbe Warnung nennt den DMARC-Eintrag, der geprüft werden soll.');

// The provider no longer accepts the stored password (e.g. the account is locked): the login step fails with advice,
// the sender is not tried. A wrong password cannot be saved in the form: this server is in use, so saving sends a test
// mail over the new details first and refuses (covered with Mailpit in e2e/mailservers.mjs).
accepted = 'gesperrt';
await p.goto(`${BASE}/admin/mail-servers`);
await p.locator('h1').filter({ hasText: 'Mailserver' }).first().waitFor();
await button(p, `Verbindung testen (${NAME})`).click();
await dialog.locator('[data-testid="check-step-login"][data-status="failed"]').waitFor({ timeout: 20000 });
assert.equal(await step('sender').getAttribute('data-status'), 'skipped');
await step('login').getByText('Was kann ich tun?').waitFor();
await assertStatus(p, step('login'), 'error', 'fehlgeschlagen');
await dialog.getByText('Verbindung fehlgeschlagen', { exact: false }).waitFor();
await settled();
await statusPictures(p, 'mailserver-pruefung', 'Verbindungsprüfung: Schritte in Ordnung, Anmeldung fehlgeschlagen und Absender übersprungen.', step('login'));
await images('06-check-login-refused');
await button(dialog, 'Schließen').click();
await dialog.waitFor({ state: 'detached' });

// The provider accepts the password again (account unlocked): the same check now passes.
accepted = 'geheim-4711';
await button(p, `Verbindung testen (${NAME})`).click();
await step('sender').waitFor({ timeout: 20000 });
assert.equal(await step('sender').getAttribute('data-status'), 'ok');
await dialog.getByText('Verbindung in Ordnung', { exact: false }).waitFor();
await settled();
await images('07-check-after-fix');
await button(dialog, 'Schließen').click();

await browser.close();
assert.deepEqual(errors, []);
smtp.close();
dns.close();
console.log('Browser E2E mail check green.');
process.exit(0);
