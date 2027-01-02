// Browser E2E: deleting recipients from the list and from the page of one recipient, with the optional block
// (card 0DF14C52), and the page of the list after its last entry is gone (card 93E41A32). Started by
// scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, DB_CONTAINER, DB_NAME). With
// CONTACT_DELETE_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, CONTACT_DELETE_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement])
    .toString()
    .trim();
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function page() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const p = await ctx.newPage();
  // 4xx (the blocked address) are on purpose; the lost connection in the error case is logged by the browser itself.
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_FAILED|blocked|sandboxed/i.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}
const p = await page();

const h1 = (s, text) => s.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const tick = (email) => p.getByRole('checkbox', { name: `${email} auswählen`, exact: true }).filter({ visible: true });
const bar = () => p.getByTestId('selection-bar');
const chosen = (n) => bar().getByText(`${n} ausgewählt`, { exact: true }).waitFor();
const row = (email) => p.getByRole('link', { name: new RegExp(`^${email.replace(/[.]/g, '\\.')}`) }).filter({ visible: true });
const contacts = () => Number(sql('SELECT COUNT(*) FROM contacts'));
const known = (email) => Number(sql(`SELECT COUNT(*) FROM contacts WHERE email_norm = LOWER('${email}')`)) > 0;

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name, s = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(s, mode);
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone' });
    }
  }
  await s.emulateMedia({ colorScheme: 'light' });
  await s.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(p.context(), BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
const mia = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${mia.id}/roles`, { roles: ['Adresspflege'] });

const people = [
  'anna.berger', 'bernd.krause', 'carla.schmidt', 'david.yilmaz', 'emma.wagner', 'felix.hoffmann', 'greta.neumann',
  'hannes.wolf', 'ida.schulz', 'jonas.becker', 'karla.fischer', 'lukas.meyer',
];
const standard = sql('SELECT id FROM newsletters WHERE standard = 1');
sql(`INSERT INTO contacts (email, status, source, signup_at, confirmed_at, unsubscribe_token, consent_text_version)
  VALUES ${people.map((n, i) => `('${n}@example.test', 'subscribed', 'website', NOW() - INTERVAL ${i + 2} DAY, NOW() - INTERVAL ${i + 2} DAY, UUID(), 'v1')`).join(', ')}`);
sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribe_token)
  SELECT id, ${standard}, 'subscribed', signup_at, confirmed_at, UUID() FROM contacts`);
const [anna, bernd, carla, david] = people.slice(0, 4).map((n) => `${n}@example.test`);

// ---------------------------------------------------------------- The list: three ticked, "Löschen" in the bar
await p.goto(`${BASE}/admin/recipients`);
await h1(p, 'Empfänger');
for (const email of [anna, bernd, carla]) await tick(email).click();
await chosen(3);
await button('Löschen', bar()).waitFor();
await images('list-three-ticked');

// ---------------------------------------------------------------- Asking first: number, addresses, block off
await button('Löschen', bar()).click();
await dialog().getByRole('heading', { name: '3 Empfänger löschen?' }).waitFor();
for (const email of [anna, bernd, carla]) await dialog().getByText(email, { exact: true }).waitFor();
await dialog().getByText('Das lässt sich nicht rückgängig machen.').waitFor();
await dialog().getByText('Dann besser abmelden', { exact: false }).waitFor();
const block = dialog().getByRole('checkbox', { name: /Adressen sperren/ });
assert.equal(await block.isChecked(), false, 'block is off by default');
await button('3 Empfänger endgültig löschen', dialog()).waitFor();
await images('confirm');
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await chosen(3);
assert.equal(contacts(), people.length, 'cancelling deletes nothing');

// ---------------------------------------------------------------- While deleting, then no connection: nothing gone, ticks stay
let release;
const held = new Promise((r) => (release = r));
await p.route('**/admin/api/contacts/delete', async (route) => {
  await held;
  await route.abort();
});
await button('Löschen', bar()).click();
await button('3 Empfänger endgültig löschen', dialog()).click();
const busy = button('Wird gelöscht …', dialog());
await busy.waitFor();
assert.ok(await busy.isDisabled(), 'no second click while deleting');
await images('deleting');
release();
await dialog().getByRole('alert').getByText('Nichts wurde gelöscht.', { exact: false }).waitFor();
await images('error');
await button('Abbrechen', dialog()).click();
await p.unroute('**/admin/api/contacts/delete');
await chosen(3);
assert.equal(contacts(), people.length);

