// Browser E2E: settings in categories and own branding (card 792E646C). Categories with search, old anchors, the
// phone list with subpages, branding per newsletter (logo, color, font) reaching the signup page and the mail, and the
// look of the administration. Started by scripts/e2e.sh (own instance; sets BASE, ADMIN_LINK, MAILPIT_API). With
// SETTINGS_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { statusPictures } from './status-appearance.mjs';

const { BASE, ADMIN_LINK, MAILPIT_API, SETTINGS_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && ADMIN_LINK && MAILPIT_API && DB_CONTAINER && DB_NAME, 'environment incomplete');
/** A state no browser can reach here (a checked own domain needs real DNS), written straight into the test database. */
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement])
    .toString()
    .trim();
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage(viewport = DESKTOP) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport });
  const page = await ctx.newPage();
  // 4xx are produced on purpose (refused values).
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return page;
}

const p = await newPage();
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true });
const h1 = (name, page = p) => page.locator('h1').filter({ hasText: name }).waitFor();
const heading = (name) => p.getByRole('heading', { name, exact: true });
const categories = () => p.getByRole('navigation', { name: 'Kategorien' });
const category = (name) => categories().getByRole('link', { name: new RegExp(`^${name}`) });
const unsaved = () => p.getByText('Ungespeicherte Änderungen');
const saved = () => p.getByText('Gespeichert.', { exact: true });

/** The current page in light and dark, desktop and phone; also checks that nothing scrolls sideways and that what the
    caption speaks of (`shows`) is on the screen at every width. */
async function images(name, check, page = p, shows = null) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    await page.waitForTimeout(400);
    if (shows) assert.ok(await shows.isVisible(), `${name} on ${device}: the picture does not show what its caption says`);
    for (const wide of [false, true]) {
      if (wide && device === 'phone') continue;
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    }
    if (!IMAGES) continue;
    // Pictures show an example host instead of the test server's.
    await page.evaluate(() => {
      const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = walker.nextNode(); n; n = walker.nextNode()) {
        const t = n.textContent.replace(/http:\/\/(localhost|127\.0\.0\.1)(:\d+)?/g, 'https://newsletter.example.test').replace(/^localhost$/, 'newsletter.example.test');
        if (t !== n.textContent) n.textContent = t;
      }
    });
    for (const mode of ['light', 'dark']) {
      // Public pages have no theme class to wait for.
      if ((await page.evaluate(() => location.pathname)).startsWith('/admin')) await setScreenshotColorScheme(page, mode);
      else await page.emulateMedia({ colorScheme: mode });
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: true, handy: device === 'phone', caption: `Hier prüfen: ${typeof check === 'function' ? check(device) : check}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

/** A wide own logo is shown as it is: wide enough to read, neither squashed nor stretched. */
async function wideLogo(img, where) {
  await img.waitFor();
  const { width, off } = await img.evaluate(async (i) => {
    await i.decode();
    const box = i.getBoundingClientRect();
    return { width: box.width, off: Math.abs(box.width / box.height - i.naturalWidth / i.naturalHeight) };
  });
  assert.ok(width >= 100 && off < 0.1, `${where}: the wide logo is ${Math.round(width)}px wide, its shape is off by ${off.toFixed(2)}`);
}

await passkeyEinrichten(p, ADMIN_LINK);
await button('Weiter zur Verwaltung').click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(p.context(), BASE);

// Two logos to choose from: one for light, one for dark backgrounds.
const logoPage = await newPage({ width: 320, height: 96 });
for (const [file, background, color] of [['logo-hell.png', '#ffffff', '#1f6f54'], ['logo-dunkel.png', '#1d242b', '#ffffff']]) {
  await logoPage.setContent(`<body style="margin:0;background:${background};color:${color};font:bold 34px Arial;display:flex;height:96px;align-items:center;justify-content:center">Beispielpraxis</body>`);
  await post('media', { filename: file, data: (await logoPage.screenshot()).toString('base64'), alt_text: 'Logo Beispielpraxis' });
}
await logoPage.context().close();

// ---------------------------------------------------------------- Categories on the left, only the chosen one right
await p.goto(`${BASE}/admin/settings`);
await h1('Einstellungen');
for (const name of ['Branding', 'Anmeldung', 'Versand', 'Kontakt und Rechtliches', 'Löschfristen', 'Zuweisen', 'Aussehen der Verwaltung']) await category(name).waitFor();
await heading('Branding').waitFor();
assert.equal(await p.getByLabel('Thema').count(), 0, 'signup fields shown under branding');
await category('Branding').click();
await images('branding-empty', 'So sieht „Branding“ aus, solange nichts Eigenes eingestellt ist.', p, p.locator('#branding'));
await category('Versand').click();
await h1('Einstellungen');
await p.getByLabel('Bericht nach dem Versand an').waitFor();
assert.equal(await p.getByLabel('Akzentfarbe').count(), 0, 'branding fields shown under sending');
assert.equal(new URL(p.url()).pathname, '/admin/settings/sending');
await images('sending', 'Die Kategorie „Versand“ zeigt nur ihre eigenen Einstellungen.');

// Old anchors open the category that now holds the setting.
for (const [anchor, path] of [['logo', 'branding'], ['contact', 'contact'], ['aendern', 'signup'], ['adressen', 'sending'], ['link-address', 'signup']]) {
  await p.goto(`${BASE}/admin/settings#${anchor}`);
  await p.waitForURL(`**/admin/settings/${path}*`);
}

// ---------------------------------------------------------------- Search across all settings
await p.goto(`${BASE}/admin/settings`);
const search = p.getByRole('searchbox', { name: 'Einstellung suchen' });
await search.fill('impressum');
await p.getByRole('link', { name: /Link zum Impressum/ }).click();
await p.waitForURL('**/admin/settings/contact*');
await p.getByLabel('Link zum Impressum').waitFor();
await p.goto(`${BASE}/admin/settings`);
await search.fill('gibtesnicht');
await p.getByText('Keine Einstellung gefunden.').waitFor();
await images('search-empty', 'Die Suche sagt, wenn es keine passende Einstellung gibt.', p, p.getByText('Keine Einstellung gefunden.'));
await search.fill('');
await category('Kontakt und Rechtliches').click();
await p.getByLabel('Link zum Impressum').waitFor();

