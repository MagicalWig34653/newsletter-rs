// Browser E2E: every object stays editable later (card D3F4F627): role, newsletter name, paused campaign,
// sent campaign. Started by scripts/e2e.sh (own instance; sets BASE, MAILPIT_API, ADMIN_LINK, MEMBER_LINK). With
// EDIT_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { plainVersion, foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, ADMIN_LINK, MEMBER_LINK, EDIT_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
// The line under each image: what the person who looks at it should check.
const CAPTIONS = {
  'role-card': 'Rolle · Hier prüfen: Jede Rolle hat den Knopf „Ändern“ für Name und Beschreibung, auch mit Mitgliedern.',
  'role-rename-taken': 'Rolle ändern · Hier prüfen: Ein Name, den es schon gibt, wird am Feld gemeldet; nichts wird gespeichert.',
  'role-rename': 'Rolle ändern · Hier prüfen: Name und Beschreibung stehen im Fenster; „Mitglieder und Rechte bleiben wie sie sind“.',
  'role-renamed': 'Rolle · Hier prüfen: Die Meldung „Rolle … gespeichert“ und die Karte mit neuem Namen und neuer Beschreibung.',
  'role-no-rights': 'Rolle ohne Berechtigung · Hier prüfen: Statt eines Knopfs steht der Grund, warum diese Rolle nicht geändert werden darf.',
  'signup-page-unsaved': 'Einstellungen · Hier prüfen: Der Schalter „Anmeldeseite“ ist umgelegt, darunter steht unten „Ungespeicherte Änderungen“ neben „Speichern“.',
  'signup-page-off': 'Einstellungen · Hier prüfen: Der Schalter „Anmeldeseite“ ist aus, der Text darunter sagt, was weiter geht.',
  'signup-public-off': 'Öffentliche Seite /subscribe bei Schalter aus · Hier prüfen: Die Seite „Seite nicht gefunden“, ohne Formular und ohne Knopf zur Anmeldung.',
  'rename-only': 'Seite „Newsletter“ mit dem Recht „Name ändern“ · Hier prüfen: Es gibt nur „Umbenennen“, kein Anlegen, Stilllegen oder Löschen.',
  'rename-only-dialog': 'Seite „Newsletter“, umbenennen · Hier prüfen: Das Fenster zum neuen Namen.',
  'rename-only-done': 'Seite „Newsletter“, umbenannt · Hier prüfen: Die Meldung „Umbenannt in …“ und der neue Name.',
  'paused-unchanged': 'Angehaltener Versand · Hier prüfen: Neben „Fortsetzen“ steht „Text ändern“; „Zugestellt 1“ und „Offen 2“ zeigen, wer die Mail schon hat.',
  'edit-paused': 'Angehaltener Versand, Text ändern · Hier prüfen: Der Hinweis sagt, wer die Mail schon hat und wer die Änderung noch bekommt.',
  'edit-paused-saved': 'Angehaltener Versand, gespeichert · Hier prüfen: Drei nummerierte Schritte bis zum Fortsetzen; „Fortsetzen“ ist noch gesperrt.',
  'edit-paused-conflict': 'Angehaltener Versand, Text ändern, zweite Person · Hier prüfen: Clara Chef hat zuerst gespeichert. Die Meldung sagt das; der eigene Text steht noch da und ist nicht gespeichert.',
  'paused-changed': 'Angehaltener Versand, Text geändert · Hier prüfen: Statt „Fortsetzen“ steht „Testen und fortsetzen“, der Bericht nennt die Änderung.',
  'edit-paused-wrong-code': 'Test und Fortsetzen · Hier prüfen: Ein falscher Code wird in Worten abgelehnt, mit der Zahl der Versuche; es geht nichts raus.',
  'edit-paused-code': 'Test und Fortsetzen · Hier prüfen: Der Code aus der Test-Mail ist eingetragen; „Fortsetzen an …“ nennt die offenen Empfänger.',
  resumed: 'Versand fortgesetzt · Hier prüfen: „Der Versand läuft mit der neuen Fassung weiter“ und wie viele die frühere Fassung schon hatten.',
  sent: 'Versendeter Newsletter · Hier prüfen: Ändern geht über „Als neuen Entwurf übernehmen“; der versendete bleibt unverändert.',
  'sent-copy-failed': 'Versendeter Newsletter · Hier prüfen: Wenn das Übernehmen scheitert, steht der Grund in Worten da und man kann es noch einmal versuchen.',
  'sent-copying': 'Versendeter Newsletter · Hier prüfen: Während des Übernehmens ist der Knopf gesperrt, es entsteht nur ein Entwurf.',
  'copied-draft': 'Neuer Entwurf · Hier prüfen: Der Entwurf ist geändert und gespeichert (Betreff „Winterpause“); für die Freigabe braucht er eine neue Test-Mail.',
  'paused-no-rights': 'Angehaltener Versand ohne Berechtigung · Hier prüfen: Es gibt weder „Text ändern“ noch „Fortsetzen“.',
};

