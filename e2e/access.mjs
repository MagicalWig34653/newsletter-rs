// Browser E2E: roles and access per newsletter (card D3818C8E). Without a role a person sees no newsletter and is told
// so; the operator grants a role on the page of the person, the newsletter appears, and it is gone again as soon as the
// role is taken away. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK).
// With ACCESS_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi, menuOf } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, ACCESS_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const EMPTY = 'Ihnen ist noch kein Newsletter freigegeben.';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function page() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const p = await ctx.newPage();
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}
const operator = await page();
const member = await page();
const h1 = (s, text) => s.locator('h1').filter({ hasText: text }).first().waitFor();
const button = (s, name) => s.getByRole('button', { name, exact: true }).filter({ visible: true }).first();

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name, s) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    const open = (await s.getByRole('dialog').count()) > 0;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(s, mode);
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await s.emulateMedia({ colorScheme: 'light' });
  await s.setViewportSize(DESKTOP);
}

for (const [s, link] of [[operator, ADMIN_LINK], [member, MEMBER_LINK]]) {
  await passkeyEinrichten(s, link);
  await s.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await h1(s, 'Übersicht');
}
const { post, get } = await verwaltungsApi(operator.context(), BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('customers/1', { name: 'Beispielpraxis' });
await post('customers', { name: 'Beispielverein' });
const noah = (await get('users')).benutzer.find((u) => u.email === 'noah.neu@example.test');
// As after the update: a person listed at a newsletter whose old groups held no right has no role there.
sql(`DELETE FROM access_grants WHERE user_id = ${noah.id}`);

// ---------------------------------------------------------------- Without a role: nothing to see, and it says so
await member.goto(`${BASE}/admin`);
await h1(member, EMPTY);
await member.getByText('Beispielpraxis', { exact: true }).waitFor({ state: 'detached' });
await member.getByText('Fragen Sie', { exact: false }).waitFor();
await images('no-access', member);
// Deep links show the same, not an empty page.
await member.goto(`${BASE}/admin/recipients`);
await h1(member, EMPTY);

// ---------------------------------------------------------------- The operator grants a role
await operator.goto(`${BASE}/admin/people/person/${noah.id}`);
await h1(operator, 'Noah Neu');
const card = operator.getByRole('listitem', { name: 'Beispielpraxis', exact: true });
await card.getByText('Keine Rolle – darf hier nichts.').waitFor();
await images('person-without-role', operator);
await card.getByRole('checkbox', { name: /^Adresspflege/ }).click();
await card.getByText('Keine Rolle – darf hier nichts.').waitFor({ state: 'detached' });
await images('person-with-role', operator);

await member.goto(`${BASE}/admin`);
await h1(member, 'Übersicht');
assert.equal(await member.getByText('Beispielverein').count(), 0, 'the other newsletter stays invisible');
await images('access-granted', member);
// On a phone the overview names no newsletter; the opened menu shows which one the person now has.
await member.setViewportSize(PHONE);
await member.getByRole('button', { name: 'Navigation öffnen' }).click();
const menu = member.locator('#leiste');
await menu.getByText('Beispielpraxis').first().waitFor();
await member.waitForTimeout(300); // the drawer slides in
assert.equal(await menu.getByText('Beispielverein').count(), 0);
// A group in which the person may see nothing has no heading either (card 9F055689).
assert.deepEqual(await menuOf(member),
  [['', ['Übersicht']], ['Adressen', ['Empfänger', 'Tags', 'Formulare']], ['Verwaltung', ['Newsletter']]]);
if (IMAGES) {
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(member, mode);
    await foto(member, `${IMAGES}/access-granted-menu-phone-${mode}.png`, { voll: false, handy: true });
  }
  await member.emulateMedia({ colorScheme: 'light' });
}
await menu.getByRole('button', { name: 'Schließen', exact: true }).click();
await member.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Recipients: only those of the own newsletter
const theirs = (await get('customers')).mandanten.find((m) => m.name === 'Beispielverein').id;
const addAt = async (newsletter, email) => {
  const session = await (await operator.request.get(`${BASE}/admin/api/session`)).json();
  const r = await operator.request.post(`${BASE}/admin/api/recipients`, {
    headers: { 'x-csrf-token': session.csrf, 'x-mandant': String(newsletter), 'x-mail-bestaetigt': 'ja', origin: BASE },
    data: { email },
  });
  assert.equal(r.status(), 200, await r.text());
};
await addAt(1, 'anna.praxis@example.test');
await addAt(1, 'bernd.praxis@example.test');
await addAt(theirs, 'vera.verein@example.test');
await member.goto(`${BASE}/admin/recipients`);
await h1(member, 'Empfänger');
await member.getByText('anna.praxis@example.test').filter({ visible: true }).first().waitFor();
assert.equal(await member.getByText('vera.verein@example.test').count(), 0);
assert.equal(await member.getByText('Beispielverein').count(), 0);
await images('own-recipients-only', member);
const foreign = await member.request.get(`${BASE}/admin/api/recipients`, { headers: { 'x-mandant': String(theirs) } });
assert.equal(foreign.status(), 403, 'the other newsletter is refused');
await member.goto(`${BASE}/admin`);

