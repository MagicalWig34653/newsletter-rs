// Browser E2E: every overview page of the administration fits a laptop screen without scrolling the page (card
// CF59EC27). Lists may scroll inside their own area; head and actions stay on screen. The long forms (settings, own
// account) are not overview pages: their heights are printed, not checked. Started by scripts/e2e.sh (own instance;
// sets BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK). With LAYOUT_IMAGES=<dir> it also writes one image per page, size
// and colour scheme (only what fits on the screen). LAYOUT_REPORT_ONLY=1 measures and takes images without failing.
// With RELEASE_IMAGES=<dir> (make release-images) it takes every page of the administration instead, laptop, tablet and
// phone, light and dark, with dialogs, tabs, the empty and the loading lists, and stops there.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi, link, useWideFont, menuOf, mailView } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, LAYOUT_IMAGES: IMAGES, LAYOUT_REPORT_ONLY, RELEASE_IMAGES } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK, 'environment incomplete');
const SIZES = [{ width: 1440, height: 900 }, { width: 1280, height: 800 }];
const ADMIN = 'chef@example.test';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

// Native controls (file inputs) follow the browser language, not the page locale; the pictures show them in German.
const browser = await chromium.launch(RELEASE_IMAGES ? { args: ['--lang=de-DE'], env: { ...process.env, LANG: 'de_DE.UTF-8', LANGUAGE: 'de' } } : {});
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

// Some pages poll (mails still on their way), so a quiet network is waited for only briefly.
const quiet = (page) => page.waitForLoadState('networkidle', { timeout: 2000 }).catch(() => {});
const settle = async (page = p) => {
  await page.locator('main h1').first().waitFor();
  await quiet(page);
  // Every placeholder is gone (the preview keeps its own until the mail has arrived) and nothing is still flying in.
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]') &&
    !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
};

const DEVICES = {
  laptop: { viewport: SIZES[0] },
  tablet: { viewport: { width: 820, height: 1180 }, hasTouch: true },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true },
};
const lists = ['', 'recipients', 'tags', 'forms', 'drafts', 'campaigns', 'media', 'templates', 'senders', 'mail-servers', 'people', 'audit-log'];
// Release pictures of every list with nothing entered yet, and while its data never arrives.
if (RELEASE_IMAGES) {
  mkdirSync(RELEASE_IMAGES, { recursive: true });
  const storageState = await ctx.storageState();
  for (const [device, options] of Object.entries(DEVICES)) {
    for (const state of ['empty', 'loading']) {
      const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, storageState });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(String(e)));
      if (state === 'loading') await page.route(/\/admin\/api\/(?!session)/, () => {});
      for (const path of lists) {
        await page.goto(`${BASE}/admin/${path}`);
        if (state === 'empty') await settle(page);
        else await page.waitForTimeout(1200);
        for (const mode of ['light', 'dark']) {
          await setScreenshotColorScheme(page, mode);
          await foto(page, `${RELEASE_IMAGES}/${state}-${path || 'overview'}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
        }
      }
      await context.close();
    }
  }
}

// ---------------------------------------------------------------- Data as after some months of use
const [host, port] = SMTP_ADDR.split(':');
const server = (bezeichnung, standard) => ({ bezeichnung, host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard });
await post('mail-servers', server('Praxis-Postfach', true));
await post('mail-servers', server('Aktionen', false));
const tags = [];
for (const name of ['Kartenverkauf', 'Sommerfest', 'Rückenkurs', 'Ernährung', 'Laufgruppe', 'Vorträge', 'Kinderturnen', 'Aktionstage', ...Array.from({ length: 16 }, (_, i) => `Kursgruppe ${i + 1}`)]) {
  tags.push((await post('tags', { name })).id);
}
const recipients = [];
for (let i = 1; i <= 60; i++) recipients.push(`person${String(i).padStart(2, '0')}.beispiel@example.test`);
for (const email of recipients) await post('recipients', { email });
// One confirmed address, so that a release reaches somebody.
const reader = await (await browser.newContext({ locale: 'de-DE' })).newPage();
await reader.goto(link(await mail(recipients[0], 'Bitte bestätigen Sie'), '/confirm'));
await reader.click('button[type=submit]');
await reader.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
await reader.context().close();

for (const [name, tag] of [['Website', tags[0]], ['Sommerfest-Anmeldung', tags[1]], ['Kursliste', tags[2]], ['Vortragsreihe', tags[5]], ['Laufgruppe', tags[4]], ['Kinderturnen', tags[6]], ['Aktionstage', tags[7]], ['Ernährungsberatung', tags[3]], ['Herbstkurs', tags[8]], ['Winterkurs', tags[9]]]) {
  await post('ways', { name, tag_id: tag, integration: 'php', confirmation_mail: false });
}

const body = Array.from({ length: 12 }, (_, i) => `Absatz ${i + 1}: Neues aus der Beispielpraxis, mit Terminen und Hinweisen für die nächsten Wochen.`).join('\n\n');
const html = `<h1>Neues aus der Praxis</h1>${body.split('\n\n').map((t) => `<p>${t}</p>`).join('')}`;
const test = async (id, subject) => {
  await post(`campaigns/${id}/test`);
  return (await mail(ADMIN, subject)).match(/\b(\d{6})\b/)[1];
};
let campaign;
for (const betreff of ['Frühlingsfest im April', 'Neue Kurse ab Mai', 'Sommeröffnungszeiten', 'Rückblick Aktionstag', 'Herbstprogramm', 'Ferienzeiten', 'Neues Team', 'Wandertag', 'Laufgruppe startet', 'Vortrag Schlaf', 'Kinderturnen', 'Rezept des Monats']) {
  const { id } = await post('campaigns', { betreff, text: body });
  await post(`campaigns/${id}/release`, { code: await test(id, betreff) });
  campaign = id;
}
for (const betreff of ['Winterpause', 'Gutscheine zum Fest', 'Neue Vortragsreihe', 'Jahresrückblick', 'Kursplan Januar', ...Array.from({ length: 10 }, (_, i) => `Ideen für Ausgabe ${i + 1}`)]) {
  await post('campaigns', { betreff, text: body });
}
// The draft with the most on its page: HTML version, tags to choose from, two mail servers and a tested state.
// Its subject is long on purpose: the page head must not grow with it and push the form off the screen.
const subject = 'Einladung zum Tag der offenen Tür mit Kursvorstellung und Vorträgen';
const draft = (await post('campaigns', { betreff: subject, text: body, html })).id;
await test(draft, subject);

for (const name of ['Beispielverein Nord', 'Beispielwerkstatt Süd', 'Beispielladen Mitte']) await post('customers', { name });
await post('roles', { name: 'Theke', description: 'Pflegt die Empfängerliste', rights: ['kontakte.lesen'] });
await post('roles', { name: 'Kursleitung', description: 'Schreibt die Newsletter', rights: ['versand.lesen', 'versand.bearbeiten'] });
for (const [name, email] of [['Mia Muster', 'mia.muster@example.test'], ['Paula Pflege', 'paula.pflege@example.test'], ['Tom Theke', 'tom.theke@example.test'], ['Rita Redaktion', 'rita.redaktion@example.test']]) {
  await post('users', { name, email, roles: ['Theke'] });
}

const firstRecipient = (await get('recipients')).zeilen?.[0]?.id ?? 1;
const person = (await get('users')).benutzer?.[0]?.id ?? 1;

// ---------------------------------------------------------------- The menu in fixed groups (card 9F055689)
const MENU = [
  ['', ['Übersicht']],
  ['Adressen', ['Empfänger', 'Tags', 'Formulare', 'Import']],
  ['E-Mails', ['Entwürfe', 'Versände', 'Vorlagen', 'Medien', 'Mails an Leser']],
  ['Verwaltung', ['Absender', 'Personen & Rechte', 'Mailserver', 'Domains & Website', 'Newsletter', 'Server', 'Protokoll', 'Schutz vor Bots', 'Einstellungen']],
];
{
  const nav = p.getByRole('navigation', { name: 'Hauptnavigation' });
  const headings = MENU.map(([name]) => name).filter(Boolean);
  const shownHeadings = () => nav.evaluate((el, names) => [...el.querySelectorAll('div')]
    .filter((d) => names.includes(d.textContent.trim()) && !d.querySelector('a') && d.getBoundingClientRect().height > 1)
    .map((d) => d.textContent.trim()), headings);
  const shoot = async (name) => {
    if (!IMAGES) return;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/menu-${name}-${mode}.png`, { voll: false });
    }
    await setScreenshotColorScheme(p, 'light');
  };
  await p.setViewportSize({ width: 1280, height: 1100 });
  await p.goto(`${BASE}/admin/drafts`);
  await nav.getByRole('link', { name: 'Empfänger' }).waitFor();
  await shoot('desktop');
  await p.getByRole('button', { name: 'Seitenleiste einklappen' }).click();
  await p.waitForFunction(() => document.querySelector('#leiste').getBoundingClientRect().width === 64);
  await shoot('strip');
  const strip = { menu: await menuOf(p), headings: await shownHeadings() };
  await p.getByRole('button', { name: 'Seitenleiste ausklappen' }).click();
  await p.setViewportSize({ width: 390, height: 1140 });
  await p.getByRole('button', { name: 'Navigation öffnen' }).click();
  await p.waitForFunction(() => document.querySelector('#leiste').getBoundingClientRect().left === 0);
  await shoot('phone');
  assert.deepEqual(await menuOf(p), MENU, 'menu groups in the phone drawer');
  assert.deepEqual(await shownHeadings(), headings, 'headings in the phone drawer');
  await p.keyboard.press('Escape');
  await p.setViewportSize({ width: 1280, height: 1100 });
  assert.deepEqual(await menuOf(p), MENU, 'menu groups on the laptop');
  assert.deepEqual(await shownHeadings(), headings, 'headings on the laptop');
  assert.deepEqual(strip.menu, MENU, 'menu groups in the icon strip');
  assert.deepEqual(strip.headings, [], 'no heading text in the icon strip');
}

