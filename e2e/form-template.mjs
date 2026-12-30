// Browser E2E: editing the HTML of the sign-up forms in the administration (card 656D40E8). Template of the newsletter
// and own HTML of a form: draft saves by itself, preview with the look of the website in three states on phone and
// desktop, mistakes block publishing, publish, versions and restore, conflict, load failure, and a person who may only
// look. A website with the code pasted once shows every published change without being touched again. Started by scripts/e2e.sh (own instance with NEWSLETTER_LINK_CHECK_LOCAL=on, so the look can be read from a
// stand-in website on localhost; sets BASE, ADMIN_LINK, MEMBER_LINK). With FORM_TEMPLATE_IMAGES=<dir> it also writes
// the images (phone, tablet and desktop, light and dark). Addresses only under example.test.
import { chromium, firefox, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { createServer } from 'node:http';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi, warte } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MEMBER_LINK, NEWSLETTER_BIN, MCP_DATABASE_URL, MCP_KEY, FORM_TEMPLATE_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && MEMBER_LINK && NEWSLETTER_BIN && MCP_DATABASE_URL && MCP_KEY, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const TABLET = { width: 820, height: 1180 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

/** One tool call of the assistant (`newsletter mcp` on the same database as the running program). */
function assistant(name, args) {
  const call = (id, method, params) => JSON.stringify({ jsonrpc: '2.0', ...(id && { id }), method, params });
  const out = execFileSync(NEWSLETTER_BIN, ['mcp'], {
    encoding: 'utf8',
    env: { PATH: process.env.PATH, DATABASE_URL: MCP_DATABASE_URL, NEWSLETTER_ENCRYPTION_KEY: MCP_KEY,
      NEWSLETTER_MAILSERVER_INTERN: 'an', NEWSLETTER_PUBLIC_URL: BASE },
    input: [call(1, 'initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'e2e', version: '1' } }),
      call(0, 'notifications/initialized', {}), call(2, 'tools/call', { name, arguments: args })].join('\n') + '\n',
  });
  const answer = out.trim().split('\n').map((l) => JSON.parse(l)).find((a) => a.id === 2).result;
  assert.ok(!answer.isError, answer.content[0].text);
  return answer;
}

// ---------------------------------------------------------------- A stand-in website whose look the preview takes
let siteCode = ''; // pasted once from the administration, never touched again
const site = createServer((req, res) => {
  const { pathname } = new URL(req.url, 'http://localhost');
  if (pathname === '/style.css') {
    res.writeHead(200, { 'content-type': 'text/css' }).end(`body{font:16px/1.5 Arial,sans-serif;color:#1f2937;margin:24px}
.nl-heading{font-size:22px;margin:0 0 12px;color:#0054a3}.nl-email{display:block;box-sizing:border-box;width:100%;max-width:420px;padding:10px;border:1px solid #9ca3af;border-radius:6px;font:inherit}
.nl-consent{display:block;margin:12px 0}.nl-submit{background:#0054a3;color:#fff;border:0;border-radius:6px;padding:10px 18px;font:inherit}.nl-status{margin:12px 0}.nl-note{color:#4b5563}`);
    return;
  }
  if (pathname === '/start') {
    res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(
      `<!doctype html><html lang="de"><meta name="viewport" content="width=device-width"><title>Beispielpraxis</title><link rel="stylesheet" href="/style.css"><h1>Beispielpraxis am Markt</h1><p>Willkommen auf unserer Website.</p>${siteCode}<footer><p>Musterstraße 12, 12345 Musterstadt</p></footer>`,
    );
    return;
  }
  if (pathname !== '/newsletter') return void res.writeHead(404).end();
  res.writeHead(200, { 'content-type': 'text/html; charset=utf-8' }).end(
    '<!doctype html><title>Beispielpraxis</title><link rel="stylesheet" href="/style.css"><link rel="stylesheet" href="/fehlt.css"><main><h1>Beispielpraxis</h1></main>',
  );
});
await new Promise((done) => site.listen(0, 'localhost', done));
const PAGE = `http://localhost:${site.address().port}/newsletter`;

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
let tolerate = false; // while a refusal or a failure is provoked on purpose
async function page(options = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP, ...options });
  const p = await ctx.newPage();
  p.on('console', (m) => m.type() === 'error' && !tolerate && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}

const chef = await page();
await passkeyEinrichten(chef, ADMIN_LINK);
await chef.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await chef.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post, get } = await verwaltungsApi(chef.context(), BASE);

/** The registered websites of the newsletter. */
const websites = (form_hosts) =>
  post('signup-protection', { enabled: form_hosts.length > 0, system: true, domain: false, forms: true, form_hosts });

