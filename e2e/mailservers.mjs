// Browser E2E: one default mail server for all newsletters, another one assigned per newsletter (card 9BF35111). The
// operator creates the servers once, a newsletter gets another one assigned, and test mails really arrive. Started by scripts/e2e.sh (own instance; sets
// BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK). With MAILSERVER_IMAGES=<dir> it also writes the images
// (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { connect, createServer } from 'node:net';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, MAILSERVER_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
const SOUTH = 'Beispielwerkstatt Süd';
const DEFAULT = 'Versand-Postfach';
const OTHER = 'Vereins-Postfach';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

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
  await p.goto(`${BASE}/verwaltung/mailserver`);
  await h1(p, 'Mailserver');
  await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
}

const customerSwitch = (p) => p.locator('label > select.feld-auswahl').filter({ visible: true }).first();

async function chooseCustomer(p, name) {
  const selector = customerSwitch(p);
  const selected = selector.locator('option:checked');
  if (await selected.textContent() !== name) {
    // Switching customers loads a new dashboard document, even from the dashboard itself.
    await Promise.all([
      p.waitForEvent('framenavigated', (frame) => (
        frame === p.mainFrame() && new URL(frame.url()).pathname === '/verwaltung'
      )),
      selector.selectOption({ label: name }),
    ]);
    await h1(p, 'Übersicht');
  }
  await mailServers(p);
  assert.equal(await selected.textContent(), name);
}

// ---------------------------------------------------------------- Operator: two more customers, one staff member
const { ctx, page: p } = await open();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const north = (await post('mandanten', { name: NORTH })).id;
await post('mandanten', { name: SOUTH });
const member = (await get('benutzer')).benutzer.find((b) => b.email === 'mia.muster@example.test');
await post(`people/${member.id}/customers`, { action: 'add', customer: north, groups: ['Verwaltung'] });

// ---------------------------------------------------------------- The first server becomes the default of all
await mailServers(p);
await images(p, '01-operator-empty');
const [host, port] = SMTP_ADDR.split(':');
const dialog = p.getByRole('dialog');
async function create(name, address) {
  await button(p, (await p.getByRole('button', { name: 'Ersten Mailserver anlegen' }).count()) ? 'Ersten Mailserver anlegen' : 'Mailserver anlegen').click();
  await dialog.getByLabel('Bezeichnung').fill(name);
  await dialog.locator('#ms-absender-name').fill('Beispielpraxis');
  await dialog.locator('#ms-absender-adresse').fill(address);
  await dialog.locator('#ms-host').fill(host);
  await dialog.locator('#ms-port').fill(port);
  await dialog.locator('#ms-tls').selectOption('none');
}
await create(DEFAULT, 'versand@example.test');
const defaultBox = dialog.getByLabel('Standard: alle Newsletter ohne eigene Zuweisung versenden hierüber');
assert.ok(await defaultBox.isChecked(), 'the first server is not the default');
assert.ok(await defaultBox.isDisabled(), 'the first server could be created without being the default');
for (const gone of ['Für mehrere Kunden', 'Freigabe für Kunden', 'Eigener Absender']) {
  assert.equal(await dialog.getByText(gone).count(), 0, `dialog still offers ${gone}`);
}
await images(p, '02-operator-dialog');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });
await p.getByText(`„${DEFAULT}“ ist angelegt.`, { exact: false }).waitFor();
await card(p, DEFAULT).locator('span').getByText('Standard', { exact: true }).waitFor();
await card(p, DEFAULT).getByText('alle Newsletter ohne eigene Zuweisung').waitFor();
// One server: nothing to choose yet.
assert.equal(await p.getByLabel('Dieser Newsletter versendet über').count(), 0, 'choice with a single server');
await button(card(p, DEFAULT), `Test-Mail an mich (${DEFAULT})`).click();
await card(p, DEFAULT).getByText('an chef@example.test unterwegs', { exact: false }).waitFor();
assert.ok(await mail('chef@example.test', 'Test'), 'no test mail');
await images(p, '03-operator-default-and-test-mail');