// ---------------------------------------------------------------- Save per category, unsaved changes are named
await p.getByLabel('Name oder Einrichtung', { exact: true }).fill('Beispielpraxis am Markt');
await p.getByLabel('Link zum Impressum').fill('https://praxis.example.test/impressum');
await unsaved().waitFor();
let question = '';
p.once('dialog', async (d) => { question = d.message(); await d.dismiss(); });
await category('Versand').click();
await p.waitForTimeout(300);
assert.match(question, /nicht gespeichert/);
assert.equal(new URL(p.url()).pathname, '/admin/settings/contact', 'left in spite of declining');
await button('Speichern').click();
await saved().waitFor();
assert.equal(await unsaved().count(), 0);
await images('contact', 'Kontakt und Rechtliches auf einer Seite mit eigenem Speichern-Knopf.');

// ---------------------------------------------------------------- Branding: color, font, logos with live preview
await category('Branding').click();
const color = p.getByRole('textbox', { name: 'Akzentfarbe' });
const warning = p.getByText('Weiße Schrift auf dieser Farbe ist schwer lesbar.');
await color.fill('#f2c200');
await warning.waitFor();
await color.fill('#1f6f54');
await warning.waitFor({ state: 'detached' });
await p.getByLabel('Schrift', { exact: true }).selectOption({ label: 'Mit Serifen (Georgia)' });
const group = (name) => p.getByRole('group', { name, exact: true });
const picker = () => p.locator('[data-testid="media-picker"][data-state="open"]');
/** Picks an image of "Medien" for one field of the branding. */
async function choose(name, file) {
  await group(name).getByRole('button', { name: /^(Bild wählen|Ändern)$/ }).click();
  await picker().getByRole('button', { name: new RegExp(file) }).click();
  await group(name).getByRole('img', { name: `Gewählt: ${name}` }).waitFor();
}
/** Asks until the preview (fetched again after a change) shows what is expected. */
async function until(what, check) {
  for (let i = 0; i < 100; i++) {
    if (await check().catch(() => false)) return;
    await p.waitForTimeout(100);
  }
  assert.fail(what);
}
// A wide logo is recognised in the choice only when it shows in full, not cut to the tile.
await group('Logo (hell)').getByRole('button', { name: /^(Bild wählen|Ändern)$/ }).click();
const thumbnail = picker().getByRole('button', { name: /logo-hell/ }).locator('img');
await until('the wide logo is not loaded', async () => (await thumbnail.evaluate((i) => i.naturalWidth)) > 0);
assert.equal(await thumbnail.evaluate((i) => getComputedStyle(i).objectFit), 'contain', 'a wide logo is cut off in the image choice');
await images('pick-logo', 'Beide Logos sind in der Bildauswahl ganz zu sehen.');
await p.keyboard.press('Escape');
await picker().waitFor({ state: 'detached' });
await choose('Logo (hell)', 'logo-hell');
// The keyboard alone does the same: open with Enter, close with Escape.
await group('Logo für dunklen Hintergrund').getByRole('button', { name: 'Bild wählen' }).focus();
await p.keyboard.press('Enter');
await picker().waitFor();
await p.keyboard.press('Escape');
await picker().waitFor({ state: 'detached' });
await choose('Logo für dunklen Hintergrund', 'logo-dunkel');
const style = (locator, property) => locator.evaluate((e, x) => getComputedStyle(e)[x], property);
const preview = p.getByRole('region', { name: 'Vorschau', exact: true });
const frame = preview.frameLocator('iframe[title="Vorschau der Seite"]');
const sample = frame.getByRole('button', { name: /anmelden|Abonnieren/i }).first();
await until('preview does not follow the color', async () => (await style(sample, 'backgroundColor')) === 'rgb(31, 111, 84)');
assert.match(await style(sample, 'fontFamily'), /Georgia/);
const framed = frame.getByRole('img').first();
await until('no logo in the preview', async () => (await framed.evaluate((i) => i.naturalWidth)) > 0);
const light = await framed.evaluate((i) => i.currentSrc);
await preview.getByRole('checkbox', { name: 'Dunkles Gerät' }).check();
await until('the dark logo appears in no preview', async () => (await framed.evaluate((i) => i.currentSrc)) !== light);
await until('the preview page stays light', async () => (await style(frame.locator('body'), 'backgroundColor')) !== 'rgb(255, 255, 255)');
await images('branding-preview-dark', '„Dunkles Gerät“ in der Vorschau zeigt das Logo für dunklen Hintergrund.');
await preview.getByRole('checkbox', { name: 'Dunkles Gerät' }).uncheck();
// Tabs with arrow keys.
await preview.getByRole('tab', { name: 'Anmeldeseite' }).focus();
await p.keyboard.press('ArrowRight');
assert.equal(await preview.getByRole('tab', { name: 'Mail' }).getAttribute('aria-selected'), 'true');
await frame.getByText('Fast geschafft!').waitFor();
await images('branding-preview-mail', 'Die Vorschau „Mail“ zeigt die echte Bestätigungs-Mail, noch vor dem Speichern.');
await preview.getByRole('tab', { name: 'Mail' }).focus();
await p.keyboard.press('ArrowRight');
await preview.getByRole('img', { name: 'Symbol im Browser-Tab' }).waitFor();
await images('branding-preview-tab', 'Die Vorschau „Browser-Tab“ zeigt Symbol und Name.');
await preview.getByRole('tab', { name: 'Browser-Tab' }).focus();
await p.keyboard.press('ArrowRight');
await sample.waitFor();
await unsaved().waitFor();
await images('branding-changed', 'Farbe, Schrift und Logo wirken sofort in der Vorschau, noch vor dem Speichern.');
await button('Speichern').click();
await saved().waitFor();
await images('branding', 'Branding des Newsletters: Logo hell und dunkel, Symbol, Farbe, Schrift, Vorschau.');

