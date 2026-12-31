// Browser E2E: drafts as tiles or list with a small preview of each mail (card CB582188). Started by scripts/e2e.sh
// (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK). With GALLERY_IMAGES=<dir> it also writes the images (390 px and
// desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, useWideFont, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, GALLERY_IMAGES: IMAGES } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await ctx.newPage();
// The preview blocks what the mail would fetch, and says so on the console; 4xx are produced on purpose.
p.on('console', (m) => m.type() === 'error' && !/status of [45]\d\d|violates|sandboxed|ERR_FAILED/i.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));
// What reaches the network: the browser reports a request its content policy blocks, but never sends it, so it
// passes no route and never finishes.
const foreign = [];
await ctx.route((url) => !url.href.startsWith(BASE), (route) => { foreign.push(route.request().url()); return route.abort(); });
ctx.on('requestfinished', (r) => !r.url().startsWith(BASE) && !r.url().startsWith('data:') && foreign.push(r.url()));

const h1 = () => p.locator('h1').filter({ hasText: 'Entwürfe' }).first().waitFor();
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const view = (name) => button(name, p.getByRole('group', { name: 'Ansicht' }));
const list = (kind) => p.locator(`ul[data-view="${kind}"]`);
const entries = () => p.locator('ul[data-view] > li');
const entry = (subject) => entries().filter({ has: p.getByRole('link', { name: subject }) });
const tick = (subject) => p.getByRole('checkbox', { name: `Entwurf „${subject}“ auswählen`, exact: true });
const bar = () => p.getByTestId('selection-bar');
const preview = (subject) => entry(subject).frameLocator(`iframe[title="Vorschau: ${subject}"]`);

// `show` scrolls that draft into the middle before each picture.
async function images(name, show) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    await p.evaluate(() => new Promise((done) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(done)), 800)));
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    if (show) await entry(show).evaluate((el) => el.scrollIntoView({ block: 'center' }));
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').first().waitFor();
const { post } = await verwaltungsApi(ctx, BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });

// ---------------------------------------------------------------- No drafts yet
await p.goto(`${BASE}/admin/drafts`);
await h1();
await p.getByText('Noch kein Entwurf.').waitFor();
assert.equal((await p.locator('main').innerText()).match(/Versände/g).length, 1, 'where sent newsletters are is said once');
assert.equal(await p.getByRole('group', { name: 'Ansicht' }).count(), 0, 'nothing to switch without drafts');
await images('empty');

// ---------------------------------------------------------------- Tiles with the own mail
const LONG = 'Grippeschutzimpfungssprechstundenterminvergabe: ab sofort jeden Dienstag und Donnerstag ohne Wartezeit am Empfang';
const letter = (title, line, color) => `<div style="font-family:Helvetica,Arial,sans-serif;max-width:600px;margin:0 auto">
<div style="background:${color};color:#fff;padding:36px 28px;font-size:30px;font-weight:bold">${title}</div>
<div style="padding:24px 28px;font-size:18px;line-height:1.6"><p>Guten Tag,</p><p>${line}</p>
<p style="margin:28px 0"><span style="background:${color};color:#fff;padding:14px 26px;border-radius:8px;display:inline-block">Termin vereinbaren</span></p>
<p>Ihre Beispielpraxis</p></div></div>`;
const drafts = [
  ['Herbstsprechstunde: neue Zeiten', 'Herbst', 'Ab November sind wir auch am Mittwochnachmittag für Sie da.', '#9a3412'],
  ['Praxis geschlossen am Brückentag', 'Brückentag', 'Am Freitag nach Himmelfahrt bleibt die Praxis geschlossen.', '#0054a3'],
  [LONG, 'Grippeschutz', 'Die Impfung ist jetzt da. Kommen Sie ohne Termin vorbei.', '#166534'],
];
await post('import', { ausfuehren: true, dateien: [{ art: 'angemeldet', name: 'x.csv', inhalt: 'Email Address\nanna.beispiel@example.test\nben.beispiel@example.test\ncarla.beispiel@example.test\n' }] });
const PHOTO = '<img src="https://bilder.example.test/team.jpg" alt="Foto vom Team" width="600" height="300" style="display:block;max-width:100%;height:auto;margin:0 auto">';
// A logo styled like the pictures from "Medien" and the mail builder.
const LOGO = '<img src="https://bilder.example.test/logo.png" alt="Logo der Praxis" width="120" height="40" style="display:block;width:100%;max-width:120px;height:auto;border:0">';
for (const [betreff, title, line, color] of drafts) await post('campaigns', { betreff, text: line, html: (title === 'Herbst' ? PHOTO : title === 'Brückentag' ? LOGO : '') + letter(title, line, color) });
// Everything a mail could fetch: none of it may be requested by the preview.
const tracked = await post('campaigns', {
  betreff: 'Rezepte bestellen ohne Wartezeit',
  text: 'Rezepte',
  html: `<link rel="stylesheet" href="https://tracker.example.test/a.css"><style>@import url(https://tracker.example.test/b.css);
body{background:url(https://tracker.example.test/bg.png)}</style>${letter('Rezepte', 'Bestellen Sie Ihr Rezept vorab.', '#7c2d92')}
<img src="https://tracker.example.test/pixel.png" alt="Foto der Anmeldung" width="540" height="180"><iframe src="https://tracker.example.test/f"></iframe>`,
});
await post(`campaigns/${tracked.id}/test`);

