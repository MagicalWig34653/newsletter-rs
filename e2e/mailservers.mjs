// Browser E2E: shared mail servers (card E452AA2C). The operator creates one server once, releases it per customer,
// each customer picks it as default, and a test mail really arrives. Started by scripts/e2e.sh (own instance; sets
// BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK). With MAILSERVER_IMAGES=<dir> it also writes the images
// (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, MAILSERVER_IMAGES: IMAGES } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
const SOUTH = 'Beispielwerkstatt Süd';
const SHARED = 'Versand-Postfach';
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
      await p.emulateMedia({ colorScheme: mode });
      await p.waitForTimeout(400);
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
  await customerSwitch(p).selectOption({ label: name });
  await p.waitForLoadState('networkidle');
  await mailServers(p);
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

// ---------------------------------------------------------------- Create once, release per customer
await mailServers(p);
await images(p, '01-operator-empty');
const [host, port] = SMTP_ADDR.split(':');
await button(p, 'Ersten Mailserver anlegen').click();
const dialog = p.getByRole('dialog');
await dialog.getByLabel('Für mehrere Kunden').check();
await dialog.getByLabel('Bezeichnung').fill(SHARED);
await dialog.locator('#ms-absender-name').fill('Beispielpraxis');
await dialog.locator('#ms-absender-adresse').fill('versand@example.test');
await dialog.locator('#ms-host').fill(host);
await dialog.locator('#ms-port').fill(port);
await dialog.locator('#ms-tls').selectOption('none');
const release = (name) => dialog.getByRole('group', { name, exact: true });
await release('Standard').getByLabel('Standard').check();
await release(NORTH).getByLabel(NORTH).check();
await release(NORTH).getByLabel('Eigener Absender').check();
await release(NORTH).getByLabel('Name', { exact: true }).fill(NORTH);
await release(NORTH).getByLabel('E-Mail-Adresse').fill('nord@example.test');
await dialog.getByLabel('Für mehrere Kunden').scrollIntoViewIfNeeded();
await images(p, '02-operator-dialog');
await release(NORTH).scrollIntoViewIfNeeded();
await images(p, '03-operator-dialog-releases');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });
await p.getByText(`„${SHARED}“ ist angelegt.`, { exact: false }).waitFor();
await p.getByText('Noch kein Standard gewählt.', { exact: false }).waitFor();
await images(p, '04-operator-created');

// ---------------------------------------------------------------- Choose it as default and send a real test mail
await button(card(p, SHARED), `${SHARED} zum Standard machen`).click();
await card(p, SHARED).locator('span').getByText('Standard', { exact: true }).waitFor();
await button(card(p, SHARED), `Test-Mail an mich (${SHARED})`).click();
await card(p, SHARED).getByText('an chef@example.test unterwegs', { exact: false }).waitFor();
assert.ok(await mail('chef@example.test', 'Test'), 'no test mail');
await images(p, '05-operator-default-and-test-mail');

// ---------------------------------------------------------------- The customer it is not released to
await chooseCustomer(p, SOUTH);
await card(p, SHARED).getByText('Für den gerade gewählten Kunden nicht freigegeben.', { exact: false }).waitFor();
assert.equal(await button(card(p, SHARED), `${SHARED} zum Standard machen`).count(), 0, 'default offered without release');
await images(p, '06-operator-not-released');

// ---------------------------------------------------------------- Customer staff: sees it, no access data
const { page: m } = await open();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(m, 'Übersicht');
if (await customerSwitch(m).count()) {
  await chooseCustomer(m, NORTH);
} else {
  await mailServers(m);
}
const own = card(m, SHARED);
await own.getByText('Vom Betreiber bereitgestellt').waitFor();
await own.getByText('nord@example.test', { exact: false }).waitFor();
const text = await m.locator('main').innerText();
for (const secret of [host, 'Verschlüsselung', 'Anmeldung']) assert.ok(!text.includes(secret), `customer sees ${secret}`);
assert.equal(await own.getByRole('button', { name: /bearbeiten/i }).count(), 0);
assert.equal(await own.getByRole('button', { name: /löschen/i }).count(), 0);
await images(m, '07-customer-released');
await button(own, `${SHARED} zum Standard machen`).click();
await own.locator('span').getByText('Standard', { exact: true }).waitFor();
await button(own, `Test-Mail an mich (${SHARED})`).click();
await own.getByText('an mia.muster@example.test unterwegs', { exact: false }).waitFor();
await mail('mia.muster@example.test', 'Test');
await images(m, '08-customer-default-and-test-mail');

// ---------------------------------------------------------------- In use: no delete, no silent withdrawal
await chooseCustomer(p, 'Standard');
await card(p, SHARED).getByText('Er ist noch in Benutzung bei', { exact: false }).waitFor();
assert.ok(await button(card(p, SHARED), `${SHARED} löschen`).isDisabled(), 'delete enabled although in use');
await images(p, '09-operator-in-use');
await button(card(p, SHARED), `${SHARED} bearbeiten`).click();
await release(NORTH).getByLabel(NORTH).uncheck();
await button(dialog, 'Speichern').click();
await dialog.getByRole('alert').filter({ hasText: NORTH }).waitFor();
await images(p, '10-operator-withdraw-refused');
await button(dialog, 'Abbrechen').click();

// ---------------------------------------------------------------- An existing own server becomes a shared one (card 535C313E)
const OWN = 'Praxis-Postfach';
await chooseCustomer(p, 'Standard');
await button(p, 'Mailserver anlegen').click();
await dialog.getByLabel('Bezeichnung').fill(OWN);
await dialog.locator('#ms-absender-name').fill('Beispielpraxis');
await dialog.locator('#ms-absender-adresse').fill('praxis@example.test');
await dialog.locator('#ms-host').fill(host);
await dialog.locator('#ms-port').fill(port);
await dialog.locator('#ms-tls').selectOption('none');
await button(dialog, 'Anlegen').click();
await dialog.waitFor({ state: 'detached' });
await button(card(p, OWN), `${OWN} zum Standard machen`).click();
await card(p, OWN).locator('span').getByText('Standard', { exact: true }).waitFor();
await button(card(p, OWN), `${OWN} bearbeiten`).click();
await dialog.getByLabel('Für mehrere Kunden').check();
assert.ok(await release('Standard').getByLabel('Standard').isChecked(), 'owner not preselected');
await release(NORTH).getByLabel(NORTH).check();
await dialog.getByLabel('Für mehrere Kunden').scrollIntoViewIfNeeded();
await images(p, '11-own-server-becomes-shared');
await button(dialog, 'Speichern').click();
await dialog.waitFor({ state: 'detached' });
await card(p, OWN).getByText('Freigegeben für', { exact: false }).waitFor();
await card(p, OWN).locator('span').getByText('Standard', { exact: true }).waitFor();
await images(p, '12-own-server-shared');
await chooseCustomer(p, NORTH);
await card(p, OWN).waitFor();
await button(card(p, OWN), `${OWN} zum Standard machen`).waitFor();

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E mail servers green.');