// It reaches the signup page as readers see it, with the dark logo on a dark device.
const { kunde } = await get('settings');
const reader = await newPage();
await reader.goto(kunde.anmeldeseite);
const logo = reader.getByRole('img', { name: /Logo|Beispielpraxis/ }).first();
await logo.waitFor();
const shown = () => logo.evaluate((i) => i.currentSrc);
assert.match(await shown(), /logo-hell/);
assert.match(await style(reader.getByRole('button', { name: /anmelden|Abonnieren/i }).first(), 'fontFamily'), /Georgia/);
await images('signup-page', 'Die Anmeldeseite trägt Logo, Farbe und Schrift des Newsletters.', reader);
await reader.emulateMedia({ colorScheme: 'dark' });
// The other picture source loads after the switch; until then the image has no current source.
await reader.waitForFunction(() => [...document.images].some((i) => i.currentSrc.includes('logo-dunkel')), null, { timeout: 15000 }).catch(() => {});
assert.match(await shown(), /logo-dunkel/, 'dark logo not used on a dark device');
await reader.emulateMedia({ colorScheme: 'light' });

// And the mail: signing up sends the confirmation with the same color and font.
await reader.getByLabel(/E-Mail/).first().fill('leser@example.test');
await reader.getByRole('checkbox').check();
await reader.getByRole('button', { name: /anmelden|Abonnieren/i }).first().click();
const { mail } = postfach(MAILPIT_API);
await mail('leser@example.test', '');
const found = await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent('to:"leser@example.test"')}`)).json();
const message = await (await fetch(`${MAILPIT_API}/api/v1/message/${found.messages[0].ID}`)).json();
assert.match(message.HTML, /#1f6f54/i);
assert.match(message.HTML, /Georgia/);
assert.match(message.HTML, /nl-logo-dark/);
const mailPage = await newPage();
// The pictures travel inside the mail: put them back in for the picture of it.
let html = message.HTML;
for (const part of message.Inline) {
  const bytes = Buffer.from(await (await fetch(`${MAILPIT_API}/api/v1/message/${message.ID}/part/${part.PartID}`)).arrayBuffer());
  html = html.replaceAll(`cid:${part.ContentID}`, `data:${part.ContentType};base64,${bytes.toString('base64')}`);
}
assert.ok(message.Inline.length >= 2 && !html.includes('cid:'), 'both logos travel inside the mail');
await mailPage.setContent(html);
await images('mail', 'Die Bestätigungs-Mail trägt Farbe und Schrift des Newsletters.', mailPage);
await mailPage.context().close();

// "Auf Standard zurücksetzen" takes color, font and logos back, after asking; typed link preview texts stay.
const confirmation = () => p.getByTestId('confirm');
await p.getByLabel('Titel', { exact: true }).fill('Neues aus der Praxis');
await button('Auf Standard zurücksetzen').click();
await confirmation().waitFor();
await images('confirm-branding-reset', 'Vor dem Zurücksetzen fragt die Seite nach.');
await button('Abbrechen', confirmation()).click();
assert.equal(await p.getByLabel('Schrift', { exact: true }).inputValue(), 'serif');
await button('Auf Standard zurücksetzen').click();
await button('Zurücksetzen', confirmation()).click();
await saved().waitFor();
assert.equal(await p.getByLabel('Schrift', { exact: true }).inputValue(), 'sans');
assert.equal(await group('Logo (hell)').getByRole('img').count(), 0);
assert.equal(await p.getByLabel('Titel', { exact: true }).inputValue(), 'Neues aus der Praxis', 'typed text lost by the reset');
await unsaved().waitFor();
const unloadAsks = () => p.evaluate(() => {
  const e = new Event('beforeunload', { cancelable: true });
  window.dispatchEvent(e);
  return e.defaultPrevented;
});
assert.ok(await unloadAsks(), 'reload would lose the typed text without asking');
await p.getByLabel('Titel', { exact: true }).fill('');
assert.ok(!(await unloadAsks()), 'asks although nothing is unsaved');
await color.fill('#1f6f54');
await button('Speichern').click();
await saved().waitFor();

// ---------------------------------------------------------------- Look of the administration and its login page
const brandingApi = (url) => url.pathname === '/admin/api/branding';
let answer;
const held = new Promise((ok) => { answer = ok; });
await p.route(brandingApi, async (route) => { await held; await route.continue(); });
await category('Aussehen der Verwaltung').click();
await h1('Einstellungen');
assert.ok(!(await p.getByLabel('Name der Verwaltung').isEditable()), 'typing before the stored values arrived would be overwritten');
answer();
await p.waitForFunction(() => !document.querySelector('#admin-name')?.matches(':disabled'));
await p.unroute(brandingApi);
await p.getByLabel('Name der Verwaltung').fill('Praxis-Post');
await p.getByRole('textbox', { name: 'Akzentfarbe' }).fill('#7a2e6b');
const square = await newPage({ width: 192, height: 192 });
await square.setContent('<body style="margin:0;background:#7a2e6b;color:#fff;font:bold 110px Arial;display:flex;height:192px;align-items:center;justify-content:center">P</body>');
const symbol = { name: 'symbol.png', mimeType: 'image/png', buffer: await square.screenshot() };
await square.context().close();
assert.equal(await p.getByText('Gilt für alle Newsletter dieser Installation').count(), 1);
// Logo and symbol come from „Medien“ through the same dialog as everywhere: one picked, one uploaded there.
await images('admin-empty', 'Noch ohne eigenes Logo und Symbol: je Feld der Knopf „Bild wählen“.');
await button('Bild wählen', group('Logo')).click();
await picker().getByRole('button', { name: /logo-hell/ }).waitFor();
await images('admin-picker', 'Der Dialog „Bild wählen“ zeigt die Bilder aus „Medien“ und lädt neue hoch.', p, picker());
await picker().getByRole('button', { name: /logo-hell/ }).click();
await picker().waitFor({ state: 'detached' });
await unsaved().waitFor();
await statusPictures(p, 'darstellung-speicherleiste', 'Die Speicherleiste weist auf ungespeicherte Änderungen hin.', unsaved());
// An image that does not suit is refused at its field, and nothing is saved.
await button('Bild wählen', group('Symbol (Tab und App auf dem Handy)')).click();
await picker().getByRole('button', { name: /logo-hell/ }).click();
await picker().waitFor({ state: 'detached' });
await button('Speichern').click();
const refused = p.getByText(/Symbol: bitte ein quadratisches Bild/);
await refused.waitFor();
await images('admin-refused', 'Ein nicht quadratisches Bild wird als Symbol abgelehnt, mit Hinweis beim Feld.', p, refused);
assert.equal((await get('branding')).has_logo, false, 'saved in spite of the refusal');
await button('Ändern', group('Symbol (Tab und App auf dem Handy)')).click();
await picker().getByRole('button', { name: 'Hochladen' }).click();
await p.getByLabel('Bilder auswählen').setInputFiles(symbol);
await p.getByText(/Hochgeladen:/).waitFor();
await images('admin-upload', 'Hochladen geht direkt im Dialog; das Bild liegt danach unter „Medien“.', p, p.getByText(/Hochgeladen:/));
// A single new picture is chosen by itself.
await button('Fertig').click();
await picker().waitFor({ state: 'detached' });
assert.equal((await get('branding')).has_symbol, false, 'saved before „Speichern“');
await button('Speichern').click();
await saved().waitFor();
await p.waitForFunction(() => document.title.includes('Praxis-Post'));
await p.locator('aside img[src^="/admin/branding/logo"]').first().waitFor();
await p.locator('aside').getByText('Praxis-Post').first().waitFor();
// The chosen color reaches the main action of the lab glass look; without one it stays orange.
const actionColor = () => button('Speichern').evaluate((e) => getComputedStyle(e).backgroundColor);
await p.waitForTimeout(400);
assert.equal(await actionColor(), 'rgb(122, 46, 107)', 'the own color of the administration does not reach the buttons');
// The administration has its own copy: deleting both images in „Medien“ leaves logo and symbol.
for (const m of (await get('media')).media.filter((m) => /^(logo-hell|symbol)\./.test(m.filename))) await post(`media/${m.id}/delete`, { confirm: true });
for (const picture of ['logo', 'symbol']) assert.equal((await p.request.get(`${BASE}/admin/branding/${picture}`)).status(), 200, `${picture} gone with the medium`);
const menuLogo = () => p.locator('aside img[data-testid="app-tile"]');
await wideLogo(menuLogo(), 'menu');
await wideLogo(p.getByTestId('login-preview').locator('img'), 'preview of the sign-in');
await images('admin-look', 'Name, Logo, Symbol und Farbe der Verwaltung: Logo im Menü und in der Vorschau der Anmeldung.');
await p.setViewportSize(PHONE);
await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
await wideLogo(menuLogo(), 'menu on the phone');
await p.waitForTimeout(400);
if (IMAGES) {
  for (const mode of ['light', 'dark']) {
    await setScreenshotColorScheme(p, mode);
    await foto(p, `${IMAGES}/admin-menu-phone-${mode}.png`, { handy: true, caption: 'Hier prüfen: Das breite Logo im Menü am Handy.' });
  }
  await p.emulateMedia({ colorScheme: 'light' });
}
await button('Schließen').click();
await p.setViewportSize(DESKTOP);
const visitor = await newPage();
await visitor.goto(`${BASE}/admin`);
await visitor.getByText('Praxis-Post').first().waitFor();
for (const viewport of [DESKTOP, PHONE]) {
  await visitor.setViewportSize(viewport);
  await wideLogo(visitor.locator('img.zeichen:visible'), `sign-in page at ${viewport.width}px`);
}
await images('admin-login', 'Die Anmeldung der Verwaltung zeigt das eigene Logo unverzerrt, mit Name und Farbe.', visitor);
await visitor.context().close();
// Removing asks first and takes effect with "Speichern"; the typed name stays.
await p.getByLabel('Name der Verwaltung').fill('Praxis-Post 2');
await button('Entfernen', group('Logo')).click();
await confirmation().waitFor();
await images('confirm-logo', 'Vor dem Entfernen des Logos fragt die Seite nach.');
await p.keyboard.press('Escape');
await confirmation().waitFor({ state: 'detached' });
await group('Logo').getByRole('img').waitFor();
await button('Entfernen', group('Symbol (Tab und App auf dem Handy)')).click();
await button('Symbol entfernen', confirmation()).click();
assert.equal(await p.getByLabel('Name der Verwaltung').inputValue(), 'Praxis-Post 2');
assert.equal((await get('branding')).has_symbol, true, 'removed before saving');
await button('Speichern').click();
await saved().waitFor();
assert.equal((await get('branding')).has_symbol, false);
assert.equal((await get('branding')).name, 'Praxis-Post 2');
await button('Auf Standard zurücksetzen').click();
await confirmation().waitFor();
await images('confirm-admin-reset', 'Vor dem Zurücksetzen der Verwaltung fragt die Seite nach.');
assert.equal((await get('branding')).name, 'Praxis-Post 2', 'reset without the confirmation');
await button('Zurücksetzen', confirmation()).click();
await saved().waitFor();
await p.waitForFunction(() => !document.title.includes('Praxis-Post'));
await p.waitForTimeout(400);
assert.equal(await actionColor(), 'rgb(207, 68, 0)', 'after the reset the orange of the look is back');

// ---------------------------------------------------------------- Phone: list of categories, one subpage each
await p.setViewportSize(PHONE);
await p.goto(`${BASE}/admin/settings`);
await h1('Einstellungen');
assert.equal(await p.getByRole('textbox', { name: 'Akzentfarbe' }).count(), 0, 'the phone list shows fields');
await images('phone-list', 'Die Liste der Kategorien: auf dem Handy allein, auf Tablet und Rechner links neben dem Inhalt.');
await p.setViewportSize(PHONE);
await category('Anmeldung').click();
await h1('Anmeldung');
await p.getByLabel('Thema').waitFor();
assert.equal(await categories().count(), 0, 'list and subpage at once');
await p.getByRole('link', { name: 'Einstellungen', exact: true }).filter({ visible: true }).last().click();
await category('Versand').waitFor();
await p.setViewportSize(DESKTOP);
for (const name of ['signup', 'assign']) {
  await p.goto(`${BASE}/admin/settings/${name}`);
  await h1('Einstellungen');
  await p.locator('section').first().waitFor();
  await images(name, name === 'signup' ? 'Anmeldeseite, Bestätigung und Website in einer Kategorie.' : 'Zuweisen an einen anderen Newsletter.');
}
// ---------------------------------------------------------------- Mail "bereits angemeldet" (card E81257AE)
const knownSwitch = () => p.getByRole('switch', { name: 'Mail „Sie sind bereits angemeldet“' });
/** Frames the switch and its help text, so the picture shows at once what is new. */
const markSwitch = () => knownSwitch().evaluate((el) => {
  const block = el.closest('div.flex-col');
  block.style.outline = '3px solid #e8590c';
  block.style.outlineOffset = '8px';
  block.style.borderRadius = '4px';
});
await p.goto(`${BASE}/admin/settings/signup`);
await h1('Einstellungen');
await knownSwitch().waitFor();
assert.equal(await knownSwitch().getAttribute('aria-checked'), 'true', 'on by default');
await p.getByRole('link', { name: 'Text der Mail „Sie sind bereits angemeldet“ bearbeiten' }).waitFor();
await markSwitch();
await images('known-mail-on', 'Neu und markiert: der Schalter für die Mail „Sie sind bereits angemeldet“, hier an (Vorgabe).', p, knownSwitch());
await knownSwitch().click();
await button('Speichern').click();
await saved().waitFor();
await p.reload();
await knownSwitch().waitFor();
assert.equal(await knownSwitch().getAttribute('aria-checked'), 'false', 'stays off after reload');
await markSwitch();
await images('known-mail-off', 'Derselbe Schalter ausgeschaltet: Der Hilfetext sagt, wer dann noch die Mail bekommt.', p, knownSwitch());
await knownSwitch().click();
await button('Speichern').click();
await saved().waitFor();

// ---------------------------------------------------------------- Deletion periods (card 934BA115)
const people = (prefix, n, columns, values) =>
  sql(`INSERT INTO contacts (email, source, signup_at, unsubscribe_token, ${columns}) VALUES ${Array.from({ length: n }, (_, i) => `('${prefix}${i + 1}@example.test', 'website', '2016-02-01', UUID(), ${values})`).join(', ')}`);
people('abgemeldet', 4, 'status, confirmed_at, unsubscribed_at', `'unsubscribed', '2016-02-01', '2016-05-01'`);
people('offen', 3, 'status, confirm_expires_at, created_at', `'pending', NOW() - INTERVAL 60 DAY, NOW() - INTERVAL 70 DAY`);
people('bleibt', 2, 'status, confirmed_at', `'subscribed', '2016-02-01'`);
const everybody = () => sql(`SELECT COUNT(*) FROM contacts`);
const before = everybody();
const due = () => p.getByTestId('deletion-due');
const deletionState = () => p.getByTestId('deletion-state');
await p.goto(`${BASE}/admin/settings`);
await search.fill('automatisch löschen');
await p.getByRole('link', { name: /Löschfristen/ }).first().click();
await p.waitForURL('**/admin/settings/deletion*');
await deletionState().getByText('Ausgeschaltet').waitFor();
assert.match(await due().innerText(), /Nie bestätigt\s*3\s*Abgemeldet\s*4/, 'the page says how many go before anything is switched on');
await images('deletion-off', 'Neu: Löschfristen. Nach dem Update ist nichts eingeschaltet; die Seite nennt vorher, wie viele Adressen betroffen wären.', p, due());
await p.getByLabel('Abgemeldete löschen').selectOption({ label: 'nach 10 Jahren' });
const tenYears = new Date().getFullYear() - 2016 > 10 ? 4 : 0;
await due().getByText(String(tenYears), { exact: true }).waitFor();
await p.getByLabel('Abgemeldete löschen').selectOption({ label: 'nach 3 Jahren' });
await due().getByText('4', { exact: true }).waitFor();
await button('Einschalten').click();
const yes = p.getByTestId('confirm');
await yes.getByText('7 Adressen').waitFor();
await images('deletion-question', 'Vor dem Einschalten: Die Frage nennt die Zahl der Adressen und wann frühestens gelöscht wird.', p, yes);
await button('Abbrechen', yes).click();
await yes.waitFor({ state: 'hidden' });
await deletionState().getByText('Ausgeschaltet').waitFor();
// One more is due by now than the page says: nothing is switched on, the new number is shown.
people('spaeter', 1, 'status, confirmed_at, unsubscribed_at', `'unsubscribed', '2016-02-01', '2016-05-01'`);
await button('Einschalten').click();
await button('Einschalten', yes).click();
await p.getByText(/Inzwischen sind mehr Adressen betroffen/).waitFor();
await due().getByText('5', { exact: true }).waitFor();
await images('deletion-more', 'Sind inzwischen mehr Adressen betroffen, wird nichts eingeschaltet, sondern die neue Zahl gezeigt.', p, p.getByText(/Inzwischen sind mehr Adressen betroffen/));
await button('Einschalten').click();
await yes.getByText('8 Adressen').waitFor();
await button('Einschalten', yes).click();
await deletionState().getByText('Eingeschaltet').waitFor();
await p.getByText(/Die ersten Adressen gehen frühestens am/).waitFor();
assert.equal(everybody(), String(Number(before) + 1), 'nothing is deleted on the spot');
await images('deletion-on', 'Eingeschaltet: wer es wann war und ab wann gelöscht wird. Ausschalten geht jederzeit.', p, deletionState());
await button('Ausschalten').click();
await deletionState().getByText('Ausgeschaltet').waitFor();
sql(`DELETE FROM contacts WHERE signup_at = '2016-02-01'`);
await p.reload();
await due().getByText(/^0$/).first().waitFor();
await images('deletion-empty', 'Keine Adresse betroffen: beide Zahlen stehen auf 0, einschalten geht trotzdem.', p, due());
await button('Einschalten').click();
await yes.getByText(/Heute ist keine Adresse betroffen/).waitFor();
await button('Abbrechen', yes).click();
await yes.waitFor({ state: 'hidden' });
// The page while the numbers load, and when they do not come.
let showNumbers;
const wait = new Promise((done) => { showNumbers = done; });
await p.route('**/admin/api/deletion-periods*', async (r) => { await wait; await r.fulfill({ status: 500, json: { fehler: 'Bitte später noch einmal versuchen.' } }); });
await p.reload();
await p.getByTestId('deletion-due').waitFor({ state: 'attached' });
await images('deletion-loading', 'Während die Zahlen laden, steht die Seite schon in ihrer Form.');
showNumbers();
await button('Erneut versuchen').waitFor();
await images('deletion-failed', 'Kommen die Zahlen nicht, sagt die Seite das und bietet „Erneut versuchen“ an.', p, button('Erneut versuchen'));
await p.unroute('**/admin/api/deletion-periods*');
await button('Erneut versuchen').click();
await deletionState().getByText('Ausgeschaltet').waitFor();

// ---------------------------------------------------------------- Domains & Website (card 5F17216F)
const menuEntry = () => p.getByRole('link', { name: 'Domains & Website', exact: true });
const addressCard = () => p.getByRole('region', { name: 'Adresse in E-Mails' });
const websiteCard = () => p.getByRole('region', { name: 'Anmeldung über die eigene Website' });
const way = (name) => addressCard().getByRole('radio', { name });
const noOldControls = async () => {
  for (const name of ['Adresse in E-Mails ändern', 'Anbindung entfernen', 'Schlüsseldatei erzeugen', 'Prüfen und speichern', 'Übernehmen']) {
    assert.equal(await button(name).count(), 0, `old place still has „${name}“`);
  }
  assert.equal(await p.getByRole('radio').count(), 0, 'old place still has the choice of the address');
};

await p.setViewportSize(DESKTOP);
await p.goto(`${BASE}/admin/settings/signup`);
await h1('Einstellungen');
const moved = p.locator('#website');
await moved.getByRole('link', { name: 'Domains & Website' }).waitFor();
await noOldControls();
await images('old-place', 'In „Einstellungen“ → „Anmeldung“ steht nur noch der Satz mit dem Link, keine zweite Bedienung.', p, moved);
await moved.getByRole('link', { name: 'Domains & Website' }).click();
await h1('Domains & Website');
await way(/^Adresse des Newsletter-Systems/).waitFor();
assert.equal(await menuEntry().getAttribute('aria-current'), 'page', 'menu entry not marked');
await websiteCard().getByText('Noch kein Schlüssel eingerichtet.').waitFor();
// The marked entry is on the screen after loading, also where the menu is longer than the window.
const entryInView = (when) =>
  p.waitForFunction(() => {
    const entry = document.querySelector('#leiste nav [aria-current="page"]');
    if (!entry) return false;
    const e = entry.getBoundingClientRect();
    const n = entry.closest('nav').getBoundingClientRect();
    return e.height > 0 && e.top >= n.top - 1 && e.bottom <= n.bottom + 1;
  }, null, { timeout: 5000 }).catch(() => assert.fail(`marked menu entry not on the screen ${when}`));
await p.reload();
await way(/^Adresse des Newsletter-Systems/).waitFor();
await entryInView('at 1280x800');
await images('domains', (device) => `${device === 'desktop' ? 'Links ist „Domains & Website“ markiert. ' : ''}Oben die Adresse in E-Mails, darunter die Anbindung der Website.`);
// Tablet and phone: the entry in the opened menu.
for (const [device, viewport] of [['tablet', TABLET], ['phone', PHONE]]) {
  await p.setViewportSize(viewport);
  await button('Menü: Navigation öffnen').click();
  await entryInView(`in the opened menu on the ${device}`);
  await p.waitForTimeout(400);
  if (IMAGES) {
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/domains-menu-${device}-${mode}.png`, { handy: device === 'phone', caption: 'Hier prüfen: Im geöffneten Menü steht „Domains & Website“ und ist markiert.' });
    }
    await p.emulateMedia({ colorScheme: 'light' });
  }
  await p.keyboard.press('Escape');
}
await p.setViewportSize(DESKTOP);
await way(/^Eigene Domain \(DNS\)/).check();
await addressCard().getByLabel('Eigene Domain', { exact: true }).fill('192.0.2.1');
await addressCard().getByRole('button', { name: 'Prüfen und speichern' }).click();
await addressCard().locator('#link-host-fehler').waitFor();
assert.equal(await addressCard().getByRole('listitem').getByText('192.0.2.1').count(), 0, 'the steps use the refused entry as a domain name');
await images('domains-error', 'Eine nicht passende Domain: Die Meldung steht am Feld, nichts wird gespeichert.', p, addressCard().locator('#link-host-fehler'));
await way(/^Über Ihre Website/).check();
await Promise.all([p.waitForEvent('download'), button('Schlüsseldatei erzeugen').click()]);
await websiteCard().getByText('Ein Schlüssel ist eingerichtet.').waitFor();
await images('domains-website-way', 'Weg „Über Ihre Website“ mit erzeugtem Schlüssel; die Karte darunter nennt ihn.');
await websiteCard().getByRole('button', { name: 'Anbindung entfernen' }).click();
await p.getByTestId('confirm').getByRole('button', { name: 'Anbindung entfernen' }).click();
await websiteCard().getByText('Noch kein Schlüssel eingerichtet.').waitFor();
// An own domain in use and an earlier one, which can be removed.
const newsletter = sql('SELECT id FROM mandanten ORDER BY id LIMIT 1');
const current = 'news.beispielpraxis.example.test';
const earlier = 'post.beispielpraxis.example.test';
sql(`INSERT INTO customer_hosts (host, mandant_id, created_at) VALUES ('${current}', ${newsletter}, NOW()), ('${earlier}', ${newsletter}, NOW())`);
sql(`UPDATE mandanten SET link_mode = 'subdomain', link_url = 'https://${current}', link_checked_at = NOW() WHERE id = ${newsletter}`);
await p.reload();
await addressCard().getByText(`https://${current}`, { exact: true }).waitFor();
assert.ok(await way(/^Eigene Domain \(DNS\)/).isChecked(), 'own domain not selected');
const earlierList = addressCard().getByRole('listitem').filter({ hasText: earlier });
await earlierList.getByRole('button', { name: 'Entfernen' }).waitFor();
await images('domains-own-domain', 'Eigene Domain ist in Gebrauch („Gilt gerade“), darunter die frühere Adresse mit „Entfernen“.', p, earlierList);
await earlierList.getByRole('button', { name: 'Entfernen' }).click();
await addressCard().getByText(`${earlier} ist entfernt.`).waitFor();
// The message is there before the list is read again, so wait for the entry to leave.
await earlierList.waitFor({ state: 'detached' });
sql(`UPDATE mandanten SET link_mode = 'system', link_url = NULL, link_checked_at = NULL WHERE id = ${newsletter}`);
sql(`DELETE FROM customer_hosts WHERE mandant_id = ${newsletter}`);
// The search of the settings still finds both, on the page with the link.
await p.goto(`${BASE}/admin/settings`);
await p.getByLabel('Einstellung suchen').fill('Adresse in E-Mails');
await p.getByRole('list', { name: 'Gefundene Einstellungen' }).getByRole('link', { name: /Adresse in E-Mails/ }).click();
await p.locator('#website').getByRole('link', { name: 'Domains & Website' }).waitFor();

