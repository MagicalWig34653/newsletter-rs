// Browser E2E: every overview page of the administration fits a laptop screen without scrolling the page (card
// CF59EC27). Lists may scroll inside their own area; head and actions stay on screen. The long forms (settings, own
// account) are not overview pages: their heights are printed, not checked. Started by scripts/e2e.sh (own instance;
// sets BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK). With LAYOUT_IMAGES=<dir> it also writes one image per page, size
// and colour scheme (only what fits on the screen). LAYOUT_REPORT_ONLY=1 measures and takes images without failing.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi, link, useWideFont } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, LAYOUT_IMAGES: IMAGES, LAYOUT_REPORT_ONLY } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK, 'environment incomplete');
const SIZES = [{ width: 1440, height: 900 }, { width: 1280, height: 800 }];
const ADMIN = 'chef@example.test';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const { mail } = postfach(API);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: SIZES[1] });
const p = await ctx.newPage();
p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)|Blocked script execution/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post, get } = await verwaltungsApi(ctx, BASE);

// ---------------------------------------------------------------- Data as after some months of use
const [host, port] = SMTP_ADDR.split(':');
const server = (bezeichnung, standard) => ({ bezeichnung, host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard });
await post('mailserver', server('Praxis-Postfach', true));
await post('mailserver', server('Aktionen', false));
const tags = [];
for (const name of ['Kartenverkauf', 'Sommerfest', 'Rückenkurs', 'Ernährung', 'Laufgruppe', 'Vorträge', 'Kinderturnen', 'Aktionstage', ...Array.from({ length: 16 }, (_, i) => `Kursgruppe ${i + 1}`)]) {
  tags.push((await post('tags', { name })).id);
}
const recipients = [];
for (let i = 1; i <= 60; i++) recipients.push(`person${String(i).padStart(2, '0')}.beispiel@example.test`);
for (const email of recipients) await post('empfaenger', { email });
// One confirmed address, so that a release reaches somebody.
const reader = await (await browser.newContext({ locale: 'de-DE' })).newPage();
await reader.goto(link(await mail(recipients[0], 'Bitte bestätigen Sie'), '/bestaetigen'));
await reader.click('button[type=submit]');
await reader.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
await reader.context().close();

for (const [name, tag] of [['Website', tags[0]], ['Sommerfest-Anmeldung', tags[1]], ['Kursliste', tags[2]], ['Vortragsreihe', tags[5]], ['Laufgruppe', tags[4]], ['Kinderturnen', tags[6]], ['Aktionstage', tags[7]], ['Ernährungsberatung', tags[3]], ['Herbstkurs', tags[8]], ['Winterkurs', tags[9]]]) {
  await post('ways', { name, tag_id: tag, integration: 'php', confirmation_mail: false });
}

const body = Array.from({ length: 12 }, (_, i) => `Absatz ${i + 1}: Neues aus der Beispielpraxis, mit Terminen und Hinweisen für die nächsten Wochen.`).join('\n\n');
const html = `<h1>Neues aus der Praxis</h1>${body.split('\n\n').map((t) => `<p>${t}</p>`).join('')}`;
const test = async (id, subject) => {
  await post(`versaende/${id}/test`);
  return (await mail(ADMIN, subject)).match(/\b(\d{6})\b/)[1];
};
let campaign;
for (const betreff of ['Frühlingsfest im April', 'Neue Kurse ab Mai', 'Sommeröffnungszeiten', 'Rückblick Aktionstag', 'Herbstprogramm', 'Ferienzeiten', 'Neues Team', 'Wandertag', 'Laufgruppe startet', 'Vortrag Schlaf', 'Kinderturnen', 'Rezept des Monats']) {
  const { id } = await post('versaende', { betreff, text: body });
  await post(`versaende/${id}/freigeben`, { code: await test(id, betreff) });
  campaign = id;
}
for (const betreff of ['Winterpause', 'Gutscheine zum Fest', 'Neue Vortragsreihe', 'Jahresrückblick', 'Kursplan Januar', ...Array.from({ length: 10 }, (_, i) => `Ideen für Ausgabe ${i + 1}`)]) {
  await post('versaende', { betreff, text: body });
}
// The draft with the most on its page: HTML version, tags to choose from, two mail servers and a tested state.
// Its subject is long on purpose: the page head must not grow with it and push the form off the screen.
const subject = 'Einladung zum Tag der offenen Tür mit Kursvorstellung und Vorträgen';
const draft = (await post('versaende', { betreff: subject, text: body, html })).id;
await test(draft, subject);

