// Browser E2E: mail servers are only the way out, senders say who sends (cards 9BF35111, CE415332). The operator
// creates the servers and senders once (one with the program's own DKIM key, one with the provider's), a newsletter
// chooses another sender, and test mails really arrive, signed or not. Started by scripts/e2e.sh (own instance; sets
// BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK). With MAILSERVER_IMAGES=<dir> it also writes the images
// (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { connect, createServer } from 'node:net';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { fakeDns, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { DNS_PORT, BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, MAILSERVER_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(DNS_PORT && BASE && API && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
const SOUTH = 'Beispielwerkstatt Süd';
const DEFAULT = 'Versand-Postfach';
const OTHER = 'Vereins-Postfach';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

// The domains have no entries until the test publishes one.
const records = {};
const dns = await fakeDns(DNS_PORT, records);

const browser = await chromium.launch();
mailJa(browser);
const { mail } = postfach(API);
const errors = [];
async function open() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx are produced on purpose in the error cases.
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return { ctx, page };
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const button = (scope, name) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const card = (p, name) => p.getByRole('listitem').filter({ has: p.locator('strong').getByText(name, { exact: true }) });

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(p, name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    const dialog = p.getByRole('dialog');
    const opened = (await dialog.count()) > 0;
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (opened) assert.ok(await dialog.evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    // Resizing keeps the old scroll position: bring a refusal back into the picture.
    if (opened && (await dialog.getByRole('alert').count())) {
      await dialog.getByRole('alert').first().evaluate((e) => e.scrollIntoView({ block: 'center' }));
    }
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !opened, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

async function mailServers(p) {
  await p.goto(`${BASE}/admin/mail-servers`);
  await h1(p, 'Mailserver');
  await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
}

async function senders(p) {
  await p.goto(`${BASE}/admin/senders`);
  await h1(p, 'Absender');
  await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
}

const customerSwitch = (p) => p.locator('label > select.feld-auswahl').filter({ visible: true }).first();

async function chooseCustomer(p, name, page = senders) {
  const selector = customerSwitch(p);
  const selected = selector.locator('option:checked');
  if (await selected.textContent() !== name) {
    // Switching customers loads a new dashboard document, even from the dashboard itself.
    await Promise.all([
      p.waitForEvent('framenavigated', (frame) => (
        frame === p.mainFrame() && new URL(frame.url()).pathname === '/admin'
      )),
      selector.selectOption({ label: name }),
    ]);
    await h1(p, 'Übersicht');
  }
  await page(p);
  assert.equal(await selected.textContent(), name);
}

/** The headers of the newest mail to `to` in Mailpit. */
async function headersTo(to) {
  const found = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)).json();
  assert.ok(found.messages?.length, `no mail to ${to}`);
  return (await fetch(`${API}/api/v1/message/${found.messages[0].ID}/headers`)).json();
}

// ---------------------------------------------------------------- Operator: two more customers, one staff member
const { ctx, page: p } = await open();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const north = (await post('customers', { name: NORTH })).id;
await post('customers', { name: SOUTH });
const member = (await get('users')).benutzer.find((b) => b.email === 'mia.muster@example.test');
await post(`people/${member.id}/customers`, { action: 'add', customer: north, roles: ['Verwaltung'] });

