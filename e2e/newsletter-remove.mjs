// Browser E2E: deactivate ("Stilllegen"), switch on again and delete a newsletter for good (card 2599BBF6), only for
// who manages all customers. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, MAILPIT_API).
// With REMOVE_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { foto, link, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { statusPictures } from './status-appearance.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, MAILPIT_API, REMOVE_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && MAILPIT_API && DB_CONTAINER && DB_NAME, 'environment incomplete');
// For the state "mails are still on their way".
const sql = (statement) => execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
const SOUTH = 'Beispielwerkstatt Süd';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP, acceptDownloads: true });
const p = await ctx.newPage();
// 4xx/500 are produced on purpose in the error cases.
p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const message = (text) => p.getByText(text, { exact: false }).first().waitFor();
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await dialog().count()) > 0;
    if (open) assert.ok(await dialog().evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('customers', { name: NORTH });
await post('customers', { name: SOUTH });
const customers = (await get('customers')).mandanten;
const north = customers.find((c) => c.name === NORTH);
const south = customers.find((c) => c.name === SOUTH);
// North sends over its own server: one default for all, another one assigned per newsletter (card 9BF35111).
const { id: northServer } = await post('mail-servers', { bezeichnung: 'Post Nord', host, port: Number(port), tls: 'none', absender_name: 'Beispielverein', absender_adresse: 'nord@example.test', standard: false });
const northSender = (await get('senders')).senders.find((x) => x.mail_server.id === northServer).id;
await post('senders/assignment', { sender: northSender }, { 'X-Mandant': String(north.id) });
// Something to lose: recipients and a draft at the newsletter that gets deleted.
for (const email of ['anna.beispiel@example.test', 'ben.beispiel@example.test']) await post('recipients', { email }, { 'X-Mandant': String(north.id) });
await post('campaigns', { betreff: 'Frühjahrsgruß', text: 'Hallo zusammen' }, { 'X-Mandant': String(north.id) });

// ---------------------------------------------------------------- The list: every state of a newsletter
await p.goto(`${BASE}/admin/newsletter`);
await h1('Newsletter');
// One word for one thing: the page speaks of "Newsletter" only (the switcher in the sidebar is another view).
const pageText = await p.locator('main').innerText();
assert.ok(!/\bKunde[n]?\b/.test(pageText), `the page mixes "Kunde" and "Newsletter": ${pageText.match(/.{0,40}\bKunde[n]?\b.{0,40}/)?.[0]}`);
assert.equal(await p.getByRole('button', { name: 'Neuer Newsletter' }).count(), 1, 'button to create a newsletter');
await p.getByText('Der erste Newsletter bleibt', { exact: false }).waitFor();
assert.equal(await p.getByRole('button', { name: /Standard (stilllegen|endgültig löschen)/ }).count(), 0, 'the first newsletter cannot be removed');
await button(`${NORTH} stilllegen`).waitFor();
await images('list');

// ---------------------------------------------------------------- One switcher: the sidebar (card 02CD2017)
// The page has no button to switch; it only says which newsletter is chosen, and that follows the sidebar.
async function switchesInSidebar(page, device) {
  const main = page.locator('main');
  const chosen = main.locator('li').filter({ has: page.getByText('gerade gewählt', { exact: true }) }).locator('strong');
  const choose = async (name) => {
    if (device === 'phone') await page.getByRole('button', { name: 'Navigation öffnen' }).click();
    await page.getByRole('combobox', { name: 'Newsletter', exact: true }).selectOption({ label: name });
    await page.locator('h1').filter({ hasText: 'Übersicht' }).first().waitFor();
    await page.goto(`${BASE}/admin/newsletter`);
    await main.locator('li').first().waitFor();
    assert.deepEqual(await chosen.allInnerTexts(), [name], `${device}: "gerade gewählt" after choosing ${name}`);
  };
  await page.goto(`${BASE}/admin/newsletter`);
  await main.locator('li').first().waitFor();
  assert.equal(await chosen.count(), 1, `${device}: exactly one newsletter is marked as chosen`);
  assert.equal(await main.getByRole('button', { name: /wechseln/i }).count(), 0, `${device}: a second way to switch on the page`);
  await choose(SOUTH);
  assert.equal(await main.getByRole('button', { name: /wechseln/i }).count(), 0, `${device}: a second way to switch on the page`);
  await choose(NORTH);
}
await switchesInSidebar(p, 'desktop');
await p.setViewportSize(PHONE);
await switchesInSidebar(p, 'phone');
await p.setViewportSize(DESKTOP);
// Without superadmin: a person who manages two newsletters.
const member = 'mia.muster@example.test';
const grant = (id) => post('users', { name: 'Mia Muster', email: member, roles: ['Verwaltung'] }, { 'X-Mandant': String(id) });
// The first mail carries the setup link, the second one (more access) none: read it in between.
await grant(north.id);
const setup = link(await postfach(MAILPIT_API).mail(member, 'Zugang'), '/admin/setup');
await grant(south.id);
const memberCtx = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP });
const m = await memberCtx.newPage();
m.on('pageerror', (e) => errors.push(String(e)));
await passkeyEinrichten(m, setup);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.locator('h1').filter({ hasText: 'Übersicht' }).first().waitFor();
await switchesInSidebar(m, 'desktop');
assert.equal(await m.getByRole('button', { name: 'Neuer Newsletter' }).count(), 0, 'the second person is not a superadmin');
await m.setViewportSize(PHONE);
await switchesInSidebar(m, 'phone');
await memberCtx.close();
await p.goto(`${BASE}/admin/newsletter`);
// Choose the first newsletter again for the steps below.
await p.getByRole('combobox', { name: 'Newsletter', exact: true }).selectOption({ label: 'Standard' });
await h1('Übersicht');
await p.goto(`${BASE}/admin/newsletter`);
await h1('Newsletter');