// While loading and after a failure.
const linkApi = (url) => url.pathname === '/admin/api/link-address/manage';
let open;
const hold = new Promise((ok) => { open = ok; });
await p.route(linkApi, async (route) => { await hold; await route.continue(); });
await p.goto(`${BASE}/admin/domains-and-website`);
await p.locator('main [data-form="formular"]').first().waitFor();
// Placeholder values are never readable: the example address only sits under the bar.
assert.equal(await p.locator('main').getByText('beispielpraxis').evaluateAll((all) => all.filter((e) => !e.closest('.laden-wert')).length), 0,
  'the example address is readable while loading');
await images('domains-loading', '„Domains & Website“ während des Ladens: nur Balken, wo Werte kommen.');
open();
await way(/^Adresse des Newsletter-Systems/).waitFor();
await p.unroute(linkApi);
// The server's trouble code: the sentence in the picture is the app's own.
await p.route(linkApi, (route) => route.fulfill({ status: 409, json: { fehler: 'stoerung' } }));
await p.reload();
await button('Erneut versuchen').waitFor();
await p.getByText('Das konnte nicht geladen werden.').waitFor();
await images('domains-failure', 'Lässt sich die Seite nicht laden, steht das da, mit „Erneut versuchen“.');
await p.unroute(linkApi);