// ---------------------------------------------------------------- A mail server is only the way out
await mailServers(p);
await images(p, '01-operator-empty');
// Both pages point at each other, and „Absender“ is in view in the sidebar on a 1280×800 screen.
await p.locator('main').getByRole('link', { name: '„Absender“' }).waitFor();
const viewport = p.viewportSize();
await p.setViewportSize({ width: 1280, height: 800 });
const nav = p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Absender', exact: true }).filter({ visible: true }).first();
const box = await nav.boundingBox();
assert.ok(box && box.y + box.height <= 800, `„Absender“ below the fold: ${JSON.stringify(box)}`);
if (viewport) await p.setViewportSize(viewport);
const [host, port] = SMTP_ADDR.split(':');
const dialog = p.getByRole('dialog');
async function addServer(name) {
  await mailServers(p);
  await p.getByRole('button', { name: /^(Ersten )?Mailserver anlegen$/ }).filter({ visible: true }).first().click();
  await dialog.getByLabel('Bezeichnung').fill(name);
  await dialog.locator('#ms-host').fill(host);
  await dialog.locator('#ms-port').fill(port);
  await dialog.locator('#ms-tls').selectOption('none');
  // Name and address of the sender live under „Absender“ now (card CE415332).
  for (const gone of ['#ms-absender-name', '#ms-absender-adresse']) assert.equal(await dialog.locator(gone).count(), 0, `dialog still has ${gone}`);
  assert.equal(await dialog.getByText('Standard:', { exact: false }).count(), 0, 'dialog still offers the default');
  if (name === DEFAULT) await images(p, '02-operator-dialog');
  await button(dialog, 'Anlegen').click();
  await dialog.waitFor({ state: 'detached' });
  await p.getByText(`„${name}“ ist angelegt. Legen Sie unter „Absender“ an, wer darüber verschickt.`).waitFor();
  await card(p, name).getByText('Noch kein Absender').waitFor();
  // Without a sender there is no address to send a test mail from.
  assert.ok(await button(card(p, name), `Test-Mail an mich (${name})`).isDisabled(), 'test mail without a sender');
}

/** A sender over `server`; `own`: the program signs with its own key, else the provider's selector. */
async function createSender(name, address, server, own, selector = '', shoot = true) {
  await senders(p);
  await p.getByRole('button', { name: /^(Ersten )?Absender anlegen$/ }).filter({ visible: true }).first().click();
  await dialog.locator('#sender-name').fill(name);
  await dialog.locator('#sender-address').fill(address);
  await dialog.getByText(`Domain: ${address.split('@')[1]}`).waitFor();
  await dialog.locator('#sender-server').selectOption({ label: server });
  if (!own) {
    await dialog.getByRole('radio', { name: /Schlüssel vom Mail-Anbieter/ }).check();
    await dialog.locator('#sender-selector').fill(selector);
  }
  assert.ok(await dialog.getByRole('radio', { name: own ? /unterschreibt selbst/ : /Mail-Anbieter/ }).isChecked());
  if (shoot) await images(p, own ? '04-sender-dialog-own' : '07-sender-dialog-provider');
  await button(dialog, 'Anlegen').click();
  await dialog.waitFor({ state: 'detached' });
  // Straight to its DNS check: that is the next thing to do.
  await h1(p, name);
  await p.getByRole('button', { name: 'Erneut prüfen' }).waitFor();
}