await p.goto(`${BASE}/admin/drafts`);
await h1();
await list('tiles').waitFor();
assert.equal(await view('Kacheln').getAttribute('aria-pressed'), 'true', 'tiles are the first view');
assert.equal(await entries().count(), 4);
await preview('Rezepte bestellen ohne Wartezeit').getByText('Bestellen Sie Ihr Rezept vorab.').waitFor();
await preview('Praxis geschlossen am Brückentag').getByText('Am Freitag nach Himmelfahrt').waitFor();
await p.waitForTimeout(1000);
assert.deepEqual(foreign, [], 'the preview loads nothing from elsewhere');
// A picture that is not loaded shows as a calm placeholder of its own size, so the mail below stays in sight.
for (const [subject, alt, ratio, widest, below] of [
  ['Herbstsprechstunde: neue Zeiten', 'Foto vom Team', 600 / 300, 600, 'Herbst'],
  ['Praxis geschlossen am Brückentag', 'Logo der Praxis', 120 / 40, 120, 'Brückentag'],
  ['Rezepte bestellen ohne Wartezeit', 'Foto der Anmeldung', 540 / 180, 540, null],
]) {
  const picture = preview(subject).getByRole('img', { name: alt });
  const shown = await picture.evaluate((img) => {
    const r = img.getBoundingClientRect();
    return { placeholder: img.currentSrc.startsWith('data:image/svg+xml'), loaded: img.complete && img.naturalWidth > 0, width: r.width, height: r.height };
  });
  assert.ok(shown.placeholder && shown.loaded, `${subject}: no placeholder ${JSON.stringify(shown)}`);
  assert.ok(shown.width > 0 && shown.width <= widest && Math.abs(shown.height - shown.width / ratio) <= 2, `${subject}: wrong size ${JSON.stringify(shown)}`);
  if (!below) continue;
  const head = await preview(subject).getByText(below, { exact: true }).evaluate((el) => ({ bottom: el.getBoundingClientRect().bottom, visible: window.innerHeight }));
  assert.ok(head.bottom <= head.visible, `${subject}: the head of the mail is out of sight ${JSON.stringify(head)}`);
}
const rezepte = entry('Rezepte bestellen ohne Wartezeit');
for (const text of ['Alle Abonnenten', 'Test-Mail verschickt', 'Geändert von Clara Chef']) await rezepte.getByText(text).first().waitFor();
await entry('Praxis geschlossen am Brückentag').getByText('Noch nicht getestet').waitFor();
await images('tiles');
if (IMAGES) await images('photo-mail', 'Herbstsprechstunde: neue Zeiten');

/** A long subject stays inside its entry, at most on two lines, also in the wider font of a Linux browser. */
async function longSubjectFits(where) {
  for (const viewport of [DESKTOP, PHONE]) {
    await p.setViewportSize(viewport);
    const box = await entry(LONG).getByTestId('subject').evaluate((el) => {
      const li = el.closest('li').getBoundingClientRect();
      const r = el.getBoundingClientRect();
      return { inside: r.left >= li.left && r.right <= li.right, lines: Math.round(r.height / parseFloat(getComputedStyle(el).lineHeight)), title: el.title };
    });
    assert.ok(box.inside && box.lines <= 2 && box.title === LONG, `long subject ${where} ${viewport.width}: ${JSON.stringify(box)}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${where} scrolls sideways at ${viewport.width}`);
  }
  await p.setViewportSize(DESKTOP);
}

/** Tick and bar work the same in this view. */
async function ticking(where) {
  assert.equal(await p.locator('main [data-slot="checkbox"]').count(), 0, `${where}: no ticks before „Auswählen“`);
  await button('Auswählen').click();
  await tick('Praxis geschlossen am Brückentag').click();
  await bar().getByText('1 ausgewählt', { exact: true }).waitFor();
  await button('Löschen', bar()).waitFor();
  assert.ok(p.url().endsWith('/admin/drafts'), `${where}: ticking does not open the draft`);
  await p.getByRole('checkbox', { name: 'Alle auswählen' }).click();
  await bar().getByText('4 ausgewählt', { exact: true }).waitFor();
  await p.getByRole('checkbox', { name: 'Alle auswählen' }).click();
  await bar().waitFor({ state: 'hidden' });
  await button('Fertig').click();
}
await ticking('tiles');
if (IMAGES) {
  await button('Auswählen').click();
  await tick('Praxis geschlossen am Brückentag').click();
  await bar().waitFor();
  await images('selected');
  await button('Fertig').click();
  await button('Filter').click();
  await p.getByRole('dialog').waitFor();
  await images('filter-dialog');
  await p.keyboard.press('Escape');
  await p.getByRole('dialog').waitFor({ state: 'hidden' });
}