// ---------------------------------------------------------------- A second newsletter, and taken away again
await button(operator, 'Newsletter hinzufügen').click();
const add = operator.getByRole('dialog');
await add.getByRole('heading', { name: 'Newsletter hinzufügen' }).waitFor();
await add.locator('select').selectOption({ label: 'Beispielverein' });
await add.getByRole('checkbox', { name: /^Adresspflege/ }).check();
await images('person-add-newsletter', operator);
await add.getByRole('button', { name: 'Hinzufügen', exact: true }).click();
await add.waitFor({ state: 'detached' });
const second = operator.getByRole('listitem', { name: 'Beispielverein', exact: true });
await second.waitFor();
await member.reload();
await h1(member, 'Übersicht');
const session = async () => (await member.request.get(`${BASE}/admin/api/session`)).json();
assert.deepEqual((await session()).mandanten.map((m) => m.name), ['Beispielpraxis', 'Beispielverein']);
await second.getByRole('button', { name: 'Bei Beispielverein entfernen' }).click();
await images('person-remove', operator);
await operator.getByRole('dialog').getByRole('button', { name: /entfernen/i }).click();
await second.waitFor({ state: 'detached' });
assert.deepEqual((await session()).mandanten.map((m) => m.name), ['Beispielpraxis'], 'gone at once');

// ---------------------------------------------------------------- A role for a whole newsletter group
const other = (await get('customers')).mandanten.find((m) => m.name === 'Beispielverein').id;
const group = (await post('newsletter-groups', { name: 'Vereine' })).id;
await post(`customers/${other}/group`, { group });
await operator.reload();
const groupCard = operator.getByRole('listitem', { name: 'Gruppe Vereine', exact: true });
await groupCard.getByText('Zurzeit: Beispielverein').waitFor();
await groupCard.getByRole('checkbox', { name: /^Adresspflege/ }).click();
await operator.getByText('Rollen für die Gruppe Vereine gespeichert.').waitFor();
await images('person-group-role', operator);
// Access only through the group is changed there, so the newsletter itself offers no removal that would fail.
assert.equal(await operator.getByRole('button', { name: 'Bei Beispielverein entfernen' }).count(), 0);
assert.deepEqual((await session()).mandanten.map((m) => m.name), ['Beispielpraxis', 'Beispielverein'], 'through the group');
// Deleting the group names who loses the role.
await operator.goto(`${BASE}/admin/newsletter`);
await button(operator, 'Gruppe Vereine verwalten').click();
await operator.getByRole('dialog').getByRole('button', { name: 'Gruppe löschen', exact: true }).click();
await operator.getByRole('dialog').getByText('Diese Personen verlieren ihre Rollen für die Gruppe: Noah Neu.').waitFor();
await images('group-delete', operator);
await operator.getByRole('dialog').getByRole('button', { name: 'Gruppe endgültig löschen' }).click();
await operator.getByRole('dialog').waitFor({ state: 'detached' });
assert.deepEqual((await session()).mandanten.map((m) => m.name), ['Beispielpraxis'], 'gone with the group');

// ---------------------------------------------------------------- Nothing left: the person is told so again
sql(`DELETE FROM access_grants WHERE user_id = ${noah.id}`);
await member.reload();
await h1(member, EMPTY);
await button(member, 'Abmelden').click();
await member.getByText('Sie sind abgemeldet.').waitFor();

// ---------------------------------------------------------------- The roles themselves
await operator.goto(`${BASE}/admin/people/roles`);
await h1(operator, 'Personen & Rechte');
await operator.getByText('Eine Rolle legt fest, was jemand darf.', { exact: false }).waitFor();
await operator.getByText('Adresspflege', { exact: true }).first().waitFor();
await images('roles', operator);

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
