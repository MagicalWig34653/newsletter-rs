// Browser E2E: the page "Protokoll" (card D39D6B66): own menu item, filters, entries in words with links, older
// entries, empty, loading, error and no-rights states. Started by scripts/e2e.sh (own instance; sets BASE,
// MAILPIT_API, ADMIN_LINK, MEMBER_LINK). With AUDIT_IMAGES=<dir> it also writes the images (390 px and desktop,
// light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MEMBER_LINK, AUDIT_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx/500 are produced on purpose in the error cases.
  page.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return [ctx, page];
}
const [ctx, p] = await newPage();

const h1 = (text, page = p) => page.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const message = (text, page = p) => page.getByText(text).filter({ visible: true }).first().waitFor();
const rows = () => p.locator('.page-scroll li');
const row = (text) => rows().filter({ hasText: text }).first();
// The placeholder only shows after 200 ms; its text for screen readers is there as long as anything loads.
const settled = (page = p) =>
  page.waitForFunction(() => !document.body.innerText.includes('wird geladen') && !document.querySelector('[data-testid="platzhalter"]')
    && ![...document.querySelectorAll('[role="status"]')].some((e) => /wird geladen/i.test(e.textContent)), null, { timeout: 10000 });
const count = async (n) => {
  await p.waitForFunction((expected) => document.querySelectorAll('.page-scroll li').length === expected, n, { timeout: 10000 })
    .catch(async () => assert.fail(`expected ${n} entries, got ${await rows().count()}`));
};

/** The current state in four versions; also checks that nothing scrolls sideways or, on a laptop, down the window. */
async function images(name, { page = p, loading = false } = {}) {
  for (const wide of [false, true]) {
    for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
      await page.setViewportSize(viewport);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
      const open = (await page.getByRole('dialog').count()) > 0;
      if (device === 'desktop' && !open)
        await page.waitForFunction(() => document.documentElement.scrollHeight <= window.innerHeight, null, { timeout: 5000 })
          .catch(() => assert.fail(`${name} needs vertical scrolling at 1280x800`));
      if (!loading) await settled(page);
      if (!IMAGES || wide) continue;
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(page, mode);
        await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: device === 'phone' && !open, handy: device === 'phone' });
      }
    }
    // Linux fonts are wider; the images are taken first, then the same checks with them.
    if (!wide) await useWideFont(page);
  }
  await page.evaluate(() => (document.adoptedStyleSheets = document.adoptedStyleSheets.slice(0, -1)));
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const [memberContext, m] = await newPage();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht', m);
const mia = await verwaltungsApi(memberContext, BASE);

// ---------------------------------------------------------------- Empty log, reached over the menu
sql('DELETE FROM audit_log');
await p.getByRole('link', { name: 'Protokoll', exact: true }).filter({ visible: true }).first().click();
await h1('Protokoll');
await message('Noch keine Einträge.');
await images('empty');

// ---------------------------------------------------------------- Things happen: two people, two days, many entries
const addresses = ['anna.beispiel', 'ben.beispiel'].map((n) => `${n}@example.test`);
await post('import', { ausfuehren: true, dateien: [{ art: 'angemeldet', name: 'x.csv', inhalt: `Email Address\n${addresses.join('\n')}\n` }] });
const draft = (await post('campaigns', { betreff: 'Herbstfest', text: 'Am Samstag.' })).id;
await mia.post('tags', { name: 'Chor', kennung: 'chor' });
await mia.post('tags', { name: 'Probe', kennung: 'probe' });
const tags = await get('tags');
await mia.post(`tags/${tags.find((t) => t.name === 'Probe').id}/delete`);
const contact = (await get('recipients')).empfaenger[0].id;
await mia.post('tag-assignments', { target: { tag_id: tags.find((t) => t.name === 'Chor').id }, contacts: [contact], confirmation: 'none' });
await post(`campaigns/${draft}/test`);
sql("UPDATE audit_log SET actor = 'mcp' WHERE action = 'versand.test'");
sql("UPDATE audit_log SET at = at - INTERVAL 1 DAY WHERE action IN ('import.ausfuehren', 'versand.anlegen')");
await p.reload();
await h1('Protokoll');
await row('Test-Mail verschickt').waitFor();
assert.match(await row('Test-Mail verschickt').innerText(), /Clara Chef über den Assistenten: Test-Mail verschickt\s+·\s+Herbstfest/);
assert.match(await row('Tag gelöscht').innerText(), /Mia Muster: Tag gelöscht\s+·\s+Tag \(gelöscht\)\s+Probe/);
assert.match(await row('Ohne Bestätigung zugeordnet').innerText(), /Chor/);
await p.getByRole('region', { name: 'Heute' }).waitFor();
await p.getByRole('region', { name: 'Gestern' }).waitFor();
assert.ok(!(await p.locator('main').innerText()).includes('@example.test'), 'a recipient address in the log');
// The two main images come first, while there are only a few lines: a phone image of 60 equal lines says nothing.
await images('log');
await p.getByRole('button', { name: /^Einzelheiten: Test-Mail verschickt/ }).click();
await row('Test-Mail verschickt').locator('dl').waitFor();
await images('entry-open');
await p.getByRole('button', { name: /^Einzelheiten: Test-Mail verschickt/ }).click();