/** The state on three devices, light and dark, only when images are wanted; a phone gets its own emulated page width. */
async function images(name, p, { preview = false } = {}) {
  const overflow = () => p.evaluate(() => {
    const d = document.querySelector('[role=dialog]');
    return document.documentElement.scrollWidth > window.innerWidth || (!!d && d.scrollWidth > d.clientWidth + 1);
  });
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    // On a phone the preview has a tab of its own.
    if (preview && device === 'phone') await button(p, 'Vorschau').click();
    await p.waitForTimeout(250);
    assert.ok(!(await overflow()), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    const open = (await p.getByRole('dialog').count()) > 0;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  if (preview) await button(p, 'HTML').click();
  await p.setViewportSize(DESKTOP);
}

const dialog = (p) => p.getByTestId('form-template');
const source = (p) => p.getByLabel('Ihr HTML');
const preview = (p) => p.frameLocator('iframe[title="Vorschau des Formulars"]');
const button = (p, name) => p.getByRole('button', { name, exact: true });
// The corner cross is a „Schließen“ too.
const close = (p) => dialog(p).locator('[data-slot=dialog-footer]').getByRole('button', { name: 'Schließen', exact: true });
const saved = (p) => p.getByTestId('form-template-saving').getByText('Entwurf automatisch gespeichert.').waitFor();
const closed = (p) => dialog(p).waitFor({ state: 'detached' });
// Bounded by the clock: a locator inside `check` waits 30 s on its own for an element that is gone.
const until = async (check, what) => {
  for (const end = Date.now() + 10000; Date.now() < end; ) {
    // Each new preview replaces the frame; one that goes while it is being read is not the answer yet.
    if (await Promise.resolve(check()).catch((e) => /Frame was detached/.test(e.message) ? false : Promise.reject(e))) return;
    await warte(100);
  }
  assert.fail(what);
};
const template = (target) => get(`form-templates/${target}`);

// ---------------------------------------------------------------- The address of the website is suggested
const address = (p) => p.getByLabel('Aussehen Ihrer Website: Adresse der Seite');
const lookHint = (p) => p.getByTestId('form-look-status').textContent();
// The hint names the next step: typing an address while the field is empty, loading it once it stands there.
const ENTER = /Tragen Sie die Adresse einer Ihrer erlaubten Seiten ein/;
const LOAD = /Laden Sie es mit „Aussehen laden“/;
const suggestions = (p) => address(p).evaluate((e) => [...(e.list?.options ?? [])].map((o) => o.value));
const NEUTRAL = 'https://www.ihre-praxis.de/';
const WEBSITE_CASES = [
  { name: 'none', hosts: [], value: '', placeholder: NEUTRAL },
  { name: 'one', hosts: ['www.example.test'], value: 'https://www.example.test/', placeholder: NEUTRAL },
  { name: 'several', hosts: ['www.example.test', 'shop.example.test'], value: '', placeholder: 'Wählen oder eintippen' },
];
/** The field with no, one and several registered websites; typing stays free and nothing loads by itself. */
async function addressField(p, engine) {
  const loads = [];
  const count = (r) => r.url().endsWith('/form-look') && loads.push(r.url());
  p.on('request', count);
  for (const c of WEBSITE_CASES) {
    const what = `${engine}, ${c.name} website(s)`;
    await websites(c.hosts);
    await p.goto(`${BASE}/admin/forms`);
    await button(p, 'Vorlage bearbeiten').click();
    await source(p).waitFor({ state: 'attached' });
    // On a phone the field sits on the tab „Vorschau“.
    if (p.viewportSize().width < 768) await button(p, 'Vorschau').click();
    await address(p).waitFor();
    assert.equal(await address(p).inputValue(), c.value, what);
    assert.deepEqual(await suggestions(p), c.hosts.map((h) => `https://${h}/`), what);
    assert.equal(await address(p).getAttribute('placeholder'), c.placeholder, what);
    assert.equal(await button(p, 'Aussehen laden').isDisabled(), c.value === '', what);
    assert.match(await lookHint(p), c.value ? LOAD : ENTER, what);
    await address(p).fill('https://www.example.test/newsletter');
    assert.match(await lookHint(p), LOAD, `${what}: typed`);
    assert.equal(await address(p).inputValue(), 'https://www.example.test/newsletter', `${what}: a page below stays`);
    await address(p).fill(c.value);
    if (engine === 'chromium') await images(`address-${c.name}`, p, { preview: true });
    await close(p).click();
    await closed(p);
  }
  p.off('request', count);
  assert.deepEqual(loads, [], `${engine}: nothing loads by itself`);
}
await addressField(chef, 'chromium');
const signedIn = await chef.context().storageState();
for (const [engine, type, options] of [
  ['firefox', firefox, {}],
  ['webkit', webkit, {}],
  ['webkit-phone', webkit, { viewport: PHONE, hasTouch: true, isMobile: true, deviceScaleFactor: 3 }],
]) {
  const other = await type.launch();
  const ctx = await other.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP, storageState: signedIn, ...options });
  const p = await ctx.newPage();
  p.on('pageerror', (e) => errors.push(`${engine}: ${e}`));
  await addressField(p, engine);
  await other.close();
}
await websites(['localhost']);

// ---------------------------------------------------------------- No form yet: the template is there already
await chef.goto(`${BASE}/admin/forms`);
await chef.getByText('Noch keine Formulare.').waitFor();
await chef.getByTestId('form-template-card').waitFor();
await images('list-empty', chef);
await button(chef, 'Vorlage bearbeiten').click();
await source(chef).waitFor();
assert.match(await source(chef).inputValue(), /\{\{consent_text\}\}/, 'the shipped template is there');
await preview(chef).locator('input[type=email]').waitFor();
assert.equal(await button(chef, 'Veröffentlichen').isDisabled(), true, 'nothing to publish yet');
await close(chef).click();
await closed(chef);