// Menu entry and cards only with a right: without `kunde.verwalten` and `mailserver.verwalten` there is neither, only a
// sentence.
const sessionApi = (url) => url.pathname === '/admin/api/session';
const withRights = async (change) => {
  await p.unrouteAll({ behavior: 'ignoreErrors' });
  await p.route(sessionApi, async (route) => {
    const response = await route.fetch();
    const session = await response.json();
    session.rechte = change(session.rechte);
    session.superadmin = false;
    await route.fulfill({ response, json: session });
  });
};
await withRights((rights) => rights.filter((r) => !['kunde.verwalten', 'mailserver.verwalten', 'superadmin'].includes(r)));
await p.goto(`${BASE}/admin/domains-and-website`);
await p.getByText('Für diese Seite fehlt Ihnen die Berechtigung.', { exact: false }).waitFor();
assert.equal(await menuEntry().count(), 0, 'menu entry without either right');
assert.equal(await addressCard().count(), 0);
await images('domains-no-right', 'Ohne das Recht: kein Menüpunkt und keine Karten, nur der Hinweis.');
await p.goto(`${BASE}/admin/settings/signup`);
await p.locator('#website').getByText('wer den Newsletter verwaltet', { exact: false }).waitFor();
assert.equal(await p.locator('#website').getByRole('link').count(), 0, 'link to a page the person may not open');
await images('old-place-no-right', 'Ohne das Recht: der Satz ohne Link.', p, p.locator('#website'));
// The right to manage the newsletter is enough, also without the right to see the settings.
await withRights(() => ['kunde.verwalten']);
await p.goto(`${BASE}/admin/domains-and-website`);
await way(/^Adresse des Newsletter-Systems/).waitFor();
await menuEntry().waitFor();
// The right for the mail servers alone shows the domain cards, without the address and the website.
await withRights(() => ['mailserver.verwalten']);
await p.goto(`${BASE}/admin/domains-and-website`);
await button('Domain hinzufügen').first().waitFor();
await p.locator('[data-testid="domain-card"], [data-testid="domains-empty"]').first().waitFor();
await menuEntry().waitFor();
assert.equal(await addressCard().count(), 0, 'address card without the right to manage the newsletter');
assert.equal(await p.locator('#website').count(), 0, 'website card without the right to manage the newsletter');
await p.unrouteAll({ behavior: 'ignoreErrors' });