// 60 older entries, so that there is something behind "Mehr laden".
sql(`INSERT INTO audit_log (mandant_id, at, user_id, actor, action, object_type, object_id, details)
  SELECT mandant_id, at - INTERVAL 20 DAY, user_id, 'web', 'kontakt.export', 'contact', NULL, CONCAT(seq, ' Adressen')
  FROM audit_log, seq_1_to_60 WHERE action = 'import.ausfuehren'`);
// The older ones must also be older by id: the log pages by the order of writing.
sql('UPDATE audit_log SET id = id + 1000 WHERE at > NOW() - INTERVAL 10 DAY ORDER BY id DESC');
await p.reload();
await h1('Protokoll');
await row('Test-Mail verschickt').waitFor();
assert.equal(await rows().count(), 50);
await button('Mehr laden').click();
await p.waitForFunction(() => document.querySelectorAll('.page-scroll li').length > 50);
assert.equal(await button('Mehr laden').count(), 0);

// ---------------------------------------------------------------- One entry opened, then everything about its object
await p.getByRole('button', { name: /^Einzelheiten: Test-Mail verschickt/ }).click();
const details = row('Test-Mail verschickt').locator('dl');
await details.waitFor();
assert.match(await details.innerText(), /Bereich\s+Entwürfe und Versände\s+Entwurf\s+Herbstfest/);
await button('Alle Einträge dazu').click();
await message('Entwurf „Herbstfest“');
await count(2); // draft created and test mail
await images('filtered-object');
await p.goBack();
await row('Tag gelöscht').waitFor();

// ---------------------------------------------------------------- Filter by person and period
await button('Filter').click();
await dialog().getByRole('button', { name: 'Person', exact: true }).waitFor();
await images('filter-kinds');
await button('Person', dialog()).click();
await button('Mia Muster', dialog()).waitFor();
await images('filter-person');
await button('Mia Muster', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await message('Person: Mia Muster');
await message(/^\s*\d+ Einträge/);
await settled();
assert.equal(await rows().filter({ hasText: 'Clara Chef' }).count(), 0);
await button('Filter').click();
await button('Zeitraum', dialog()).click();
await images('filter-period');
await button('Letzte 7 Tage', dialog()).click();
await message('Zeitraum: letzte 7 Tage');
await message(/^\s*4 Einträge/);
await images('filtered-person');
assert.match(p.url(), /person=\d+.*from=\d{4}-\d\d-\d\d/);
await p.reload();
await message('Person: Mia Muster');
await message(/^\s*4 Einträge/);
await button('Filter zurücksetzen').click();
await message(/^\s*67 Einträge/);

// ---------------------------------------------------------------- Area and action
await button('Filter').click();
await button('Bereich', dialog()).click();
await button('Tags und Adressgruppen', dialog()).click();
await message('Bereich: Tags und Adressgruppen');
await count(3);
await button('Bereich entfernen').click();
await button('Filter').click();
await button('Aktion', dialog()).click();
await button('Tag angelegt', dialog()).click();
await message('Aktion: Tag angelegt');
await count(2);
await button('Aktion entfernen').click();

// ---------------------------------------------------------------- No matches: the period can be widened
const clara = (await get('audit-log')).filters.people.find((x) => x.name === 'Clara Chef').id;
await p.goto(`${BASE}/admin/audit-log?person=${clara}&from=2020-01-01&to=2020-01-31`);
await message('Keine Einträge von Clara Chef im Zeitraum');
await images('no-matches');
await button('Ganzen Zeitraum zeigen').click();
await row('Test-Mail verschickt').waitFor();
await message('Person: Clara Chef');

// ---------------------------------------------------------------- The link of an entry leads to the object
await p.getByRole('link', { name: 'Herbstfest', exact: true }).first().click();
await h1('Herbstfest');
assert.equal(new URL(p.url()).pathname, `/admin/drafts/${draft}`);

// ---------------------------------------------------------------- "Verlauf ansehen" on the draft: the log, already filtered, and back
await p.getByTestId('more-menu').getByRole('button', { name: 'Mehr' }).click();
const history = p.getByTestId('object-history');
// On the draft the state of saving already names who changed it last; the head offers only the link to the log.
await history.getByRole('link', { name: 'Im Protokoll ansehen' }).waitFor();
assert.equal(await history.innerText(), 'Im Protokoll ansehen');
await images('history-draft');
await history.getByRole('link', { name: 'Im Protokoll ansehen' }).click();
await h1('Protokoll');
await message('Entwurf „Herbstfest“');
await count(2);
await images('history-log');
// The table holds exactly the two entries on screen, no addresses.
const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('link', { name: 'Als Tabelle herunterladen' }).click()]);
assert.equal(download.suggestedFilename(), 'protokoll.csv');
const csv = readFileSync(await download.path(), 'utf8').trim().split('\n');
assert.equal(csv.length, 3, csv.join('\n'));
assert.ok(csv.slice(1).every((line) => line.includes('Herbstfest')), csv.join('\n'));
assert.ok(!csv.join('').includes('@example.test'));
await p.getByRole('link', { name: 'Zurück zum Entwurf' }).click();
await h1('Herbstfest');
assert.equal(new URL(p.url()).pathname, `/admin/drafts/${draft}`);