// ---------------------------------------------------------------- Forms: new ones take the system's fields
await button(chef, 'Neues Formular').first().click();
let form = chef.getByRole('dialog');
await form.getByLabel('Name', { exact: true }).fill('Startseite');
await form.getByRole('radio', { name: /^Felder aus dem Newslettersystem/ }).waitFor();
assert.equal(await form.getByRole('radio', { name: /^Felder aus dem Newslettersystem/ }).isChecked(), true);
await form.getByLabel('Überschrift').fill('Neues aus der Praxis');
await form.getByLabel('Knopftext').fill('Jetzt eintragen');
await form.getByLabel('Datenschutz-Adresse').fill('https://www.example.test/datenschutz');
await images('form-new', chef);
await form.getByRole('button', { name: 'Anlegen', exact: true }).click();
await form.getByLabel('Code für die Website').waitFor();
siteCode = await form.getByLabel('Code für die Website').inputValue();
assert.match(siteCode, /data-newsletter-form=/);
await images('form-code', chef);
await chef.keyboard.press('Escape');
await form.waitFor({ state: 'detached' });
assistant('tag_speichern', { name: 'Veranstaltungen' });
assistant('optin_way_save', { name: 'Seitenleiste', tag: 'Veranstaltungen', integration: 'domain', publish: true, field_source: 'website' });
await chef.reload();
const row = (name) => chef.getByRole('listitem').filter({ hasText: name });
await row('Startseite').getByTestId('form-html-state').getByText('Nutzt die Vorlage · Neuer Code noch nicht auf der Website').waitFor();
await row('Seitenleiste').getByTestId('form-html-state').getByText('Felder auf der Website').waitFor();
await images('list', chef);
const ways = await get('ways');
const id = (name) => ways.find((w) => w.name === name).id;
const start = id('Startseite');
assert.equal(ways.find((w) => w.id === start).field_source, 'system');
assert.equal(ways.find((w) => w.id === start).heading, 'Neues aus der Praxis');

// The hint about the old code shows when an existing form is switched.
await button(chef, '„Seitenleiste“ bearbeiten').click();
form = chef.getByRole('dialog');
assert.equal(await form.getByRole('radio', { name: /^Felder auf der Website/ }).isChecked(), true, 'as it was');
await form.getByRole('radio', { name: /^Felder aus dem Newslettersystem/ }).check();
await form.getByText('Ist der alte Code noch auf Ihrer Website', { exact: false }).waitFor();
await images('form-switch', chef);
await chef.keyboard.press('Escape');
await form.waitFor({ state: 'detached' });

// ---------------------------------------------------------------- The website with the code pasted once
const visitor = await page();
/** Pictures of the website itself, which has one look only. */
const websiteImages = async (name) => {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    if (!IMAGES) return;
    await visitor.setViewportSize(viewport);
    await visitor.screenshot({ path: `${IMAGES}/${name}-${device}.png` });
  }
};
/** A visitor opens the website anew. */
const visit = async () => {
  await visitor.goto(PAGE.replace('/newsletter', '/start'));
  await visitor.locator('.nl-submit').waitFor();
};
await visit();
await visitor.getByText('Neues aus der Praxis').waitFor();
assert.equal(await visitor.getByText('Höchstens einmal im Monat.').count(), 0);
await websiteImages('website-before');
await chef.reload();
await row('Startseite').getByTestId('form-html-state').getByText('Nutzt die Vorlage · Neuer Code eingebaut').waitFor();

// ---------------------------------------------------------------- Loading fails, and works on the second try
tolerate = true;
await chef.route('**/admin/api/form-templates/newsletter', (r) => r.fulfill({ status: 500, contentType: 'application/json', body: '{}' }));
await button(chef, 'Vorlage bearbeiten').click();
await dialog(chef).getByText('Die Vorlage konnte nicht geladen werden.', { exact: false }).waitFor();
await images('load-failed', chef);
await chef.unroute('**/admin/api/form-templates/newsletter');
tolerate = false;
await dialog(chef).getByRole('button', { name: 'Erneut versuchen' }).click();
await source(chef).waitFor();

// ---------------------------------------------------------------- Autosave, preview and its three states
await dialog(chef).locator('[data-slot=dialog-description]').getByText('Seitenleiste', { exact: false }).waitFor(); // what publishing means
const original = await source(chef).inputValue();
const changed = `${original}\n<p class="nl-note">Höchstens einmal im Monat.</p>`;
await source(chef).fill(changed);
await preview(chef).getByText('Höchstens einmal im Monat.').waitFor();
await saved(chef);
let state = await template('newsletter');
assert.equal(state.has_draft, true);
assert.equal(state.html.trim(), changed.trim());
assert.equal(state.published, false, 'the websites still have what they had');
await preview(chef).getByText('Neues aus der Praxis').waitFor(); // the form chosen for the preview
await preview(chef).locator('.nl-submit').getByText('Jetzt eintragen').waitFor();

const frame = chef.locator('iframe[title="Vorschau des Formulars"]');
const width = async () => Math.round((await frame.boundingBox()).width);
await button(chef, 'Handy').click();
await until(async () => (await width()) <= 390, 'phone width');
const narrow = await width();
await button(chef, 'Rechner').click();
await until(async () => (await width()) > narrow, 'desktop width is wider');
assert.equal(await button(chef, 'Rechner').getAttribute('aria-pressed'), 'true');
const before = await preview(chef).locator('.nl-status').textContent();
await images('template-empty', chef, { preview: true });
await button(chef, 'Fehler').click();
await until(async () => (await preview(chef).locator('.nl-status').textContent()) !== before, 'error state has a message');
const failure = await preview(chef).locator('.nl-status').textContent();
await images('template-error', chef, { preview: true });
await button(chef, 'Gesendet').click();
await until(async () => {
  const text = await preview(chef).locator('.nl-status').textContent();
  return !!text && text !== failure;
}, 'sent state has its line');
await images('template-sent', chef, { preview: true });
await button(chef, 'Leer').click();