// Stilllegen: reversible, says what it does and shows in the list.
await button(`${NORTH} stilllegen`).click();
await message(`„${NORTH}“ ist stillgelegt: keine Anmeldung und kein Versand mehr, die Daten bleiben.`);
await p.getByText('Stillgelegt', { exact: true }).waitFor();
await statusPictures(p, 'newsletter-liste', 'In der Liste ist der stillgelegte Newsletter grau markiert.', p.getByText('Stillgelegt', { exact: true }));
assert.equal(await p.getByRole('combobox', { name: 'Newsletter', exact: true }).locator('option', { hasText: NORTH }).count(), 0, 'cannot switch into a deactivated newsletter');
assert.equal((await get('customers')).mandanten.find((c) => c.id === north.id).archived_at !== null, true);
// The public sign-up page takes nobody and says so.
const reader = await ctx.newPage();
await reader.goto(`${BASE}/c/${north.kennung}/subscribe`);
await reader.getByText('Hier ist gerade keine Anmeldung möglich.').waitFor();
assert.equal(await reader.getByRole('button', { name: /anmelden|eintragen/i }).count(), 0, 'sign-up button on a deactivated newsletter');
await images('paused');

// A deactivated newsletter: its delete dialog does not offer "Stilllegen" again.
await button(`${NORTH} endgültig löschen`).click();
await dialog().getByText('2 Empfänger').waitFor();
assert.equal(await dialog().getByRole('button', { name: 'Stilllegen', exact: true }).count(), 0, 'Stilllegen offered for a deactivated newsletter');
assert.equal(await dialog().getByText('Nur vorübergehend aufhören?').count(), 0, 'hint to deactivate on a deactivated newsletter');
await dialog().getByText('Dieser Newsletter ist schon stillgelegt', { exact: false }).waitFor();
await images('delete-dialog-paused');
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });

// Switch on again.
await button(`${NORTH} wieder einschalten`).click();
await message(`„${NORTH}“ ist wieder eingeschaltet.`);
await p.getByText('Stillgelegt', { exact: true }).waitFor({ state: 'detached' });
await reader.reload();
await reader.getByRole('button', { name: /anmelden|eintragen/i }).first().waitFor();