// ---------------------------------------------------------------- Logins: wrong password of a known person, success, never an address
const attempt = (email) => p.request.post(`${BASE}/admin/api/sign-in/password`, {
  headers: { origin: BASE, 'x-forwarded-for': '198.51.100.77' },
  data: { email, passwort: 'falsch' },
});
assert.equal((await attempt('chef@example.test')).status(), 401);
assert.equal((await attempt('nobody@example.test')).status(), 401); // an unknown address leaves no trace
// A successful sign-in is written by the program itself (rule test in tests/verwaltung.rs); for the image one is seeded here.
sql(`INSERT INTO audit_log (mandant_id, at, user_id, actor, action, object_type, object_id, details)
  SELECT 1, NOW(3) - INTERVAL 5 MINUTE, id, 'web', 'anmeldung.erfolg', 'user', id, 'Gerät: Mac' FROM users WHERE email = 'chef@example.test'`);
await p.goto(`${BASE}/admin/audit-log?area=logins`);
await h1('Protokoll');
await row('Anmeldung fehlgeschlagen').waitFor();
await row('Angemeldet').waitFor();
assert.match(await row('Angemeldet').innerText(), /Clara Chef: Angemeldet\s+·\s+Clara Chef\s+Gerät: Mac/);
assert.match(await row('Anmeldung fehlgeschlagen').innerText(), /Nicht angemeldet: Anmeldung fehlgeschlagen\s+·\s+Clara Chef\s+Passwort/);
await count(2);
const loginText = await p.locator('main').innerText();
assert.ok(!loginText.includes('198.51.100.77') && !loginText.includes('127.0.0.1'), 'an address in the log');
await images('logins');

// ---------------------------------------------------------------- Loading and error
let release;
const gate = new Promise((done) => (release = done));
await p.route('**/api/audit-log*', async (route) => {
  await gate;
  await route.continue();
});
await p.goto(`${BASE}/admin/audit-log`);
await p.getByTestId('platzhalter').first().waitFor();
await images('loading', { loading: true });
release();
await row('Test-Mail verschickt').waitFor();
await p.unrouteAll({ behavior: 'wait' });
await p.route('**/api/audit-log*', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Das Protokoll konnte nicht geladen werden."}' }));
await p.reload();
await message('Das Protokoll konnte nicht geladen werden.');
await images('error');
await p.unrouteAll({ behavior: 'wait' });
await button('Erneut versuchen').click();
await row('Test-Mail verschickt').waitFor();

// ---------------------------------------------------------------- The old address still works, the old tab is gone
await p.goto(`${BASE}/admin/audit-log`);
await h1('Protokoll');
assert.equal(new URL(p.url()).pathname, '/admin/audit-log');
await p.goto(`${BASE}/admin/people`);
await h1('Personen & Rechte');
assert.equal(await p.getByRole('navigation', { name: 'Bereiche von Personen & Rechte' }).getByRole('link', { name: 'Protokoll' }).count(), 0);

// ---------------------------------------------------------------- Without the right: no menu item, no entries
const user = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${user.id}/roles`, { roles: ['Adresspflege'] });
await m.goto(`${BASE}/admin/`);
await h1('Übersicht', m);
assert.equal(await m.getByRole('link', { name: 'Protokoll', exact: true }).count(), 0);
await m.goto(`${BASE}/admin/audit-log`);
await message(/Berechtigung|nicht freigegeben/i, m);
assert.equal(await m.getByText('Herbstfest').count(), 0);
await images('no-rights', { page: m });

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E audit log green.');