// ---------------------------------------------------------------- With block: gone, and blocked
await button('Löschen', bar()).click();
await dialog().getByRole('checkbox', { name: /Adressen sperren/ }).click();
await images('confirm-block');
await button('3 Empfänger endgültig löschen', dialog()).click();
await p.getByText('3 Empfänger gelöscht. 3 Adressen gesperrt', { exact: false }).waitFor();
for (const email of [anna, bernd, carla]) await row(email).waitFor({ state: 'detached' });
await bar().waitFor({ state: 'detached' });
assert.equal(contacts(), people.length - 3);
assert.equal(Number(sql('SELECT COUNT(*) FROM blocked_addresses')), 3);
assert.equal(Number(sql(`SELECT COUNT(*) FROM blocked_addresses WHERE address_hash LIKE '%@%'`)), 0, 'only hashes');
await images('deleted');

// ---------------------------------------------------------------- A blocked address cannot sign up again
const signup = await p.evaluate(async (email) => {
  const r = await fetch('/api/subscribe', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ email, einwilligung: true, quelle: 'website' }) });
  return r.status;
}, anna);
assert.equal(signup, 200, 'the answer looks like any other');
assert.equal(known(anna), false, 'blocked address signed up again');

// ---------------------------------------------------------------- Adding it by hand: the block is named, lifting it is a choice
await button('Empfänger hinzufügen').click();
await dialog().getByLabel('E-Mail-Adresse').fill(bernd);
await button('Hinzufügen', dialog()).click();
await dialog().getByText(`${bernd} wurde gelöscht und gesperrt`, { exact: false }).waitFor();
await button('Sperre aufheben und hinzufügen', dialog()).waitFor();
assert.equal(known(bernd), false);
await images('add-blocked');
await button('Sperre aufheben und hinzufügen', dialog()).click();
await p.getByText(`${bernd} ist eingetragen und bekommt eine Bestätigungs-Mail.`, { exact: false }).waitFor();
assert.equal(known(bernd), true);
assert.equal(Number(sql('SELECT COUNT(*) FROM blocked_addresses')), 2);

// ---------------------------------------------------------------- One recipient, from their page
await row(david).click();
await h1(p, david);
await button('Löschen').waitFor();
// The final action weighs more than the reversible one: "Löschen" filled red, "Empfänger abmelden" only outlined.
assert.match(await button('Löschen').getAttribute('class'), /bg-destructive/);
assert.doesNotMatch(await button('Empfänger abmelden').getAttribute('class'), /bg-destructive/);
await images('detail');

// A blocked address does not become someone's new address unless the block is lifted on purpose.
await button('Adresse ändern').click();
await dialog().getByLabel('Neue E-Mail-Adresse').fill(anna);
await button('Bestätigungs-Mail senden', dialog()).click();
await dialog().getByText(`${anna} wurde gelöscht und gesperrt`, { exact: false }).waitFor();
await button('Sperre aufheben und Mail senden', dialog()).waitFor();
await images('change-blocked');
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
assert.equal(Number(sql('SELECT COUNT(*) FROM contacts WHERE request_email IS NOT NULL')), 0, 'nothing waits for the blocked address');
assert.equal(known(anna), false);
assert.equal(Number(sql('SELECT COUNT(*) FROM blocked_addresses')), 2, 'the block stays');
await button('Löschen').click();
await dialog().getByRole('heading', { name: 'Empfänger löschen?' }).waitFor();
await dialog().getByText(david, { exact: true }).waitFor();
await images('confirm-single');
await button('Endgültig löschen', dialog()).click();
await h1(p, 'Empfänger');
await p.getByText('1 Empfänger gelöscht.', { exact: true }).waitFor();
assert.equal(known(david), false);
assert.equal(Number(sql('SELECT COUNT(*) FROM blocked_addresses')), 2, 'no block without the tick');
await images('deleted-single');

// ---------------------------------------------------------------- "Abmelden" says how it differs
await row('emma.wagner@example.test').click();
await h1(p, 'emma.wagner@example.test');
await button('Empfänger abmelden').click();
await dialog().getByText('ganz entfernen lässt sie sich mit „Löschen“', { exact: false }).waitFor();
await images('unsubscribe-differs');
await button('Abbrechen', dialog()).click();

// ---------------------------------------------------------------- The log names how many, never who
await p.goto(`${BASE}/admin/audit-log`);
await p.getByText('3 Empfänger gelöscht, 3 Adressen gesperrt', { exact: false }).waitFor();
assert.equal(await p.getByText(anna, { exact: false }).count(), 0, 'address in the log');