// ---------------------------------------------------------------- List, and the choice stays after reloading
await view('Liste').click();
await list('list').waitFor();
await preview('Praxis geschlossen am Brückentag').getByText('Am Freitag nach Himmelfahrt').waitFor();
await p.reload();
await h1();
await list('list').waitFor();
assert.equal(await view('Liste').getAttribute('aria-pressed'), 'true', 'the list is still chosen after reloading');
for (const text of ['Alle Abonnenten', 'Test-Mail verschickt', 'Geändert von Clara Chef']) await rezepte.getByText(text).first().waitFor();
await images('list');
await ticking('list');
await useWideFont(p);
await longSubjectFits('list');
await view('Kacheln').click();
await longSubjectFits('tiles');
await p.reload();
await h1();
await list('tiles').waitFor();

// ---------------------------------------------------------------- Filter bar: search, state, changed by
const count = (n) => p.waitForFunction((n) => document.querySelectorAll('ul[data-view] > li').length === n, n);
await p.getByLabel('Betreff suchen').fill('brücken');
await count(1);
await p.getByLabel('Betreff suchen').fill('');
await count(4);
await button('Auswählen').click();
await tick('Praxis geschlossen am Brückentag').click();
await button('Filter').click();
await button('Stand', p.getByRole('dialog')).click();
await button('Test-Mail verschickt', p.getByRole('dialog')).click();
await count(1);
await bar().waitFor({ state: 'hidden' });
await images('filtered');
await button('Stand entfernen').click();
await count(4);
await button('Filter').click();
await button('Geändert von', p.getByRole('dialog')).click();
await button('Clara Chef', p.getByRole('dialog')).click();
await count(4);
await p.getByLabel('Betreff suchen').fill('gibt es nicht');
await p.getByText('Keine Entwürfe passen zu Suche und Filter.').waitFor();
await button('Alle Entwürfe anzeigen').click();
await count(4);

// ---------------------------------------------------------------- While loading: nothing moves when the drafts arrive
const listed = /\/admin\/api\/campaigns(\?|$)/;
const box = (selector) => p.locator(selector).first().evaluate((el) => { const r = el.getBoundingClientRect(); return { top: r.top, height: r.height }; });
for (const [kind, name] of [['tiles', 'Kacheln'], ['list', 'Liste']]) {
  await view(name).click();
  for (const viewport of [DESKTOP, PHONE]) {
    await p.setViewportSize(viewport);
    let release;
    const held = new Promise((done) => (release = done));
    await p.route(listed, async (route) => { await held; await route.continue().catch(() => {}); });
    await p.reload();
    await h1();
    await p.getByTestId('platzhalter').waitFor();
    // Pictures first, so they show the real font.
    if (viewport === PHONE && IMAGES) await images(`loading-${kind}`);
    await p.setViewportSize(viewport);
    // As wide as on a Linux browser: there the toolbar wraps first. The reload drops the style each time.
    await useWideFont(p);
    await p.waitForTimeout(500);
    const before = await box('[data-testid="platzhalter"] [data-placeholder]');
    release();
    await list(kind).waitFor();
    await p.waitForTimeout(500);
    const after = await box('ul[data-view] > li');
    assert.ok(Math.abs(after.top - before.top) <= 2, `${kind} ${viewport.width}: the first entry moves from ${before.top} to ${after.top}`);
    if (kind === 'list') assert.ok(Math.abs(after.height - before.height) <= 24, `list ${viewport.width}: placeholder ${before.height} high, entry ${after.height}`);
    await p.unroute(listed);
  }
  await p.setViewportSize(DESKTOP);
}
await view('Kacheln').click();

// ---------------------------------------------------------------- At most 24 at once; a preview that fails
for (let i = 1; i <= 22; i++) await post('campaigns', { betreff: `Weiterer Entwurf ${i}`, text: 'Guten Tag.' });
await p.reload();
await h1();
await count(24);
await button('Mehr laden').click();
await count(26);
await p.route('**/admin/thumbnail/*', (route) => route.fulfill({ status: 500, body: 'no' }));
await p.reload();
await h1();
await entry('Weiterer Entwurf 22').getByTestId('preview-failed').waitFor();
if (IMAGES) await images('preview-failed');
await p.unroute('**/admin/thumbnail/*');

// ---------------------------------------------------------------- Load error (pictures)
if (IMAGES) {
  await p.route(listed, (route) => route.fulfill({ status: 500, body: 'no' }));
  await p.reload();
  await button('Erneut versuchen').waitFor();
  await images('load-error');
  await p.unroute(listed);
}

// ---------------------------------------------------------------- A tile opens its draft
await p.reload();
await h1();
await entry('Weiterer Entwurf 22').getByRole('link').click();
await p.getByLabel('Betreff').first().waitFor();
assert.match(p.url(), /\/admin\/drafts\/\d+$/);

await browser.close();
assert.deepEqual(errors, []);
console.log('Browser E2E draft gallery green.');
