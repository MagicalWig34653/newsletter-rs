// Browser E2E: newsletter groups (card 3BAF0BDA, step 1): the operator creates groups on the page "Newsletter", puts
// newsletters into them, the switcher shows them, delete keeps the newsletters. Started by scripts/e2e.sh (own
// instance; sets BASE, ADMIN_LINK). With GROUP_IMAGES=<dir> it also writes the images (390 px and desktop, light and
// dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, GROUP_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
const SOUTH = 'Beispielverein Süd';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await ctx.newPage();
// 4xx are produced on purpose (duplicate name).
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const message = (text) => p.getByText(text, { exact: true }).waitFor();
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const group = (name) => p.getByRole('region', { name: `Gruppe ${name}` });
const ungrouped = () => p.getByRole('region', { name: 'Newsletter ohne Gruppe' });
const switcher = () => p.locator('#leiste select').first();

/** What to check, written into the pictures of these states. */
const CAPTIONS = {
  'group-assign': 'Newsletter → Gruppe ändern. Hier prüfen: „Gruppe“ ist ein Auswahlfeld; darunter steht, wer Zugriff bekommt.',
  grouped: 'Newsletter, nach dem Speichern. Hier prüfen: Die Meldung nennt, wer Zugriff bekam; je Zeile stehen die Zahlen.',
};

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await dialog().count()) > 0;
    if (open) assert.ok(await dialog().evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    // A select in a dialog is a field, not a line of text: 44 px on the phone, 40 px otherwise.
    for (const select of await p.getByRole('dialog').locator('select').all()) {
      // The layout height: the dialog may still be zooming in.
      const height = await select.evaluate((e) => e.offsetHeight);
      assert.ok(height >= (device === 'phone' ? 44 : 40), `${name}: select is ${height} px high on ${device}`);
    }
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone', caption: CAPTIONS[name] });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post } = await verwaltungsApi(ctx, BASE);
await post('customers', { name: NORTH });
await post('customers', { name: SOUTH });

// ---------------------------------------------------------------- No group yet: nothing about groups is in the way
await p.goto(`${BASE}/admin/newsletter`);
await h1('Newsletter');
await p.locator('main').getByText(NORTH, { exact: true }).waitFor();
assert.equal(await p.getByRole('button', { name: /Gruppe .*ändern/ }).count(), 0, 'group choice without a group');
assert.equal(await p.getByRole('heading', { name: 'Ohne Gruppe' }).count(), 0, 'heading without a group');
assert.equal(await switcher().locator('optgroup').count(), 0, 'switcher groups without a group');
await images('no-group');

// ---------------------------------------------------------------- New group: name needed, duplicate refused
await button('Neue Gruppe').click();
assert.ok(await button('Anlegen', dialog()).isDisabled(), 'create enabled without a name');
await dialog().getByLabel('Name der Gruppe').fill('Vereine');
await images('group-new');
await button('Anlegen', dialog()).click();
await message('Gruppe Vereine ist angelegt. Ordnen Sie ihr Newsletter über „Gruppe ändern“ zu.');
await group('Vereine').getByText('Noch kein Newsletter in dieser Gruppe.', { exact: false }).waitFor();
await ungrouped().getByText(NORTH, { exact: true }).waitFor();
await images('group-empty');
await button('Neue Gruppe').click();
await dialog().getByLabel('Name der Gruppe').fill('Vereine');
await button('Anlegen', dialog()).click();
await dialog().getByText('Eine Gruppe mit diesem Namen gibt es schon.').waitFor();
await images('group-duplicate');
await button('Abbrechen', dialog()).click();

// ---------------------------------------------------------------- Put a newsletter into the group
// Somebody holds a role for the group: saving gives them the newsletter's addresses, which the dialog says first.
await p.evaluate(async () => {
  const get = async (path) => (await fetch(`/admin/api/${path}`)).json();
  const { csrf } = await get('session');
  const person = (await get('users')).benutzer.find((x) => x.email === 'mia.muster@example.test');
  const group = (await get('newsletter-groups')).groups[0];
  const role = { action: 'group_roles', group: group.id, roles: ['Adresspflege'] };
  const r = await fetch(`/admin/api/people/${person.id}/customers`, { method: 'POST', headers: { 'content-type': 'application/json', 'x-csrf-token': csrf }, body: JSON.stringify(role) });
  if (!r.ok) throw new Error(`group role: ${r.status} ${await r.text()}`);
});
const gains = `1 Person bekommt dadurch Zugriff auf „${NORTH}“, je nach Rolle auch auf die Adressen: Mia Muster (Adresspflege).`;
// Without that answer nothing can be saved: nobody would learn who gets the addresses.
await p.route('**/admin/api/customers/*/group*', (r) => r.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Testfehler beim Laden."}' }));
await button(`Gruppe von ${NORTH} ändern`).click();
await dialog().getByLabel('Gruppe').selectOption({ label: 'Vereine' });
await dialog().getByText('Testfehler beim Laden.').waitFor();
assert.equal(await button('Speichern', dialog()).isDisabled(), true, 'saving without knowing who gets access');
await button('Abbrechen', dialog()).click();
await p.unroute('**/admin/api/customers/*/group*');
// The injected 500 answers are the only console errors expected so far.
assert.ok(errors.every((e) => /status of 500/.test(e)), errors.join('\n'));
errors.length = 0;
await button(`Gruppe von ${NORTH} ändern`).click();
await dialog().getByLabel('Gruppe').selectOption({ label: 'Vereine' });
await dialog().getByText(gains, { exact: true }).waitFor();
await images('group-assign');
await button('Speichern', dialog()).click();
await message(`${NORTH} ist jetzt in der Gruppe Vereine. ${gains}`);
await group('Vereine').getByText('0 angemeldet · Zugriff: 1 Person', { exact: true }).waitFor();
await group('Vereine').getByText(NORTH, { exact: true }).waitFor();
assert.equal(await ungrouped().getByText(NORTH, { exact: true }).count(), 0, 'newsletter listed twice');
await ungrouped().getByText(SOUTH, { exact: true }).waitFor();
await images('grouped');

// The switcher lists the group as a heading with its newsletter below; the others stay on top.
assert.deepEqual(await switcher().locator('optgroup').evaluateAll((g) => g.map((x) => [x.label, [...x.querySelectorAll('option')].map((o) => o.textContent)])), [['Vereine', [NORTH]]]);
assert.ok((await switcher().locator(':scope > option').allTextContents()).includes(SOUTH), 'ungrouped newsletter missing in the switcher');
await p.reload();
await h1('Newsletter');
assert.equal(await switcher().locator('optgroup').count(), 1, 'group gone after reload');

// ---------------------------------------------------------------- Rename, then delete: the newsletter stays
await button('Gruppe Vereine verwalten').click();
await dialog().getByLabel('Name der Gruppe').fill('Mitgliedsvereine');
await button('Umbenennen', dialog()).click();
await message('Gruppe umbenannt in Mitgliedsvereine.');
await group('Mitgliedsvereine').getByText(NORTH, { exact: true }).waitFor();
await button('Gruppe Mitgliedsvereine verwalten').click();
await button('Gruppe löschen', dialog()).click();
await dialog().getByText(`Beim Löschen bleiben die Newsletter erhalten (${NORTH}), sie sind danach ohne Gruppe.`).waitFor();
await images('group-delete-question');
await button('Gruppe endgültig löschen', dialog()).click();
await message('Gruppe Mitgliedsvereine ist gelöscht. Die Newsletter darin sind jetzt ohne Gruppe.');
await ungrouped().getByText(NORTH, { exact: true }).waitFor();
// The message appears before the session (and with it the switcher) has reloaded.
await switcher().locator('optgroup').waitFor({ state: 'detached' });
await images('group-deleted');

// ---------------------------------------------------------------- History tells what happened
await p.goto(`${BASE}/admin/audit-log`);
for (const text of ['Newsletter-Gruppe angelegt', 'Newsletter-Gruppe umbenannt', 'Newsletter-Gruppe gelöscht']) {
  await p.getByText(text).first().waitFor();
}
// Moving a newsletter into a group is written at that newsletter.
await switcher().selectOption({ label: NORTH });
await h1('Übersicht');
await p.goto(`${BASE}/admin/audit-log`);
await p.getByText('Gruppe eines Newsletters geändert').first().waitFor();

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('newsletter-groups.mjs: ok');