await addServer(DEFAULT);
await images(p, '03-operator-server-without-sender');
// A form error marks its field, says why right there and puts the cursor into it.
await senders(p);
await p.getByRole('button', { name: /^(Ersten )?Absender anlegen$/ }).filter({ visible: true }).first().click();
await dialog.locator('#sender-address').fill('versand@example.test');
await button(dialog, 'Anlegen').click();
const nameField = dialog.locator('#sender-name');
await dialog.locator('#sender-name-fehler').getByText('Bitte den Namen eingeben, der im Postfach erscheinen soll', { exact: false }).waitFor();
assert.equal(await nameField.getAttribute('aria-invalid'), 'true');
assert.match(await nameField.getAttribute('aria-describedby'), /sender-name-fehler/);
assert.ok(await nameField.evaluate((el) => el === document.activeElement), 'the field with the error has the focus');
await images(p, '04a-sender-form-error');
await button(dialog, 'Abbrechen').click();
await dialog.waitFor({ state: 'detached' });
await createSender('Beispielpraxis', 'versand@example.test', DEFAULT, true);
const toCard = () => p.getByRole('link', { name: 'DNS-Einträge unter „Domains & Website“' });
const senderPage = p.url();
await toCard().click();
const dkim = p.getByTestId('domain-entry-dkim');
await dkim.locator('code').first().waitFor({ timeout: 20000 });
const ownName = await dkim.locator('code').first().textContent();
const ownValue = await dkim.locator('code').nth(1).textContent();
assert.match(ownName, /^nl\d+\._domainkey\.example\.test$/);
assert.match(ownValue, /^v=DKIM1; k=rsa; p=MII/);
await p.getByTestId('domain-entry-dmarc').getByText('v=DMARC1; p=none; rua=mailto:versand@example.test').waitFor();
await p.goto(senderPage);
await p.getByRole('button', { name: 'Erneut prüfen' }).and(p.locator(':enabled')).waitFor();
await images(p, '05-sender-dns-own-key');
// The first sender is the default of all; now a test mail goes out, signed with the own key.
await mailServers(p);
await card(p, DEFAULT).getByText('Absender: Beispielpraxis <versand@example.test>').waitFor();
await assertStatus(p, card(p, DEFAULT), 'neutral', 'Werden nicht abgeholt');
await statusPictures(p, 'mailserver-liste', 'Der Mailserver zeigt in Grau, dass Rückläufer nicht abgeholt werden.', card(p, DEFAULT));
await button(card(p, DEFAULT), `Test-Mail an mich (${DEFAULT})`).click();
await card(p, DEFAULT).getByText('an chef@example.test unterwegs', { exact: false }).waitFor();
assert.ok(await mail('chef@example.test', 'Test'), 'no test mail');
const signature = (await headersTo('chef@example.test'))['Dkim-Signature']?.[0] ?? '';
assert.ok(signature.includes(`s=${ownName.split('.')[0]}`) && signature.includes('d=example.test'), `not signed: ${signature}`);
await senders(p);
await card(p, 'Beispielpraxis').locator('span').getByText('Standard', { exact: true }).waitFor();
// One sender: nothing to choose yet.
assert.equal(await p.getByLabel('Dieser Newsletter versendet als').count(), 0, 'choice with a single sender');
await images(p, '06-operator-first-sender');

// ---------------------------------------------------------------- Does the own signature arrive intact? (card F3B00450)
await p.getByRole('link', { name: /DNS-Prüfung von example\.test \(Beispielpraxis\)/ }).click();
const probe = p.getByTestId('signature-probe');
const verdict = p.getByTestId('signature-verdict');
/** The section on screen, under the name of the sender (the head of the page does not scroll). */
async function probeImages(name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await probe.evaluate((e) => e.scrollIntoView({ block: 'end' }));
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}
await probeImages('14-probe-empty');
await button(probe, 'Unterschrift prüfen').click();
await verdict.getByText('Bitte zuerst die angekommene Mail', { exact: false }).waitFor();