// ---------------------------------------------------------------- A second server, assigned to one newsletter
await create(OTHER, 'nord@example.test');
assert.ok(!(await defaultBox.isChecked()), 'a second server is the default without asking');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });
await card(p, OTHER).getByText('noch keinen Newsletter').waitFor();
const choice = p.getByLabel('Dieser Newsletter versendet über');
assert.equal(await choice.locator('option:checked').textContent(), `Standard („${DEFAULT}“)`);
await images(p, '04-operator-two-servers');

// A newsletter without an assignment follows the default; the assignment holds only for that newsletter.
await chooseCustomer(p, NORTH);
assert.equal(await choice.locator('option:checked').textContent(), `Standard („${DEFAULT}“)`);
await choice.selectOption({ label: OTHER });
await p.getByText(`Dieser Newsletter versendet jetzt über „${OTHER}“.`, { exact: false }).waitFor();
await card(p, OTHER).getByText('Versendet diesen Newsletter').waitFor();
await card(p, OTHER).getByText(`„${NORTH}“`, { exact: true }).waitFor();
await images(p, '05-operator-assigned');
await chooseCustomer(p, 'Standard');
assert.equal(await choice.locator('option:checked').textContent(), `Standard („${DEFAULT}“)`);
await card(p, OTHER).getByText('Er ist zugewiesen', { exact: false }).waitFor();
assert.ok(await button(card(p, OTHER), `${OTHER} löschen`).isDisabled(), 'delete enabled although assigned');
await card(p, DEFAULT).getByText('Er ist der Standard', { exact: false }).waitFor();
assert.ok(await button(card(p, DEFAULT), `${DEFAULT} löschen`).isDisabled(), 'the default can be deleted');
await images(p, '06-operator-in-use');

// ---------------------------------------------------------------- Newsletter staff: choose, test, no access data
const { page: m } = await open();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(m, 'Übersicht');
if (await customerSwitch(m).count()) {
  await chooseCustomer(m, NORTH);
} else {
  await mailServers(m);
}
const staffChoice = m.getByLabel('Dieser Newsletter versendet über');
assert.equal(await staffChoice.locator('option:checked').textContent(), OTHER);
const text = await m.locator('main').innerText();
for (const secret of [host, 'Verschlüsselung', 'Anmeldung']) assert.ok(!text.includes(secret), `staff sees ${secret}`);
for (const name of [/bearbeiten/i, /löschen/i, /zum Standard machen/i, /anlegen/i]) {
  assert.equal(await m.getByRole('button', { name }).count(), 0, `staff gets ${name}`);
}
await images(m, '07-staff-view');
await button(card(m, OTHER), `Test-Mail an mich (${OTHER})`).click();
await card(m, OTHER).getByText('an mia.muster@example.test unterwegs', { exact: false }).waitFor();
await mail('mia.muster@example.test', 'Test');
await staffChoice.selectOption({ label: `Standard („${DEFAULT}“)` });
await m.getByText(`Dieser Newsletter versendet jetzt über „${DEFAULT}“.`, { exact: false }).waitFor();
await staffChoice.selectOption({ label: OTHER });
await m.getByText(`Dieser Newsletter versendet jetzt über „${OTHER}“.`, { exact: false }).waitFor();
await images(m, '08-staff-assigned');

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
await button(card(p, OTHER), `${OTHER} bearbeiten`).click();
await dialog.getByText('Dieser Mailserver ist in Benutzung.', { exact: false }).waitFor();
await dialog.locator('#ms-host').fill('127.0.0.1');
await dialog.locator('#ms-port').fill('9');
await button(dialog, 'Speichern').click();
await dialog.getByRole('alert').filter({ hasText: 'Nicht gespeichert' }).waitFor().catch(async (e) => {
  console.log(await p.locator('body').innerText());
  throw e;
});
await images(p, '09-operator-change-refused');
await dialog.locator('#ms-port').fill(String(forwarder.address().port));
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await p.getByText('Die Test-Mail mit den neuen Angaben ist an chef@example.test unterwegs.', { exact: false }).waitFor();
await images(p, '10-operator-change-tested');

const inNorth = async (path, body) =>
  body ? post(path, body, { 'x-mandant': String(north) })
    : (await ctx.request.get(`${BASE}/verwaltung/api/${path}`, { headers: { 'x-mandant': String(north) } })).json();