// ---------------------------------------------------------------- Measure every page
const ROUTES = [
  ['draft', `drafts/${draft}`],
  ['draft-new', 'drafts/new'],
  ['overview', ''],
  ['recipients', 'recipients'],
  ['recipient', `recipients/${firstRecipient}`],
  ['tags', 'tags'],
  ['forms', 'forms'],
  ['drafts', 'drafts'],
  ['campaigns', 'campaigns'],
  ['media', 'media'],
  ['campaign', `campaigns/${campaign}`],
  ['import', 'import'],
  ['people', 'people'],
  ['groups', 'people/roles'],
  ['log', 'audit-log'],
  ['person', `people/person/${person}`],
  ['mail-servers', 'mail-servers'],
  ['bot-protection', 'bot-protection'],
  ['newsletters', 'newsletter'],
  ['server', 'server'],
  ['settings', 'settings'],
  ['domains', 'domains-and-website'],
  ['account', 'account'],
];

// ---------------------------------------------------------------- Every page, for the release pictures
if (RELEASE_IMAGES) {
  mkdirSync(RELEASE_IMAGES, { recursive: true });
  const picture = await ctx.newPage();
  await picture.setViewportSize({ width: 1200, height: 800 });
  for (const [file, title, colors] of [['sommerfest.png', 'Sommerfest im Garten', '#f4a259,#bc4b51'], ['wartezimmer.png', 'Unser neues Wartezimmer', '#5b8e7d,#8cb369'], ['logo.png', 'Beispielpraxis', '#0054a3,#2a7fd0']]) {
    await picture.setContent(`<body style="margin:0;height:100vh;display:grid;place-items:center;background:linear-gradient(135deg,${colors});font:700 80px -apple-system,sans-serif;color:#fff">${title}</body>`);
    await post('media', { filename: file, data: (await picture.screenshot()).toString('base64') });
  }
  await picture.close();
  await post('templates', { campaign: draft, name: 'Monatsbrief mit Terminen' });
  const planned = (await post('campaigns', { betreff: 'Neujahrsgruß', text: body })).id;
  await post(`campaigns/${planned}/release`, { code: await test(planned, 'Neujahrsgruß'), send_at: '2027-01-05T10:00' });
  await post('settings', { akzentfarbe: '#0054a3', contact_name: 'Beispielpraxis', contact_street: 'Beispielweg 1', contact_city: '12345 Beispielstadt', contact_email: 'empfang@example.test', datenschutz_url: 'https://praxis.example.test/datenschutz', impressum_url: 'https://praxis.example.test/impressum' });
  const sender = (await get('senders')).senders?.[0]?.id;
  const medium = (await get('media')).media?.[0]?.id;
  assert.ok(sender && medium, 'sender or medium missing for the detail pages');
  // Spread the sign-ups over the past weeks, so the overview charts show a course instead of one dot.
  const history = (set, where) => execFileSync('docker', ['exec', process.env.DB_CONTAINER, 'mariadb', '-uroot', `-p${process.env.DB_ROOT_PW ?? 'testpw'}`, process.env.DB_NAME,
    '-e', `UPDATE contacts SET ${set} WHERE email <> 'person01.beispiel@example.test' AND ${where}`]);
  const joined = (days) => `status = 'subscribed', signup_at = NOW(3) - INTERVAL ${days} DAY, confirmed_at = NOW(3) - INTERVAL ${days} DAY`;
  history(joined('(40 + id)'), 'id % 3 = 0');
  history(joined('(id * 7 % 29)'), 'id % 3 = 1 OR id % 6 = 2');
  history("status = 'unsubscribed', unsubscribed_at = NOW(3) - INTERVAL (id % 11) DAY", 'id % 13 = 3 AND confirmed_at IS NOT NULL');
  // The editor addresses carry the newsletter, so they are taken from the list itself.
  const list = await ctx.newPage();
  await list.goto(`${BASE}/admin/reader-mails`);
  await settle(list);
  const readerLinks = await list.locator('main a[href*="reader-mails/"]').evaluateAll((all) => all.map((a) => a.getAttribute('href').split('/admin/')[1]));
  await list.close();
  const confirmMail = readerLinks.find((l) => /confirm$/.test(l));
  const signupPage = readerLinks.find((l) => /page_signup$/.test(l));
  assert.ok(confirmMail && signupPage, `editor links missing: ${readerLinks.join(', ')}`);
  const pages = [
    ...ROUTES,
    ['templates', 'templates'],
    ['medium', `media/${medium}`],
    ['reader-mails', 'reader-mails'],
    ['reader-mail-confirm', confirmMail],
    ['reader-page-signup', signupPage],
    ['senders', 'senders'],
    ['sender', `senders/${sender}`],
    ['settings-branding', 'settings/branding'],
    ['settings-signup', 'settings/signup'],
    ['settings-sending', 'settings/sending'],
    ['settings-contact', 'settings/contact'],
    ['settings-assign', 'settings/assign'],
    ['settings-admin', 'settings/admin-appearance'],
  ];
  const login = await ctx.storageState();
  for (const [device, options] of Object.entries(DEVICES)) {
    for (const [signedIn, list] of [[true, pages], [false, [['sign-in', '']]]]) {
      const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, ...(signedIn ? { storageState: login } : {}) });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(String(e)));
      for (const [name, path] of list) {
        await page.goto(`${BASE}/admin/${path}`);
        await (signedIn ? settle(page) : page.locator('h1').first().waitFor().then(() => quiet(page)));
        assert.notEqual(await page.locator('h1').first().innerText(), 'Seite nicht gefunden', `wrong address: ${path}`);
        assert.equal(await page.getByText('gibt es nicht').count(), 0, `error on the page: ${path}`);
        for (const mode of ['light', 'dark']) {
          await setScreenshotColorScheme(page, mode);
          // Phone and tablet pictures show the whole page, the laptop one what the screen shows.
          await foto(page, `${RELEASE_IMAGES}/${name}-${device}-${mode}.png`, { voll: device !== 'laptop', handy: device === 'phone' });
          if (device !== 'laptop') await page.setViewportSize(options.viewport);
        }
        const wide = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
        if (wide > 0) console.log(`  TOO WIDE ${name} ${device}: ${wide} px`);
      }
      await context.close();
    }
  }
  // Dialogs, tabs and the pages before sign-in: states that have no address of their own.
  const unsubscribed = (await get('recipients?statuses=unsubscribed')).empfaenger[0].id;
  await post('users', { name: 'Ada Muster', email: 'ada.muster@example.test', roles: ['Theke'] });
  const invite = link(await mail('ada.muster@example.test', 'Ihr Zugang'), '/setup');
  const registered = await (await ctx.request.post(`${BASE}/oauth/register`, { data: { client_name: 'Beispiel-Assistent', redirect_uris: ['https://assistent.example.test/zurueck'] } })).json();
  const connect = `${BASE}/oauth/authorize?${new URLSearchParams({ response_type: 'code', client_id: registered.client_id, redirect_uri: 'https://assistent.example.test/zurueck', code_challenge: 'E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM', code_challenge_method: 'S256', resource: `${BASE}/mcp`, state: 'bilder' })}`;
  const open = (path) => async (page) => {
    await page.goto(`${BASE}/admin/${path}`);
    await settle(page);
  };
  const dialog = (path, button) => async (page) => {
    await open(path)(page);
    await page.getByRole('button', button).first().click();
    await page.getByRole('dialog').waitFor();
    await quiet(page);
  };
  const failing = (page, pattern) => page.route(pattern, (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Das hat nicht geklappt. Bitte später noch einmal versuchen."}' }));
  const retryShown = async (page) => {
    const retry = page.getByRole('button', { name: 'Erneut versuchen' }).first();
    await retry.waitFor({ timeout: 10000 });
    // To the middle: a fixed bar at the bottom would cover a button at the edge.
    await retry.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    await quiet(page);
    // The server's general sentence does not say what failed (HIG, finding M1).
    assert.equal(await page.getByText('Das hat nicht geklappt.').filter({ visible: true }).count(), 0, `general error text: ${page.url()}`);
  };
  const failedPage = (path) => async (page) => {
    await failing(page, /\/admin\/api\/(?!session)/);
    await page.goto(`${BASE}/admin/${path}`);
    await retryShown(page);
    assert.ok(await page.locator('main h1').count(), `no page heading after a load error: ${path}`);
  };
  // `after`: the part loads only when it is opened, so the failure starts once the page is complete.
  const failedPart = (path, pattern, act, { after = false } = {}) => async (page) => {
    if (!after) await failing(page, pattern);
    await page.goto(`${BASE}/admin/${path}`);
    await page.locator('main h1').first().waitFor();
    await quiet(page);
    if (after) await failing(page, pattern);
    await act?.(page);
    await retryShown(page);
  };
  const atHeading = (url, then, fail) => async (page) => {
    if (fail) await failing(page, fail);
    await page.goto(url);
    await page.locator('h1').first().waitFor();
    await then?.(page);
    if (fail) await retryShown(page);
    await quiet(page);
  };
  const STATES = [
    [true, 'forms-new', dialog('forms', { name: 'Neues Formular' })],
    [true, 'forms-edit', dialog('forms', { name: /bearbeiten$/ })],
    [true, 'forms-code', dialog('forms', { name: /^Einbau und Test für/ })],
    [true, 'sender-new', dialog('senders', { name: 'Absender anlegen' })],
    [true, 'sender-edit', dialog('senders', { name: /bearbeiten$/ })],
    [true, 'mail-server-new', dialog('mail-servers', { name: 'Mailserver anlegen' })],
    [true, 'mail-server-edit', dialog('mail-servers', { name: /bearbeiten$/ })],
    [true, 'person-new', dialog('people', { name: 'Person anlegen' })],
    [true, 'appearance-pick-image', dialog('settings/admin-appearance', { name: 'Bild wählen' })],
    ...['forms', 'sensitivity', 'addresses'].map((tab) => [true, `bot-protection-${tab}`, async (page) => {
      await open('bot-protection')(page);
      await page.locator(`#bot-tab-${tab}`).click();
      await settle(page);
    }]),
    [true, 'compare-sends', async (page) => {
      await open('')(page);
      await page.getByTestId('chart-open-sends').click();
      await page.getByRole('dialog').waitFor();
      await quiet(page);
    }],
    [true, 'forms-code-developer', async (page) => {
      await dialog('forms', { name: /^Einbau und Test für/ })(page);
      await page.getByRole('dialog').getByText('Für die Webentwicklung', { exact: true }).click();
      await page.getByRole('dialog').getByText('Für die Webentwicklung', { exact: true }).evaluate((e) => e.scrollIntoView({ block: 'start' }));
      await quiet(page);
    }],
    // The menu of phone and tablet; a laptop has the side bar in every picture.
    [true, 'menu', async (page) => {
      await open('')(page);
      await page.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
      await quiet(page);
    }],
    // A load that fails, in every view that loads something: it says so and offers a retry (card 84A94CEE).
    ...[...lists, 'settings/admin-appearance'].map((path) => [true, `failed-${path.split('/').at(-1) || 'overview'}`, failedPage(path)]),
    ...[
      ['recipient', `recipients/${firstRecipient}`], ['draft', `drafts/${draft}`], ['campaign', `campaigns/${campaign}`], ['medium', `media/${medium}`],
      ['sender', `senders/${sender}`], ['person', `people/person/${person}`], ['roles', 'people/roles'], ['reader-mails', 'reader-mails'],
      ['reader-mail', confirmMail], ['bot-protection', 'bot-protection'], ['settings', 'settings'], ['settings-branding', 'settings/branding'],
      ['settings-signup', 'settings/signup'], ['settings-sending', 'settings/sending'], ['settings-contact', 'settings/contact'],
      ['settings-assign', 'settings/assign'], ['newsletters', 'newsletter'], ['server', 'server'], ['account', 'account'],
    ].map(([name, path]) => [true, `failed-${name}`, failedPage(path)]),
    // Only a part of the page or a dialog fails; the page itself has loaded.
    [true, 'failed-draft-new', failedPart('drafts/new', /\/api\/campaigns\/tags/, async (page) => {
      const fold = page.getByRole('button', { name: 'Empfänger wählen' });
      if (await fold.isVisible()) await fold.click();
    })],
    [true, 'failed-overview-charts', failedPart('', /\/api\/overview\/series/)],
    [true, 'failed-compare-sends', failedPart('', /\/api\/overview\/series/, async (page) => {
      await page.getByTestId('chart-open-sends').click();
      // The range the page shows is cached; another one is read when it is chosen.
      await page.getByTestId('big-range-all').click();
    }, { after: true })],
    [true, 'failed-preview', failedPart(`drafts/${draft}`, /\/api\/campaigns\/preview/, async (page) => {
      // The laptop has no preview switch for a draft: the preview stands beside the HTML field in full screen.
      const tab = page.getByRole('button', { name: 'Vorschau', exact: true }).filter({ visible: true });
      if (await tab.count()) await tab.first().click();
      else {
        await page.getByRole('button', { name: 'HTML', exact: true }).filter({ visible: true }).first().click();
        await page.getByRole('button', { name: 'Vollbild' }).filter({ visible: true }).first().click();
      }
    })],
    // Below 1280 px the preview of a reader mail is behind the editor's own switch.
    [true, 'failed-reader-preview', failedPart(confirmMail, /\/signup-mails\/[^/]+\/preview/, async (page) => {
      const tab = page.getByRole('button', { name: 'Vorschau', exact: true }).filter({ visible: true });
      if (await tab.count()) await tab.first().click();
    })],
    [true, 'failed-spam-check', failedPart(`drafts/${draft}`, /\/spam-check/, async (page) => {
      const fold = page.getByRole('button', { name: 'Empfänger, Absender und Spam-Einschätzung' });
      if (await fold.isVisible()) await fold.click();
    })],
    [true, 'failed-versions', failedPart(`drafts/${draft}`, /\/api\/campaigns\/\d+\/versions/, async (page) => {
      await page.getByRole('button', { name: 'Frühere Fassungen' }).first().click();
    }, { after: true })],
    [true, 'failed-text-edit', failedPart(`drafts/${draft}`, /\/api\/campaigns\/text-edit/, async (page) => {
      await page.getByRole('button', { name: 'Text ändern', exact: true }).click();
    })],
    [true, 'failed-convert', failedPart(`drafts/${draft}`, /\/api\/mail-blocks\/convert/, async (page) => {
      await page.getByRole('button', { name: 'In Bausteine umwandeln …' }).first().click();
    }, { after: true })],
    [true, 'failed-pick-image', failedPart('settings/admin-appearance', /\/api\/media(\?|$)/, async (page) => {
      await page.getByRole('button', { name: 'Bild wählen' }).first().click();
    }, { after: true })],
    [true, 'failed-pick-template', failedPart('drafts', /\/api\/templates(\?|$)/, async (page) => {
      await page.getByRole('button', { name: 'Aus Vorlage' }).click();
    })],
    [true, 'failed-assign', failedPart('tags', /\/api\/assign\/targets/, async (page) => {
      const assign = page.getByRole('button', { name: /einem anderen Newsletter zuweisen/ }).filter({ visible: true }).first();
      // The phone has it in the edit window of the tag.
      if (!(await assign.count())) await page.getByRole('button', { name: /bearbeiten$/ }).first().click();
      await assign.click();
    }, { after: true })],
    [true, 'failed-tag-assign', failedPart(`recipients/${firstRecipient}`, /\/api\/tag-assignments\/targets/, async (page) => {
      await page.getByRole('button', { name: 'Tag setzen' }).first().click();
    }, { after: true })],
    [true, 'failed-resubscribe', failedPart(`recipients/${unsubscribed}`, /\/api\/resubscribe\/preview/, async (page) => {
      await page.getByRole('button', { name: 'Wieder anmelden' }).first().click();
    }, { after: true })],
    [true, 'failed-newsletter-remove', failedPart('newsletter', /\/api\/customers\/\d+\/deletion/, async (page) => {
      await page.getByRole('button', { name: /endgültig löschen$/ }).first().click();
    }, { after: true })],
    [true, 'failed-filters', failedPart('recipients', /\/api\/contact-groups/)],
    [false, 'failed-session', atHeading(`${BASE}/admin`, null, /\/admin\/api\/session/)],
    [false, 'failed-setup', atHeading(invite, null, /\/admin\/api\//)],
    [false, 'failed-address', atHeading(`${BASE}/admin/address?token=beispiel`, null, /\/admin\/api\//)],
    [false, 'forgot-password', atHeading(`${BASE}/admin`, (page) => page.getByRole('button', { name: /Link per E-Mail anfordern/ }).click())],
    [false, 'setup', atHeading(invite, (page) => page.getByRole('heading', { name: /Willkommen/ }).waitFor())],
    [false, 'setup-password', atHeading(invite, (page) => page.getByRole('button', { name: /^Passwort/ }).click())],
    [false, 'connect-assistant', atHeading(connect)],
  ];
  const problems = [];
  for (const [device, options] of Object.entries(DEVICES)) {
    for (const [signedIn, name, reach] of STATES.filter(([, state]) => (state !== 'menu' || device !== 'laptop') && (state !== 'failed-settings' || device !== 'phone'))) {
      // The window of the device, not a taller one: the picture shows whether the buttons of a dialog are in reach.
      const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, ...(signedIn ? { storageState: login } : {}) });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(String(e)));
      // One view that does not come up must not cost the pictures of all the others; the run fails at the end.
      await reach(page).catch((e) => problems.push(`${name} ${device}: ${e.message.split('\n')[0]}`));
      for (const mode of ['light', 'dark']) {
        // The assistant sign-in is rendered by the server and has no theme class to wait for.
        if (name === 'connect-assistant') await page.emulateMedia({ colorScheme: mode });
        else await setScreenshotColorScheme(page, mode);
        await foto(page, `${RELEASE_IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
      }
      await context.close();
    }
  }
  // Menu and sign-in with an own wide logo (card 7CEE93AC), last: the look applies to every page.
  const studio = await ctx.newPage();
  await studio.setViewportSize({ width: 900, height: 200 });
  await studio.setContent('<body style="margin:0;height:100vh;display:grid;place-items:center;background:#0054a3;font:700 88px -apple-system,sans-serif;color:#fff">Beispielpraxis</body>');
  const wideLogo = (await post('media', { filename: 'logo-breit.png', data: (await studio.screenshot()).toString('base64') })).id;
  await studio.close();
  // Saved through the page: a change for the whole installation asks for the passkey (the signed-in page holds it).
  await p.setViewportSize(SIZES[0]);
  await p.goto(`${BASE}/admin/settings/admin-appearance`);
  await settle();
  await p.getByRole('button', { name: 'Bild wählen' }).first().click();
  await p.getByRole('dialog').getByRole('button', { name: /logo-breit/ }).click();
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  const saved = p.getByText('Gespeichert.', { exact: true });
  const confirm = p.getByRole('dialog').getByRole('button', { name: /Passkey/ });
  await saved.or(confirm).first().waitFor();
  if (await confirm.isVisible()) await confirm.click();
  await saved.waitFor();
  for (const [device, options] of Object.entries(DEVICES)) {
    for (const [signedIn, name] of [[true, 'menu-wide-logo'], [false, 'sign-in-wide-logo']]) {
      const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, ...(signedIn ? { storageState: login } : {}) });
      const page = await context.newPage();
      page.on('pageerror', (e) => errors.push(String(e)));
      await page.goto(`${BASE}/admin/`);
      await page.locator('h1').first().waitFor();
      if (signedIn && device !== 'laptop') await page.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
      await quiet(page);
      await page.waitForFunction(() => [...document.images].every((i) => i.complete && i.naturalWidth > 0));
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(page, mode);
        await foto(page, `${RELEASE_IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone' });
      }
      await context.close();
    }
  }
  assert.deepEqual(problems, [], 'views that did not come up as described');
  assert.deepEqual(errors, []);
  await browser.close();
  console.log(`release pictures written to ${RELEASE_IMAGES}`);
  process.exit(0);
}

const LONG_FORMS = ['settings', 'account'];
const tooTall = [];
// One tab per size, side by side: half the time.
await Promise.all(SIZES.map(async (size) => {
  const page = await ctx.newPage();
  await page.setViewportSize(size);
  page.on('pageerror', (e) => errors.push(String(e)));
  for (const [name, path] of ROUTES) {
    await page.goto(`${BASE}/admin/${path}`);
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

// No text of the sign-in page is smaller than 11 px (Apple HIG minimum, card 84A94CEE).
{
  const anonymous = await browser.newContext({ locale: 'de-DE', viewport: SIZES[1] });
  const out = await anonymous.newPage();
  await out.goto(`${BASE}/admin/`);
  await out.locator('h1').first().waitFor();
  for (const size of [SIZES[1], { width: 390, height: 844 }]) {
    await out.setViewportSize(size);
    assert.deepEqual(await out.evaluate(() => [...document.querySelectorAll('body *')].filter((e) => e.checkVisibility() && [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && parseFloat(getComputedStyle(e).fontSize) < 11).map((e) => e.textContent.trim())), [], `small text on the sign-in page at ${size.width}px`);
  }
  await anonymous.close();
}

// A detail page whose data does not load still says which page it is (HIG: clear page title, card 84A94CEE).
{
  const page = await ctx.newPage();
  await page.route((url) => url.pathname.startsWith('/admin/api/') && !url.pathname.endsWith('/session'), (route) => route.fulfill({ status: 500, body: 'x' }));
  const without = [];
  for (const path of [`campaigns/${campaign}`, `drafts/${draft}`, `recipients/${firstRecipient}`, `people/person/${person}`, 'media/1', 'senders/1']) {
    await page.goto(`${BASE}/admin/${path}`);
    await page.getByRole('button', { name: 'Erneut versuchen' }).first().waitFor();
    if (!(await page.locator('main h1').count())) without.push(path);
  }
  assert.deepEqual(without, [], 'detail pages without a heading after a load error');
  await page.close();
}

// One orange main button per page: the buttons of the rows are quiet (HIG: one prominent action, card 84A94CEE).
{
  const several = [];
  const page = await ctx.newPage();
  for (const path of ['forms', 'senders', 'drafts/new']) {
    await page.goto(`${BASE}/admin/${path}`);
    await settle(page);
    const orange = await page.evaluate(() => {
      const probe = document.body.appendChild(document.createElement('i'));
      probe.style.background = 'var(--action)';
      const action = getComputedStyle(probe).backgroundColor;
      probe.remove();
      return [...document.querySelectorAll('main :is(button, a)')]
        .filter((e) => e.getBoundingClientRect().height > 1 && getComputedStyle(e).backgroundColor === action)
        .map((e) => e.textContent.trim());
    });
    if (orange.length > 1) several.push(`${path}: ${orange.join(' | ')}`);
  }
  assert.deepEqual(several, [], 'pages with several main buttons');
  await page.close();
}

// The truly empty recipient list names the next step (card 84A94CEE).
{
  const page = await ctx.newPage();
  await page.route('**/admin/api/recipients?*', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), empfaenger: [] } });
  });
  await page.goto(`${BASE}/admin/recipients`);
  await page.getByText('Noch keine Empfänger.').waitFor();
  const empty = await page.getByTestId('no-hits').innerText();
  assert.match(empty, /Empfänger hinzufügen/, 'the empty recipient list names no next step');
  await page.close();
}

// The dialog for a new form keeps its buttons in sight (HIG: actions of a sheet, card 84A94CEE).
{
  const hidden = [];
  for (const viewport of [SIZES[0], { width: 390, height: 844 }]) {
    const page = await ctx.newPage();
    await page.setViewportSize(viewport);
    await page.goto(`${BASE}/admin/forms`);
    await settle(page);
    await page.getByRole('button', { name: 'Neues Formular' }).click();
    const dialog = page.getByRole('dialog');
    await dialog.waitFor();
    await page.waitForTimeout(500);
    for (const name of ['Abbrechen', 'Anlegen']) {
      const box = await dialog.getByRole('button', { name, exact: true }).boundingBox();
      if (box.y + box.height > viewport.height) hidden.push(`${name} at ${viewport.width}px`);
    }
    await page.close();
  }
  assert.deepEqual(hidden, [], 'dialog buttons out of sight');
}

// A look that does not load says so and offers no saving of empty fields (card 84A94CEE).
{
  const page = await ctx.newPage();
  await page.route('**/admin/api/branding', (route) => route.fulfill({ status: 500, body: 'x' }));
  await page.goto(`${BASE}/admin/settings/admin-appearance`);
  await page.getByRole('button', { name: 'Erneut versuchen' }).waitFor({ timeout: 10000 });
  assert.equal(await page.getByRole('button', { name: 'Speichern' }).count(), 0, 'saving is offered without the stored look');
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.getByRole('button', { name: 'Erneut versuchen' }).click();
  await page.getByRole('button', { name: 'Speichern' }).waitFor();
  await page.close();
}

// Picking the logo or symbol of the administration does not ask for image descriptions: they play no part there.
{
  const page = await ctx.newPage();
  await page.setViewportSize(SIZES[1]);
  await page.goto(`${BASE}/admin/settings/admin-appearance`);
  await page.setContent('<body style="margin:0;background:#0054a3">');
  await post('media', { filename: 'ohne-beschreibung.png', data: (await page.screenshot({ clip: { x: 0, y: 0, width: 400, height: 200 } })).toString('base64') });
  await page.goto(`${BASE}/admin/settings/admin-appearance`);
  await page.getByRole('button', { name: 'Bild wählen' }).first().click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('button', { name: /ohne-beschreibung/ }).waitFor();
  assert.equal(await dialog.getByText('Beschreibung fehlt').count(), 0, 'a missing description is flagged while picking the administration logo');
  await page.close();
}

// Every text link has a finger target of at least 28 px, whatever its line height (card 84A94CEE).
{
  const small = new Set();
  const options = { locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true };
  const touch = await browser.newContext({ ...options, storageState: await ctx.storageState() });
  const page = await touch.newPage();
  const scan = async (where, root = 'body') => {
    const found = await page.evaluate((root) => [...document.querySelector(root).querySelectorAll('a[href], button.underline, button.cursor-pointer, .quiet-link, summary')]
      .filter((e) => e.checkVisibility() && !e.closest('.sr-only, .mail-card') && e.textContent.trim())
      .map((e) => {
        e.scrollIntoView({ block: 'center' });
        const r = e.getClientRects()[0];
        if (!r || r.height >= 28 || r.width < 2) return null;
        const x = r.left + r.width / 2;
        const middle = r.top + r.height / 2;
        const covered = [-13, 13].map((dy) => [dy, document.elementFromPoint(x, middle + dy)]).filter(([, hit]) => !e.contains(hit));
        // What lies there instead, so a failing run names the cause.
        return covered.length ? `${Math.round(r.height)}px ${e.textContent.trim().slice(0, 50)} [${covered.map(([dy, hit]) => `${dy}: ${hit?.tagName}.${String(hit?.className).slice(0, 40)}`).join(', ')}]` : null;
      }).filter(Boolean), root);
    for (const text of found) small.add(`${where}: ${text}`);
  };
  for (const path of ['', 'recipients', 'recipients/1', 'people', 'people/person/1', 'media', 'media/1', 'senders', 'senders/1', 'mail-servers', 'settings/signup', 'settings/sending', 'settings/contact', 'settings/branding', 'bot-protection', 'forms', 'drafts', 'drafts/new', 'campaigns', 'import', 'account', 'newsletter', 'server', 'audit-log', 'reader-mails']) {
    await page.goto(`${BASE}/admin/${path}`);
    await settle(page);
    await scan(path || 'overview');
  }
  await page.goto(`${BASE}/admin/forms`);
  await settle(page);
  await page.getByRole('button', { name: /bearbeiten/i }).filter({ visible: true }).first().click();
  await page.getByRole('dialog').getByRole('link').first().waitFor();
  await scan('form dialog', '[role="dialog"]');
  await touch.close();
  const anonymous = await browser.newContext(options);
  const out = await anonymous.newPage();
  await out.goto(`${BASE}/admin/`);
  await out.locator('h1').first().waitFor();
  await out.waitForTimeout(500);
  for (const text of await out.evaluate(() => [...document.querySelectorAll('a[href], button')].filter((e) => e.checkVisibility() && e.textContent.trim() && e.getBoundingClientRect().height < 28).filter((e) => {
    const r = e.getBoundingClientRect();
    return ![-13, 13].every((dy) => e.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2 + dy)));
  }).map((e) => e.textContent.trim()))) small.add(`sign-in: ${text}`);
  await anonymous.close();
  assert.deepEqual([...small], [], 'text links below 28 px for a finger');
}

// ---------------------------------------------------------------- The draft: preview and every action on screen
// The draft is checked a second time in a wide font (see useWideFont).

/** Fully inside the window and not cut off by a scrolling area around it. */
async function onScreen(locator, what) {
  await locator.waitFor();
  const ok = await locator.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const events = el.style.pointerEvents;
    el.style.pointerEvents = 'auto'; // disabled buttons ignore the pointer, hit testing would look past them
    // The middle of each side: hit testing follows the border radius, the corners of a round button are not part of it.
    const [midX, midY] = [(r.left + r.right) / 2, (r.top + r.bottom) / 2];
    const points = [[r.left + 4, midY], [r.right - 4, midY], [midX, r.top + 4], [midX, r.bottom - 4]];
    const visible = r.width > 0 && r.top >= 0 && r.bottom <= window.innerHeight && points.every(([x, y]) => el.contains(document.elementFromPoint(x, y)));
    el.style.pointerEvents = events;
    return visible;
  });
  assert.ok(ok, `${what} is not fully on screen`);
}
if (!LAYOUT_REPORT_ONLY) {
  for (const [size, wide] of SIZES.flatMap((size) => [[size, false], [size, true]])) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/admin/drafts/${draft}`);
    await settle();
    if (wide) await useWideFont(p);
    const at = `at ${size.width}x${size.height}${wide ? ' in a wide font' : ''}`;
    // This draft has pasted HTML: the mail editor opens on „Text ändern“ (card 51A9F673) with the mail on screen,
    // and its HTML has the whole width (card 8F14B715).
    // The other views of the mail are in „⋯“ (card BB05585F).
    await onScreen(p.getByRole('button', { name: 'Mehr', exact: true }), `editor modes ${at}`);
    const wanted = size.height >= 900 ? 298 : 260;
    const mail = await p.getByRole('region', { name: 'Text ändern' }).locator('iframe').boundingBox();
    assert.ok(Math.min(mail.y + mail.height, size.height) - mail.y >= wanted, `mail to change not ${wanted} px in view ${at}`);
    await mailView(p, 'HTML');
    // The code takes the whole width, the preview follows below it (card 8F14B715; beside it only in fullscreen).
    for (const [what, part] of [['HTML field', p.getByLabel('HTML der Mail', { exact: true })]]) {
      const box = await part.boundingBox();
      const shown = Math.min(box.y + box.height, size.height) - box.y;
      assert.ok(shown >= wanted, `${what} only ${shown} px in view ${at}, wanted ${wanted}`);
    }
    await onScreen(p.getByLabel('Betreff'), `subject ${at}`);
    await onScreen(p.getByRole('button', { name: /Test-Mail an mich|Erneut senden/ }), `test mail ${at}`);
    await onScreen(p.getByLabel('Code aus der Test-Mail'), `code field ${at}`);
    await onScreen(p.getByRole('button', { name: /^An .* senden$/ }), `release ${at}`);
    // Who gets it is said in the column; the tags to choose from open on request, without the page scrolling.
    const send = p.getByRole('region', { name: 'Versand', exact: true });
    await onScreen(send.getByText('Alle Angemeldeten', { exact: true }), `audience ${at}`);
    const tag = send.getByRole('checkbox', { name: /Sommerfest/ });
    assert.equal(await tag.isVisible(), false, `tag choice open before it was asked for ${at}`);
    await send.getByRole('button', { name: 'Ändern', exact: true }).click();
    await onScreen(send.getByRole('button', { name: 'Fertig', exact: true }), `close the tag choice ${at}`);
    await tag.scrollIntoViewIfNeeded();
    await onScreen(tag, `tag to choose ${at}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight), `page scrolls with the tag choice open ${at}`);
    await send.getByRole('button', { name: 'Fertig', exact: true }).click();
    await tag.waitFor({ state: 'hidden' });
    // Test mail, code and release stay in view with the tag choice closed again.
    await onScreen(p.getByRole('button', { name: /^An .* senden$/ }), `release after the tag choice ${at}`);
  }
  // A long list scrolls in its own area: the last row is reachable and the page stays where it is.
  await p.setViewportSize(SIZES[1]);
  await p.goto(`${BASE}/admin/recipients`);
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
  await p.goto(`${BASE}/admin/drafts/${draft}`);
  await settle();
  await sidebarIs(238);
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
  await onScreen(sidebar.getByRole('button', { name: /^Newsletter wechseln/ }).getByText('Standard', { exact: true }), 'active customer with the sidebar collapsed');
  // Remembered across a reload.
  await p.reload();
  await settle();
  await sidebarIs(64);
  await sidebar.getByRole('button', { name: /^Newsletter wechseln/ }).click();
  await sidebarIs(238);
  await p.waitForFunction(() => document.activeElement === document.querySelector('#leiste select'), null, { timeout: 5000 });
  // Keyboard shortcut, both ways.
  await p.locator('main').focus();
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(64);
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(238);
  await p.keyboard.press('ControlOrMeta+b');
  await sidebarIs(64);
  // The single draft takes the whole width, also on a large screen; the page still does not scroll.
  for (const size of [{ width: 1920, height: 1080 }, ...SIZES]) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/admin/drafts/${draft}`);
    await settle();
    for (const sidebarWidth of [64, 238]) {
      await sidebarIs(sidebarWidth);
      const at = `at ${size.width}x${size.height} with the sidebar ${sidebarWidth} px`;
      assert.equal(await widthOf(p.locator('main')), size.width - sidebarWidth - 12, `draft does not use the whole width ${at}`);
      assert.ok(await p.evaluate(() => document.documentElement.scrollHeight <= window.innerHeight && document.documentElement.scrollWidth <= window.innerWidth), `page scrolls ${at}`);
      await onScreen(p.getByRole('button', { name: /^An .* senden$/ }), `release ${at}`);
      await p.keyboard.press('ControlOrMeta+b');
    }
  }
  await sidebarIs(64);
  // On the phone nothing changes: the menu opens as a drawer with names, whatever was remembered for the laptop.
  await p.setViewportSize({ width: 390, height: 844 });
  await p.goto(`${BASE}/admin/drafts/${draft}`);
  await settle();
  assert.equal(await p.getByRole('button', { name: /Seitenleiste (ein|aus)klappen/ }).count(), 0, 'collapse button on the phone');
  await p.getByRole('button', { name: 'Navigation öffnen' }).click();
  await p.waitForFunction(() => document.querySelector('#leiste').getBoundingClientRect().left === 0, null, { timeout: 5000 }); // slid in
  await sidebarIs(262);
  await onScreen(sidebar.getByText('Empfänger', { exact: true }), 'entry name in the phone drawer');
  await onScreen(sidebar.getByRole('combobox', { name: 'Newsletter', exact: true }), 'customer choice in the phone drawer');
  await p.keyboard.press('Escape');
  await p.setViewportSize(SIZES[1]);
  await p.goto(`${BASE}/admin/`);
  await settle();
  await p.getByRole('button', { name: 'Seitenleiste ausklappen' }).click();
  await sidebarIs(238);
}

// ---------------------------------------------------------------- HIG findings (card FF25E07D)
{
  const touch = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 390, height: 844 }, isMobile: true, hasTouch: true, storageState: await ctx.storageState() });
  const page = await touch.newPage();
  const open = async (path) => {
    await page.goto(`${BASE}/admin/${path}`);
    await page.locator('h1').first().waitFor();
    await page.waitForLoadState('networkidle', { timeout: 2000 }).catch(() => {});
    await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]'), null, { timeout: 3000 }).catch(() => {});
  };
  // All findings are collected, so one run names every one of them.
  const findings = [];
  const check = (ok, what) => ok || findings.push(what);
  const height = async (locator) => Math.round((await locator.boundingBox()).height);

  await open('recipients');
  for (const name of ['Empfänger hinzufügen', 'Filter']) {
    check(await height(page.getByRole('button', { name })) >= 44, `touch target „${name}“ is lower than 44 px`);
  }
  check(await height(page.getByLabel('Suche')) >= 44, 'the search field is lower than 44 px');

  // Links that look like buttons are as high as their neighbours.
  await open('senders');
  check(await height(page.getByRole('link', { name: 'DNS-Prüfung' }).first()) >= 44, 'the link button „DNS-Prüfung“ is lower than 44 px');

  await open(`recipients/${firstRecipient}`);
  check(await page.locator('main h1 wbr').count() === 1, 'a long address has no break point before the @');

  await open('drafts');
  const clipped = await page.getByText(subject).first().evaluate((e) => e.scrollWidth > e.clientWidth);
  check(!clipped, 'the subject is cut off in the phone list of drafts');

  // Lab glass: the envelope window is the title of a campaign; a long subject must not end after two lines. (The draft
  // list shows two lines and the whole subject on hover: e2e/draft-gallery.mjs.)
  const longSubject = `${subject}, Führungen durch alle Räume und einem Rückblick auf das ganze Jahr`;
  await page.route('**/admin/api/campaigns', async (route) => {
    const json = await (await route.fetch()).json();
    for (const c of json.versaende) c.betreff = longSubject;
    await route.fulfill({ json });
  });
  for (const [width, h] of [[390, 844], [820, 1180], [1440, 900]]) {
    await page.setViewportSize({ width, height: h });
    for (const path of ['campaigns']) {
      await open(path);
      const title = page.locator('main [data-testid="envelope"] b').first();
      await title.waitFor();
      // Descenders may stick out of the tight line box by a few pixels; a missing line is at least half a line high.
      check(await title.evaluate((e) => e.scrollHeight - e.clientHeight < parseFloat(getComputedStyle(e).lineHeight) / 2
        && e.getBoundingClientRect().bottom <= e.parentElement.getBoundingClientRect().bottom + 1),
        `the subject is cut off on the envelope of ${path} at ${width}`);
    }
  }
  await page.unroute('**/admin/api/campaigns');
  await page.setViewportSize({ width: 390, height: 844 });

  // An empty checkbox must be seen: its edge has 3:1 against the envelope and the page, light and dark (WCAG 1.4.11).
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(page, scheme);
    await open('drafts');
    // Ticking starts with „Auswählen“ (card BB05585F).
    await page.getByRole('button', { name: 'Auswählen', exact: true }).click();
    const box = page.locator('main [data-slot="checkbox"]').first();
    await box.waitFor();
    const contrasts = await box.evaluate((e) => {
      const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
      const paint = (...colors) => {
        for (const color of colors) { canvas.fillStyle = color; canvas.fillRect(0, 0, 1, 1); }
        const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const edge = getComputedStyle(e).borderTopColor;
      return ['--envelope', '--background'].map((token) => {
        const surface = getComputedStyle(e).getPropertyValue(token);
        const [light, dark] = [paint(surface), paint(surface, edge)].sort((a, b) => b - a);
        return Math.round(((light + 0.05) / (dark + 0.05)) * 100) / 100;
      });
    });
    check(contrasts.every((c) => c >= 3), `empty checkbox, ${scheme}: edge contrast on envelope and page ${contrasts}`);
  }
  await setScreenshotColorScheme(page, 'light');
  // A locked choice keeps its shape: the radio button does not shrink to a dot.
  await open('forms');
  await page.getByRole('button', { name: /bearbeiten/i }).filter({ visible: true }).first().click();
  const locked = page.getByRole('dialog').locator('input[type="radio"]:disabled').first();
  await locked.waitFor();
  const lockedSize = await locked.evaluate((e) => [e.offsetWidth, e.offsetHeight]);
  check(lockedSize.every((side) => side >= 13), `the locked radio button is ${lockedSize} px`);

  // The oldest entries come from the command line; their name must not yield „S(“.
  await page.route('**/admin/api/audit-log*', async (route) => {
    const json = await (await route.fetch()).json();
    json.entries[0].name = 'Server (Befehlszeile)';
    await route.fulfill({ json });
  });
  await open('audit-log');
  const initials = await page.locator('main li span.rounded-full[aria-hidden="true"]').allInnerTexts();
  check(initials.length && initials.every((t) => /^\p{L}+$/u.test(t)), `initials with other characters than letters: ${initials}`);

  await page.route('**/admin/api/recipients?**', (route) => route.fulfill({ json: { sentence: '', empfaenger: [], gesamt: 0, seite: 1, pro_seite: 50 } }));
  await open('recipients');
  check(await page.getByText('Noch keine Empfänger.').count() === 1, 'no empty state for a newsletter without recipients');
  await page.unroute('**/admin/api/recipients?**');

  // Text links (.quiet-link) are lower and have a larger touch area; overview.mjs checks that.
  // Every page on phone and tablet: each button, field and tab is at least 44 px, and no label spills over its button.
  await post('templates', { campaign: draft, name: 'Monatsbrief' });
  const picture = await page.screenshot({ clip: { x: 0, y: 0, width: 300, height: 120 } });
  const medium = await post('media', { filename: 'praxis.png', data: picture.toString('base64'), alt_text: 'Empfang der Beispielpraxis' });
  // The key of a reader mail carries the newsletter, so the list names it.
  await open('reader-mails');
  const readerMail = (await page.locator('main a[href*="reader-mails/"]').first().getAttribute('href')).split('/admin/')[1];
  const pages = [...ROUTES.map(([, path]) => path), 'templates', `media/${medium.id}`, 'reader-mails', readerMail];
  for (const size of [{ width: 390, height: 844 }, { width: 820, height: 1180 }]) {
    await page.setViewportSize(size);
    for (const path of pages) {
      await open(path);
      check(await page.getByText('gibt es nicht').count() === 0, `${path}: the page was not found`);
      const bad = await page.evaluate(() => {
        const list = [];
        for (const e of document.querySelectorAll('.app-main :is(button, a[data-slot="button"], a.border, select, input, [role="tab"]), .app-topbar :is(button, select)')) {
          if (e.closest('.draft-view, .mail-editor') /* the editor is reworked in its own cards */ || e.matches('[role="switch"], [role="checkbox"], .underline, .quiet-link, [type="checkbox"], [type="radio"], [type="color"], [type="file"], [type="hidden"]')) continue;
          const box = e.getBoundingClientRect();
          if (!box.width || !box.height || getComputedStyle(e).visibility === 'hidden') continue;
          const name = (e.getAttribute('aria-label') || e.textContent || e.getAttribute('placeholder') || e.tagName).trim().slice(0, 40);
          if (box.height < 43.5 || box.width < 43.5) list.push(`„${name}“ is ${Math.round(box.width)} × ${Math.round(box.height)}`);
          if (e.matches('button, a') && e.scrollWidth > e.clientWidth + 1) list.push(`„${name}“ spills over its button`);
        }
        return [...new Set(list)];
      });
      for (const b of bad.slice(0, 4)) check(false, `${path} at ${size.width}: ${b}`);
    }
  }
  // Name and subject on a template card are readable as a whole, on every width.
  for (const [width, h] of [[390, 844], [820, 1180], [1440, 900]]) {
    await page.setViewportSize({ width, height: h });
    await open('templates');
    const onCard = page.locator('[data-testid="template-card"]').getByText(subject).first();
    check(await onCard.evaluate((e) => e.scrollWidth <= e.clientWidth), `the subject is cut off on the card of a template at ${width}`);
  }
  await page.setViewportSize({ width: 820, height: 1180 });
  // Tablet: the row buttons of forms and tags leave the name its room.
  await open('forms');
  check(await page.locator('.list-row > div:first-child').first().evaluate((e) => e.clientWidth) >= 300, 'forms on the tablet: name and description are squeezed');
  await open('tags');
  const assign = page.getByRole('button', { name: /einem anderen Newsletter zuweisen/ }).filter({ visible: true }).first();
  check(await height(assign) <= 50, 'tags on the tablet: the assign button wraps over several lines');
  await page.setViewportSize({ width: 390, height: 844 });

  await page.route('**/admin/api/**', (route) => /\/api\/session$/.test(route.request().url()) ? route.continue() : route.fulfill({ status: 500, body: '' }));
  await open('account');
  check(await page.getByText('Das konnte nicht geladen werden.').count() > 0, 'a load error does not say that loading failed');
  check(await page.getByRole('heading', { name: /Zweite Stufe|Gemerkte Geräte/ }).count() === 0, 'cards without content after a load error');
  assert.deepEqual(findings, [], 'HIG findings');
  // Back links are a finger target of at least 28 px, whatever their line height (card 84A94CEE).
  for (const path of ['recipients/1', 'people/person/1', 'media/1', 'senders/1']) {
    await open(path);
    const back = page.locator('main a:has(> svg.lucide-arrow-left)').first();
    await back.waitFor();
    const reach = await back.evaluate((e) => {
      e.scrollIntoView({ block: 'center' });
      const r = e.getBoundingClientRect();
      const middle = r.top + r.height / 2;
      return [-14, 13].every((dy) => e.contains(document.elementFromPoint(r.left + r.width / 2, middle + dy)));
    });
    check(reach, `the back link on ${path} is lower than 28 px for a finger`);
  }
  assert.deepEqual(findings, [], 'HIG findings');
  await touch.close();
}

// ---------------------------------------------------------------- Lab glass look: font, colours, frame (card E8A95BD2)
{
  await p.setViewportSize(SIZES[0]);
  await setScreenshotColorScheme(p, 'light');
  await p.goto(`${BASE}/admin/`);
  await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
  const fonts = await p.evaluate(async () => {
    await document.fonts.ready;
    return [...document.fonts].filter((f) => f.status === 'loaded').map((f) => f.family.replaceAll('"', ''));
  });
  assert.ok(fonts.includes('National Park Variable'), `font not loaded: ${fonts}`);
  const licence = await p.locator('link[rel="license"]').getAttribute('href');
  assert.match(await (await p.request.get(new URL(licence, p.url()).href)).text(), /SIL Open Font License/, 'licence of the font');
  const colour = (locator, property) => locator.first().evaluate((e, k) => getComputedStyle(e)[k], property);
  assert.match(await colour(p.locator('h1'), 'fontFamily'), /National Park/);
  assert.equal(await colour(p.locator('body'), 'backgroundColor'), 'rgb(236, 239, 240)', 'page background');
  // Laptop: no bar above the page; the sidebar carries appearance, collapse and sign-out.
  assert.equal(await p.locator('.app-topbar').isVisible(), false, 'top bar on the laptop');
  const side = p.getByRole('complementary', { name: 'Seitenleiste' });
  for (const name of ['Darstellung ändern', 'Seitenleiste einklappen', 'Abmelden']) assert.ok(await side.getByRole('button', { name }).isVisible(), `${name} in the sidebar`);
  // Orange belongs to the administration and not to the accent colour of the settings: main button, icon of the
  // current area, most important figure. Every other icon and entry is grey.
  const accent = await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--akzent').trim());
  assert.ok(accent, 'the accent colour of the settings is still delivered');
  assert.equal(await colour(p.locator('main').getByRole('link', { name: 'Weiterschreiben' }), 'backgroundColor'), 'rgb(207, 68, 0)', 'main button');
  assert.equal(await colour(side.locator('[aria-current="page"] svg'), 'color'), 'rgb(160, 63, 0)', 'icon of the current area');
  assert.equal(await colour(side.getByRole('link', { name: 'Tags' }).locator('svg'), 'color'), 'rgb(86, 100, 104)', 'other icons');
  // Phone: only „Menü“, nothing with the areas; tablet: the four main areas in the top bar (card 6623D0B7).
  for (const [size, areas] of [[{ width: 390, height: 844 }, []], [{ width: 800, height: 900 }, ['Übersicht', 'Empfänger', 'Entwürfe', 'Versände']]]) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/admin/`);
    await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
    const links = p.getByRole('navigation', { name: 'Hauptbereiche' }).filter({ visible: true }).locator('a');
    assert.deepEqual((await links.allInnerTexts()).map((t) => t.trim()), areas, `main areas at ${size.width}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `sideways scrolling at ${size.width}`);
  }
}

// ---------------------------------------------------------------- One main button, writing first, true preview (card 43D0909A)
{
  const ORANGE = 'rgb(207, 68, 0)';
  const background = (locator) => locator.evaluate((e) => getComputedStyle(e).backgroundColor);
  await p.setViewportSize(SIZES[0]);
  await setScreenshotColorScheme(p, 'light');
  // Orange marks the one main action of a view, never an action that repeats per row or card.
  const crowded = [];
  for (const path of ['', 'recipients', 'tags', 'forms', 'drafts', 'drafts/new', `drafts/${draft}`, 'campaigns', 'media', 'templates', 'senders', 'mail-servers', 'people', 'people/roles', 'newsletter', 'bot-protection']) {
    await p.goto(`${BASE}/admin/${path}`);
    await settle();
    const labels = await p.locator('main [data-slot="button"]').evaluateAll((all, orange) => all.filter((e) => e.getBoundingClientRect().width && getComputedStyle(e).backgroundColor === orange).map((e) => e.textContent.trim()), ORANGE);
    if (labels.length > 1) crowded.push(`${path || 'overview'}: ${labels.join(' | ')}`);
  }
  assert.deepEqual(crowded, [], 'pages with several main buttons');

  // The picture of the sign-in page shows the page as it is now: orange without an own colour, light and dark.
  await p.goto(`${BASE}/admin/settings/admin-appearance`);
  await settle();
  const picture = p.getByRole('region', { name: 'Vorschau Anmeldung der Verwaltung' });
  const button = picture.getByTestId('login-preview-button');
  assert.equal(await background(button), ORANGE, 'preview button without an own colour');
  const paper = await background(picture.getByTestId('login-preview'));
  await setScreenshotColorScheme(p, 'dark');
  assert.notEqual(await background(picture.getByTestId('login-preview')), paper, 'the preview does not follow the dark view');
  await setScreenshotColorScheme(p, 'light');
  await p.locator('#admin-color').fill('#0054a3');
  assert.equal(await background(button), 'rgb(0, 84, 163)', 'preview button with an own colour');
  await p.locator('#admin-color').fill('');

  // On the phone a new draft starts with writing; the recipients are one tap away.
  await p.setViewportSize({ width: 390, height: 844 });
  await p.goto(`${BASE}/admin/drafts/new`);
  await settle();
  const canvas = p.getByTestId('mail-canvas');
  await canvas.waitFor();
  const top = (await canvas.boundingBox()).y;
  assert.ok(top < 600, `the mail of a new draft starts at ${Math.round(top)} px on the phone`);
  const choose = p.getByRole('button', { name: 'Ändern', exact: true });
  assert.equal(await choose.getAttribute('aria-expanded'), 'false');
  await choose.click();
  await p.getByRole('checkbox', { name: /Sommerfest/ }).first().waitFor();

  // Dark view (HIG H14): the two ways to start a mail keep an edge on the white mail, the chosen period stands out.
  {
    // Contrast of two stacks of colours, each painted over one another.
    const contrast = (locator, below, above) => locator.evaluate((e, [below, above]) => {
      const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
      const value = (name) => name === 'edge' ? getComputedStyle(e).borderTopColor : name === 'fill' ? getComputedStyle(e).backgroundColor : name === 'marker' ? getComputedStyle(e, '::before').backgroundColor
        : name.startsWith('--') ? getComputedStyle(e).getPropertyValue(name) : name;
      const [one, two] = [below, above].map((colors) => {
        for (const color of colors) { canvas.fillStyle = value(color); canvas.fillRect(0, 0, 1, 1); }
        const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      }).sort((a, b) => b - a);
      return (one + 0.05) / (two + 0.05);
    }, [below, above]);
    await p.setViewportSize(SIZES[0]);
    await setScreenshotColorScheme(p, 'dark');
    await p.goto(`${BASE}/admin/drafts/new`);
    await settle();
    // The first way is the main button and stands out by its fill; the other one needs its edge.
    for (const [name, what] of [['Überschrift und Text', 'fill'], ['Fertige Mail einfügen', 'edge']]) {
      const edge = await contrast(p.getByRole('button', { name }), ['#ffffff'], ['#ffffff', what]);
      assert.ok(edge >= 1.15, `dark: „${name}“ on the empty mail has no visible edge (${edge.toFixed(2)}:1)`);
    }
    await p.goto(`${BASE}/admin/`);
    await settle();
    // The chosen entry is marked by the surface that glides under it (`segmented.ts`).
    await p.getByTestId('figures-toggle').click();
    const periods = p.getByRole('group', { name: 'Zeitraum der Diagramme' });
    const chosen = await contrast(periods, ['--desk', '--wash'], ['--desk', '--wash', 'marker']);
    assert.ok(chosen >= 3, `dark: the chosen period stands out by ${chosen.toFixed(2)}:1 only`);
    await setScreenshotColorScheme(p, 'light');
    await p.setViewportSize({ width: 390, height: 844 });
  }

  // No text below 11 px on the sign-in page, the first page a person sees on the phone (HIG H16).
  const guest = await browser.newContext({ locale: 'de-DE', viewport: { width: 390, height: 844 } });
  const signIn = await guest.newPage();
  await signIn.goto(`${BASE}/admin`);
  await signIn.locator('h1').first().waitFor();
  const tiny = await signIn.evaluate(() => [...document.querySelectorAll('body *')]
    .filter((e) => [...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) && e.getBoundingClientRect().width > 1 && parseFloat(getComputedStyle(e).fontSize) < 11)
    .map((e) => `${getComputedStyle(e).fontSize} ${e.textContent.trim()}`));
  assert.deepEqual(tiny, [], 'text below 11 px on the sign-in page');
  await guest.close();
}

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('ok layout: every page fits the screen');