// A preview that does not come says so and can be asked again.
tolerate = true;
await chef.route('**/preview', (r) => r.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Die Vorschau lässt sich gerade nicht laden."}' }));
await button(chef, 'Fehler').click();
await dialog(chef).getByText('Die Vorschau lässt sich gerade nicht laden.').waitFor();
await images('preview-failed', chef, { preview: true });
await chef.unroute('**/preview');
tolerate = false;
await dialog(chef).getByRole('button', { name: 'Erneut versuchen' }).click();
await dialog(chef).getByText('Die Vorschau lässt sich gerade nicht laden.').waitFor({ state: 'detached' });
await button(chef, 'Leer').click();

// The connection was away and comes back: the message at the preview goes by itself.
tolerate = true;
await chef.route('**/admin/api/form-templates/**', (r) => r.abort());
await source(chef).fill(`${changed}\n`);
const previewAlert = dialog(chef).getByRole('group', { name: 'Vorschau' }).getByRole('alert');
await previewAlert.waitFor();
await chef.unroute('**/admin/api/form-templates/**');
await previewAlert.waitFor({ state: 'detached', timeout: 60000 });
await saved(chef);
tolerate = false;

// ---------------------------------------------------------------- The look of the website
await chef.getByTestId('form-look-status').getByText('Ohne das Aussehen Ihrer Website.', { exact: false }).waitFor();
tolerate = true;
await chef.getByLabel('Aussehen Ihrer Website: Adresse der Seite').fill('https://fremd.example.test/');
await button(chef, 'Aussehen laden').click();
await chef.getByTestId('form-look-error').getByText('fremd.example.test ist für diesen Newsletter nicht eingetragen.', { exact: false }).waitFor();
await chef.getByTestId('form-look-error').getByText('Die Vorschau zeigt das Formular ohne Gestaltung', { exact: false }).waitFor();
assert.match(await dialog(chef).getByRole('link', { name: '„Schutz vor Bots“ öffnen' }).getAttribute('href'), /\/bot-protection$/, 'the way to the allowed websites');
await images('look-refused', chef, { preview: true });
tolerate = false;
await chef.getByLabel('Aussehen Ihrer Website: Adresse der Seite').fill(PAGE);
await button(chef, 'Aussehen laden').click();
await chef.getByTestId('form-look-status').getByText('Gestaltet mit dem CSS von localhost.', { exact: false }).waitFor();
await chef.getByTestId('form-look-status').getByText('fehlt.css', { exact: false }).waitFor();
const color = () => preview(chef).locator('.nl-submit').evaluate((e) => getComputedStyle(e).backgroundColor);
await until(async () => (await color()) === 'rgb(0, 84, 163)', 'the button takes the colour of the website');
await images('template-with-look', chef, { preview: true });
// The address the look was read from stays in the field, however many websites are registered.
await saved(chef);
await close(chef).click();
await closed(chef);
await websites(['localhost', 'www.example.test']);
await button(chef, 'Vorlage bearbeiten').click();
await source(chef).waitFor();
assert.equal(await address(chef).inputValue(), PAGE);
assert.deepEqual(await suggestions(chef), ['https://localhost/', 'https://www.example.test/']);
await websites(['localhost']);

// ---------------------------------------------------------------- A mistake blocks publishing
tolerate = true;
await source(chef).fill(`${changed}\n<script>alert(1)</script>`);
await chef.getByTestId('form-template-problems').getByText('Nicht veröffentlichbar:', { exact: false }).waitFor();
assert.match(await chef.getByTestId('form-template-problems').textContent(), /Zeile \d+/);
assert.equal(await source(chef).getAttribute('aria-invalid'), 'true');
assert.equal(await button(chef, 'Veröffentlichen').isDisabled(), true);
await images('template-mistake', chef);
// The buttons stay at the lower edge of the dialog, also in a low window with more text than fits.
await chef.setViewportSize({ width: 1280, height: 560 });
const sizes = () => dialog(chef).evaluate((d) => {
  const [box, buttons] = [d, d.querySelector('[data-slot=dialog-footer]')].map((e) => e.getBoundingClientRect());
  return { window: innerHeight, dialog: box.bottom, footer: buttons.bottom, seen: d.clientHeight, all: d.scrollHeight,
    background: getComputedStyle(d.querySelector('[data-slot=dialog-footer]')).backgroundColor };
});
let size;
await until(async () => (size = await sizes()).window === 560 && size.all > size.seen + 40, 'the low window needs scrolling')
  .catch((e) => { throw new Error(`${e.message}: ${JSON.stringify(size)}`); });
assert.ok(Math.abs(size.dialog - size.footer) <= 1, `the buttons are not at the lower edge: ${JSON.stringify(size)}`);
assert.doesNotMatch(size.background, /transparent|rgba|\//, 'nothing shines through behind the buttons');
if (IMAGES) await chef.screenshot({ path: `${IMAGES}/low-window.png` });
await chef.setViewportSize(DESKTOP);
tolerate = false;
await source(chef).fill(changed);
await chef.getByTestId('form-template-problems').waitFor({ state: 'detached' });
await saved(chef);

// ---------------------------------------------------------------- Publish
await button(chef, 'Veröffentlichen').click();
const prompt = chef.getByTestId('form-template-prompt');
await prompt.getByText('Jetzt veröffentlichen?').waitFor();
assert.equal(await close(chef).count(), 0, 'the question hides the other buttons');
await images('publish-question', chef);
await button(chef, 'Abbrechen').click();
assert.equal((await template('newsletter')).published, false);
await button(chef, 'Veröffentlichen').click();
await button(chef, 'Jetzt veröffentlichen').click();
await dialog(chef).getByText('Veröffentlicht.', { exact: true }).waitFor();
state = await template('newsletter');
assert.equal(state.published, true);
assert.equal(state.has_draft, false);
assert.match(state.html, /Höchstens einmal im Monat/);
assert.equal(await dialog(chef).getByText('gilt er erst nach', { exact: false }).count(), 0, 'nothing waits any more');
await images('published', chef);
const live = button(chef, 'Auf der echten Seite ansehen');
await live.click();
await prompt.getByText('Es gibt keinen Entwurf.', { exact: false }).waitFor();
await button(chef, 'Zurück').click();
// The website shows it, and signing up works there.
await visit();
await visitor.getByText('Höchstens einmal im Monat.').waitFor();
await websiteImages('website-after');
await visitor.locator('.nl-email').fill('leser@example.test');
await visitor.locator('.nl-consent input').check();
await visitor.locator('.nl-submit').click();
await until(() => /leser@example\.test/.test(assistant('contacts', { search: 'leser@example.test' }).content[0].text), 'the signup from the website arrives');
await visitor.waitForFunction(() => document.querySelector('.nl-email')?.value === '' || !document.querySelector('.nl-email'));
assert.equal(await visitor.locator('.nl-status[role=alert]').count(), 0, await visitor.locator('.nl-status').textContent());
await websiteImages('website-signed-up');

// ---------------------------------------------------------------- The draft on the real page, by a link
const chosen = dialog(chef).getByRole('combobox', { name: /^Formular/ });
const START = PAGE.replace('/newsletter', '/start');
await source(chef).fill(`${changed}\n<p class="nl-note">Erst einmal nur zum Ansehen.</p>`);
await live.click();
// The page of the look is offered first; the form stands on another one.
const linkField = chef.getByLabel('Link zur Vorschau auf Ihrer Seite');
await linkField.waitFor();
assert.ok((await linkField.inputValue()).startsWith(`${PAGE}?nl-preview=`));
// What a button opens stands at the top of the dialog, and nothing above it has scrolled away.
const atTop = async (what) => assert.deepEqual(await dialog(chef).evaluate((d) => ({
  scrolled: d.scrollTop, focus: d.querySelector('[data-testid=form-template-prompt]').contains(document.activeElement),
})), { scrolled: 0, focus: true }, what);
await atTop('the link at once');
await button(chef, 'Andere Seite').click();
const liveAddress = chef.getByLabel('Adresse der Seite, auf der „Startseite“ steht');
tolerate = true;
await liveAddress.fill('https://fremd.example.test/');
await button(chef, 'Link erstellen').click();
await prompt.getByRole('alert').getByText('fremd.example.test ist für diesen Newsletter nicht eingetragen.', { exact: false }).waitFor();
tolerate = false;
await atTop('the refused address');
await images('live-address', chef);
await liveAddress.fill(START);
await button(chef, 'Link erstellen').click();
await linkField.waitFor();
await atTop('the link after another address');
const link = await linkField.inputValue();
assert.match(link, /\/start\?nl-preview=[\w-]{43}$/);
await prompt.getByText('Der Link zeigt den Entwurf nur dem, der ihn öffnet, und gilt 1 Stunde.', { exact: false }).waitFor();
await images('live-link', chef);
const opened = chef.context().waitForEvent('page');
await prompt.getByRole('link', { name: 'Seite öffnen' }).click();
const seen = await opened;
const banner = (p) => p.locator('body > [role=status]').first();
await seen.getByText('Erst einmal nur zum Ansehen.').waitFor();
assert.match(await banner(seen).textContent(), /^Entwurf: nur Sie sehen diese Fassung, bis (heute|morgen) \d\d:\d\d Uhr\. Besucher sehen die veröffentlichte\.$/);
assert.equal(await seen.evaluate(() => window.opener), null, 'the website gets no hold on the administration');
await seen.close();
await visit();
assert.equal(await visitor.getByText('Erst einmal nur zum Ansehen.').count(), 0, 'visitors keep what is published');
assert.equal(await banner(visitor).count(), 0);

// Whoever has the link, without an account; the draft sends nothing, a copy of the form neither.
const guest = await page();
const sent = [];
guest.on('request', (r) => r.method() === 'POST' && sent.push(r.url()));
await guest.goto(link);
await guest.getByText('Erst einmal nur zum Ansehen.').waitFor();
await guest.locator('.nl-submit').click();
await guest.locator('.nl-status[role=alert]').getByText('Bitte geben Sie Ihre E-Mail-Adresse ein.').waitFor();
await guest.locator('.nl-email').fill('vorschau@example.test');
await guest.locator('.nl-consent input').check();
await guest.locator('.nl-submit').click();
await guest.locator('.nl-status').getByText('Das ist eine Vorschau: Es wurde nichts verschickt und niemand eingetragen.').waitFor();
await guest.evaluate(() => document.body.append(document.querySelector('form.nl-form').cloneNode(true)));
await guest.locator('.nl-email').nth(1).fill('vorschau@example.test');
await guest.locator('.nl-submit').nth(1).click();
await warte(500);
assert.deepEqual(sent, []);
assert.equal(guest.url(), link, 'nothing of the form lands in the address');
assert.match(assistant('contacts', { search: 'vorschau@example.test' }).content[0].text, /^0 Treffer/);
/** Pictures of the page a link leads to; the website has one look only. */
const guestImages = async (name) => {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await guest.setViewportSize(viewport);
    assert.ok(await guest.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (IMAGES) await guest.screenshot({ path: `${IMAGES}/${name}-${device}.png` });
  }
  await guest.setViewportSize(DESKTOP);
};
await guest.goto(link);
await guest.getByText('Erst einmal nur zum Ansehen.').waitFor();
await guestImages('website-draft');
// Another form on the page that the link does not reach is a real one, and the line says so.
await guest.evaluate(() => {
  const real = document.querySelector('form.nl-form').cloneNode(true);
  delete real.dataset.nlPreview;
  real.action = `${new URL(document.querySelector('script[src$="/embed/v1.js"]').src).origin}/api/ways/other`;
  document.body.append(real);
});
await banner(guest).getByText('Ein weiteres Formular auf dieser Seite ist echt: Anmeldungen dort gelten.', { exact: false }).waitFor();
await guest.goto(link.slice(0, -6));
await banner(guest).getByText('Dieser Vorschau-Link gilt nicht mehr.', { exact: false }).waitFor();
assert.equal(await guest.getByText('Erst einmal nur zum Ansehen.').count(), 0);
await guest.locator('.nl-submit').waitFor();
await guestImages('website-expired');

// Forms that cannot show it say why, also when another one is chosen while the panel is open.
await chosen.selectOption('Seitenleiste');
await prompt.getByText('„Seitenleiste“ geht erst mit dem neuen Code.', { exact: false }).waitFor();
await prompt.getByText('„Wo steht das Formular?“', { exact: false }).waitFor();
await chosen.selectOption('Startseite');
await linkField.waitFor();
assert.ok((await linkField.inputValue()).startsWith(`${START}?nl-preview=`), 'the page is remembered');
await button(chef, 'Zurück').click();
assistant('optin_way_save', { name: 'Fußzeile', tag: 'Veranstaltungen', integration: 'domain', publish: true, field_source: 'system' });
await close(chef).click();
await closed(chef);
await chef.reload();
await button(chef, 'Vorlage bearbeiten').click();
await chosen.selectOption('Fußzeile');
await live.click();
await prompt.getByText('„Fußzeile“ geht erst mit dem neuen Code.', { exact: false }).waitFor();
await images('live-old-code', chef);
await button(chef, 'Code anzeigen').click();
await closed(chef);
await chef.getByRole('dialog').getByRole('heading', { name: 'Code für „Fußzeile“' }).waitFor();
assert.match(await chef.getByLabel('Code für die Website').inputValue(), /data-newsletter-form=/);
await chef.keyboard.press('Escape');
await chef.getByRole('dialog').waitFor({ state: 'detached' });

// The code with the fields on the website: short, the identifier only in `action`.
await button(chef, 'Code für „Seitenleiste“ anzeigen').click();
const fixed = await chef.getByLabel('Code für die Website').inputValue();
assert.equal(fixed.split(ways.find((w) => w.name === 'Seitenleiste').public_id).length, 2);
await chef.getByRole('dialog').getByText('Nach jeder Änderung bitte neu einfügen.', { exact: false }).waitFor();
await chef.getByRole('dialog').getByText('Bereits eingebaute alte Codes funktionieren weiter.', { exact: false }).waitFor();
await images('form-code-website', chef);
await chef.keyboard.press('Escape');
await chef.getByRole('dialog').waitFor({ state: 'detached' });
await button(chef, 'Vorlage bearbeiten').click();
await button(chef, 'Entwurf verwerfen').click();
await prompt.getByRole('button', { name: 'Entwurf verwerfen' }).click();
await dialog(chef).getByText('Entwurf verworfen.').waitFor();
await guest.goto(link);
await banner(guest).getByText('Es gibt keinen Entwurf mehr. Sie sehen die veröffentlichte Fassung.').waitFor();
await guest.context().close();

// ---------------------------------------------------------------- Versions and restore
await button(chef, 'Vorherige Version').click();
await prompt.getByText('Mitgelieferte Vorlage').waitFor();
await images('versions', chef);
await prompt.getByRole('button', { name: 'Als Entwurf wiederherstellen' }).first().click();
await dialog(chef).getByText('Als Entwurf wiederhergestellt.', { exact: false }).waitFor();
assert.equal((await source(chef).inputValue()).trim(), original.trim());
state = await template('newsletter');
assert.equal(state.has_draft, true);
assert.ok(state.versions.length, 'the earlier version stays');
await preview(chef).getByText('Höchstens einmal im Monat.').waitFor({ state: 'detached' });
await button(chef, 'Entwurf verwerfen').click();
await images('discard-question', chef);
await prompt.getByRole('button', { name: 'Entwurf verwerfen' }).click();
await dialog(chef).getByText('Entwurf verworfen.').waitFor();
assert.match(await source(chef).inputValue(), /Höchstens einmal im Monat/);

// ---------------------------------------------------------------- Someone else was faster: the typed text stays
// Also when it turns out while the question about the draft is open: nothing stale on screen, no publishing.
state = await template('newsletter');
await post('form-templates/newsletter', { html: `${state.html}\n<p>Dazwischen.</p>`, revision: state.revision });
const between = `${state.html}\n<p>Noch getippt.</p>`;
tolerate = true;
await source(chef).fill(between);
await button(chef, 'Entwurf verwerfen').click();
await prompt.getByRole('button', { name: 'Entwurf verwerfen' }).click();
await button(chef, 'Neuen Stand laden').waitFor();
assert.equal(await source(chef).inputValue(), between);
tolerate = false;
await button(chef, 'Neuen Stand laden').click();
await until(async () => /Dazwischen/.test(await source(chef).inputValue()), 'the state in between is loaded');
state = await template('newsletter');
await post('form-templates/newsletter', { html: `${state.html}\n<p>Von anderer Stelle.</p>`, revision: state.revision });
const mine = `${state.html}\n<p>Meine Fassung.</p>`;
tolerate = true;
await source(chef).fill(mine);
await dialog(chef).getByRole('button', { name: 'Neuen Stand laden' }).waitFor();
assert.equal(await source(chef).inputValue(), mine);
assert.equal(await button(chef, 'Veröffentlichen').isDisabled(), true);
await images('conflict', chef);
tolerate = false;
await dialog(chef).getByRole('button', { name: 'Neuen Stand laden' }).click();
await until(async () => /Von anderer Stelle/.test(await source(chef).inputValue()), 'the new state is loaded');

// The answer to a save already holds the text of somebody else: no publishing of what is not on screen.
await chef.route('**/admin/api/form-templates/newsletter', async (r) => {
  if (r.request().method() !== 'POST') return r.fallback();
  const answer = await r.fetch();
  await r.fulfill({ response: answer, json: { ...(await answer.json()), html: '<p>Von jemand anderem.</p>' } });
});
const typed = `${await source(chef).inputValue()}\n<p>Gleichzeitig.</p>`;
await source(chef).fill(typed);
await button(chef, 'Neuen Stand laden').waitFor();
assert.equal(await button(chef, 'Veröffentlichen').isDisabled(), true);
assert.equal(await source(chef).inputValue(), typed, 'the typed text stays');
await chef.unroute('**/admin/api/form-templates/newsletter');
await button(chef, 'Neuen Stand laden').click();
await button(chef, 'Neuen Stand laden').waitFor({ state: 'detached' });

// Closing right after typing stores the draft first.
await source(chef).fill(`${await source(chef).inputValue()}\n<p>Kurz vor dem Schließen.</p>`);
await close(chef).click();
await closed(chef);
assert.match((await template('newsletter')).html, /Kurz vor dem Schließen/);

// A draft that was waiting says who saved it and when.
await button(chef, 'Vorlage bearbeiten').click();
await chef.getByTestId('form-template-saving').getByText(/^Gespeicherter Entwurf von .*Clara Chef/).waitFor();
await close(chef).click();
await closed(chef);

// ---------------------------------------------------------------- Own HTML of one form, and back to the template
await button(chef, '„Startseite“ bearbeiten').click();
form = chef.getByRole('dialog');
await form.getByLabel('Aussehen', { exact: true }).selectOption('own');
await form.getByRole('button', { name: 'Eigene Vorlage bearbeiten' }).click();
await dialog(chef).getByRole('heading', { name: 'Eigene Vorlage: „Startseite“' }).waitFor();
await images('own-new', chef);
assert.equal(await button(chef, 'Wieder die Vorlage verwenden').count(), 0, 'nothing of its own is in use yet');
await source(chef).fill(`${original}\n<p>Nur auf der Startseite.</p>`);
await preview(chef).getByText('Nur auf der Startseite.').waitFor();
await saved(chef);
await button(chef, 'Veröffentlichen').click();
await button(chef, 'Jetzt veröffentlichen').click();
await dialog(chef).getByText('Veröffentlicht.', { exact: true }).waitFor();
assert.equal((await template(start)).own_in_use, true);
assert.doesNotMatch((await template('newsletter')).html, /Nur auf der Startseite/);
await visit();
await visitor.getByText('Nur auf der Startseite.').waitFor();
assert.equal(await visitor.getByText('Höchstens einmal im Monat.').count(), 0, 'its own HTML instead of the template');
await button(chef, 'Wieder die Vorlage verwenden').waitFor();
await images('own-published', chef);
await close(chef).click();
await closed(chef);
await chef.keyboard.press('Escape');
await chef.getByRole('dialog').waitFor({ state: 'detached' });
await row('Startseite').getByTestId('form-html-state').getByText('Eigene Vorlage', { exact: false }).waitFor();

await button(chef, '„Startseite“ bearbeiten').click();
form = chef.getByRole('dialog');
assert.equal(await form.getByLabel('Aussehen', { exact: true }).inputValue(), 'own');
await form.getByRole('button', { name: 'Eigene Vorlage bearbeiten' }).click();
await source(chef).waitFor();
await button(chef, 'Wieder die Vorlage verwenden').click();
await images('use-template-question', chef);
await button(chef, 'Vorlage verwenden').click();
await chef.getByText('„Startseite“ nutzt wieder die Vorlage.').waitFor();
await chef.getByRole('dialog').waitFor({ state: 'detached' });
assert.equal((await template(start)).own_in_use, false);
await visit();
await visitor.getByText('Höchstens einmal im Monat.').waitFor();
assert.equal(await visitor.getByText('Nur auf der Startseite.').count(), 0, 'back to the template');

// Its own HTML was kept. Going back in the form itself takes effect only when the form can be stored.
await button(chef, '„Startseite“ bearbeiten').click();
form = chef.getByRole('dialog');
await form.getByLabel('Aussehen', { exact: true }).selectOption('own');
await form.getByText('Sie gilt, sobald Sie sie unter „Eigene Vorlage bearbeiten“ veröffentlichen.', { exact: false }).waitFor();
await form.getByRole('button', { name: 'Eigene Vorlage bearbeiten' }).click();
await source(chef).waitFor();
assert.match(await source(chef).inputValue(), /Nur auf der Startseite/);
await button(chef, 'Veröffentlichen').click();
await button(chef, 'Jetzt veröffentlichen').click();
await dialog(chef).getByText('Veröffentlicht.', { exact: true }).waitFor();
await close(chef).click();
await closed(chef);
form = chef.getByRole('dialog');
await form.getByLabel('Aussehen', { exact: true }).selectOption('template');
tolerate = true;
await form.getByLabel('Datenschutz-Adresse').fill('javascript:alert(1)');
await form.getByRole('button', { name: 'Speichern', exact: true }).click();
await form.getByLabel('Datenschutz-Adresse').and(chef.locator('[aria-invalid=true]')).waitFor();
assert.equal((await template(start)).own_in_use, true, 'a refused form changes nothing on the website');
tolerate = false;
await form.getByLabel('Datenschutz-Adresse').fill('');
await form.getByRole('button', { name: 'Speichern', exact: true }).click();
await form.waitFor({ state: 'detached' });
assert.equal((await template(start)).own_in_use, false);
await row('Startseite').getByTestId('form-html-state').getByText('Nutzt die Vorlage', { exact: false }).waitFor();

// ---------------------------------------------------------------- Phone: tabs, targets large enough
const phone = await page({ viewport: PHONE, isMobile: true, hasTouch: true, storageState: await chef.context().storageState() });
await phone.goto(`${BASE}/admin/forms`);
await button(phone, 'Vorlage bearbeiten').click();
await source(phone).waitFor();
assert.equal(await preview(phone).locator('input').first().isVisible(), false, 'the preview waits behind its tab');
await button(phone, 'Vorschau').click();
await preview(phone).locator('input[type=email]').waitFor();
assert.equal(await source(phone).isVisible(), false);
assert.equal(await button(phone, 'Handy').getAttribute('aria-pressed'), 'true', 'a phone starts with the phone');
const small = await dialog(phone).locator('button, select, input, textarea').evaluateAll((all) => all
  .map((e) => ({ name: e.getAttribute('aria-label') ?? e.textContent.trim(), box: e.getBoundingClientRect() }))
  .filter((e) => e.box.width > 0 && e.box.height > 0 && Math.round(e.box.height) < 44)
  .map((e) => `${e.name} ${Math.round(e.box.height)}`));
assert.deepEqual(small, [], 'touch targets');
await phone.context().close();

// ---------------------------------------------------------------- Without the right: look, do not change
const role = (await post('roles', { name: 'Formulare ansehen', description: '', rights: ['kontakte.lesen'] })).id;
const noah = (await get('users')).benutzer.find((u) => u.email === 'noah.neu@example.test');
await post(`users/${noah.id}/roles`, { roles: ['Formulare ansehen'] }).catch(() => post(`users/${noah.id}/roles`, { roles: [String(role)] }));
const member = await page();
await passkeyEinrichten(member, MEMBER_LINK);
await member.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await member.goto(`${BASE}/admin/forms`);
await button(member, 'Vorlage ansehen').click();
await source(member).waitFor();
assert.equal(await source(member).getAttribute('readonly') !== null, true);
await dialog(member).getByText('Sie können die Vorlage ansehen. Ändern darf, wer das Recht', { exact: false }).waitFor();
await preview(member).locator('input[type=email]').waitFor();
for (const name of ['Veröffentlichen', 'Entwurf verwerfen', 'Aussehen laden']) assert.equal(await button(member, name).count(), 0, name);
await images('read-only', member);
// Looking on the real page changes nothing for anybody: this is open to them too.
await button(member, 'Auf der echten Seite ansehen').click();
assert.ok((await member.getByLabel('Link zur Vorschau auf Ihrer Seite').inputValue()).startsWith(`${START}?nl-preview=`));
await button(member, 'Zurück').click();
await button(member, 'Vorherige Version').click();
await member.getByTestId('form-template-prompt').getByText('Mitgelieferte Vorlage').waitFor();
assert.equal(await button(member, 'Als Entwurf wiederherstellen').count(), 0);
await button(member, 'Zurück').click();
await close(member).click();
await closed(member);
const session = await (await member.request.get(`${BASE}/admin/api/session`)).json();
const refused = await member.request.post(`${BASE}/admin/api/form-templates/newsletter`, {
  headers: { 'x-csrf-token': session.csrf, origin: BASE }, data: { html: '<p></p>', revision: 'x' },
});
assert.equal(refused.status(), 403);

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
site.close();