// One reader of the second newsletter, written directly: signing up is covered elsewhere.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
  `INSERT INTO contacts (mandant_id, email, status, source, unsubscribe_token) VALUES (${north}, 'leser@example.test', 'subscribed', 'test', 'tok-leser')`]);
const campaign = (await inNorth('versaende', { betreff: 'Vereinsnachricht', text: 'Hallo' })).id;
// The draft goes over the server of its newsletter; there is no second place to choose it.
await chooseCustomer(p, NORTH);
await p.goto(`${BASE}/verwaltung/versaende/${campaign}`);
await p.getByText(`Versendet über „${OTHER}“`, { exact: false }).waitFor();
assert.equal(await p.getByLabel('Versenden über').count(), 0, 'the draft still offers a server choice');
// The preview shows the sender of the assigned server; in the mail editor it stands beside the HTML (card 7B5355B7).
await p.getByRole('group', { name: 'Art' }).getByRole('button', { name: 'HTML', exact: true }).click();
await p.getByRole('region', { name: 'Vorschau' }).getByText('Beispielpraxis <nord@example.test>').waitFor();
await images(p, '11-draft-sends-over-assigned');
await inNorth(`versaende/${campaign}/test`, {});
const testMail = await mail('chef@example.test', 'Vereinsnachricht');
const fromAssigned = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent('from:"nord@example.test" subject:"Vereinsnachricht"')}`)).json();
assert.ok(fromAssigned.messages?.length >= 1, 'the test mail did not go out with the assigned sender');
await new Promise((done) => forwarder.close(done) && connections.forEach((s) => s.destroy()));
await inNorth(`versaende/${campaign}/freigeben`, { code: /Freigabe-Code: (\d{6})/.exec(testMail)[1] });
for (let i = 0; !(await inNorth(`versaende/${campaign}`)).bericht.outage; i++) {
  assert.ok(i < 60, 'no outage reported');
  await p.waitForTimeout(500);
}
await p.goto(`${BASE}/verwaltung/versaende/${campaign}`);
await p.getByText('Der Versand stockt.', { exact: false }).waitFor();
await images(p, '12-outage-send');
await p.goto(`${BASE}/verwaltung/`);
// The warnings are one line on top; the list opens with "Ansehen".
await p.getByRole('region', { name: 'Warnungen' }).getByRole('button', { name: 'Ansehen' }).click();
await p.getByText('stockt.', { exact: false }).first().waitFor();
await images(p, '13-outage-overview');
// The operator moves the server back: the approved send waits until someone resumes it.
await mailServers(p);
await button(card(p, OTHER), `${OTHER} bearbeiten`).click();
await dialog.locator('#ms-port').fill(port);
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await p.goto(`${BASE}/verwaltung/versaende/${campaign}`);
await p.getByText('Angehalten: Der Betreiber hat den Mailserver umgestellt', { exact: false }).waitFor();
await images(p, '14-send-paused-after-change');
await button(p, 'Fortsetzen').click();
// The delivery itself waits for its next attempt after the outage; resuming and sending is covered by the Rust test.
await p.getByText('Versand läuft weiter.').waitFor();

// ---------------------------------------------------------------- Another default; the old one can go
await chooseCustomer(p, 'Standard');
await button(card(p, OTHER), `${OTHER} zum Standard machen`).click();
await card(p, OTHER).getByText('ist jetzt der Standard. Alle Newsletter ohne eigene Zuweisung versenden darüber.', { exact: false }).waitFor();
await card(p, OTHER).locator('span').getByText('Standard', { exact: true }).waitFor();
// The first newsletter had no assignment: it follows the new default.
assert.equal(await choice.locator('option:checked').textContent(), `Standard („${OTHER}“)`);
await card(p, DEFAULT).getByText('noch keinen Newsletter').waitFor();
await images(p, '15-operator-new-default');
await button(card(p, DEFAULT), `${DEFAULT} löschen`).click();
await button(dialog, 'Löschen').click();
await p.getByText(`„${DEFAULT}“ ist gelöscht.`).waitFor();
await card(p, DEFAULT).waitFor({ state: 'detached', timeout: 5000 }).catch(() => assert.fail('deleted server still listed'));
// A single server again: nothing to choose.
assert.equal(await choice.count(), 0, 'choice with a single server');
await images(p, '16-operator-old-default-deleted');

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E mail servers green.');
