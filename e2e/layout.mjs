// Browser E2E: every overview page of the administration fits a laptop screen without scrolling the page (card
// CF59EC27). Lists may scroll inside their own area; head and actions stay on screen. The long forms (settings, own
// account) are not overview pages: their heights are printed, not checked. Started by scripts/e2e.sh (own instance;
// sets BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK). With LAYOUT_IMAGES=<dir> it also writes one image per page, size
// and colour scheme (only what fits on the screen). LAYOUT_REPORT_ONLY=1 measures and takes images without failing.
// With RELEASE_IMAGES=<dir> (make release-images) it takes every page of the administration instead, laptop and phone,
// light and dark (plus tablet, 820 px), and stops there.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import { execFileSync } from 'node:child_process';
import assert from 'node:assert/strict';
import { mkdirSync, writeFileSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi, link, useWideFont, menuOf } from '../scripts/browser-hilfen.mjs';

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


// ---------------------------------------------------------------- Release pictures: states and measured HIG checks
const DEVICES = {
  laptop: { viewport: SIZES[0] },
  tablet: { viewport: { width: 820, height: 1180 }, deviceScaleFactor: 1, hasTouch: true, isMobile: true },
  phone: { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true },
};
const findings = {};
/** Text under 11 px, contrast under 4.5 (large 3), targets under 44 px on touch (28 px with a pointer), unnamed controls. */
const measure = (page, touch) => page.evaluate((touch) => {
  const g = document.createElement('canvas'); g.width = g.height = 1;
  const c = g.getContext('2d', { willReadFrequently: true });
  const rgba = (v) => { c.clearRect(0, 0, 1, 1); c.fillStyle = v; c.fillRect(0, 0, 1, 1); const d = c.getImageData(0, 0, 1, 1).data; return [d[0], d[1], d[2], d[3] / 255]; };
  const over = (top, under) => [0, 1, 2].map((i) => top[i] * top[3] + under[i] * (1 - top[3])).concat(1);
  const background = (el) => {
    const layers = [];
    for (let e = el; e; e = e.parentElement) { const b = rgba(getComputedStyle(e).backgroundColor); if (b[3] > 0) layers.push(b); if (b[3] === 1) break; }
    return layers.reverse().reduce((u, t) => over(t, u), rgba(getComputedStyle(document.body).backgroundColor)[3] ? rgba(getComputedStyle(document.body).backgroundColor) : [255, 255, 255, 1]);
  };
  const lum = (x) => x.slice(0, 3).map((v) => v / 255).map((v) => v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4).reduce((a, v, i) => a + v * [0.2126, 0.7152, 0.0722][i], 0);
  const shown = (e) => { const r = e.getBoundingClientRect(); const st = getComputedStyle(e); return r.width > 1 && r.height > 1 && st.visibility !== 'hidden' && !e.closest('[inert],[aria-hidden="true"],.sr-only'); };
  const say = (e) => `${e.tagName.toLowerCase()}${e.className && typeof e.className === 'string' ? '.' + e.className.trim().split(/\s+/).slice(0, 2).join('.') : ''} "${(e.getAttribute('aria-label') || e.textContent || e.getAttribute('placeholder') || '').trim().replace(/\s+/g, ' ').slice(0, 50)}"`;
  const out = [];
  for (const e of document.querySelectorAll('body *')) {
    if (e.closest('svg') || ![...e.childNodes].some((n) => n.nodeType === 3 && n.textContent.trim()) || !shown(e)) continue;
    const st = getComputedStyle(e); const size = parseFloat(st.fontSize);
    if (size < 11) out.push(`font ${size}px: ${say(e)}`);
    if (e.closest(':disabled,[aria-disabled="true"],option')) continue;
    const bg = background(e); const ratio = ((a, b) => (Math.max(a, b) + 0.05) / (Math.min(a, b) + 0.05))(lum(over(rgba(st.color), bg)), lum(bg));
    const large = size >= 24 || (size >= 19 && +st.fontWeight >= 700);
    if (ratio < (large ? 3 : 4.5)) out.push(`contrast ${ratio.toFixed(2)}: ${say(e)}`);
  }
  const min = touch ? 44 : 20;
  for (const e of document.querySelectorAll('button,a[href],input:not([type=hidden]),select,textarea,summary,[role=button],[role=tab],[role=switch]')) {
    if (!shown(e)) continue;
    let r = (e.closest('label') ?? e).getBoundingClientRect();
    const inline = e.tagName === 'A' && getComputedStyle(e).display === 'inline' && e.parentElement.textContent.trim() !== e.textContent.trim();
    if (!inline && (r.height < min - 0.5 || r.width < min - 0.5)) out.push(`target ${Math.round(r.width)}x${Math.round(r.height)}: ${say(e)}`);
    const name = e.getAttribute('aria-label') || e.getAttribute('aria-labelledby') || e.textContent.trim() || e.labels?.length || e.title || e.value && e.type === 'submit';
    if (!name) out.push(`unnamed: ${say(e)} ${e.outerHTML.slice(0, 80)}`);
  }
  return out;
}, touch);
const still = (page) => page.waitForLoadState('networkidle', { timeout: 2000 }).catch(() => {}).then(() => page.waitForTimeout(700));
/** One picture per colour scheme; the light and the dark view are measured too. */
async function record(page, device, name, modes = ['light', 'dark']) {
  const phone = device !== 'laptop';
  for (const mode of modes) {
    // The assistant sign-in is rendered by the server: it follows the media query alone and never gets the class.
    if (page.url().includes('/oauth/')) await page.emulateMedia({ colorScheme: mode });
    else await setScreenshotColorScheme(page, mode);
    // Phone and tablet pictures show the whole page, the laptop one what the screen shows.
    await foto(page, `${RELEASE_IMAGES}/${name}-${device}-${mode}.png`, { voll: phone, handy: phone });
    if (phone) await page.setViewportSize(DEVICES[device].viewport);
    findings[`${name}-${device}-${mode}`] = await measure(page, phone);
  }
  const wide = await page.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  if (wide > 0) findings[`${name}-${device}-${modes[0]}`].push(`too wide: ${wide}px`);
  writeFileSync(`${RELEASE_IMAGES}/findings.json`, JSON.stringify(findings, null, 1));
}
const LISTS = [['overview', ''], ['recipients', 'recipients'], ['tags', 'tags'], ['forms', 'forms'], ['drafts', 'drafts'], ['campaigns', 'campaigns'], ['templates', 'templates'], ['media', 'media'], ['reader-mails', 'reader-mails'], ['senders', 'senders'], ['people', 'people'], ['groups', 'people/roles'], ['log', 'audit-log'], ['mail-servers', 'mail-servers'], ['bot-protection', 'bot-protection'], ['newsletters', 'newsletter'], ['server', 'server'], ['settings', 'settings'], ['account', 'account'], ['import', 'import'], ['draft-new', 'drafts/new']];