for (const name of ['Beispielverein Nord', 'Beispielwerkstatt Süd', 'Beispielladen Mitte']) await post('mandanten', { name });
await post('gruppen', { name: 'Theke', beschreibung: 'Pflegt die Empfängerliste', rechte: ['kontakte.lesen'] });
await post('gruppen', { name: 'Kursleitung', beschreibung: 'Schreibt die Newsletter', rechte: ['versand.lesen', 'versand.bearbeiten'] });
for (const [name, email] of [['Mia Muster', 'mia.muster@example.test'], ['Paula Pflege', 'paula.pflege@example.test'], ['Tom Theke', 'tom.theke@example.test'], ['Rita Redaktion', 'rita.redaktion@example.test']]) {
  await post('benutzer', { name, email, gruppen: ['Theke'] });
}

const firstRecipient = (await get('empfaenger')).zeilen?.[0]?.id ?? 1;
const person = (await get('benutzer')).benutzer?.[0]?.id ?? 1;

// ---------------------------------------------------------------- Measure every page
const ROUTES = [
  ['draft', `drafts/${draft}`],
  ['draft-new', 'drafts/neu'],
  ['overview', ''],
  ['recipients', 'empfaenger'],
  ['recipient', `empfaenger/${firstRecipient}`],
  ['tags', 'tags'],
  ['forms', 'formulare'],
  ['drafts', 'drafts'],
  ['campaigns', 'campaigns'],
  ['campaign', `campaigns/${campaign}`],
  ['import', 'import'],
  ['people', 'personen'],
  ['groups', 'personen/gruppen'],
  ['log', 'personen/protokoll'],
  ['person', `personen/person/${person}`],
  ['mail-servers', 'mailserver'],
  ['newsletters', 'newsletter'],
  ['server', 'server'],
  ['settings', 'einstellungen'],
  ['account', 'konto'],
];

// Some pages poll (mails still on their way), so a quiet network is waited for only briefly.
const quiet = (page) => page.waitForLoadState('networkidle', { timeout: 2000 }).catch(() => {});
const settle = async (page = p) => {
  await page.locator('main h1').first().waitFor();
  await quiet(page);
  // Every placeholder is gone (the preview keeps its own until the mail has arrived) and nothing is still flying in.
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]') &&
    !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
};

const LONG_FORMS = ['settings', 'account'];
const tooTall = [];
// One tab per size, side by side: half the time.
await Promise.all(SIZES.map(async (size) => {
  const page = await ctx.newPage();
  await page.setViewportSize(size);
  page.on('pageerror', (e) => errors.push(String(e)));
  for (const [name, path] of ROUTES) {
    await page.goto(`${BASE}/verwaltung/${path}`);
    await settle(page);
    const { height, width } = await page.evaluate(() => ({ height: document.documentElement.scrollHeight, width: document.documentElement.scrollWidth }));
    const label = `${name} ${size.width}x${size.height}`;
    console.log(`  ${label}: page height ${height}`);
    if (height > size.height && !LONG_FORMS.includes(name)) tooTall.push(`${label}: ${height - size.height} px too tall`);
    if (width > size.width) tooTall.push(`${label}: ${width - size.width} px too wide`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(page, mode);
      await foto(page, `${IMAGES}/${name}-${size.width}-${mode}.png`, {});
    }
    await setScreenshotColorScheme(page, 'light');
  }
  await page.close();
}));
tooTall.sort();
if (!LAYOUT_REPORT_ONLY) assert.deepEqual(tooTall, [], 'pages that need scrolling');

// ---------------------------------------------------------------- The draft: preview and every action on screen
// The draft is checked a second time in a wide font (see useWideFont).