const browser = await chromium.launch();
mailJa(browser);
const { mail, bekannte } = postfach(API);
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

const h1 = (text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const linkTo = (name) => p.getByRole('link', { name, exact: true }).filter({ visible: true }).first();
const message = (text, page = p) => page.getByText(text).filter({ visible: true }).first().waitFor();

/** The current state in four versions; also checks that nothing scrolls sideways. `at` is scrolled into view. */
async function images(name, at, page = p, block = 'center', reader = false) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await page.getByRole('dialog').count()) > 0;
    // Overview pages fit a laptop window (card CF59EC27); "Einstellungen" is a long form and scrolls.
    if (device === 'desktop' && !open && !name.startsWith('signup-page-'))
      await page.waitForFunction(() => document.documentElement.scrollHeight <= window.innerHeight, null, { timeout: 5000 })
        .catch(() => assert.fail(`${name} needs vertical scrolling at 1280x800`));
    // Nothing is still loading; a preview that stays on its placeholder fails here.
    await page.waitForFunction(() => ![...document.querySelectorAll('[data-testid="platzhalter"]')].some((e) => e.checkVisibility()), null, { timeout: 10000 });
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      // Reader pages have no theme switch of their own, they follow the browser setting by CSS alone.
      if (reader) await page.emulateMedia({ colorScheme: mode });
      else await setScreenshotColorScheme(page, mode);
      // 'start' leaves room above for the page bar, so that a switch at the top of a tall section stays visible.
      if (at) await at.evaluate((e, block) => { e.style.scrollMarginTop = '6rem'; e.scrollIntoView({ block }); }, block);
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open && !at, handy: device === 'phone', caption: CAPTIONS[name] });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const rows = ['anna.beispiel', 'ben.beispiel', 'cem.beispiel'].map((n) => `${n}@example.test`).join('\n');
await post('import', { ausfuehren: true, dateien: [{ art: 'angemeldet', name: 'x.csv', inhalt: `Email Address\n${rows}\n` }] });