// ---------------------------------------------------------------- A refused value, loading, failure, without the right
await p.goto(`${BASE}/admin/settings/branding`);
await color.fill('blau');
await button('Speichern').click();
await p.locator('#farbe-fehler').waitFor();
await images('color-error', 'Ein ungültiger Farbcode: Die Meldung steht am Feld, nichts wird gespeichert.');

const settingsApi = (url) => url.pathname === '/admin/api/settings';
const PAGES = [['branding', 'Branding'], ['signup', 'Anmeldung'], ['sending', 'Versand'], ['contact', 'Kontakt und Rechtliches']];
// While loading no category shows example values as if they were stored.
p.once('dialog', (d) => d.accept());
for (const [path, title] of PAGES) {
  let release;
  const gate = new Promise((ok) => { release = ok; });
  await p.route(settingsApi, async (route) => { await gate; await route.continue(); });
  await p.goto(`${BASE}/admin/settings/${path}`);
  const placeholder = p.locator('main [data-form="formular"]').first();
  await placeholder.waitFor();
  const readableExamples = await placeholder.evaluate((root) => {
    const found = [];
    const walker = document.createTreeWalker(root, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) {
      const t = n.textContent.trim();
      if (/beispielpraxis|#0054a3|^4$|noch kein logo/i.test(t) && !t.includes('z. B.') && getComputedStyle(n.parentElement).color !== 'rgba(0, 0, 0, 0)') found.push(t);
    }
    return found;
  });
  assert.deepEqual(readableExamples, [], `${path}: example values readable while loading`);
  await images(`loading-${path}`, `„${title}“ während des Ladens: nur Balken, wo Werte kommen.`);
  release();
  await placeholder.waitFor({ state: 'detached' });
  await p.unroute(settingsApi);
}

await p.route(settingsApi, (route) => route.fulfill({ status: 409, json: { fehler: 'Die Einstellungen ließen sich nicht laden.' } }));
await p.reload();
await button('Erneut versuchen').waitFor();
await images('load-failure', 'Lässt sich die Seite nicht laden, steht das da, mit „Erneut versuchen“.');
await p.unroute(settingsApi);

await p.route((url) => url.pathname === '/admin/api/session', async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.rechte = (session.rechte ?? []).filter((right) => !['kunde.verwalten', 'superadmin'].includes(right));
  session.superadmin = false;
  await route.fulfill({ response, json: session });
});
await p.route(settingsApi, async (route) => {
  const response = await route.fetch();
  const data = await response.json();
  delete data.eigene;
  delete data.logo_choices;
  await route.fulfill({ response, json: data });
});
for (const [path, title] of PAGES) {
  await p.goto(`${BASE}/admin/settings/${path}`);
  await p.getByText('Sie können die Einstellungen ansehen. Ändern darf, wer den Newsletter verwaltet.').waitFor();
  assert.equal(await button('Speichern').count(), 0, `${path}: save button without the right`);
  assert.equal(await category('Aussehen der Verwaltung').count(), 0, 'installation-wide category without the right');
  await images(`no-right-${path}`, `„${title}“ ohne das Recht zum Ändern: nur ansehen.`);
}
await p.unrouteAll({ behavior: 'ignoreErrors' });