await button(probe, 'Test-Mail an mich senden').click();
await probe.getByText('Die Test-Mail ist unterwegs an chef@example.test.', { exact: false }).waitFor();
// A second click right away: nothing is sent twice, and no recipient is made up.
await button(probe, 'Test-Mail an mich senden').click();
await probe.getByText('Die Test-Mail ist schon unterwegs.', { exact: false }).waitFor();
assert.equal(await probe.getByText('undefined').count(), 0, 'raw value on the page');
await probeImages('18-probe-sent-twice');
await mail('chef@example.test', 'Test-Mail von');
const found = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent('to:"chef@example.test" subject:"Test-Mail von"')}`)).json();
const raw = await (await fetch(`${API}/api/v1/message/${found.messages[0].ID}/raw`)).text();
const upload = () => probe.locator('input[type="file"]').setInputFiles({ name: 'test-mail.eml', mimeType: 'message/rfc822', buffer: Buffer.from(raw) });
/** As far down as a person can scroll. */
const atPageEnd = () => probe.evaluate((e) => {
  for (let box = e.parentElement; box; box = box.parentElement) box.scrollTop = box.scrollHeight;
});
const paste = async (text) => {
  await p.locator('#probe-mail').fill(text);
  await atPageEnd();
  await button(probe, 'Unterschrift prüfen').click();
};
/** The person stands at the end of the page and checks: the verdict has to be on screen without scrolling by hand. */
async function verdictInSight(name, check, expected) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    // The layout moves for a moment after a new window size; a person acts on a page at rest.
    await probe.evaluate(async (e) => {
      for (let last = ''; last !== JSON.stringify(e.getBoundingClientRect()); ) {
        last = JSON.stringify(e.getBoundingClientRect());
        await new Promise((done) => setTimeout(done, 400));
      }
    });
    await p.locator('#probe-mail').fill('x');
    await p.locator('#probe-mail').fill('');
    await atPageEnd();
    await check();
    await verdict.getByText(expected, { exact: false }).waitFor();
    await p.waitForFunction(() => {
      const box = document.querySelector('[data-testid="signature-verdict"]').getBoundingClientRect();
      const seen = (y) => document.querySelector('[data-testid="signature-verdict"]').contains(document.elementFromPoint(box.left + box.width / 2, y));
      return box.height > 0 && seen(box.top + 2) && seen(box.bottom - 2);
    }, undefined, { timeout: 5000 }).catch(async () => {
      const at = await p.evaluate(() => {
        const e = document.querySelector('[data-testid="signature-verdict"]');
        const r = e.getBoundingClientRect();
        const boxes = [];
        for (let box = e.parentElement; box; box = box.parentElement) {
          if (box.scrollHeight > box.clientHeight) boxes.push(`${box.tagName} ${getComputedStyle(box).overflowY} ${box.scrollTop}+${box.clientHeight}/${box.scrollHeight}`);
        }
        const hit = (y) => document.elementFromPoint(r.left + r.width / 2, y)?.outerHTML.slice(0, 80) ?? 'none';
        return { top: r.top, bottom: r.bottom, height: innerHeight, upper: hit(r.top + 2), lower: hit(r.bottom - 2), boxes };
      });
      assert.fail(`${name}: verdict out of sight on ${device} ${JSON.stringify(at)}`);
    });
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// Nothing published yet: said in plain words, with what to do.
await verdictInSight('15-probe-key-missing', upload, 'Der Schlüssel steht noch nicht bei example.test.');
await assertStatus(p, verdict, 'error', /^Der Schlüssel steht noch nicht bei example\.test\./);
records[`TXT ${ownName}`] = [ownValue];
await verdictInSight('16-probe-valid', upload, 'Die Unterschrift ist gültig.');
await assertStatus(p, verdict, 'success', /^Die Unterschrift ist gültig\./);
await statusPictures(p, 'unterschrift-probe', 'Unterschrift-Probe: Das Ergebnis steht direkt unter der Eingabe.', verdict);
// Pasted and changed on the way.
const changed = `${raw.replace(/\r\n/g, '\n')}Angehängte Werbung\n`;
await verdictInSight('17-probe-changed', () => paste(changed), 'Der Inhalt der Mail wurde unterwegs verändert');
await p.locator('#probe-mail').fill(`${changed} `);
assert.equal(await verdict.getByText('verändert', { exact: false }).count(), 0, 'old verdict stays next to changed text');

// ---------------------------------------------------------------- A second sender with the provider's key, for one newsletter
await addServer(OTHER);
await createSender('Beispielverein', 'nord@example.test', OTHER, false, 's1');
await images(p, '08-sender-dns-provider-key');
// One domain, two senders: the card names the key of each.
await toCard().click();
for (const host of [ownName, 's1._domainkey.example.test'])
  await p.getByTestId('domain-entry-dkim').getByText(host, { exact: true }).waitFor({ timeout: 20000 });
await senders(p);
await card(p, 'Beispielverein').getByText('noch keinem Newsletter').waitFor();
const choice = p.getByLabel('Dieser Newsletter versendet als');
assert.equal(await choice.locator('option:checked').textContent(), 'Standard („Beispielpraxis“ <versand@example.test>)');
await images(p, '09-operator-two-senders');

// A newsletter without a choice follows the default; the choice holds only for that newsletter.
await chooseCustomer(p, NORTH);
assert.equal(await choice.locator('option:checked').textContent(), 'Standard („Beispielpraxis“ <versand@example.test>)');
await choice.selectOption({ label: 'Beispielverein <nord@example.test>' });
await p.getByText('Dieser Newsletter versendet jetzt als „Beispielverein“ <nord@example.test>.', { exact: false }).waitFor();
await card(p, 'Beispielverein').getByText('Versendet diesen Newsletter').waitFor();
await card(p, 'Beispielverein').getByText(`Newsletter „${NORTH}“`, { exact: true }).waitFor();
await images(p, '10-operator-assigned');
await chooseCustomer(p, 'Standard');
assert.equal(await choice.locator('option:checked').textContent(), 'Standard („Beispielpraxis“ <versand@example.test>)');
assert.ok(await button(card(p, 'Beispielverein'), 'Beispielverein löschen').isDisabled(), 'delete enabled although chosen');
assert.ok(await button(card(p, 'Beispielpraxis'), 'Beispielpraxis löschen').isDisabled(), 'the default can be deleted');
await mailServers(p);
assert.ok(await button(card(p, OTHER), `${OTHER} löschen`).isDisabled(), 'a server with a sender can be deleted');
await images(p, '11-operator-in-use');

// ---------------------------------------------------------------- Newsletter staff: choose, test, no access data
const { page: m } = await open();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(m, 'Übersicht');
if (await customerSwitch(m).count()) {
  await chooseCustomer(m, NORTH, mailServers);
} else {
  await mailServers(m);
}
const text = await m.locator('main').innerText();
for (const secret of [host, 'Verschlüsselung', 'Anmeldung']) assert.ok(!text.includes(secret), `staff sees ${secret}`);
for (const name of [/bearbeiten/i, /löschen/i, /anlegen/i]) {
  assert.equal(await m.getByRole('button', { name }).count(), 0, `staff gets ${name} on mail servers`);
}
await button(card(m, OTHER), `Test-Mail an mich (${OTHER})`).click();
await card(m, OTHER).getByText('an mia.muster@example.test unterwegs', { exact: false }).waitFor();
await mail('mia.muster@example.test', 'Test');
assert.equal((await headersTo('mia.muster@example.test'))['Dkim-Signature'], undefined, 'the provider way signs in the program');
await images(m, '12-staff-mail-servers');
await senders(m);
const staffChoice = m.getByLabel('Dieser Newsletter versendet als');
assert.equal(await staffChoice.locator('option:checked').textContent(), 'Beispielverein <nord@example.test>');
for (const name of [/bearbeiten/i, /löschen/i, /zum Standard machen/i, /anlegen/i]) {
  assert.equal(await m.getByRole('button', { name }).count(), 0, `staff gets ${name} on senders`);
}
await images(m, '13-staff-senders');
await staffChoice.selectOption({ label: 'Standard („Beispielpraxis“ <versand@example.test>)' });
await m.getByText('Dieser Newsletter versendet jetzt als „Beispielpraxis“ <versand@example.test>.', { exact: false }).waitFor();
await staffChoice.selectOption({ label: 'Beispielverein <nord@example.test>' });
await m.getByText('Dieser Newsletter versendet jetzt als „Beispielverein“ <nord@example.test>.', { exact: false }).waitFor();

// ---------------------------------------------------------------- Changing a used server, frozen send, outage
// A forwarder in front of the test mail server: closing it is the outage.
const connections = new Set();
const forwarder = createServer((from) => {
  const to = connect(Number(port), host);
  from.pipe(to).pipe(from);
  for (const s of [from, to]) {
    connections.add(s);
    s.on('error', () => {});
  }
});
await new Promise((done) => forwarder.listen(0, '127.0.0.1', done));
await mailServers(p);
await button(card(p, OTHER), `${OTHER} bearbeiten`).click();
await dialog.getByText('Dieser Mailserver ist in Benutzung.', { exact: false }).waitFor();
await dialog.locator('#ms-host').fill('127.0.0.1');
await dialog.locator('#ms-port').fill('9');
await button(dialog, 'Speichern').click();
await dialog.getByRole('alert').filter({ hasText: 'Nicht gespeichert' }).waitFor().catch(async (e) => {
  console.log(await p.locator('body').innerText());
  throw e;
});
await images(p, '14-operator-change-refused');
await dialog.locator('#ms-port').fill(String(forwarder.address().port));
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await p.getByText('Die Test-Mail mit den neuen Angaben ist an chef@example.test unterwegs.', { exact: false }).waitFor();
await images(p, '15-operator-change-tested');

const inNorth = async (path, body) =>
  body ? post(path, body, { 'x-mandant': String(north) })
    : (await ctx.request.get(`${BASE}/admin/api/${path}`, { headers: { 'x-mandant': String(north) } })).json();
// One reader of the second newsletter, written directly: signing up is covered elsewhere.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
  `INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) VALUES (${north}, 'leser@example.test', 'subscribed', 'test', 'tok-leser')`]);
const campaign = (await inNorth('campaigns', { betreff: 'Vereinsnachricht', text: 'Hallo' })).id;
// The draft goes over the server of its newsletter; there is no second place to choose it.
await chooseCustomer(p, NORTH);
await p.goto(`${BASE}/admin/campaigns/${campaign}`);
await p.getByText(`Versendet über „${OTHER}“`, { exact: false }).waitFor();
assert.equal(await p.getByLabel('Versenden über').count(), 0, 'the draft still offers a server choice');
// The preview shows the sender of the assigned server; in the mail editor it stands beside the HTML (card 7B5355B7).
await p.getByRole('group', { name: 'Art' }).getByRole('button', { name: 'HTML', exact: true }).click();
await p.getByRole('region', { name: 'Vorschau' }).getByText('Beispielverein <nord@example.test>').waitFor();
await images(p, '16-draft-sends-over-assigned');
// The test mail names what is still missing at the sender's domain; sending still works (card CE415332).
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
const senderWarning = p.getByRole('status').filter({ hasText: 'Senden geht trotzdem.' });
await senderWarning.waitFor();
assert.match(await senderWarning.innerText(), /example\.test/);
await assertStatus(p, senderWarning, 'warning', /Senden geht trotzdem\.$/);
await images(p, '16a-draft-test-mail-sender-warning');
const testMail = await mail('chef@example.test', 'Vereinsnachricht');
const fromAssigned = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent('from:"nord@example.test" subject:"Vereinsnachricht"')}`)).json();
assert.ok(fromAssigned.messages?.length >= 1, 'the test mail did not go out with the assigned sender');
await new Promise((done) => forwarder.close(done) && connections.forEach((s) => s.destroy()));
await inNorth(`campaigns/${campaign}/release`, { code: /Freigabe-Code: (\d{6})/.exec(testMail)[1] });
for (let i = 0; !(await inNorth(`campaigns/${campaign}`)).bericht.outage; i++) {
  assert.ok(i < 60, 'no outage reported');
  await p.waitForTimeout(500);
}
await p.goto(`${BASE}/admin/campaigns/${campaign}`);
await p.getByText('Der Versand stockt.', { exact: false }).waitFor();
await images(p, '16b-outage-send');
await p.goto(`${BASE}/admin/`);
// The warnings are one line on top; the list opens with "Ansehen".
await p.getByRole('region', { name: 'Warnungen' }).getByRole('button', { name: 'Ansehen' }).click();
await p.getByText('stockt.', { exact: false }).first().waitFor();
await images(p, '16c-outage-overview');
// The operator moves the server back: the approved send waits until someone resumes it.
await mailServers(p);
await button(card(p, OTHER), `${OTHER} bearbeiten`).click();
await dialog.locator('#ms-port').fill(port);
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await p.goto(`${BASE}/admin/campaigns/${campaign}`);
await p.getByText('Angehalten: Der Betreiber hat den Mailserver umgestellt', { exact: false }).waitFor();
await images(p, '16d-send-paused-after-change');
await button(p, 'Fortsetzen').click();
// The delivery itself waits for its next attempt after the outage; resuming and sending is covered by the Rust test.
await p.getByText('Versand läuft weiter.').waitFor();

