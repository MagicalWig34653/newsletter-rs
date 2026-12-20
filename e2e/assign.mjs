// Browser E2E: "assign to another customer" and the page per person (card 8466046A), only for who manages all
// customers. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, MAILPIT_API). With
// ASSIGN_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, ASSIGN_IMAGES: IMAGES } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const MIA = 'mia.muster@example.test';
const NORTH = 'Beispielverein Nord';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const { mail } = postfach(API);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await ctx.newPage();
// 4xx/500 are produced on purpose in the error cases.
p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const card = (name) => p.getByRole('listitem', { name, exact: true });
const message = (text) => p.getByText(text, { exact: true }).waitFor();
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const assignButton = () => p.getByRole('button', { name: /zuweisen/ }).filter({ visible: true }).first();
const preview = () => p.getByTestId('assign-preview');

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await dialog().count()) > 0;
    if (open) assert.ok(await dialog().evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: mode });
      await p.waitForTimeout(400); // colour transitions of the dialog
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

/** Opens the dialog behind `trigger` and chooses the target customer. */
async function openFor(trigger, target) {
  await trigger.click();
  await dialog().getByLabel('Neuer Kunde').selectOption({ label: target });
}
const close = async () => {
  await button('Abbrechen', dialog()).click();
  await dialog().waitFor({ state: 'detached' });
};

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);

