// Browser E2E: Mailchimp import with tags (card BCFD0D25). Upload, dry run, import, tags on the contact, second run.
// Started by scripts/e2e.sh (own instance; sets BASE, ADMIN_LINK, MAILPIT_API). With IMPORT_IMAGES=<dir> it also
// writes the images (390 px and desktop, light and dark).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { foto, link, mailView, plainVersion, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MAILPIT_API, IMPORT_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && MAILPIT_API, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const FILE = fileURLToPath(new URL('../tests/fixtures/mailchimp/tags.csv', import.meta.url));

const browser = await chromium.launch();
mailJa(browser);
const context = await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });
const owner = await context.newPage();
const p = owner;
const errors = [];
p.on('pageerror', (e) => errors.push(e.message));

async function shoot(name, target, p = owner, voll = false) {
  for (const [device, width, height] of [['desktop', 1280, 800], ['phone', 390, 844]]) {
    await p.setViewportSize({ width, height });
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await target.evaluate((e) => e.scrollIntoView({ block: 'start' }));
      await p.evaluate(() => window.scrollBy(0, -70));
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize({ width: 1280, height: 800 });
}

const openImport = async (p = owner) => {
  await p.goto(`${BASE}/admin/import`);
  // With nothing chosen yet, picking the file is the main action and looks like it (orange).
  const pick = p.locator('label[for="datei-zip"]');
  await pick.waitFor();
  assert.equal(await pick.evaluate((e) => getComputedStyle(e).backgroundColor), 'rgb(207, 68, 0)', 'file button is not the main button');
  await p.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
  await p.getByLabel('Angemeldete', { exact: true }).setInputFiles(FILE);
  await p.getByRole('button', { name: 'Probelauf' }).click();
  await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
};
const NOTICE = 'Beim Import werden keine Mails verschickt. Schon freigegebene Newsletter gehen nicht an die neuen Kontakte.';
// Once above the upload form, and once more in the report of a dry run.
const notices = () => p.getByRole('main').getByText(NOTICE).filter({ visible: true }).count();
const rows = async () => (await p.getByTestId('import-tags').locator('tbody tr').allInnerTexts()).map((t) => t.replace(/\s+/g, ' ').trim());

// The test mail server is shared with earlier tests: compare before and after instead of expecting none.
const importedMails = async () => {
  const found = await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent('to:"tags-"')}`)).json();
  return found.messages_count;
};
const mailsBefore = await importedMails();
assert.equal(typeof mailsBefore, 'number');

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();

// ---------------------------------------------------------------- dry run without the right to create tags
const admin = await verwaltungsApi(context, BASE);
await admin.post('roles', {
  name: 'Adresspflege mit Import',
  description: 'Adressen pflegen und importieren, keine Tags anlegen',
  rights: ['kontakte.lesen', 'kontakte.anlegen', 'kontakte.aendern', 'kontakte.abmelden', 'import.ausfuehren'],
});
await admin.post('users', { email: 'paul@example.test', name: 'Paul Pflege', roles: ['Adresspflege mit Import'] });
const limited = await (await browser.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 800 } })).newPage();
limited.on('pageerror', (e) => errors.push(e.message));
await passkeyEinrichten(limited, link(await postfach(MAILPIT_API).mail('paul@example.test', 'Zugang'), '/admin/setup'));
await limited.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await limited.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await openImport(limited);
await limited.getByTestId('import-tags').getByText('Neue Tags anlegen darf nur', { exact: false }).first().waitFor();
await shoot('import-without-tag-right', limited.getByRole('heading', { name: 'Tags', exact: true }), limited);

// ---------------------------------------------------------------- empty, loading, broken file
const reportHeading = () => p.getByRole('heading', { name: '2. Bericht' });
await p.goto(`${BASE}/admin/import`);
await p.getByText('Zuerst eine Datei wählen.').waitFor();
assert.equal(await notices(), 1, 'notice in the import dialog');
await shoot('import-empty', reportHeading());
await p.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
await p.getByLabel('Angemeldete', { exact: true }).setInputFiles({ name: 'falsch.csv', mimeType: 'text/csv', buffer: Buffer.from('Name\nBeispiel\n') });
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByRole('alert').waitFor();
await shoot('import-error', reportHeading());
// Too much at once is said in plain words, for too many rows and for a file the server does not take at all.
const tooBig = async (name, buffer) => {
  await p.getByLabel('Angemeldete', { exact: true }).setInputFiles({ name, mimeType: 'text/csv', buffer });
  await p.getByRole('button', { name: 'Probelauf' }).click();
  await p.getByRole('alert').filter({ hasText: name === 'viele.csv' ? 'höchstens 400.000 Zeilen' : 'zu groß' }).waitFor();
};
await tooBig('viele.csv', Buffer.from(`Email Address\n${'x\n'.repeat(400001)}`));
await shoot('import-too-many-rows', p.getByRole('alert'), owner, true);
await tooBig('riesig.csv', Buffer.from(`Email Address\n${'x\n'.repeat(11 * 1024 * 1024)}`));
await shoot('import-too-large', p.getByRole('alert'), owner, true);
await p.getByLabel('Angemeldete', { exact: true }).setInputFiles(FILE);
let release;
const held = new Promise((done) => (release = done));
await p.route('**/admin/api/import', async (r) => { await held; await r.continue(); });
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByRole('button', { name: 'Probelauf läuft …' }).waitFor();
await shoot('import-loading', reportHeading());
release();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
await p.unroute('**/admin/api/import');

// ---------------------------------------------------------------- dry run
await openImport();
assert.deepEqual(await rows(), [
  'Kurse wird angelegt 3 3',
  'Rundbrief Herbst wird angelegt 1 1',
  'Vortrag, abends wird angelegt 1 1',
]);
const fields = await p.getByTestId('import-angaben').innerText();
assert.ok(fields.includes('Zeitpunkt der Anmeldung: 3 Personen') && fields.includes('IP-Adresse bei der Anmeldung: 2 Personen'), fields);
assert.ok((await p.getByTestId('import-ignoriert').innerText()).includes('First Name, Last Name, MEMBER_RATING'));
assert.equal(await notices(), 2, 'notice in the dialog and in the dry run');
await shoot('import-dialog-notice', p.locator('h1'));
// On a phone the column heads of "Je Status" must not run into each other.
await p.setViewportSize({ width: 390, height: 844 });
const gaps = await p.getByRole('heading', { name: 'Je Status' }).locator('xpath=following-sibling::table[1]').locator('thead th').evaluateAll((cells) => {
  const boxes = cells.map((cell) => { const r = document.createRange(); r.selectNodeContents(cell); return r.getBoundingClientRect(); });
  return boxes.slice(1).map((box, i) => box.left - boxes[i].right);
});
assert.ok(gaps.length === 3 && gaps.every((gap) => gap >= 6), `column heads touch: ${gaps}`);
await p.setViewportSize({ width: 1280, height: 800 });
await shoot('import-dry-run', p.getByRole('heading', { name: '2. Bericht' }));
await shoot('import-dry-run-tags', p.getByRole('heading', { name: 'Tags', exact: true }));

// ---------------------------------------------------------------- import
await p.getByRole('button', { name: 'Import ausführen' }).click();
await p.getByText('Import ausgeführt und gespeichert.').waitFor();
assert.deepEqual(await rows(), [
  'Kurse neu angelegt 3 3',
  'Rundbrief Herbst neu angelegt 1 1',
  'Vortrag, abends neu angelegt 1 1',
]);
// Saved means past tense.
const saved = await p.getByTestId('import-posten').innerText();
assert.ok(saved.includes('sind hinzugekommen') && saved.includes('Stand angepasst') && !/kommen hinzu|wird angepasst/.test(saved), saved);
await shoot('import-done', p.getByRole('heading', { name: '2. Bericht' }));

await p.goto(`${BASE}/admin/recipients`);
await p.locator('table').getByRole('link', { name: 'tags-anna@example.test' }).click();
await p.getByText('„Kurse“ wurde aus Mailchimp übernommen.').waitFor();
await p.getByText('„Vortrag, abends“ wurde aus Mailchimp übernommen.').waitFor();
// No system name on the contact page.
assert.ok(!(await p.getByRole('main').innerText()).includes('mailchimp-import'), 'system name on the contact page');
await shoot('contact-with-tags', p.getByText('„Kurse“ wurde aus Mailchimp übernommen.'));

// ---------------------------------------------------------------- second run changes nothing
await openImport();
assert.deepEqual(await rows(), ['Kurse 3 0', 'Rundbrief Herbst 1 0', 'Vortrag, abends 1 0']);
assert.equal(await p.getByTestId('import-ergaenzt').count(), 0);

assert.equal(await importedMails(), mailsBefore, 'the import sends no mail');

// ---------------------------------------------------------------- send to the imported tag (card 5D74036B)
// The tag is a recipient filter: all three imported subscribers carry „Kurse“ and get the mail.
const SUBJECT = 'Neue Kurse im Januar';
await p.goto(`${BASE}/admin/drafts`);
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await p.getByLabel('Betreff').fill(SUBJECT);
await (await plainVersion(p)).fill('Guten Tag,\n\nim Januar beginnen die neuen Kurse.\n\nViele Grüße\nBeispielpraxis');
const audience = p.getByRole('group', { name: 'Empfänger' });
await p.getByRole('button', { name: 'Ändern', exact: true }).click();
await audience.getByRole('checkbox', { name: 'Tag „Kurse“ (3 Personen)' }).check();
await p.getByText('Geht an 3 Personen mit dem Tag „Kurse“. Es zählt, wer den Newsletter abonniert', { exact: false }).waitFor();
// The preview has loaded: the footer is the newsletter's. It comes with „HTML“, which is in „⋯“; its text view
// carries the footer as page text.
await mailView(p, 'HTML');
await p.getByRole('button', { name: 'Text', exact: true }).click();
await p.getByText('weil Sie den Newsletter', { exact: false }).waitFor();
await shoot('send-choose-tag', audience);
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.getByRole('heading', { name: 'An 3 Personen' }).waitFor();
await p.getByText('Personen mit dem Tag „Kurse“', { exact: true }).waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Geschickt an chef@example.test\./).waitFor();
const { mail } = postfach(MAILPIT_API);
const testMail = await mail('chef@example.test', `[Test] ${SUBJECT}`);
assert.match(testMail, /an 3 Personen mit dem Tag „Kurse“/);
await p.getByLabel('Code aus der Test-Mail').fill(testMail.match(/Code: (\d{6})/)[1]);
const releaseButton = p.getByRole('button', { name: 'An 3 Personen senden' });
await shoot('send-release', releaseButton);
await releaseButton.click();
await p.getByText('Empfänger: Tag „Kurse“').waitFor();
for (const who of ['anna', 'bert', 'clara']) {
  const text = await mail(`tags-${who}@example.test`, SUBJECT);
  // A subscriber reached through the filter gets the newsletter's footer, not one about an entry they never made.
  assert.match(text, /abonniert haben/);
  link(text, '/unsubscribe');
  assert.doesNotMatch(text, /eingetragen|preregistration/);
}
await p.getByText(/fertig gesendet/).first().waitFor({ timeout: 20000 });
await shoot('send-done', p.getByRole('heading', { level: 1 }));

// ---------------------------------------------------------------- one word per state (card A4AC80AD)
// The preview names a person's state exactly like the recipient list does before and after.
const csv = (name, text) => ({ name, mimeType: 'text/csv', buffer: Buffer.from(text) });
const statusOf = (email, word) =>
  p.locator('tr', { hasText: email }).getByRole('button', { name: `Status: ${word}` }).waitFor();
await admin.post('recipients', { email: 'words-open@example.test' });
await p.goto(`${BASE}/admin/recipients`);
await statusOf('words-open@example.test', 'unbestätigt');
// The tag of the newsletter names the state with the same word.
await p.locator('tr', { hasText: 'words-open@example.test' }).getByText('· unbestätigt').waitFor({ timeout: 5000 });
// The page of the person and its „Adresse ändern“ dialog, too.
await p.locator('table').getByRole('link', { name: 'words-open@example.test' }).click();
await p.getByRole('button', { name: 'Adresse ändern' }).click();
const addressDialog = p.getByRole('dialog', { name: 'Adresse ändern' });
await addressDialog.getByText('words-open@example.test ist noch unbestätigt und wird sofort ersetzt.').waitFor({ timeout: 5000 });
await shoot('words-address-dialog', p.locator('h1'));
await addressDialog.getByRole('button', { name: 'Abbrechen' }).click();
await p.goto(`${BASE}/admin/import`);
await p.getByText('Stattdessen einzelne CSV-Dateien wählen').click();
await p.getByLabel('Angemeldete', { exact: true }).setInputFiles(csv('angemeldet.csv',
  'Email Address,OPTIN_TIME,CONFIRM_TIME\nwords-open@example.test,2024-01-01 00:00:00,2024-01-01 00:01:00\n'));
await p.getByLabel('Dauerhaft ausgeschlossene', { exact: true }).setInputFiles(csv('bereinigt.csv',
  'Email Address,CLEAN_TIME\nwords-gone@example.test,2025-01-01 00:00:00\n'));
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('unbestätigt → angemeldet: 1').waitFor();
await p.getByRole('row', { name: /^Dauerhaft ausgeschlossen 1 1 0$/ }).waitFor();
await shoot('words-preview', p.getByRole('heading', { name: 'Je Status' }));
await p.getByRole('button', { name: 'Import ausführen' }).click();
await p.getByText('Import ausgeführt und gespeichert.').waitFor();
await p.goto(`${BASE}/admin/recipients`);
await statusOf('words-open@example.test', 'angemeldet');
await statusOf('words-gone@example.test', 'dauerhaft ausgeschlossen');
await p.locator('tr', { hasText: 'words-gone@example.test' }).getByRole('button', { name: /^Status:/ }).click();
await shoot('words-list', p.locator('table'));
assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E (Mailchimp import with tags) green.');