if (RELEASE_IMAGES) {
  mkdirSync(RELEASE_IMAGES, { recursive: true });
  for (const [device, options] of Object.entries(DEVICES)) {
    const context = await browser.newContext({ locale: 'de-DE', ...options });
    const page = await context.newPage();
    await page.goto(ADMIN_LINK);
    await still(page);
    await record(page, device, 'setup');
    await context.close();
  }
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post, get } = await verwaltungsApi(ctx, BASE);

// Empty states: the fresh installation, before there is any data.
if (RELEASE_IMAGES) {
  const login = await ctx.storageState();
  for (const [device, options] of Object.entries(DEVICES)) {
    const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, storageState: login });
    const page = await context.newPage();
    for (const [name, path] of LISTS) {
      await page.goto(`${BASE}/admin/${path}`);
      await page.locator('h1').first().waitFor();
      await still(page);
      await record(page, device, `empty-${name}`);
    }
    await context.close();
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
  ['Verwaltung', ['Absender', 'Personen & Rechte', 'Mailserver', 'Newsletter', 'Server', 'Protokoll', 'Schutz vor Bots', 'Einstellungen']],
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
  ['account', 'account'],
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
  await post('installation', { mcp_http: true });
  const clientResponse = await ctx.request.post(`${BASE}/oauth/register`, { data: { client_name: 'Assistent', redirect_uris: ['http://127.0.0.1:8765/callback'] } });
  assert.ok(clientResponse.ok(), `register: ${clientResponse.status()}`);
  const { client_id } = await clientResponse.json();
  const authorize = `/oauth/authorize?response_type=code&client_id=${encodeURIComponent(client_id)}&redirect_uri=${encodeURIComponent('http://127.0.0.1:8765/callback')}&code_challenge=E9Melhoa2OwvFrEMTJguCHaoeK1t8URWbuGJSstw-cM&code_challenge_method=S256&state=x&resource=${encodeURIComponent(`${BASE}/mcp`)}`;
  for (const [device, options] of Object.entries(DEVICES)) {
    const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...options, storageState: login });
    const page = await context.newPage();
    page.on('pageerror', (e) => errors.push(String(e)));
    for (const [name, path] of pages) {
      await page.goto(`${BASE}/admin/${path}`);
      await settle(page);
      assert.notEqual(await page.locator('h1').first().innerText(), 'Seite nicht gefunden', `wrong address: ${path}`);
      assert.equal(await page.getByText('gibt es nicht').count(), 0, `error on the page: ${path}`);
      await record(page, device, name);
    }
    // Menu of phone and tablet.
    if (device !== 'laptop') {
      await page.goto(`${BASE}/admin/`);
      await settle(page);
      await page.getByRole('button', { name: 'Navigation öffnen' }).click();
      await page.waitForTimeout(600);
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(page, mode);
        await foto(page, `${RELEASE_IMAGES}/menu-${device}-${mode}.png`, { handy: true });
        findings[`menu-${device}-${mode}`] = await measure(page, true);
      }
    }
    // Loading and failure: every page once with an answer that never comes, once with a server error.
    for (const [state, handler] of [['loading', () => {}], ['failed', (route) => route.fulfill({ status: 500, body: 'x' })]]) {
      for (const [name, path] of pages) {
        await page.unrouteAll({ behavior: 'ignoreErrors' });
        await page.route((url) => url.pathname.startsWith('/admin/api/') && !url.pathname.endsWith('/session'), handler);
        await page.goto(`${BASE}/admin/${path}`);
        await page.waitForTimeout(state === 'loading' ? 700 : 900);
        await record(page, device, `${state}-${name}`);
      }
    }
    await page.unrouteAll({ behavior: 'ignoreErrors' });
    await page.goto(`${BASE}${authorize}`);
    await still(page);
    await record(page, device, 'assistant-connect');
    await context.close();
    const anonymous = await browser.newContext({ locale: 'de-DE', ...options });
    const out = await anonymous.newPage();
    await out.goto(`${BASE}/admin/`);
    await out.locator('h1').first().waitFor();
    await still(out);
    await record(out, device, 'sign-in');
    await out.goto(`${BASE}${authorize}`);
    await still(out);
    await record(out, device, 'assistant-sign-in');
    await anonymous.close();
  }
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
    assert.deepEqual((await measure(out, false)).filter((f) => f.startsWith('font ')), [], `small text on the sign-in page at ${size.width}px`);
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
    await onScreen(p.getByRole('group', { name: 'Art' }), `editor modes ${at}`);
    const wanted = size.height >= 900 ? 298 : 260;
    const mail = await p.getByRole('region', { name: 'Text ändern' }).locator('iframe').boundingBox();
    assert.ok(Math.min(mail.y + mail.height, size.height) - mail.y >= wanted, `mail to change not ${wanted} px in view ${at}`);
    await p.getByRole('group', { name: 'Art' }).getByRole('button', { name: 'HTML', exact: true }).click();
    // The code takes the whole width, the preview follows below it (card 8F14B715; beside it only in fullscreen).
    for (const [what, part] of [['HTML field', p.getByLabel('HTML der Mail', { exact: true })]]) {
      const box = await part.boundingBox();
      const shown = Math.min(box.y + box.height, size.height) - box.y;
      assert.ok(shown >= wanted, `${what} only ${shown} px in view ${at}, wanted ${wanted}`);
    }
    await onScreen(p.getByLabel('Betreff'), `subject ${at}`);
    await onScreen(p.locator('.mail-save'), `save button ${at}`);
    await onScreen(p.getByRole('button', { name: /Test-Mail an mich|Erneut senden/ }), `test mail ${at}`);
    await onScreen(p.getByLabel('Code aus der Test-Mail'), `code field ${at}`);
    await onScreen(p.getByRole('button', { name: /freigeben und versenden/i }), `release ${at}`);
    // Who gets it is said in the column; the tags to choose from open on request, without the page scrolling.
    const send = p.getByRole('region', { name: 'Versand', exact: true });
    await onScreen(send.getByText('Alle, die den Newsletter abonniert haben.'), `audience ${at}`);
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
    await onScreen(p.getByRole('button', { name: /freigeben und versenden/i }), `release after the tag choice ${at}`);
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
      await onScreen(p.locator('.mail-save'), `save button ${at}`);
      await onScreen(p.getByRole('button', { name: /freigeben und versenden/i }), `release ${at}`);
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
  check(await height(page.getByRole('link', { name: 'DNS-Einträge' }).first()) >= 44, 'the link button „DNS-Einträge“ is lower than 44 px');

  await open(`recipients/${firstRecipient}`);
  check(await page.locator('main h1 wbr').count() === 1, 'a long address has no break point before the @');

  await open('drafts');
  const clipped = await page.getByText(subject).first().evaluate((e) => e.scrollWidth > e.clientWidth);
  check(!clipped, 'the subject is cut off in the phone list of drafts');

  // Lab glass: the envelope window is the title of a draft and of a campaign; a long subject must not end after two lines.
  const longSubject = `${subject}, Führungen durch alle Räume und einem Rückblick auf das ganze Jahr`;
  await page.route('**/admin/api/campaigns', async (route) => {
    const json = await (await route.fetch()).json();
    for (const c of json.versaende) c.betreff = longSubject;
    await route.fulfill({ json });
  });
  for (const [width, h] of [[390, 844], [820, 1180], [1440, 900]]) {
    await page.setViewportSize({ width, height: h });
    for (const path of ['drafts', 'campaigns']) {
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
  assert.equal(await p.locator('.bottom-bar').isVisible(), false, 'bottom bar on the laptop');
  // Orange belongs to the administration and not to the accent colour of the settings: main button, icon of the
  // current area, most important figure. Every other icon and entry is grey.
  const accent = await p.evaluate(() => getComputedStyle(document.documentElement).getPropertyValue('--akzent').trim());
  assert.ok(accent, 'the accent colour of the settings is still delivered');
  assert.equal(await colour(p.locator('main').getByRole('link', { name: 'Neuer Entwurf' }), 'backgroundColor'), 'rgb(244, 130, 47)', 'main button');
  assert.equal(await colour(side.locator('[aria-current="page"] svg'), 'color'), 'rgb(160, 63, 0)', 'icon of the current area');
  assert.equal(await colour(side.getByRole('link', { name: 'Tags' }).locator('svg'), 'color'), 'rgb(86, 100, 104)', 'other icons');
  // Phone: the four main areas at the bottom; tablet: the same four in the top bar.
  for (const [size, bar] of [[{ width: 390, height: 844 }, 'nav.bottom-bar[aria-label="Hauptbereiche"]'], [{ width: 800, height: 900 }, '.app-topbar nav[aria-label="Hauptbereiche"]']]) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/admin/`);
    await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
    const links = p.locator(`${bar} a`);
    assert.deepEqual((await links.allInnerTexts()).map((t) => t.trim()), ['Übersicht', 'Empfänger', 'Entwürfe', 'Versände'], bar);
    assert.ok(await links.first().isVisible(), `${bar} hidden at ${size.width}`);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `sideways scrolling at ${size.width}`);
  }
}

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('ok layout: every page fits the screen');