// ---------------------------------------------------------------- Without the right: ticks for tags, no "Löschen"
const m = await page();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.locator('h1').first().waitFor();
await m.goto(`${BASE}/admin/recipients`);
await h1(m, 'Empfänger');
await m.getByRole('checkbox', { name: 'emma.wagner@example.test auswählen', exact: true }).filter({ visible: true }).click();
await m.getByTestId('selection-bar').getByRole('button', { name: 'Tag setzen' }).waitFor();
assert.equal(await m.getByTestId('selection-bar').getByRole('button', { name: 'Löschen' }).count(), 0, 'delete without the right');
await images('no-right', m);
await m.goto(`${BASE}/admin/recipients`);
await m.getByRole('link', { name: /^emma\.wagner@example\.test/ }).filter({ visible: true }).click();
await h1(m, 'emma.wagner@example.test');
assert.equal(await m.getByRole('button', { name: 'Löschen' }).count(), 0, 'delete on the page without the right');
// Changing an address to a blocked one: the notice, but no way to lift the block without the right.
await m.getByRole('button', { name: 'Adresse ändern', exact: true }).click();
await m.getByRole('dialog').getByLabel('Neue E-Mail-Adresse').fill(carla);
await m.getByRole('dialog').getByRole('button', { name: 'Bestätigungs-Mail senden' }).click();
await m.getByRole('dialog').getByText('Die Sperre aufheben darf nur, wer Empfänger löschen darf.').waitFor();
assert.equal(await m.getByRole('dialog').getByRole('button', { name: 'Sperre aufheben und Mail senden' }).count(), 0);
await images('change-blocked-no-right', m);