// ---------------------------------------------------------------- Another default; the old one can go
await chooseCustomer(p, 'Standard');
await button(card(p, 'Beispielverein'), 'Beispielverein zum Standard machen').click();
await card(p, 'Beispielverein').getByText('ist jetzt der Standard. Alle Newsletter ohne eigene Auswahl versenden damit.', { exact: false }).waitFor();
await card(p, 'Beispielverein').locator('span').getByText('Standard', { exact: true }).waitFor();
// The first newsletter had no choice: it follows the new default.
assert.equal(await choice.locator('option:checked').textContent(), 'Standard („Beispielverein“ <nord@example.test>)');
await card(p, 'Beispielpraxis').getByText('noch keinem Newsletter').waitFor();
await images(p, '17-operator-new-default');
await button(card(p, 'Beispielpraxis'), 'Beispielpraxis löschen').click();
// The program's own key goes with the sender: its DKIM entry may be removed afterwards.
await dialog.getByText('löschen?').waitFor();
assert.match((await dialog.textContent()).replace(/\s+/g, ' '), /Schlüssel, mit dem das Newslettersystem unterschreibt.*DKIM-Eintrag nl\d+\._domainkey\.example\.test bei der Domain können Sie danach löschen/);
await images(p, '17b-sender-delete-own-key');
await button(dialog, 'Löschen').click();
await p.getByText('„Beispielpraxis“ ist gelöscht.').waitFor();
await card(p, 'Beispielpraxis').waitFor({ state: 'detached', timeout: 5000 }).catch(() => assert.fail('deleted sender still listed'));
// With the provider's key the DKIM entry is the provider's: deleting it would cost every mail of the domain its signature.
await createSender('Sommerfest-Team', 'fest@example.test', DEFAULT, false, 'selector1', false);
await senders(p);
await button(card(p, 'Sommerfest-Team'), 'Sommerfest-Team löschen').click();
await dialog.getByText('Den DKIM-Eintrag bei der Domain bitte nicht löschen: Er gehört Ihrem Mail-Anbieter', { exact: false }).waitFor();
assert.equal(await dialog.getByText('Newslettersystem unterschreibt', { exact: false }).count(), 0);
await images(p, '17c-sender-delete-provider-key');
await button(dialog, 'Löschen').click();
await p.getByText('„Sommerfest-Team“ ist gelöscht.').waitFor();
// A single sender again: nothing to choose.
assert.equal(await choice.count(), 0, 'choice with a single sender');
// Its server has no sender left and can go.
await mailServers(p);
await button(card(p, DEFAULT), `${DEFAULT} löschen`).click();
await button(dialog, 'Löschen').click();
await p.getByText(`„${DEFAULT}“ ist gelöscht.`).waitFor();
await card(p, DEFAULT).waitFor({ state: 'detached', timeout: 5000 }).catch(() => assert.fail('deleted server still listed'));
await images(p, '18-operator-old-default-deleted');

assert.deepEqual(errors, []);
await browser.close();
dns.close();
console.log('Browser E2E mail servers and senders green.');