/** Fully inside the window and not cut off by a scrolling area around it. */
async function onScreen(locator, what) {
  await locator.waitFor();
  const ok = await locator.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const events = el.style.pointerEvents;
    el.style.pointerEvents = 'auto'; // disabled buttons ignore the pointer, hit testing would look past them
    // Inset past rounded corners (hit testing follows the border radius).
    const points = [[r.left + 8, r.top + 8], [r.right - 8, r.top + 8], [r.left + 8, r.bottom - 8], [r.right - 8, r.bottom - 8]];
    const visible = r.width > 0 && r.top >= 0 && r.bottom <= window.innerHeight && points.every(([x, y]) => el.contains(document.elementFromPoint(x, y)));
    el.style.pointerEvents = events;
    return visible;
  });
  assert.ok(ok, `${what} is not fully on screen`);
}
if (!LAYOUT_REPORT_ONLY) {
  for (const [size, wide] of SIZES.flatMap((size) => [[size, false], [size, true]])) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/verwaltung/drafts/${draft}`);
    await settle();
    if (wide) await useWideFont(p);
    const at = `at ${size.width}x${size.height}${wide ? ' in a wide font' : ''}`;
    const preview = p.getByRole('region', { name: 'Vorschau' });
    await onScreen(preview, `preview ${at}`);
    await onScreen(preview.locator('iframe'), `mail view ${at}`);
    const mailHeight = (await preview.locator('iframe').boundingBox()).height;
    assert.ok(mailHeight >= 250, `mail view only ${mailHeight} px high ${at}`);
    await onScreen(p.getByLabel('Betreff'), `subject ${at}`);
    // The field the newsletter is written in: about as many lines as before the columns (14), and it can be pulled larger.
    const text = p.getByLabel('Text', { exact: true });
    const textHeight = (await text.boundingBox()).height;
    const wanted = size.height >= 900 ? 298 : 260;
    assert.ok(textHeight >= wanted, `text field only ${textHeight} px high ${at}, wanted ${wanted}`);
    await onScreen(p.getByText('HTML-Fassung (freiwillig)'), `HTML version toggle ${at}`); // not behind the save bar
    await onScreen(p.getByRole('button', { name: 'Speichern', exact: true }), `save ${at}`);
    await onScreen(p.getByLabel('Code aus der Test-Mail'), `code field ${at}`);
    await onScreen(p.getByRole('button', { name: /freigeben und versenden/i }), `release ${at}`);
    // Who gets it is said in one line; the tags to choose from open on request, without the page scrolling.
    const audience = p.getByRole('group', { name: 'Empfänger' });
    await onScreen(audience.getByText('Alle, die den Newsletter abonniert haben.'), `audience ${at}`);
    const tag = audience.getByRole('checkbox', { name: /Sommerfest/ });
    assert.equal(await tag.isVisible(), false, `tag choice open before it was asked for ${at}`);
    await audience.getByRole('button', { name: 'Tags wählen' }).click();
    // The tags open below the button: it and the sentence on who gets the mail stay where they were.
    await onScreen(audience.getByRole('button', { name: 'Auswahl schließen' }), `close the tag choice ${at}`);
    await onScreen(audience.getByText('Alle, die den Newsletter abonniert haben.'), `audience with the choice open ${at}`);
    await tag.scrollIntoViewIfNeeded();
    await onScreen(tag, `tag to choose ${at}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight), `page scrolls with the tag choice open ${at}`);
    await audience.getByRole('button', { name: 'Auswahl schließen' }).click();
    await tag.waitFor({ state: 'hidden' });
    // Pulling the corner of the text field makes it larger; the page still does not scroll.
    await text.scrollIntoViewIfNeeded();
    const box = await text.boundingBox();
    await p.mouse.move(box.x + box.width - 3, box.y + box.height - 3);
    await p.mouse.down();
    await p.mouse.move(box.x + box.width - 3, box.y + box.height + 117, { steps: 6 });
    await p.mouse.up();
    const pulled = (await text.boundingBox()).height;
    assert.ok(pulled >= box.height + 100, `text field cannot be pulled larger ${at}: ${box.height} -> ${pulled}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight), `page scrolls after pulling the text field ${at}`);
    await onScreen(p.getByRole('button', { name: 'Speichern', exact: true }), `save after pulling ${at}`);
  }
  // Who may only look gets the preview, and all of it: down to the note below the mail.
  await post('gruppen', { name: 'Nur lesen', beschreibung: 'Darf nur ansehen', rechte: ['versand.lesen'] });
  await post('benutzer', { name: 'Nora Nur', email: 'nora.nur@example.test', gruppen: ['Nur lesen'] });
  const viewer = await (await browser.newContext({ locale: 'de-DE', viewport: SIZES[1] })).newPage();
  await passkeyEinrichten(viewer, (await mail('nora.nur@example.test', '')).match(/https?:\/\/\S+/)[0]);
  await viewer.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  for (const size of SIZES) {
    await viewer.setViewportSize(size);
    await viewer.goto(`${BASE}/verwaltung/drafts/${draft}`);
    const preview = viewer.getByRole('region', { name: 'Vorschau' });
    const at = `for a viewer at ${size.width}x${size.height}`;
    await onScreen(preview.locator('iframe'), `mail view ${at}`);
    await onScreen(preview.getByText('Mailprogramme stellen manches anders dar.'), `note below the mail ${at}`);
    assert.ok(await viewer.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight), `page scrolls ${at}`);
  }
  await viewer.context().close();
  // A long list scrolls in its own area: the last row is reachable and the page stays where it is.
  await p.setViewportSize(SIZES[1]);
  await p.goto(`${BASE}/verwaltung/empfaenger`);
  await settle();
  const last = p.getByRole('table').getByRole('row').last();
  await last.scrollIntoViewIfNeeded();
  await onScreen(last.getByRole('link').first(), 'last recipient after scrolling the list');
  assert.equal(await p.evaluate(() => window.scrollY), 0, 'the page scrolled instead of the list');
  await onScreen(p.getByRole('button', { name: 'Empfänger hinzufügen' }), 'action of the recipient list');

  // ---------------------------------------------------------------- The sidebar collapses to icons (card 9C68877E)
  const sidebar = p.getByRole('complementary', { name: 'Seitenleiste' });
  const widthOf = async (locator) => Math.round((await locator.boundingBox()).width);
  const sidebarIs = (wanted) => p.waitForFunction((w) => Math.round(document.querySelector('#leiste').getBoundingClientRect().width) === w, wanted, { timeout: 5000 })
    .catch(async () => assert.fail(`sidebar is ${await widthOf(sidebar)} px wide, wanted ${wanted}`));
  await p.goto(`${BASE}/verwaltung/drafts/${draft}`);
  await settle();
  await sidebarIs(256);
  await p.getByRole('button', { name: 'Seitenleiste einklappen' }).click();
  await sidebarIs(64);
  // Only icons, but every entry keeps its name and says it in a tooltip, with the mouse and with the keyboard.
  const entry = sidebar.getByRole('link', { name: 'Empfänger', exact: true });
  assert.ok((await widthOf(entry)) <= 48, 'collapsed entry is wider than the icon strip');
  await entry.hover();
  await p.getByRole('tooltip').filter({ hasText: 'Empfänger' }).waitFor();
  await p.mouse.move(600, 400);
  await p.getByRole('tooltip').waitFor({ state: 'hidden' });
  await sidebar.getByRole('link', { name: 'Tags', exact: true }).focus();
  await p.keyboard.press('Shift+Tab');
  await p.getByRole('tooltip').filter({ hasText: 'Empfänger' }).waitFor();
  // Which customer is open stays visible; changing it opens the sidebar at the choice.
  await onScreen(p.getByRole('banner').getByText('Standard'), 'active customer with the sidebar collapsed');
  // Remembered across a reload.
  await p.reload();
  await settle();
  await sidebarIs(64);
  await sidebar.getByRole('button', { name: /^Newsletter wechseln/ }).click();
  await sidebarIs(256);
  await p.waitForFunction(() => document.activeElement === document.querySelector('#leiste select'), null, { timeout: 5000 });
  // Keyboard shortcut, both ways.
  await p.locator('main').focus();
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(64);
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(256);
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(64);
  // The single draft takes the whole width, also on a large screen; the page still does not scroll.
  for (const size of [{ width: 1920, height: 1080 }, ...SIZES]) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/verwaltung/drafts/${draft}`);
    await settle();
    for (const sidebarWidth of [64, 256]) {
      await sidebarIs(sidebarWidth);
      const at = `at ${size.width}x${size.height} with the sidebar ${sidebarWidth} px`;
      assert.equal(await widthOf(p.locator('main')), size.width - sidebarWidth, `draft does not use the whole width ${at}`);
      assert.ok(await p.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight && document.documentElement.scrollWidth <= window.innerWidth), `page scrolls ${at}`);
      await onScreen(p.getByRole('button', { name: 'Speichern', exact: true }), `save ${at}`);
      await onScreen(p.getByRole('button', { name: /freigeben und versenden/i }), `release ${at}`);
      await p.keyboard.press('ControlOrMeta+b');
    }
  }
  await sidebarIs(64);
  // On the phone nothing changes: the menu opens as a drawer with names, whatever was remembered for the laptop.
  await p.setViewportSize({ width: 390, height: 844 });
  await p.goto(`${BASE}/verwaltung/drafts/${draft}`);
  await settle();
  assert.equal(await p.getByRole('button', { name: /Seitenleiste (ein|aus)klappen/ }).count(), 0, 'collapse button on the phone');
  await p.getByRole('button', { name: 'Navigation öffnen' }).click();
  await p.waitForFunction(() => document.querySelector('#leiste').getBoundingClientRect().left === 0, null, { timeout: 5000 }); // slid in
  await sidebarIs(256);
  await onScreen(sidebar.getByText('Empfänger', { exact: true }), 'entry name in the phone drawer');
  await onScreen(sidebar.getByRole('combobox', { name: 'Newsletter', exact: true }), 'customer choice in the phone drawer');
  await p.keyboard.press('Escape');
  await p.setViewportSize(SIZES[1]);
  await p.goto(`${BASE}/verwaltung/`);
  await settle();
  await p.getByRole('button', { name: 'Seitenleiste ausklappen' }).click();
  await sidebarIs(256);
}

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('ok layout: every page fits the screen');