// ---------------------------------------------------------------- The last entry of the last page goes (card 93E41A32)
// 101 recipients make three pages. Deleting or tagging away the only one on page 3 leads to page 2, never to an empty
// page that says there are no recipients.
const total = 101;
const missing = total - contacts();
const firstNames = ['nora', 'paul', 'rosa', 'simon', 'tina', 'uwe', 'vera', 'willi', 'yara', 'anton'];
const lastNames = ['albrecht', 'brandt', 'conrad', 'dietrich', 'engel', 'franke', 'graf', 'haas', 'jung', 'kurz'];
const readers = Array.from({ length: missing }, (_, i) => `${firstNames[i % 10]}.${lastNames[Math.floor(i / 10)]}@example.test`);
const insert = (list) => {
  sql(`INSERT INTO contacts (email, status, source, signup_at, confirmed_at, unsubscribe_token, consent_text_version)
    VALUES ${list.map((email) => `('${email}', 'subscribed', 'website', NOW() - INTERVAL 1 DAY, NOW() - INTERVAL 1 DAY, UUID(), 'v1')`).join(', ')}`);
  sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribe_token)
    SELECT id, ${standard}, 'subscribed', signup_at, confirmed_at, UUID() FROM contacts WHERE email IN (${list.map((e) => `'${e}'`).join(', ')})`);
};
insert(readers);
assert.equal(contacts(), total);
// The list is newest first: the oldest entry is alone on page 3.
const oldest = () => sql('SELECT email FROM contacts ORDER BY id LIMIT 1');
const pager = (text) => p.getByRole('navigation', { name: 'Seiten' }).getByText(text, { exact: true });
const pageParam = () => new URL(p.url()).searchParams.get('page');
const listed = () => p.locator('tbody tr').count();
/** Pictures of the list as it stands, with the pager in view (it is below the cards on a phone). */
async function listImages(name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await p.evaluate(() => document.querySelector('nav[aria-label="Seiten"], [data-testid="no-hits"]')?.scrollIntoView({ block: 'end' }));
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}
/** After the change: page 2 of 2 with the 50 others (or, before the fix, the empty page: pictured, then red). */
async function onPageTwo(name) {
  await p.locator('[aria-busy="false"]').filter({ has: pager('Seite 2 von 2').or(p.getByTestId('no-hits')) }).waitFor();
  await listImages(name);
  assert.equal(await p.getByTestId('no-hits').count(), 0, `${name}: empty page although 100 recipients are left`);
  await p.getByText('100 Empfänger', { exact: true }).waitFor();
  assert.equal(await listed(), 50);
  assert.equal(pageParam(), '2', 'the address names the page that is shown');
}

// Deleting.
await p.goto(`${BASE}/admin/recipients?page=3`);
await pager('Seite 3 von 3').waitFor();
assert.equal(await listed(), 1);
await listImages('paging-delete-before');
const entries = await p.evaluate(() => history.length);
const last = oldest();
await tick(last).click();
await button('Löschen', bar()).click();
await button('Endgültig löschen', dialog()).click();
await p.getByText('1 Empfänger gelöscht.', { exact: true }).waitFor();
await onPageTwo('paging-delete-after');
assert.equal(known(last), false);
assert.equal(await p.evaluate(() => history.length), entries, '"back" must not lead to the page that is gone');

// Setting a tag while the filter excludes that tag.
const tag = (await post('tags', { name: 'Sommerfest' })).id;
insert(['zoe.neumann@example.test']);
await p.goto(`${BASE}/admin/recipients?tags_none=${tag}&page=3`);
await pager('Seite 3 von 3').waitFor();
assert.equal(await listed(), 1);
await listImages('paging-tag-before');
await tick(oldest()).click();
await button('Tag setzen', bar()).click();
await dialog().getByLabel('Tag', { exact: true }).selectOption({ label: 'Sommerfest' });
await button('Tag setzen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await p.getByText('„Sommerfest“ gilt jetzt für 1 Adresse.', { exact: false }).waitFor();
await onPageTwo('paging-tag-after');
assert.equal(new URL(p.url()).searchParams.get('tags_none'), String(tag), 'the filter stays');

// A kept link to a page that is gone leads to the last one too.
await p.goto(`${BASE}/admin/recipients?page=9`);
await pager('Seite 3 von 3').waitFor();
assert.equal(pageParam(), '3');

// ---------------------------------------------------------------- Confirming a new address at a second customer
// The block list of the person's own customer decides: what the page says and what is stored match it.
const club = (await post('customers', { name: 'Beispielverein' })).id;
const atClub = { 'X-Mandant': String(club) };
await post('mail-servers', { bezeichnung: 'Vereinspost', host, port: Number(port), tls: 'none', absender_name: 'Beispielverein', absender_adresse: 'verein@example.test', standard: true }, atClub);
const clubReader = (email) => {
  sql(`INSERT INTO contacts (mandant_id, email, status, source, signup_at, confirmed_at, unsubscribe_token, consent_text_version)
    VALUES (${club}, '${email}', 'subscribed', 'website', NOW(), NOW(), UUID(), 'v1')`);
  sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribe_token)
    SELECT c.id, n.id, 'subscribed', NOW(), NOW(), UUID() FROM contacts c JOIN newsletters n ON n.mandant_id = c.mandant_id AND n.standard = 1
    WHERE c.mandant_id = ${club} AND c.email = '${email}'`);
  return Number(sql(`SELECT id FROM contacts WHERE mandant_id = ${club} AND email = '${email}'`));
};
const clubKey = sql(`SELECT kennung FROM mandanten WHERE id = ${club}`);
async function openChange(id, email) {
  await post(`recipients/${id}/address`, { email }, atClub);
  return `${BASE}/c/${clubKey}/confirm?token=${sql(`SELECT confirm_token FROM contacts WHERE id = ${id}`)}`;
}
async function confirmInBrowser(url, title) {
  const reader = await page();
  await reader.goto(url);
  await reader.getByRole('button', { name: 'Anmeldung bestätigen' }).click();
  await reader.getByRole('heading', { level: 1, name: title, exact: true }).waitFor();
  return reader;
}
/** Reader pages follow the system alone; only the administration has its own theme class. */
async function readerImages(name, s, caption) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await s.emulateMedia({ colorScheme: mode });
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { handy: device === 'phone', caption });
    }
  }
}
const emailOf = (id) => sql(`SELECT email FROM contacts WHERE id = ${id}`);

// Blocked by the own customer after the change was asked for: refused, the old address stays.
const nina = clubReader('nina.sommer@example.test');
const refusedLink = await openChange(nina, 'nina.winter@example.test');
await post('contacts/delete', { contacts: [clubReader('nina.winter@example.test')], block: true, confirm: true }, atClub);
const refused = await confirmInBrowser(refusedLink, 'Dieser Link ist nicht mehr gültig');
assert.equal(emailOf(nina), 'nina.sommer@example.test');
await readerImages('address-change-refused', refused, 'Neue Adresse ist beim eigenen Newsletter gesperrt. Hier prüfen: Der Link wird abgelehnt.');

// Blocked only by the first customer: the change goes through.
const otto = clubReader('otto.lang@example.test');
const accepted = await confirmInBrowser(await openChange(otto, anna), 'Sie sind angemeldet');
assert.equal(emailOf(otto), anna);
await readerImages('address-change-accepted', accepted, 'Nur ein anderer Newsletter hat die Adresse gesperrt. Hier prüfen: Die Änderung klappt.');

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('Browser E2E (deleting recipients) green.');
