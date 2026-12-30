// Browser E2E: "assign to another customer" and the page per person (card 8466046A), only for who manages all
// customers. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, MAILPIT_API). With
// ASSIGN_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, useWideFont, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, ASSIGN_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
// For states that need a checked DNS record or a finished send.
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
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
    // evaluateAll checks the dialogs there right now and never waits: one may still be closing after its button.
    assert.ok(await dialog().evaluateAll((ds) => ds.every((d) => d.scrollWidth <= d.clientWidth + 1)), `${name}: dialog scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

/** Opens the dialog behind `trigger` and chooses the target customer. */
async function openFor(trigger, target) {
  await trigger.click();
  await dialog().getByLabel('Ziel-Newsletter').selectOption({ label: target });
}
const close = async () => {
  await button('Abbrechen', dialog()).click();
  await dialog().waitFor({ state: 'detached' });
};

/** Holds the answer of an endpoint back until the returned function is called, to see the loading state. */
async function hold(path) {
  let release;
  const gate = new Promise((done) => (release = done));
  const match = (url) => url.pathname.endsWith(path);
  await p.route(match, async (route) => {
    await gate;
    await route.continue();
  });
  return async () => {
    release();
    await p.unrouteAll({ behavior: 'wait' });
  };
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);

const [host, port] = SMTP_ADDR.split(':');
const server = (name) => ({ bezeichnung: name, host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('mail-servers', server('Post'));
const tag = (await post('tags', { name: 'Kartenverkauf' })).id;
await post('recipients', { email: 'anna.beispiel@example.test' });
await post('recipients', { email: 'ben.beispiel@example.test' });

// ---------------------------------------------------------------- Only one customer: the dialog says what is missing
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
await assignButton().click();
await dialog().getByText('Es gibt noch keinen anderen Newsletter.').waitFor();
await images('no-other-customer');
await close();

await post('customers', { name: NORTH });
await post('customers', { name: 'Beispielwerkstatt Süd' });

// ---------------------------------------------------------------- Page per person
await p.goto(`${BASE}/admin/people`);
await h1('Personen & Rechte');
const person = (name) => p.locator('main').getByRole('link', { name, exact: true }).filter({ visible: true }).first();
await person('Mia Muster').waitFor();
// The whole tile opens the person; there is no separate button for it (card C95EBAF9).
assert.equal(await p.locator('main').getByRole('link', { name: /bearbeiten/i }).count(), 0, 'edit button left in the list');

// The switch is only as wide as its two entries (card 74E701E6) …
const tabs = p.getByRole('navigation', { name: 'Bereiche von Personen & Rechte' });
const entry = (name) => tabs.getByRole('link', { name, exact: true });
for (const viewport of [PHONE, DESKTOP]) {
  await p.setViewportSize(viewport);
  const spare = await tabs.evaluate((n) => {
    const links = n.querySelectorAll('a');
    return n.getBoundingClientRect().width - (links[links.length - 1].getBoundingClientRect().right - links[0].getBoundingClientRect().left);
  });
  assert.ok(spare <= 8, `the switch is ${spare}px wider than its entries at ${viewport.width}px`);
}
// … and only its marker moves: it glides from the old entry to the new one, the page neither slides nor reloads the
// switch, and the keyboard stays on it.
const marker = () => tabs.evaluate((n) => {
  const s = getComputedStyle(n, '::before');
  return { x: new DOMMatrix(s.transform).m41, width: parseFloat(s.width), transition: s.transitionProperty };
});
const under = async (name) => {
  const left = await entry(name).evaluate((a) => a.offsetLeft);
  await p.waitForFunction(
    (x) => Math.abs(new DOMMatrix(getComputedStyle(document.querySelector('main nav'), '::before').transform).m41 - x) < 1,
    left,
  );
};
await under('Personen');
assert.match((await marker()).transition, /transform/, 'the marker does not glide');
await tabs.evaluate((n) => (n.dataset.probe = 'same'));
await entry('Rollen').focus();
await p.keyboard.press('Enter');
await p.getByRole('heading', { name: 'Rollen', exact: true }).waitFor();
assert.equal(await p.locator('#inhalt').evaluate((main) => main.getAnimations().length), 0, 'the whole page moves');
await under('Rollen');
assert.equal(await tabs.getAttribute('data-probe'), 'same', 'the switch was built anew');
assert.ok(await entry('Rollen').evaluate((a) => a === document.activeElement), 'focus left the switch');
await entry('Personen').click();
await under('Personen');
// The entry that is not chosen answers to the pointer.
const colour = () => entry('Rollen').evaluate((a) => getComputedStyle(a).color);
const resting = await colour();
await entry('Rollen').hover();
assert.notEqual(await colour(), resting, 'no reaction under the pointer');
await person('Mia Muster').waitFor();
const personStatus = (name) => p.getByRole('listitem')
  .filter({ has: p.getByRole('link', { name, exact: true }) }).getByTestId('person-status');
await assertStatus(p, personStatus('Clara Chef'), 'success', 'aktiv');
await assertStatus(p, personStatus('Mia Muster'), 'neutral', 'noch nicht eingerichtet');
await statusPictures(p, 'personen-liste', 'Personen & Rechte: Clara ist aktiv, Mia hat ihren Zugang noch nicht eingerichtet.');
// A person is changed in one place only: on their page. The list has no other buttons.
assert.deepEqual(await p.locator('main').getByRole('button', { name: /ändern|sperren|entfernen|Zurücksetzen|zurücksetzen|Einladung per|Weitergeben/ }).allTextContents(), [], 'second way to change a person');
// One word for one thing: the tab, the button and the text say „Person“.
await button('Person anlegen').waitFor();
await p.getByRole('link', { name: 'Personen', exact: true }).waitFor();
assert.equal(await p.locator('main').getByText(/Benutzer/).count(), 0, 'second word for a person');
await images('people-list');
// A click anywhere on the tile, here its lower right corner, and Enter on it open the person.
const tile = p.locator('main li').filter({ hasText: MIA });
const box = await tile.boundingBox();
await p.mouse.click(box.x + box.width - 12, box.y + box.height - 12);
await h1('Mia Muster');
await p.goBack();
// The focus ring of a tile is drawn inside the part that scrolls on a computer, which would cut it off otherwise.
for (const name of ['Clara Chef', 'Mia Muster']) {
  await person(name).focus();
  await p.keyboard.press('Shift+Tab');
  await p.keyboard.press('Tab');
  const cut = await person(name).evaluate((a) => {
    const tile = a.closest('li');
    const { outlineStyle, outlineWidth, outlineOffset } = getComputedStyle(tile);
    const out = outlineStyle === 'none' ? NaN : parseFloat(outlineWidth) + parseFloat(outlineOffset);
    const t = tile.getBoundingClientRect();
    const c = tile.closest('.page-scroll').getBoundingClientRect();
    return Math.max(c.top - (t.top - out), c.left - (t.left - out), t.right + out - c.right);
  });
  assert.ok(cut <= 0.5, `the focus ring of „${name}“ is cut off by ${cut}px`);
}
await person('Mia Muster').focus();
await p.keyboard.press('Enter');
await h1('Mia Muster');
await assertStatus(p, p.getByTestId('person-status'), 'neutral', 'noch nicht eingerichtet');
const address = new URL(p.url()).pathname;
await card('Standard').waitFor();
await button('Newsletter hinzufügen').click();
await dialog().getByLabel('Newsletter').selectOption({ label: NORTH });
await dialog().getByLabel('Adresspflege').check();
await images('person-add-customer');
await button('Hinzufügen', dialog()).click();
// Every newsletter sends over the default mail server (card 9BF35111), so the person is told by mail.
await message(`Mia Muster gehört jetzt zu ${NORTH}. Eine E-Mail sagt Bescheid.`);
await card('Standard').getByLabel('Adresspflege').check();
await message('Rollen bei Standard gespeichert.');
await p.reload();
await h1('Mia Muster');
assert.ok(await card('Standard').getByLabel('Adresspflege').isChecked(), 'group gone after reload');
await images('person');

// Assign the person: without a group of the target it is refused in the preview.
await openFor(card('Standard').getByRole('button', { name: 'Von Standard einem anderen Newsletter zuweisen' }), 'Beispielwerkstatt Süd');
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
await message('Mia Muster gehört nicht mehr zu Beispielwerkstatt Süd.');
await button(`Bei ${NORTH} entfernen`).click();
await dialog().getByText('Zugang von Mia Muster sperren?').waitFor();
await images('person-last-customer');
await button('Zugang sperren', dialog()).click();
await p.getByText('Der Zugang ist gesperrt: Mia Muster kann sich nicht anmelden.').waitFor();
// The reason names what happened in plain words; „Kunde entfernt“ next to the listed customer would contradict it.
await p.getByText(`Grund: „Entfernen“ beim letzten Newsletter (${NORTH}) sperrt den Zugang. (Clara Chef`).waitFor();
assert.equal(await p.getByText('Letzter Newsletter entfernt').count(), 0, 'stored reason shown');
// The page reloads the person after the answer: wait until the badge of a never set up person is gone.
await p.getByText('noch nicht eingerichtet', { exact: true }).waitFor({ state: 'detached' });
await assertStatus(p, p.getByTestId('person-status'), 'error', 'gesperrt');
await statusPictures(p, 'person-gesperrt', 'Mia Muster: Der gesperrte Zugang ist als solcher benannt.');
assert.equal(await p.getByText('noch nicht eingerichtet', { exact: true }).count(), 0, 'extra badge on the blocked page');
// The customer is still listed with its groups: the card says that it rests, so the reason does not contradict it.
// Said once above the cards, so that two customers still fit into the window.
const access = p.getByRole('region', { name: 'Newsletter und Rollen' });
await access.getByText('Ruht: Mia Muster kann sich nicht anmelden. Zuordnung und Rollen bleiben gespeichert; Änderungen gelten, sobald der Zugang wieder offen ist.').waitFor();
await images('person-blocked');

// ---------------------------------------------------------------- A blocked person stays editable: everything, then back
const fits = async (what) => {
  const over = await p.evaluate(() => document.documentElement.scrollHeight - window.innerHeight);
  assert.ok(over <= 0, `${what}: page scrolls vertically on desktop by ${over}px`);
};
await button('Name ändern').click();
await p.getByRole('textbox', { name: 'Name', exact: true }).fill('Mia Sommer');
await images('person-blocked-rename');
await button('Speichern').click();
await message('Der Name ist jetzt Mia Sommer.');
await h1('Mia Sommer');
await button('Anmelde-Adresse ändern').click();
await p.getByRole('textbox', { name: 'Anmelde-Adresse', exact: true }).fill('mia.sommer@example.test');
await button('Speichern').click();
await message('Die Anmelde-Adresse ist geändert. Es ging keine E-Mail raus.');
await button('Newsletter hinzufügen').click();
await dialog().getByLabel('Newsletter').selectOption({ label: 'Beispielwerkstatt Süd' });
await dialog().getByLabel('Adresspflege').check();
await button('Hinzufügen', dialog()).click();
await message('Mia Sommer gehört jetzt zu Beispielwerkstatt Süd. Es ging keine E-Mail raus.');
await card('Beispielwerkstatt Süd').getByLabel('Verwaltung').check();
await message('Rollen bei Beispielwerkstatt Süd gespeichert.');
// Nothing saved, so the box must not show a role that was never taken away or given (card 2E274AA8).
const roleBox = card('Beispielwerkstatt Süd').getByLabel('Verwaltung');
await p.route('**/customers', (route) => route.fulfill({ status: 403, json: { error: 'bestaetigung', text: 'Bitte bestätigen.' } }));
await roleBox.click();
await dialog().getByRole('button', { name: 'Abbrechen' }).click();
await p.getByText('Nicht gespeichert, weil Sie nicht bestätigt haben.').waitFor();
await p.unroute('**/customers');
await p.waitForFunction((e) => !e.disabled, await roleBox.elementHandle());
assert.equal(await roleBox.isChecked(), true, 'the box shows a change that was not saved');
await button('Von allen Geräten abmelden').click();
await images('person-sign-out-question');
await button('Von allen Geräten abmelden', dialog()).click();
await message('Mia Sommer ist auf allen Geräten abgemeldet.');
const history = p.getByRole('region', { name: 'Verlauf' });
await history.getByText('Von allen Geräten abgemeldet').waitFor();
// Each entry says at which customer and what changed.
await history.getByText('Newsletter: Beispielwerkstatt Süd; Rollen: Adresspflege, Verwaltung').waitFor();
assert.equal(await history.getByRole('listitem').count(), 4, 'history not shortened');
await fits('blocked person after changes');
assert.equal(await p.getByText('Ruht: ').count(), 1, 'note per card');
// Since the card "Statistiken" (draft B, card 52DE217A) "Verlauf" starts a second row; the four areas above it still
// have to fit the window.
const noInnerScroll = async (what) => assert.ok(await p.locator('.page-scroll').evaluate((e) => [...e.children].filter((c) => c.getAttribute('aria-label') !== 'Verlauf').every((c) => c.getBoundingClientRect().bottom <= e.getBoundingClientRect().bottom + 1)), `${what}: an area above the history is cut off`);
await noInnerScroll('blocked person with two customers');
// The CI (Linux) sets text wider than a Mac; a long history must still fit.
await useWideFont(p);
await noInnerScroll('blocked person with two customers, wide font');
await p.evaluate(() => { document.adoptedStyleSheets = []; });
await images('person-blocked-edited');
// Older entries are one click away.
await history.getByRole('button', { name: /^Alle \d+ Einträge anzeigen$/ }).click();
assert.ok((await history.getByRole('listitem').count()) > 8, 'older entries missing');
await history.getByText('Beim letzten Newsletter entfernt, Zugang gesperrt').waitFor();
await fits('blocked person with the whole history');
await images('person-history');
await button('Entsperren').click();
await message('Mia Sommer ist entsperrt.');
await fits('person');

// Who manages all customers is granted on the same page, after asking; without a second step it is refused.
await p.getByRole('checkbox', { name: /Verwaltet alle Newsletter/ }).click();
await dialog().getByText('Mia Sommer alle Newsletter verwalten lassen?').waitFor();
await images('person-manages-all-question');
await button('Abbrechen', dialog()).click();
assert.equal(await p.getByRole('checkbox', { name: /Verwaltet alle Newsletter/ }).isChecked(), false, 'right given without confirming');

// One's own page shows everything, the account itself is changed under „Mein Konto“.
await p.goto(`${BASE}/admin/people`);
await person('Clara Chef').click();
await h1('Clara Chef');
await p.getByText('Das ist Ihr eigener Zugang.', { exact: false }).waitFor();
await assertStatus(p, p.getByTestId('person-status'), 'success', 'aktiv');
assert.equal(await p.getByRole('button', { name: /^(Sperren|Name ändern|Von allen Geräten abmelden)$/ }).count(), 0, 'account actions on the own page');
await fits('own page, set up and signed in');
await images('person-own');

// ---------------------------------------------------------------- Recipients, from the list
await p.goto(`${BASE}/admin/recipients`);
await h1('Empfänger');
await p.getByRole('checkbox', { name: 'anna.beispiel@example.test auswählen' }).filter({ visible: true }).check();
await images('recipients-selected');
await openFor(assignButton(), NORTH);
await preview().getByText('Das geht mit').waitFor();
assert.ok(await button('Zuweisen', dialog()).isDisabled(), 'assign enabled without consent');
await dialog().getByLabel(/Die Einwilligung dieser Empfänger/).check();
await images('recipients-preview');
// Something changes after the preview: nothing happens, the new preview shows.
const id = (await get('recipients?suche=anna')).empfaenger[0].id;
// „Without confirmation“ only works for an address its owner has confirmed once.
sql("UPDATE contacts SET confirmed_at = NOW() WHERE email = 'anna.beispiel@example.test'");
await post('tag-assignments', { target: { tag_id: tag }, confirmation: 'none', contacts: [id] });
await button('Zuweisen', dialog()).click();
await dialog().getByText('Inzwischen hat sich etwas geändert.').waitFor();
await images('recipients-changed');
await button('Zuweisen', dialog()).click();
await dialog().getByText('Zugewiesen', { exact: true }).waitFor();
await button('Schließen', dialog()).click();
await p.getByText('1 Empfänger', { exact: true }).waitFor();

// ---------------------------------------------------------------- Loading: placeholders in the shape of the content
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
let release = await hold('/api/assign/targets');
await assignButton().click();
await dialog().getByTestId('platzhalter').waitFor();
await images('loading-customers');
await release();
release = await hold('/api/assign/preview');
await dialog().getByLabel('Ziel-Newsletter').selectOption({ label: NORTH });
await dialog().getByTestId('platzhalter').waitFor();
await images('loading-preview');
await release();
await preview().waitFor();
await close();

// ---------------------------------------------------------------- Every other kind of object has its button
await post('ways', { name: 'Website', tag_id: tag, integration: 'php', confirmation_mail: false });
const draft = (await post('campaigns', { betreff: 'Sommerprogramm', text: 'Hallo' })).id;
for (const [path, title, name] of [
  ['tags', 'Tags', 'tag'],
  ['forms', 'Formulare', 'form'],
  [`drafts/${draft}`, 'Sommerprogramm', 'draft'],
]) {
  await p.goto(`${BASE}/admin/${path}`);
  await h1(title);
  // On a draft it is one of the rarer actions in "⋯" (card BB05585F).
  if (name === 'draft') await p.getByRole('button', { name: 'Mehr', exact: true }).click();
  await assignButton().waitFor();
  if (name === 'tag') await images(`${name}-list`);
  await openFor(assignButton(), NORTH);
  await preview().waitFor();
  await images(`${name}-preview`);
  await close();
}
// Mail servers belong to the whole installation; a newsletter picks one on that page (card 9BF35111), nothing to move.
await p.goto(`${BASE}/admin/mail-servers`);
await h1('Mailserver');
await p.getByRole('button', { name: 'Verbindung testen (Post)' }).waitFor();
assert.equal(await p.getByRole('button', { name: /zuweisen/ }).count(), 0, 'mail server still offers assigning');
await p.goto(`${BASE}/admin/settings/assign`);
await h1('Einstellungen');
await openFor(button('Newsletter zuweisen'), NORTH);
await preview().waitFor();
await images('newsletter-preview');
await close();

// ---------------------------------------------------------------- Website connection, address and send, really assigned
/** Preview, image, assign, image of the success. */
async function assignNow(trigger, name) {
  await openFor(trigger, NORTH);
  await preview().getByText('Das geht mit').waitFor();
  await images(`${name}-preview`);
  await button('Zuweisen', dialog()).click();
  await dialog().getByText('Zugewiesen', { exact: true }).waitFor();
  await images(`${name}-assigned`);
  await button('Schließen', dialog()).click();
  await dialog().waitFor({ state: 'detached' });
}

await p.goto(`${BASE}/admin/domains-and-website`);
await h1('Domains & Website');
await p.getByRole('radio', { name: /Über Ihre Website/ }).check();
await Promise.all([p.waitForEvent('download'), button('Schlüsseldatei erzeugen').click()]);
await p.getByText('Ein Schlüssel ist eingerichtet.').first().waitFor();
await p.goto(`${BASE}/admin/settings/assign`);
await assignNow(button('Website-Anbindung einem anderen Newsletter zuweisen'), 'website-connection');
await p.goto(`${BASE}/admin/domains-and-website`);
await p.getByText('Noch kein Schlüssel eingerichtet.').waitFor();

const HOST = 'post.beispielpraxis.example.test';
sql(`UPDATE mandanten SET link_mode = 'subdomain', link_url = 'https://${HOST}', link_checked_at = NOW(3) WHERE id = 1;
     INSERT INTO customer_hosts (host, mandant_id) VALUES ('${HOST}', 1)`);
await p.goto(`${BASE}/admin/settings/assign`);
await h1('Einstellungen');
await assignNow(button('Adresse in E-Mails zuweisen'), 'address');
await button('Adresse in E-Mails zuweisen').waitFor({ state: 'detached' });
assert.equal((await get('settings')).link_address.mode, 'system', 'address still at the old customer');

const sent = (await post('campaigns', { betreff: 'Frühlingsfest', text: 'Hallo' })).id;
sql(`UPDATE campaigns SET status = 'done', approved_at = NOW(3), finished_at = NOW(3) WHERE id = ${Number(sent)}`);
await p.goto(`${BASE}/admin/campaigns/${sent}`);
await h1('Frühlingsfest');
await p.getByRole('button', { name: 'Mehr', exact: true }).click();
await assignNow(assignButton(), 'campaign');
await h1('Versände');
assert.equal((await ctx.request.get(`${BASE}/admin/api/campaigns/${sent}`)).status(), 404, 'send still at the old customer');

// The button of the report mail opens a new tab, which remembers no newsletter: the link names it.
const north = (await get('session')).mandanten.find((m) => m.name === NORTH).id;
const fromMail = await ctx.newPage();
fromMail.on('pageerror', (e) => errors.push(String(e)));
await fromMail.goto(`${BASE}/admin/campaigns/${sent}?newsletter=${north}`);
await fromMail.locator('h1').filter({ hasText: 'Frühlingsfest' }).waitFor();
assert.equal(new URL(fromMail.url()).search, '', 'the newsletter stays in the address bar');
if (IMAGES) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await fromMail.setViewportSize(viewport);
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(fromMail, mode);
      await foto(fromMail, `${IMAGES}/report-link-${device}-${mode}.png`, { handy: device === 'phone' });
    }
  }
}
await fromMail.close();

// ---------------------------------------------------------------- Loading error of the dialog, and without the right
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
const targets = (url) => url.pathname.endsWith('/api/assign/targets');
await p.route(targets, (route) => route.fulfill({ status: 500, json: {} }));
await assignButton().click();
await button('Erneut versuchen', dialog()).waitFor();
await images('load-error');
await p.unroute(targets);
await button('Erneut versuchen', dialog()).click();
await dialog().getByLabel('Ziel-Newsletter').waitFor();
await close();
const session = (url) => url.pathname.endsWith('/api/session');
await p.route(session, async (route) => {
  const answer = await route.fetch();
  await route.fulfill({ response: answer, json: { ...(await answer.json()), superadmin: false } });
});
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
await button('„Kartenverkauf“ bearbeiten').waitFor();
assert.equal(await p.getByRole('button', { name: /zuweisen/ }).count(), 0, 'button without the right');
await images('without-right');
await p.unroute(session);
const withoutPeople = async (route) => {
  const answer = await route.fetch();
  const body = await answer.json();
  await route.fulfill({ response: answer, json: { ...body, superadmin: false, rechte: body.rechte.filter((r) => r !== 'benutzer.verwalten') } });
};
await p.route(session, withoutPeople);
await p.goto(BASE + address);
await h1('Nicht freigegeben');
await p.getByText('Diese Seite zeigt eine Person. Dafür fehlt Ihnen die Berechtigung. Fragen Sie jemanden, der die Personen dieses Newsletters verwaltet.').waitFor();
await images('person-without-right');
await p.unroute(session);

// The page while it loads, when loading fails, and for someone who does not exist.
const personApi = `/api/people/${address.split('/').pop()}`;
release = await hold(personApi);
await p.goto(BASE + address);
await p.getByTestId('platzhalter').waitFor();
// The placeholder has the shape of the page: its four parts.
assert.deepEqual(await p.getByTestId('platzhalter').locator('h2').allTextContents(), ['Profil', 'Anmeldung und Geräte', 'Statistiken', 'Newsletter und Rollen', 'Verlauf']);
await images('person-loading');
await release();
await p.getByRole('heading', { name: 'Profil' }).waitFor();
const thisPerson = (url) => url.pathname.endsWith(personApi);
await p.route(thisPerson, (route) => route.fulfill({ status: 500, json: {} }));
await p.goto(BASE + address);
await button('Erneut versuchen').waitFor();
// The button says „try again“; the text does not repeat it.
assert.equal(await p.getByText('noch einmal versuchen').count(), 0, 'try again twice');
await images('person-load-error');
await p.unroute(thisPerson);
await button('Erneut versuchen').click();
await p.getByRole('heading', { name: 'Profil' }).waitFor();
await p.goto(`${BASE}/admin/people/person/999999`);
await p.getByText('Diese Person gibt es nicht.').waitFor();
await images('person-missing');

// Removed by the customer's administration (its only customer): the page says the same as its list and history.
await post('users', { name: 'Paul Pflege', email: 'paul.pflege@example.test', roles: ['Adresspflege'] });
await p.route(session, async (route) => {
  const answer = await route.fetch();
  await route.fulfill({ response: answer, json: { ...(await answer.json()), superadmin: false } });
});
const paul = (await get('users')).benutzer.find((b) => b.name === 'Paul Pflege').id;
await p.route((url) => url.pathname.endsWith(`/api/people/${paul}`), async (route) => {
  const answer = await route.fetch();
  const body = await answer.json();
  await route.fulfill({ response: answer, json: { ...body, may: { ...body.may, remove: !body.person.removed } } });
});
await p.goto(`${BASE}/admin/people/person/${paul}`);
await button('Bei Standard entfernen').click();
await button('Entfernen', dialog()).click();
await p.getByText('Paul Pflege ist entfernt und kann sich nicht anmelden. „Entsperren“ gibt den Zugang zurück.').waitFor();
await assertStatus(p, p.getByTestId('person-status'), 'neutral', 'entfernt');
await p.getByText('Grund: „Entfernen“ beim letzten Newsletter (Standard) sperrt den Zugang.', { exact: false }).waitFor();
assert.equal(await p.getByText('Letzter Newsletter entfernt').count(), 0, 'stored reason shown');
assert.equal(await p.getByText('hat keinen Zugang mehr zu').count(), 0, 'success message contradicts the card below');
await p.getByRole('region', { name: 'Rollen' }).or(p.getByRole('region', { name: 'Newsletter und Rollen' })).getByText('Ruht: Paul Pflege kann sich nicht anmelden.', { exact: false }).waitFor();
await p.getByRole('region', { name: 'Verlauf' }).getByText('Beim letzten Newsletter entfernt, Zugang gesperrt').waitFor();
await fits('removed person');
await images('person-removed');
await p.unrouteAll({ behavior: 'wait' });

// The audit log says it in words, at the old and at the new customer.
await p.goto(`${BASE}/admin/audit-log`);
for (const entry of [
  `Versand „Frühlingsfest“; neuer Newsletter: ${NORTH}`,
  `Adresse in E-Mails „post.beispielpraxis.example.test“; neuer Newsletter: ${NORTH}`,
  `Website-Anbindung; neuer Newsletter: ${NORTH}`,
  `Person „Mia Muster“; neuer Newsletter: Beispielwerkstatt Süd`,
]) {
  await p.getByText(entry).first().waitFor();
}
await images('audit-log');
void mail;
void MIA;

// ---------------------------------------------------------------- Phone: two shorter pages (card FF25E07D)
// Assigning tags and forms sits behind „Bearbeiten“, roles are closed and open one by one. Desktop stays as it was.
for (const name of ['Aktionstage', 'Kinderturnen', 'Sommerfest']) await post('tags', { name });
await post('ways', { name: 'Herbstkurs', tag_id: null, integration: 'domain', confirmation_mail: true });
/** The phone page in light and dark. */
async function phoneImages(name) {
  if (!IMAGES) return;
  const open = (await dialog().count()) > 0;
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(p, mode);
    await foto(p, `${IMAGES}/phone-pages-${name}-${mode}.png`, { voll: !open, handy: true });
  }
  await p.emulateMedia({ colorScheme: 'light' });
}
await p.setViewportSize(PHONE);
const rowAssign = p.locator('main').getByRole('button', { name: /zuweisen/ }).filter({ visible: true });
const roleCard = (name) => p.locator('section').filter({ has: p.getByRole('heading', { name, level: 3 }) });
const rolesPage = async () => {
  await p.goto(`${BASE}/admin/people/roles`);
  await p.getByRole('heading', { name: 'Adresspflege', level: 3 }).waitFor();
};
// Images first: they also record the state before the change.
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
await button('„Sommerfest“ bearbeiten').waitFor();
await phoneImages('tags');
await p.goto(`${BASE}/admin/forms`);
await h1('Formulare');
await button('„Herbstkurs“ bearbeiten').waitFor();
await phoneImages('forms');
await rolesPage();
await phoneImages('roles');

for (const [path, title, noun, name] of [['tags', 'Tags', 'Tag', 'Sommerfest'], ['forms', 'Formulare', 'Formular', 'Herbstkurs']]) {
  await p.goto(`${BASE}/admin/${path}`);
  await h1(title);
  await button(`„${name}“ bearbeiten`).waitFor();
  assert.equal(await rowAssign.count(), 0, `${title}: assigning still in every row on the phone`);
  await button(`„${name}“ bearbeiten`).click();
  const assign = dialog().getByRole('button', { name: `${noun} „${name}“ einem anderen Newsletter zuweisen` });
  await assign.waitFor();
  await assign.scrollIntoViewIfNeeded();
  await phoneImages(`${path}-edit`);
  // Escape leaves only the assign window: the edit window stays.
  await assign.click();
  await p.getByTestId('assign-dialog').getByLabel('Ziel-Newsletter').waitFor();
  // Turning the phone (wider than the breakpoint and back) keeps the window.
  await p.setViewportSize({ width: PHONE.height, height: PHONE.width });
  await p.getByTestId('assign-dialog').getByLabel('Ziel-Newsletter').waitFor();
  await p.setViewportSize(PHONE);
  await p.keyboard.press('Escape');
  await p.getByTestId('assign-dialog').waitFor({ state: 'detached' });
  await dialog().getByRole('button', { name: 'Speichern', exact: true }).waitFor();
  // The whole way: preview, assign, both windows close and the object has left this newsletter.
  await assign.click();
  const window = p.getByTestId('assign-dialog');
  await window.getByLabel('Ziel-Newsletter').selectOption({ label: NORTH });
  await preview().getByText('Das geht mit').waitFor();
  await window.getByRole('button', { name: 'Zuweisen', exact: true }).click();
  await window.getByText('Zugewiesen', { exact: true }).waitFor();
  await button('Schließen', window).click();
  await p.getByRole('dialog').first().waitFor({ state: 'detached' });
  await button(`„${name}“ bearbeiten`).waitFor({ state: 'detached' });
  assert.equal(await p.getByRole('dialog').count(), 0, `${title}: a window stayed open`);
}

await rolesPage();
const toggle = (name) => p.getByRole('heading', { name, level: 3 }).getByRole('button');
const care = roleCard('Adresspflege');
const right = care.getByLabel('Empfänger und Übersicht ansehen');
assert.equal(await toggle('Adresspflege').getAttribute('aria-expanded', { timeout: 5000 }), 'false');
assert.equal(await p.locator('main').getByRole('checkbox').filter({ visible: true }).count(), 0, 'rights open on the phone');
await care.getByRole('button', { name: 'Name und Beschreibung der Rolle Adresspflege ändern' }).waitFor();
await toggle('Adresspflege').click();
assert.equal(await toggle('Adresspflege').getAttribute('aria-expanded'), 'true');
await right.waitFor();
assert.equal(await roleCard('Verwaltung').getByRole('checkbox').filter({ visible: true }).count(), 0, 'another role opened too');
await care.getByRole('button', { name: 'Rechte speichern' }).waitFor();
await phoneImages('roles-open');
// Closing keeps an unsaved choice and says so.
const before = await right.isChecked();
await right.click();
await toggle('Adresspflege').click();
await care.getByText('Änderungen noch nicht gespeichert.').waitFor();
await toggle('Adresspflege').click();
assert.equal(await right.isChecked(), !before, 'unsaved choice lost on closing');
await right.click();
// A new role opens right away: its rights are the next step.
await button('Rolle anlegen').click();
await dialog().getByLabel('Name').fill('Aushilfen');
await button('Anlegen', dialog()).click();
await roleCard('Aushilfen').getByRole('button', { name: 'Rechte speichern' }).waitFor();
// Desktop: the row buttons and the open roles as before.
await p.setViewportSize(DESKTOP);
await roleCard('Verwaltung').getByRole('checkbox').first().waitFor();
assert.equal(await toggle('Verwaltung').count(), 0, 'roles can be closed on the desktop');
await p.goto(`${BASE}/admin/tags`);
await h1('Tags');
await rowAssign.first().waitFor();
await button('„Kartenverkauf“ bearbeiten').click();
await dialog().getByRole('button', { name: 'Speichern', exact: true }).waitFor();
assert.equal(await dialog().getByRole('button', { name: /zuweisen/ }).count(), 0, 'second way to assign on the desktop');

// The whole way in one go (cards A47DE3A2 and C95EBAF9): add a person without an invitation mail, hand over the link,
// then open them by tapping their tile on a phone.
const OLE = 'Ole Beispiel';
const OLE_MAIL = 'ole.beispiel@example.test';
const mailsToOle = async () => ((await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${OLE_MAIL}"`)}`)).json()).messages ?? []).length;
await p.goto(`${BASE}/admin/people`);
await h1('Personen & Rechte');
await button('Person anlegen').click();
await dialog().getByLabel('Name').fill(OLE);
await dialog().getByLabel('E-Mail-Adresse').fill(OLE_MAIL);
if (await button('Anlegen und einladen', dialog()).isDisabled()) await dialog().getByRole('checkbox', { name: /^Adresspflege/ }).check();
await dialog().getByLabel('Per E-Mail schicken').uncheck();
await images('without-mail-form');
await button('Anlegen ohne E-Mail', dialog()).click();
const handOver = p.getByRole('dialog', { name: `${OLE} ist angelegt` });
assert.match(await handOver.getByLabel('Link').inputValue(), /\/admin\/setup\?token=/);
await images('without-mail-link');
await button('Fertig', handOver).click();
await handOver.waitFor({ state: 'detached' });
await person(OLE).waitFor();
await images('without-mail-list');
const phone = await browser.newContext({
  locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: PHONE, isMobile: true, hasTouch: true, storageState: await ctx.storageState(),
});
const pp = await phone.newPage();
pp.on('pageerror', (e) => errors.push(String(e)));
await pp.goto(`${BASE}/admin/people`);
// Tap the lower right corner of the tile, far from the name.
const oleTile = pp.locator('main li').filter({ hasText: OLE_MAIL });
await oleTile.scrollIntoViewIfNeeded();
const tileBox = await oleTile.boundingBox();
await pp.touchscreen.tap(tileBox.x + tileBox.width - 12, tileBox.y + tileBox.height - 12);
await pp.locator('h1').filter({ hasText: OLE }).waitFor();
assert.match(new URL(pp.url()).pathname, /^\/admin\/people\/person\/\d+$/);
await phone.close();
await p.goto(`${BASE}${new URL(pp.url()).pathname}`);
await h1(OLE);
await button('Link zum Weitergeben anzeigen').waitFor();
await images('without-mail-person');
assert.equal(await mailsToOle(), 0, 'a mail went out without the invitation');

assert.deepEqual(errors, [], `console errors: ${errors.join(' | ')}`);
await browser.close();
console.log('Assign: green.');
