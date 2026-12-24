// Browser E2E: settings in categories and own branding (card 792E646C). Categories with search, old anchors, the
// phone list with subpages, branding per newsletter (logo, color, font) reaching the signup page and the mail, and the
// look of the administration. Started by scripts/e2e.sh (own instance; sets BASE, ADMIN_LINK, MAILPIT_API). With
// SETTINGS_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MAILPIT_API, SETTINGS_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && MAILPIT_API, 'environment incomplete');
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

/** The current page in light and dark, desktop and phone; also checks that nothing scrolls sideways. */
async function images(name, check, page = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    await page.waitForTimeout(400);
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
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: true, handy: device === 'phone', caption: `Hier prüfen: ${check}` });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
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
for (const name of ['Branding', 'Anmeldung', 'Versand', 'Kontakt und Rechtliches', 'Zuweisen', 'Aussehen der Verwaltung']) await category(name).waitFor();
await heading('Branding').waitFor();
assert.equal(await p.getByLabel('Thema').count(), 0, 'signup fields shown under branding');
await images('branding-empty', 'So sieht „Branding“ aus, solange nichts Eigenes eingestellt ist.');
await category('Versand').click();
await h1('Einstellungen');
await p.getByLabel('Bericht nach dem Versand an').waitFor();
assert.equal(await p.getByLabel('Akzentfarbe').count(), 0, 'branding fields shown under sending');
assert.equal(new URL(p.url()).pathname, '/admin/settings/sending');
await images('sending', 'Links die Kategorie „Versand“, rechts nur ihre Einstellungen.');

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
await search.fill('gibtesnicht');
await p.getByText('Keine Einstellung gefunden.').waitFor();
await images('search-empty', 'Die Suche sagt, wenn es keine passende Einstellung gibt.');
await search.fill('');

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
const choose = async (label, file) => {
  const select = p.getByLabel(label, { exact: true });
  await select.selectOption({ label: (await select.locator('option', { hasText: file }).innerText()).trim() });
};
await choose('Logo (hell)', 'logo-hell');
await choose('Logo für dunklen Hintergrund', 'logo-dunkel');
const preview = p.getByRole('region', { name: 'Vorschau' });
const sample = preview.getByTestId('preview-button');
const style = (locator, property) => locator.evaluate((e, x) => getComputedStyle(e)[x], property);
assert.equal(await style(sample, 'backgroundColor'), 'rgb(31, 111, 84)', 'preview does not follow the color');
assert.match(await style(sample, 'fontFamily'), /Georgia/);
assert.match(await preview.getByRole('img', { name: /Logo/ }).first().getAttribute('src'), /logo-hell/);
await preview.getByRole('tab', { name: 'Mail' }).click();
await preview.getByTestId('preview-mail').waitFor();
await unsaved().waitFor();
await images('branding-changed', 'Farbe, Schrift und Logo wirken sofort in der Vorschau, noch vor dem Speichern.');
const tabSymbol = p.getByRole('img', { name: 'Symbol im Browser-Tab' });
const symbolBefore = await tabSymbol.getAttribute('src');
await button('Speichern').click();
await saved().waitFor();
// The neutral symbol carries the accent color, so its preview is fetched again.
await p.waitForFunction((before) => document.querySelector('img[alt="Symbol im Browser-Tab"]')?.getAttribute('src') !== before, symbolBefore, { timeout: 5000 });
await images('branding', 'Branding des Newsletters: Logo hell und dunkel, Farbe, Schrift, Vorschau.');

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
await reader.waitForTimeout(200);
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