// ---------------------------------------------------------------- Role: name and description
await post('roles', { name: 'Aushilfen', description: 'Im Sommer', rights: ['versand.lesen', 'einstellungen.lesen', 'gruppen.verwalten'] });
await p.goto(`${BASE}/admin/people/roles`);
await h1('Personen & Rechte');
const rename = (name) => p.getByRole('button', { name: `Name und Beschreibung der Rolle ${name} ändern` });
await rename('Aushilfen').waitFor();
// The button and the window say what they do: name and description change, so it is not "Umbenennen".
assert.equal((await rename('Aushilfen').innerText()).trim(), 'Ändern');
await images('role-card', rename('Aushilfen'));
await rename('Aushilfen').click();
await dialog().getByRole('heading', { name: 'Rolle ändern', exact: true }).waitFor();
await dialog().getByLabel('Name').fill('Verwaltung');
await button('Speichern', dialog()).click();
await dialog().getByRole('alert').waitFor();
await images('role-rename-taken');
await dialog().getByLabel('Name').fill('Aushilfen Herbst');
await dialog().getByLabel('Beschreibung').fill('Für das Herbstprogramm');
await images('role-rename');
await button('Speichern', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await message('Rolle „Aushilfen Herbst“ gespeichert.');
await images('role-renamed', rename('Aushilfen Herbst'));
await p.reload();
await rename('Aushilfen Herbst').waitFor();
await message('Für das Herbstprogramm');

// ---------------------------------------------------------------- Signup page on and off, name only on „Newsletter“
await p.goto(`${BASE}/admin/settings/signup`);
await h1('Einstellungen');
const signup = p.getByRole('switch', { name: 'Anmeldeseite' });
await signup.waitFor();
assert.equal(await signup.getAttribute('aria-checked'), 'true');
assert.equal(await p.getByRole('button', { name: 'Umbenennen' }).count(), 0, 'no name field in the settings');
// A visitor of its own: the 404 of the switched-off page is expected, not an error of the administration.
const visitor = await browser.newPage();
await signup.click();
// Switched but not saved: the category says so beside its save button.
await p.getByText('Ungespeicherte Änderungen').waitFor();
await images('signup-page-unsaved', signup, p, 'start');
assert.equal((await visitor.goto(`${BASE}/subscribe`)).status(), 200, 'nothing changes before saving');
await button('Speichern').click();
await message('Gespeichert.');
await p.getByText('Ungespeicherte Änderungen').waitFor({ state: 'detached' });
await p.reload();
await signup.waitFor();
assert.equal(await signup.getAttribute('aria-checked'), 'false');
await images('signup-page-off', signup, p, 'start');
assert.equal((await visitor.goto(`${BASE}/subscribe`)).status(), 404);
await visitor.getByRole('heading', { name: 'Seite nicht gefunden' }).waitFor();
assert.equal(await visitor.locator('form, a[href$="/subscribe"]').count(), 0);
await images('signup-public-off', null, visitor, 'center', true);
await signup.click();
await button('Speichern').click();
await message('Gespeichert.');
assert.equal((await visitor.goto(`${BASE}/subscribe`)).status(), 200);
// „/“ leads to the administration: signed in the overview, otherwise the sign-in.
await p.goto(`${BASE}/`);
await h1('Übersicht');
await visitor.goto(`${BASE}/`);
assert.equal(new URL(visitor.url()).pathname, '/admin');
await visitor.getByRole('button', { name: /Anmelden|Passkey/ }).first().waitFor();
await visitor.close();

// ---------------------------------------------------------------- Paused campaign: correct, test, resume
sql('UPDATE mailserver SET pro_minute = 1');
let lastTestMail = 0;
const testMail = async (id, subject) => {
  const known = await bekannte('chef@example.test', subject);
  await post(`campaigns/${id}/test`);
  const text = await mail('chef@example.test', subject, known);
  lastTestMail = Date.now();
  return text.match(/\b\d{6}\b/)[0];
};
const paused = (await post('campaigns', { betreff: 'Herbstangebot', text: 'Ab Montag ist geöfnet.' })).id;
await post(`campaigns/${paused}/release`, { code: await testMail(paused, 'Herbstangebot') });
/** Waits until the report of a campaign fulfils `done`. */
async function until(id, done) {
  for (let i = 0; i < 300; i++) {
    if (done(await get(`campaigns/${id}`))) return;
    await p.waitForTimeout(100);
  }
  throw new Error(`campaign ${id} did not get there`);
}
// One person has the mail, two are still open (one mail per minute).
await until(paused, (d) => d.bericht.sent === 1);
await post(`campaigns/${paused}/pause`);
await p.goto(`${BASE}/admin/campaigns/${paused}`);
await h1('Herbstangebot');
await linkTo('Text ändern').waitFor();
await images('paused-unchanged');
await linkTo('Text ändern').click();
await h1('Herbstangebot');
await message('Noch nichts geändert.');
await images('edit-paused');
// A second person opens the same paused send in her own window, before the first one saves (card 9FD8D37F).
await post('roles', { name: 'Redaktion', description: 'Schreibt mit', rights: ['versand.lesen', 'versand.bearbeiten'] });
const user = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${user.id}/roles`, { roles: ['Redaktion'] });
const [, m] = await newPage();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.goto(p.url());
await message('Noch nichts geändert.', m);
const secondText = await plainVersion(m);
assert.equal(await secondText.inputValue(), 'Ab Montag ist geöfnet.');
const section = p.getByRole('region', { name: 'Test und Fortsetzen' });
// The text version moves into this column from 1280 px on and is built anew there. The pictures above just came back
// from the phone width: typing before the move would go into the field that is about to disappear.
await (await plainVersion(p)).fill('Ab Montag ist geöffnet.');
await button('Speichern').click();
await message('Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.');
// The second window still holds the earlier text: saving it is refused with who changed it, nothing is overwritten.
const stored = async () => (await get(`campaigns/${paused}`)).versand.text;
const conflict = (page) => page.getByRole('alert').filter({ hasText: 'inzwischen geändert' });
await (await plainVersion(m)).fill('Ab Dienstag ist geöffnet.');
await button('Speichern', m).click();
await conflict(m).filter({ hasText: 'Clara Chef hat diesen Versand inzwischen geändert' }).waitFor();
assert.equal(await stored(), 'Ab Montag ist geöffnet.', 'the first correction was overwritten');
await images('edit-paused-conflict', null, m);
assert.equal(await (await plainVersion(m)).inputValue(), 'Ab Dienstag ist geöffnet.');
// The test mail cannot get past it: it stays locked while the own text is not stored.
assert.ok(await button('Test-Mail an mich', m.getByRole('region', { name: 'Test und Fortsetzen' })).isDisabled(), 'test mail offered over a conflict');
// On a phone „Speichern“ and the test mail are both bars at the lower edge: neither may cover the other, and after
// „Speichern“ the message and its two choices are free to see, also on narrow and low screens.
const onScreen = () => conflict(m).evaluate((e) => [e, ...e.querySelectorAll('button')].every((part) => {
  const box = part.getBoundingClientRect();
  return box.top >= 0 && box.bottom <= innerHeight && part.contains(document.elementFromPoint(box.x + box.width / 2, box.y + box.height / 2));
}));
// The first person saves again before each size, so that the second one meets the conflict anew.
for (const [width, height, first] of [[320, 568, 'Ab Montag ist geöffnet!'], [375, 553, 'Ab Montag ist geöffnet?'], [390, 844, 'Ab Montag ist geöffnet.']]) {
  const size = `${width}x${height}`;
  await button('Neu laden', m).click();
  await conflict(m).waitFor({ state: 'detached' });
  await (await plainVersion(m)).fill('Ab Dienstag ist geöffnet.');
  await post(`campaigns/${paused}`, { betreff: 'Herbstangebot', text: first, html: null, blocks: null });
  await m.setViewportSize({ width, height });
  await m.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await button('Speichern', m).click({ timeout: 10000 });
  await conflict(m).waitFor();
  for (let i = 0; i < 50 && !(await onScreen()); i++) await m.waitForTimeout(100);
  assert.ok(await onScreen(), `${size}: message or its buttons are not free to see after „Speichern“`);
  assert.equal(await stored(), first, `${size}: the first correction was overwritten from the phone`);
  // The screen as it is, not the whole page: on a phone only this is seen.
  if (IMAGES) {
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(m, mode);
      await foto(m, `${IMAGES}/edit-paused-conflict-screen-${size}-${mode}.png`, { voll: false, handy: true, caption: `Handy ${width} × ${height}, direkt nach „Speichern“ · Hier prüfen: Meldung und beide Knöpfe sind frei zu sehen.` });
    }
    await m.emulateMedia({ colorScheme: 'light' });
  }
  await m.setViewportSize(DESKTOP);
}
// Keeping the own version is a decision of the person.
await button('Meine Fassung behalten', m).click();
await message('Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.', m);
await conflict(m).waitFor({ state: 'detached' });
assert.equal(await stored(), 'Ab Dienstag ist geöffnet.');
// Now the first window is the outdated one; „Neu laden“ takes what is stored.
await (await plainVersion(p)).fill('Ab Mittwoch ist geöffnet.');
await button('Speichern').click();
await conflict(p).filter({ hasText: 'Mia Muster' }).waitFor();
await button('Neu laden').click();
await conflict(p).waitFor({ state: 'detached' });
assert.equal(await (await plainVersion(p)).inputValue(), 'Ab Dienstag ist geöffnet.');
assert.equal(await stored(), 'Ab Dienstag ist geöffnet.');
await (await plainVersion(p)).fill('Ab Montag ist geöffnet.');
await button('Speichern').click();
await message('Gespeichert. Vor dem Fortsetzen bitte eine neue Test-Mail schicken.');
// Nothing of the column hides behind the code field and button that stay at its bottom edge (1280x800).
const nothingHidden = async (what) => {
  const over = await section.evaluate((e) => e.scrollHeight - e.clientHeight);
  assert.ok(over <= 1, `${what}: ${over}px of the column are out of sight at 1280x800`);
};
await images('edit-paused-saved', section);
await nothingHidden('saved');
await p.goto(`${BASE}/admin/campaigns/${paused}`);
await linkTo('Testen und fortsetzen').waitFor();
assert.equal(await button('Fortsetzen').count(), 0, 'resume without test mail offered');
await images('paused-changed');
await linkTo('Testen und fortsetzen').click();
await section.waitFor();
const known = await bekannte('chef@example.test', 'Herbstangebot');
// The same test mail within three seconds counts as a double click and is not sent again (src/mail_prompt.rs).
await p.waitForTimeout(Math.max(0, lastTestMail + 3100 - Date.now()));
await button('Test-Mail an mich', section).click();
const code = (await mail('chef@example.test', 'Herbstangebot', known)).match(/\b\d{6}\b/)[0];
await message('Darin steht der Code zum Fortsetzen.');
const submit = section.getByRole('button', { name: /^Fortsetzen an/ });
await section.getByLabel('Code aus der Test-Mail').fill(code === '000000' ? '111111' : '000000');
await submit.click();
await section.getByText(/Code/).filter({ hasText: /stimmt nicht|falsch|passt nicht/i }).first().waitFor();
await images('edit-paused-wrong-code', section);
await nothingHidden('wrong code');
await section.getByLabel('Code aus der Test-Mail').fill(code);
await images('edit-paused-code', section);
// The resume button is in view without scrolling its column, also with the error of a wrong code above it.
// Also in a wide font, as on Linux.
for (const wide of [false, true]) {
  if (wide) await useWideFont(p);
  await section.evaluate((e) => { e.scrollTop = 0; });
  const cut = await submit.evaluate((b) => b.getBoundingClientRect().bottom - Math.min(b.closest('section').getBoundingClientRect().bottom, window.innerHeight));
  assert.ok(cut <= 0, `resume button cut off by ${cut}px at 1280x800${wide ? ' in a wide font' : ''}`);
  await nothingHidden(`code entered${wide ? ' in a wide font' : ''}`);
}
// Back to the normal font, so the pictures that follow look like the real thing.
await p.evaluate(() => { document.adoptedStyleSheets = document.adoptedStyleSheets.slice(0, -1); });
await submit.click();
await message('Der Versand läuft mit der neuen Fassung weiter.');
await message('1 Person hatte die Mail schon in der früheren Fassung.');
await images('resumed');

// ---------------------------------------------------------------- Sent campaign: copy as a new draft
sql('UPDATE mailserver SET pro_minute = 0');
const sent = (await post('campaigns', { betreff: 'Sommerpause', text: 'Wir sind im September wieder da.' })).id;
await post(`campaigns/${sent}/release`, { code: await testMail(sent, 'Sommerpause') });
await until(sent, (d) => d.versand.status === 'done');
await p.goto(`${BASE}/admin/campaigns/${sent}`);
await h1('Sommerpause');
await button('Als neuen Entwurf übernehmen').waitFor();
await images('sent');
await p.route('**/copy', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Gerade nicht möglich. Bitte erneut versuchen."}' }));
await button('Als neuen Entwurf übernehmen').click();
await message('Gerade nicht möglich. Bitte erneut versuchen.');
await images('sent-copy-failed');
await p.unrouteAll({ behavior: 'wait' });
let release;
const gate = new Promise((done) => (release = done));
await p.route('**/copy', async (route) => {
  await gate;
  await route.continue();
});
await button('Als neuen Entwurf übernehmen').click();
assert.ok(await button('Als neuen Entwurf übernehmen').isDisabled(), 'copy twice');
await images('sent-copying');
release();
await message('Als neuer Entwurf übernommen.');
await p.unrouteAll({ behavior: 'wait' });
assert.match(new URL(p.url()).pathname, /\/drafts\/\d+$/);
assert.equal(await p.getByLabel('Betreff').inputValue(), 'Sommerpause');
// The copy is a draft like any other: it saves by itself.
await p.getByLabel('Betreff').fill('Winterpause');
await p.getByTestId('save-state').filter({ hasText: /^Gespeichert/ }).waitFor();
await images('copied-draft');
assert.equal((await get(`campaigns/${sent}`)).versand.betreff, 'Sommerpause');

// ---------------------------------------------------------------- Without the rights: nothing to change is offered
await post(`users/${user.id}/roles`, { roles: ['Aushilfen Herbst'] });
sql('UPDATE mailserver SET pro_minute = 1');
const another = (await post('campaigns', { betreff: 'Winterangebot', text: 'Ab Dezember.' })).id;
await post(`campaigns/${another}/release`, { code: await testMail(another, 'Winterangebot') });
await post(`campaigns/${another}/pause`);
await m.goto(`${BASE}/admin/campaigns/${another}`);
await m.locator('h1').filter({ hasText: 'Winterangebot' }).waitFor();
assert.equal(await m.getByRole('link', { name: 'Text ändern' }).count(), 0);
assert.equal(await m.getByRole('button', { name: 'Fortsetzen' }).count(), 0);
await images('paused-no-rights', null, m);
await m.goto(`${BASE}/admin/campaigns/${sent}`);
await m.locator('h1').filter({ hasText: 'Sommerpause' }).waitFor();
assert.equal(await m.getByRole('button', { name: 'Als neuen Entwurf übernehmen' }).count(), 0);
await m.goto(`${BASE}/admin/settings`);
await m.locator('h1').filter({ hasText: 'Einstellungen' }).waitFor();
await m.getByRole('heading', { name: 'Branding', exact: true }).waitFor();
assert.equal(await m.getByRole('button', { name: 'Umbenennen' }).count(), 0);
await m.goto(`${BASE}/admin/people/roles`);
await message('Ändern kann die Rolle nur, wer mindestens so viel darf.', m);
assert.equal(await m.getByRole('button', { name: 'Name und Beschreibung der Rolle Verwaltung ändern' }).count(), 0);
await images('role-no-rights', m.getByRole('heading', { name: 'Verwaltung', exact: true }), m);

// ---------------------------------------------------------------- Right to edit only: rename on „Newsletter“
await post('roles', { name: 'Namen', description: '', rights: ['newsletter.bearbeiten', 'kontakte.lesen'] });
await post(`users/${user.id}/roles`, { roles: ['Namen'] });
// A newsletter inside a group stays listed for them, although they do not see the groups.
const region = (await post('newsletter-groups', { name: 'Region Nord' })).id;
await post('customers/1/group', { group: region });
await m.goto(`${BASE}/admin/newsletter`);
await m.locator('h1').filter({ hasText: 'Newsletter' }).waitFor();
const renameButton = m.getByRole('button', { name: /umbenennen$/ });
await renameButton.waitFor();
assert.equal(await m.getByRole('button', { name: /Neuer Newsletter|Neue Gruppe|stilllegen|löschen/i }).count(), 0);
await images('rename-only', null, m);
await renameButton.click();
await m.getByRole('dialog').getByLabel('Name').fill('Beispielpraxis Aktuell');
await images('rename-only-dialog', null, m);
await m.getByRole('dialog').getByRole('button', { name: 'Speichern', exact: true }).click();
await message('Umbenannt in Beispielpraxis Aktuell.', m);
await images('rename-only-done', null, m);

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E editability green.');