await p.goto(`${BASE}/admin/settings/branding`);
await heading('Branding').waitFor();
await useWideFont(p);
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'branding scrolls sideways with a wide font');

// A long newsletter name and many images; then everything at 200 % zoom (half the CSS pixels of a 1280x800 window).
const LONG = 'Beispielpraxis für Allgemeinmedizin und Naturheilverfahren am Marktplatz';
for (let i = 1; i <= 24; i++) {
  const image = await newPage({ width: 320, height: 96 });
  await image.setContent(`<body style="margin:0;background:hsl(${i * 15} 40% 35%);color:#fff;font:bold 30px Arial;display:flex;height:96px;align-items:center;justify-content:center">Bild ${i}</body>`);
  await post('media', { filename: `praxis-bild-${String(i).padStart(2, '0')}.png`, data: (await image.screenshot()).toString('base64'), alt_text: `Beispielbild ${i}` });
  await image.context().close();
}
await p.route(settingsApi, async (route) => {
  const response = await route.fetch();
  const data = await response.json();
  data.kunde.name = data.link_preview.title = data.link_preview.default_title = LONG;
  await route.fulfill({ response, json: data });
});
await p.goto(`${BASE}/admin/settings/branding`);
await p.locator('strong', { hasText: LONG }).waitFor();
await images('long-name', 'Ein sehr langer Newsletter-Name bricht um, nichts läuft aus der Seite.');
await group('Logo (hell)').getByRole('button', { name: /^(Bild wählen|Ändern)$/ }).click();
await picker().getByText(/praxis-bild-24\./).first().waitFor();
await images('many-media', 'Bildauswahl mit vielen Bildern aus „Medien“.');
await p.keyboard.press('Escape');
for (const [path] of PAGES) {
  await p.setViewportSize({ width: 640, height: 400 });
  await p.goto(`${BASE}/admin/settings/${path}`);
  await p.getByRole('button', { name: 'Speichern', exact: true }).waitFor();
  assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${path} scrolls sideways at 200 % zoom`);
  if (!IMAGES) continue;
  await p.waitForTimeout(1500);
  await p.evaluate(() => {
    const walker = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = walker.nextNode(); n; n = walker.nextNode()) n.textContent = n.textContent.replace(/http:\/\/(localhost|127\.0\.0\.1)(:\d+)?/g, 'https://newsletter.example.test').replace(/^localhost$/, 'newsletter.example.test');
  });
  await p.screenshot({ path: `${IMAGES}/zoom-200-${path}.png`, fullPage: true, animations: 'disabled' });
}

await browser.close();
assert.deepEqual(errors, [], errors.join('\n'));
console.log('Browser E2E settings green.');