// "Auf Standard zurücksetzen" takes color, font and logos back, after asking.
p.once('dialog', (d) => d.accept());
await button('Auf Standard zurücksetzen').click();
await saved().waitFor();
assert.equal(await p.getByLabel('Schrift', { exact: true }).inputValue(), 'sans');
assert.equal(await p.getByLabel('Logo (hell)', { exact: true }).inputValue(), '');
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
// Both uploads are recognisable as buttons and speak German; the bare browser control is plain text in this look.
for (const id of ['admin-logo', 'admin-symbol']) await p.locator(`label[for="${id}"]`, { hasText: 'Datei wählen' }).waitFor({ timeout: 5000 });
await p.getByLabel('Logo', { exact: true }).setInputFiles(symbol);
await p.getByLabel('Symbol (Tab und App auf dem Handy)').setInputFiles(symbol);
assert.equal(await p.getByText('symbol.png', { exact: true }).count(), 2, 'the chosen files are not named');
await button('Speichern').click();
await saved().waitFor();
await p.waitForFunction(() => document.title.includes('Praxis-Post'));
await p.locator('aside img[src^="/admin/branding/logo"]').first().waitFor();
await p.locator('aside').getByText('Praxis-Post').first().waitFor();
// The chosen color reaches the main action of the lab glass look; without one it stays orange.
const actionColor = () => button('Speichern').evaluate((e) => getComputedStyle(e).backgroundColor);
await p.waitForTimeout(400);
assert.equal(await actionColor(), 'rgb(122, 46, 107)', 'the own color of the administration does not reach the buttons');
await images('admin-look', 'Name und Farbe der Verwaltung, links im Menü sofort sichtbar.');
const visitor = await newPage();
await visitor.goto(`${BASE}/admin`);
await visitor.getByText('Praxis-Post').first().waitFor();
await images('admin-login', 'Die Anmeldung der Verwaltung trägt den eigenen Namen und die eigene Farbe.', visitor);
await visitor.context().close();
await p.reload();
await button('Auf Standard zurücksetzen').click();
await saved().waitFor();
await p.waitForFunction(() => !document.title.includes('Praxis-Post'));
await p.waitForTimeout(400);
assert.equal(await actionColor(), 'rgb(244, 130, 47)', 'after the reset the orange of the look is back');

// ---------------------------------------------------------------- Phone: list of categories, one subpage each
await p.setViewportSize(PHONE);
await p.goto(`${BASE}/admin/settings`);
await h1('Einstellungen');
assert.equal(await p.getByRole('textbox', { name: 'Akzentfarbe' }).count(), 0, 'the phone list shows fields');
await images('phone-list', 'Auf dem Handy zuerst die Liste der Kategorien.');
await p.setViewportSize(PHONE);
await category('Anmeldung').click();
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
// ---------------------------------------------------------------- A refused value, loading, failure, without the right
await p.goto(`${BASE}/admin/settings/branding`);
await color.fill('blau');
await button('Speichern').click();
await p.locator('#farbe-fehler').waitFor();
await images('color-error', 'Ein ungültiger Farbcode: Die Meldung steht am Feld, nichts wird gespeichert.');

const settingsApi = (url) => url.pathname === '/admin/api/settings';
let release;
const gate = new Promise((ok) => { release = ok; });
await p.route(settingsApi, async (route) => { await gate; await route.continue(); });
p.once('dialog', (d) => d.accept());
await p.goto(`${BASE}/admin/settings/sending`);
await p.locator('main [data-form="formular"]').waitFor();
await images('loading', 'Während des Ladens steht ein Platzhalter in Form der Seite.');
release();
await p.getByLabel('Bericht nach dem Versand an').waitFor();
await p.unroute(settingsApi);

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
await p.goto(`${BASE}/admin/settings/branding`);
await heading('Branding').waitFor();
await p.getByText('Farbcode').waitFor();
assert.equal(await button('Speichern').count(), 0, 'save button without the right');
assert.equal(await category('Aussehen der Verwaltung').count(), 0, 'installation-wide category without the right');
await images('no-right', 'Ohne das Recht zum Ändern: nur ansehen, keine Felder, kein Speichern.');
await p.unrouteAll({ behavior: 'ignoreErrors' });

await p.goto(`${BASE}/admin/settings/branding`);
await heading('Branding').waitFor();
await useWideFont(p);
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'branding scrolls sideways with a wide font');

await browser.close();
assert.deepEqual(errors, [], errors.join('\n'));
console.log('Browser E2E settings green.');