// ---------------------------------------------------------------- Delete dialog: nothing happens without name and tick
await button(`${NORTH} endgültig löschen`).click();
await dialog().getByText(`„${NORTH}“ endgültig löschen?`).waitFor();
await dialog().getByText('2 Empfänger').waitFor();
await dialog().getByText('1 Versand oder Entwurf').waitFor();
const remove = button('Endgültig löschen', dialog());
assert.ok(await remove.isDisabled(), 'delete is possible without name and tick');
await dialog().getByLabel('Zum Bestätigen den Namen eintippen').fill('Beispielverein');
assert.ok(await remove.isDisabled(), 'delete with a wrong name');
await dialog().getByLabel('Zum Bestätigen den Namen eintippen').fill(NORTH);
assert.ok(await remove.isDisabled(), 'delete without the tick');
await images('delete-dialog');
await dialog().getByRole('checkbox').check();
assert.ok(await remove.isEnabled(), 'delete stays disabled with name and tick');

// The addresses and consent proofs can be saved first.
const [download] = await Promise.all([p.waitForEvent('download'), button('Adressen und Nachweise herunterladen', dialog()).click()]);
assert.equal(download.suggestedFilename(), 'einwilligungs-nachweise.csv');
await dialog().getByText('Die Tabelle wird heruntergeladen.').waitFor();
await images('delete-dialog-ready');

// Abbrechen deletes nothing.
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
assert.ok((await get('customers')).mandanten.some((c) => c.id === north.id), 'cancel deleted the newsletter');

// The gentle way out of the dialog: Stilllegen.
await button(`${SOUTH} endgültig löschen`).click();
await dialog().getByText(`„${SOUTH}“ endgültig löschen?`).waitFor();
await button('Stilllegen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await message(`„${SOUTH}“ ist stillgelegt`);
await button(`${SOUTH} wieder einschalten`).click();
await message(`„${SOUTH}“ ist wieder eingeschaltet.`);

// Endgültig löschen, straight from an active newsletter. First with a mail still on its way: nothing is deleted.
sql(`INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, locked_at)
     SELECT s.id, c.id, 'sending', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) FROM campaigns s JOIN contacts c ON c.mandant_id = s.mandant_id
     WHERE s.mandant_id = ${north.id} LIMIT 1`);
await button(`${NORTH} endgültig löschen`).click();
await dialog().getByText('Ein paar Mails sind noch unterwegs', { exact: false }).first().waitFor();
await dialog().getByLabel('Zum Bestätigen den Namen eintippen').fill(NORTH);
await dialog().getByRole('checkbox').check();
assert.ok(await button('Endgültig löschen', dialog()).isDisabled(), 'delete possible with mails on their way');
assert.ok((await get('customers')).mandanten.some((c) => c.id === north.id), 'deleted with mails on their way');
await images('delete-blocked');
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
sql(`UPDATE deliveries SET status = 'sent', sent_at = UTC_TIMESTAMP(3), locked_at = NULL WHERE status = 'sending'`);
await button(`${NORTH} endgültig löschen`).click();
await dialog().getByText('2 Empfänger').waitFor();
await dialog().getByLabel('Zum Bestätigen den Namen eintippen').fill(NORTH);
await dialog().getByRole('checkbox').check();
await button('Endgültig löschen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await message(`„${NORTH}“ ist gelöscht.`);
// The message comes first, the list reloads right after it: wait until the entry is gone instead of counting at once.
await p.getByText(NORTH, { exact: true }).first().waitFor({ state: 'detached' });
assert.ok(!(await get('customers')).mandanten.some((c) => c.id === north.id), 'still there after deleting');
assert.equal((await (await ctx.request.get(`${BASE}/c/${north.kennung}/subscribe`)).status()), 404, 'sign-up page after deleting');
await images('deleted');

assert.deepEqual(errors, [], 'errors in the browser console');
await browser.close();
console.log('Browser E2E newsletter stilllegen/löschen: ok');