const [host, port] = SMTP_ADDR.split(':');
const server = (name) => ({ bezeichnung: name, host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('mailserver', server('Post'));
const tag = (await post('tags', { name: 'Kartenverkauf' })).id;
await post('empfaenger', { email: 'anna.beispiel@example.test' });
await post('empfaenger', { email: 'ben.beispiel@example.test' });

// ---------------------------------------------------------------- Only one customer: the dialog says what is missing
await p.goto(`${BASE}/verwaltung/tags`);
await h1('Tags');
await assignButton().click();
await dialog().getByText('Es gibt noch keinen anderen Kunden.').waitFor();
await images('no-other-customer');
await close();

await post('mandanten', { name: NORTH });
await post('mandanten', { name: 'Beispielwerkstatt Süd' });

// ---------------------------------------------------------------- Page per person
await p.goto(`${BASE}/verwaltung/personen`);
await h1('Personen & Rechte');
await p.getByRole('link', { name: 'Kunden von Mia Muster' }).filter({ visible: true }).first().click();
await h1('Mia Muster');
const address = new URL(p.url()).pathname;
await card('Standard').waitFor();
await button('Kunde hinzufügen').click();
await dialog().getByLabel('Kunde').selectOption({ label: NORTH });
await dialog().getByLabel('Adresspflege').check();
await images('person-add-customer');
await button('Hinzufügen', dialog()).click();
await message(`Mia Muster hat jetzt Zugang bei ${NORTH}. Es ging keine E-Mail raus.`);
await card('Standard').getByLabel('Adresspflege').check();
await message('Gruppen bei Standard gespeichert.');
await p.reload();
await h1('Mia Muster');
assert.ok(await card('Standard').getByLabel('Adresspflege').isChecked(), 'group gone after reload');
await images('person');

// Assign the person: without a group of the target it is refused in the preview.
await openFor(card('Standard').getByRole('button', { name: 'Von Standard einem anderen Kunden zuweisen' }), 'Beispielwerkstatt Süd');
await preview().getByText('Geht gerade nicht').waitFor();
assert.ok(await button('Zuweisen', dialog()).isDisabled(), 'assign enabled although blocked');
await images('person-blocked-preview');
await dialog().getByLabel('Adresspflege').check();
await preview().getByText('Das geht mit').waitFor();
await images('person-preview');
await button('Zuweisen', dialog()).click();
await dialog().getByText('Zugewiesen', { exact: true }).waitFor();
await images('person-assigned');
await button('Schließen', dialog()).click();
await card('Beispielwerkstatt Süd').waitFor();
assert.equal(await card('Standard').count(), 0, 'old customer still listed');

// Remove, then the last customer: blocks the access after asking.
await button('Bei Beispielwerkstatt Süd entfernen').click();
await button('Entfernen', dialog()).click();
await message('Mia Muster hat keinen Zugang mehr bei Beispielwerkstatt Süd.');
await button(`Bei ${NORTH} entfernen`).click();
await dialog().getByText('Zugang von Mia Muster sperren?').waitFor();
await images('person-last-customer');
await button('Zugang sperren', dialog()).click();
await p.getByText('Der Zugang ist gesperrt: Mia Muster kann sich nicht anmelden.').waitFor();
await images('person-blocked');
await button('Entsperren').click();
await message('Mia Muster ist entsperrt.');

// ---------------------------------------------------------------- Recipients, from the list
await p.goto(`${BASE}/verwaltung/empfaenger`);
await h1('Empfänger');
await button('Empfänger auswählen').click();
await p.getByRole('checkbox', { name: 'anna.beispiel@example.test auswählen' }).filter({ visible: true }).check();
await images('recipients-selected');
await openFor(assignButton(), NORTH);
await preview().getByText('Das geht mit').waitFor();
assert.ok(await button('Zuweisen', dialog()).isDisabled(), 'assign enabled without consent');
await dialog().getByLabel(/Die Einwilligung dieser Empfänger/).check();
await images('recipients-preview');
// Something changes after the preview: nothing happens, the new preview shows.
const id = (await get('empfaenger?suche=anna')).empfaenger[0].id;
await post(`empfaenger/${id}/tags`, { tag_id: tag, aktiv: true });
await button('Zuweisen', dialog()).click();
await dialog().getByText('Inzwischen hat sich etwas geändert.').waitFor();
await images('recipients-changed');
await button('Zuweisen', dialog()).click();
await dialog().getByText('Zugewiesen', { exact: true }).waitFor();
await button('Schließen', dialog()).click();
await p.getByText('1 Empfänger', { exact: true }).waitFor();

// ---------------------------------------------------------------- Every other kind of object has its button
await post('ways', { name: 'Website', tag_id: tag, integration: 'php', confirmation_mail: false });
const draft = (await post('versaende', { betreff: 'Sommerprogramm', text: 'Hallo' })).id;
for (const [path, title, name] of [
  ['tags', 'Tags', 'tag'],
  ['formulare', 'Formulare', 'form'],
  ['mailserver', 'Mailserver', 'mail-server'],
  [`drafts/${draft}`, 'Sommerprogramm', 'draft'],
  ['personen/gruppen', 'Personen & Rechte', 'group'],
]) {
  await p.goto(`${BASE}/verwaltung/${path}`);
  await h1(title);
  await assignButton().waitFor();
  if (name === 'tag' || name === 'mail-server') await images(`${name}-list`);
  await openFor(assignButton(), NORTH);
  await preview().waitFor();
  await images(`${name}-preview`);
  await close();
}
await p.goto(`${BASE}/verwaltung/einstellungen`);
await h1('Einstellungen');
await openFor(button('Newsletter zuweisen'), NORTH);
await preview().waitFor();
await images('newsletter-preview');
await close();

// ---------------------------------------------------------------- Loading error of the dialog, and without the right
await p.goto(`${BASE}/verwaltung/tags`);
await h1('Tags');
const targets = (url) => url.pathname.endsWith('/api/assign/targets');
await p.route(targets, (route) => route.fulfill({ status: 500, json: {} }));
await assignButton().click();
await button('Erneut versuchen', dialog()).waitFor();
await images('load-error');
await p.unroute(targets);
await button('Erneut versuchen', dialog()).click();
await dialog().getByLabel('Neuer Kunde').waitFor();
await close();
const session = (url) => url.pathname.endsWith('/api/sitzung');
await p.route(session, async (route) => {
  const answer = await route.fetch();
  await route.fulfill({ response: answer, json: { ...(await answer.json()), superadmin: false } });
});
await p.goto(`${BASE}/verwaltung/tags`);
await h1('Tags');
await button('„Kartenverkauf“ bearbeiten').waitFor();
assert.equal(await p.getByRole('button', { name: /zuweisen/ }).count(), 0, 'button without the right');
await images('without-right');
await p.goto(BASE + address);
await h1('Nicht freigegeben');
await p.unroute(session);

// The audit log says it in words, at the old and at the new customer.
await p.goto(`${BASE}/verwaltung/personen/protokoll`);
await p.getByText('Einem anderen Kunden zugewiesen').first().waitFor();
await images('audit-log');
void mail;
void MIA;

assert.deepEqual(errors, [], `console errors: ${errors.join(' | ')}`);
await browser.close();
console.log('Assign: green.');
