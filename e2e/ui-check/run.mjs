// Click-through of the whole administration (card CDB61E53, rule: every page, dialog and button before a release).
// Started by scripts/ui-check.sh, which provides the program, MariaDB and Mailpit. Environment: BASE, MAILPIT_API,
// SMTP_HOST, SMTP_PORT, ADMIN_LINK, OUT; BROWSERS, WIDTHS, SCHEMES (comma lists); ONLY (page names, for debugging).
// Writes OUT/findings-<browser>-<widths>.json and one picture per state. It never fails on a finding: report.mjs
// sums up and scripts/release-gate.mjs refuses a release with open findings.
import { mkdirSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import * as playwright from '../../scripts/node_modules/playwright/index.mjs';
import { passkeyEinrichten, postfach } from '../../scripts/browser-hilfen.mjs';
import { measure } from './rules.mjs';
import { filmMovement, holdTransitions, longestFrame } from './motion.mjs';
import { ADMIN, MARKER, seed } from './seed.mjs';

const env = (name, fallback) => process.env[name] || fallback;
const { BASE, MAILPIT_API, SMTP_HOST, SMTP_PORT, ADMIN_LINK, OUT, ONLY } = process.env;
assert.ok(BASE && MAILPIT_API && SMTP_HOST && SMTP_PORT && ADMIN_LINK && OUT, 'environment incomplete');
const BROWSERS = env('BROWSERS', 'chromium,firefox,webkit').split(',');
const WIDTHS = env('WIDTHS', '390,768,1024,1440,1920').split(',').map(Number);
const SCHEMES = env('SCHEMES', 'light,dark').split(',');
const HEIGHT = { 390: 844, 768: 1024, 1024: 768, 1440: 900, 1920: 1080 };
mkdirSync(OUT, { recursive: true });

// ---------------------------------------------------------------- Sign in once (virtual authenticator: Chromium only)
const setup = await playwright.chromium.launch();
const setupContext = await setup.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin' });
const setupPage = await setupContext.newPage();
await passkeyEinrichten(setupPage, ADMIN_LINK);
await setupPage.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await setupPage.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const data = await seed({ context: setupContext, base: BASE, mailApi: MAILPIT_API, smtpHost: SMTP_HOST, smtpPort: Number(SMTP_PORT) });
console.log(`seeded: ${data.done.length} steps, ${data.missed.length} missed ${data.missed.join(' | ')}`);
const storageState = await setupContext.storageState();
// WebKit does not send a "Secure" cookie over http://localhost.
for (const cookie of storageState.cookies) cookie.secure = false;
await setup.close();

const { ids } = data;
const PAGES = [
  ['overview', ''], ['recipients', 'recipients'], ['recipient', `recipients/${ids.recipient}`], ['tags', 'tags'],
  ['forms', 'forms'], ['import', 'import'], ['drafts', 'drafts'], ['draft-new', 'drafts/new'], ['draft', `drafts/${ids.htmlDraft}`],
  ['campaigns', 'campaigns'], ['campaign', `campaigns/${ids.campaign}`], ['templates', 'templates'], ['media', 'media'],
  ['reader-mails', 'reader-mails'], ['senders', 'senders'], ['people', 'people'], ['roles', 'people/roles'],
  ['person', `people/person/${ids.person}`], ['mail-servers', 'mail-servers'], ['domains', 'domains-and-website'],
  ['newsletters', 'newsletter'], ['server', 'server'], ['audit-log', 'audit-log'], ['bot-protection', 'bot-protection'],
  ['settings', 'settings'], ['account', 'account'],
].filter(([name]) => !ONLY || ONLY.split(',').includes(name));

const findings = new Map();
const counts = { pages: new Set(), dialogs: new Set(), states: 0, clicks: 0, images: 0, movements: 0, frames: 0, mails: 0 };
const notChecked = new Set(data.missed.map((m) => `seed step failed, its states are missing: ${m}`));
function add(finding, where) {
  const key = [finding.rule, where.page, finding.what.replace(/\d+/g, '#'), finding.el ?? '', finding.rule === 'low-contrast' ? '' : (finding.text ?? '').replace(/\d+/g, '#')].join('|');
  const known = findings.get(key);
  const seen = `${where.browser} ${where.width}px ${where.scheme}`;
  if (known) { if (!known.seen.includes(seen)) known.seen.push(seen); return; }
  findings.set(key, { id: '', ...finding, page: where.page, state: where.state, image: finding.image ?? where.image, seen: [seen] });
}

const slug = (s) => String(s).toLowerCase().replace(/[^a-z0-9äöüß]+/g, '-').replace(/^-|-$/g, '').slice(0, 50) || 'x';

async function settle(page) {
  await page.waitForLoadState('networkidle', { timeout: 2500 }).catch(() => {});
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]')
    && !document.getAnimations().some((a) => a.playState === 'running' && a.effect?.getTiming().iterations !== Infinity), null, { timeout: 4000 }).catch(() => {});
}

/** Measures and photographs the state on screen, in every colour scheme. */
async function record(page, where, { full = false } = {}) {
  counts.states++;
  for (const scheme of SCHEMES) {
    await page.emulateMedia({ colorScheme: scheme });
    // Colour transitions would be photographed and measured half way.
    const still = await page.addStyleTag({ content: '*, *::before, *::after { transition: none !important; }' }).catch(() => null);
    await page.waitForTimeout(120);
    const image = `${where.browser}/${where.width}/${where.page}--${slug(where.state)}--${scheme}.jpg`;
    await page.screenshot({ path: `${OUT}/${image}`, type: 'jpeg', quality: 70, fullPage: full }).then(() => counts.images++);
    for (const f of await page.evaluate(measure)) add(f, { ...where, scheme, image });
    await still?.evaluate((el) => el.remove()).catch(() => {});
  }
  await page.emulateMedia({ colorScheme: SCHEMES[0] });
}

/** Everything that can be clicked, one per kind (the rows of a list count once). Marks them with data-ui-check. */
function candidates() {
  const dialog = document.querySelector('[role="dialog"], [role="alertdialog"], dialog[open]');
  const list = [];
  const seen = new Set();
  const sel = 'button, [role="button"], [role="tab"], [role="switch"], [role="checkbox"], input[type="checkbox"], input[type="radio"], summary, a[href], [aria-haspopup]';
  for (const el of (dialog ?? document.body).querySelectorAll(sel)) {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2 || getComputedStyle(el).visibility === 'hidden') continue;
    if (el.disabled || el.getAttribute('aria-disabled') === 'true') continue;
    if (el.closest('nav[aria-label="Hauptnavigation"]')) continue; // walked separately
    const label = (el.getAttribute('aria-label') || el.textContent || el.getAttribute('name') || el.type || '').replace(/\s+/g, ' ').trim();
    const key = `${el.tagName}|${el.getAttribute('role') ?? ''}|${label.replace(/\S+@\S+/g, '@').replace(/\d+/g, '#').slice(0, 60)}`;
    if (seen.has(key)) continue;
    seen.add(key);
    el.setAttribute('data-ui-check', String(list.length));
    list.push({ key, label: label.slice(0, 60) || el.tagName.toLowerCase(), external: el.matches('a[href^="http"], a[download], a[target="_blank"], a[href^="mailto:"]') });
  }
  return list;
}

const snapshot = () => ({
  url: location.pathname + location.search,
  title: document.querySelector('main h1')?.textContent.trim() ?? '',
  text: (document.querySelector('main')?.innerText ?? '').replace(/\s+/g, ' '),
  dialog: [...document.querySelectorAll('[role="dialog"], [role="alertdialog"], dialog[open], [role="menu"], [role="listbox"]')]
    .filter((d) => d.getBoundingClientRect().height > 1).map((d) => (d.querySelector('h1, h2, h3')?.textContent ?? d.getAttribute('aria-label') ?? d.textContent).trim().slice(0, 40)).join(' + '),
});

// Signing out or registering a passkey would end the shared session or wait for hardware.
// The sidebar switch is remembered by the browser; the flow "sidebar-collapsed" uses it and puts it back.
const SKIP = /seitenleiste (ein|aus)klappen|abmelden|passkey|überall|diese sitzung|datei wählen|datei auswählen/i;

async function openPage(page, path) {
  await page.goto(`${BASE}/admin/${path}`);
  await page.locator('main h1, h1').first().waitFor({ timeout: 8000 }).catch(() => {});
  await page.waitForTimeout(150);
  await settle(page);
}

async function clickThrough(page, where, path) {
  await openPage(page, path);
  const list = await page.evaluate(candidates);
  for (const [index, item] of list.entries()) {
    if (item.external) { notChecked.add(`${where.page}: "${item.label}" leaves the program (link or download)`); continue; }
    if (/seitenleiste/i.test(item.label)) continue;
    if (SKIP.test(item.label)) { notChecked.add(`${where.page}: "${item.label}" (would end the session or needs a device or file)`); continue; }
    try {
      await openPage(page, path);
      const again = await page.evaluate(candidates);
      const at = again.findIndex((c) => c.key === item.key);
      if (at < 0) continue;
      const before = await page.evaluate(snapshot);
      const target = page.locator(`[data-ui-check="${at}"]`).first();
      // The skip link only appears with the keyboard, so it is used with the keyboard.
      if (/^zum inhalt$/i.test(item.label)) { await target.focus(); await page.keyboard.press('Enter'); } else await target.click({ timeout: 2500 });
      counts.clicks++;
      // A page change starts a moment after the click; without this wait it is measured half faded in.
      await page.waitForTimeout(350);
      await settle(page);
      const after = await page.evaluate(snapshot);
      const state = `click ${index} ${item.label}`;
      if (after.url === before.url && after.dialog === before.dialog && after.text === before.text) continue;
      await record(page, { ...where, state });
      if (after.dialog && after.dialog !== before.dialog) {
        counts.dialogs.add(`${where.page}: ${after.dialog}`);
        await page.keyboard.press('Escape');
        await settle(page);
        if ((await page.evaluate(snapshot)).dialog === after.dialog) add({ rule: 'dialog-stays-open', what: `Escape does not close "${after.dialog}"`, text: item.label }, { ...where, state, scheme: SCHEMES[0], image: `${where.browser}/${where.width}/${where.page}--${slug(state)}--${SCHEMES[0]}.jpg` });
      } else if (after.url !== before.url) {
        await page.goBack();
        await settle(page);
        const back = await page.evaluate(snapshot);
        if (back.url !== before.url || back.title !== before.title) add({ rule: 'back-broken', what: `the Back button after "${item.label}" does not return to "${before.title}"`, text: back.title }, { ...where, state, scheme: SCHEMES[0], image: `${where.browser}/${where.width}/${where.page}--${slug(state)}--${SCHEMES[0]}.jpg` });
      } else {
        // The page swapped its content without a new address: there has to be a visible way back.
        const beforeWords = new Set(before.text.split(' '));
        const words = after.text.split(' ');
        const fresh = words.filter((w) => !beforeWords.has(w)).length / Math.max(words.length, 1);
        if (fresh > 0.4) {
          const wayBack = await page.getByRole('button', { name: /zurück|schließen|abbrechen|fertig|ausblenden|zuklappen|weniger/i })
            .or(page.getByRole('link', { name: /zurück/i })).or(page.locator(`[data-ui-check="${at}"][aria-expanded], [data-ui-check="${at}"][aria-pressed], [data-ui-check="${at}"][role="tab"]`)).count();
          if (!wayBack) add({ rule: 'no-way-back', what: `"${item.label}" replaces the view and nothing leads back`, text: after.title }, { ...where, state, scheme: SCHEMES[0], image: `${where.browser}/${where.width}/${where.page}--${slug(state)}--${SCHEMES[0]}.jpg` });
        }
      }
    } catch (e) {
      notChecked.add(`${where.browser} ${where.width}px ${where.page}: "${item.label}" could not be clicked (${String(e.message).split('\n')[0].slice(0, 100)})`);
    }
  }
}

async function openMenu(page) {
  const button = page.getByRole('button', { name: 'Navigation öffnen' });
  if (await button.isVisible().catch(() => false)) { await button.click(); await settle(page); return true; }
  return false;
}
const menuLink = (page, name) => page.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).first();

/** The flows a blind click does not reach. Each runs on its own and is reported when it cannot run. */
async function flows(page, where) {
  const flow = async (name, run) => {
    try { await run({ ...where, page: name, state: 'flow' }); counts.pages.add(name); } catch (e) { notChecked.add(`${where.browser} ${where.width}px flow "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`); }
  };
  await flow('navigation-menu', async (at) => {
    await openPage(page, '');
    await openMenu(page);
    await record(page, at);
  });
  if (where.width >= 1024) await flow('newsletter-switch-hover', async (at) => {
    await openPage(page, '');
    await page.locator('label:has(select[aria-label="Newsletter"]):visible').first().hover({ timeout: 4000 });
    await settle(page);
    await record(page, at);
    const choice = page.locator('select[aria-label="Newsletter"]:visible').first();
    const before = await choice.inputValue({ timeout: 4000 });
    await choice.selectOption({ label: 'Yoga' }, { timeout: 4000 });
    try {
      await settle(page);
      await page.locator('label:has(select[aria-label="Newsletter"]):visible').first().hover({ timeout: 4000 });
      await settle(page);
      await record(page, { ...at, state: 'short name' });
    } finally {
      await choice.selectOption(before, { timeout: 4000 });
    }
  });
  if (where.width >= 1024) await flow('sidebar-collapsed', async (at) => {
    await openPage(page, '');
    await page.getByRole('button', { name: 'Seitenleiste einklappen' }).click({ timeout: 4000 });
    await settle(page);
    await record(page, at);
    await page.getByRole('button', { name: 'Seitenleiste ausklappen' }).click({ timeout: 4000 });
  });
  await flow('drafts-selected', async (at) => {
    await openPage(page, 'drafts');
    await page.locator('main input[type="checkbox"], main [role="checkbox"]').nth(1).click({ timeout: 4000 });
    await settle(page);
    await record(page, at);
  });
  await flow('draft-previews', async (at) => {
    await openPage(page, 'drafts');
    // The card of the draft made from HTML has to show that mail, not only its subject.
    const shows = await page.evaluate(([marker, subject]) => {
      const main = document.querySelector('main');
      const title = [...main.querySelectorAll('*')].find((e) => !e.children.length && e.textContent.includes(subject));
      let card = title;
      while (card?.parentElement && card.parentElement !== main && !card.querySelector('input, [role="checkbox"]')) card = card.parentElement;
      if (!card) return null;
      const framed = [...card.querySelectorAll('iframe')].some((f) => `${f.srcdoc} ${f.contentDocument?.body?.textContent ?? ''}`.includes(marker));
      return framed || card.textContent.includes(marker) || !!card.querySelector('img[src*="preview"]');
    }, [MARKER, 'Einladung zur Weihnachtsfeier']);
    assert.notEqual(shows, null, 'the draft card was not found');
    await record(page, at);
    if (!shows) add({ rule: 'preview-missing', what: 'the draft card shows no picture of its mail, although the mail has content', text: 'Einladung zur Weihnachtsfeier' }, { ...at, scheme: SCHEMES[0], image: `${at.browser}/${at.width}/draft-previews--flow--${SCHEMES[0]}.jpg` });
  });
  await flow('connection-check', async (at) => {
    await openPage(page, 'mail-servers');
    await page.getByRole('button', { name: /Verbindung testen|Verbindung prüfen/ }).first().click({ timeout: 4000 });
    await page.getByRole('dialog').getByText(/Verbindung (in Ordnung|nicht)/).first().waitFor({ timeout: 20000 });
    await settle(page);
    await record(page, at);
    counts.dialogs.add('mail-servers: Verbindung testen');
  });
  await flow('newsletter-edit', async (at) => {
    await openPage(page, 'newsletter');
    await page.getByRole('button', { name: / bearbeiten$/ }).first().click({ timeout: 4000 });
    await page.getByRole('dialog').waitFor({ timeout: 4000 });
    await settle(page);
    await record(page, at);
    counts.dialogs.add('newsletters: Newsletter bearbeiten');
  });
  await flow('reader-mail-pending', async (at) => {
    await openPage(page, 'reader-mails');
    await page.getByRole('listitem').filter({ hasText: 'Bestätigungs-Mail' }).getByRole('link', { name: /Bearbeiten/ }).click({ timeout: 4000 });
    await page.getByTestId('mail-editor').waitFor({ timeout: 8000 });
    await settle(page);
    await record(page, at);
    const subject = page.getByLabel('Betreff', { exact: true }).first();
    await subject.fill('Bitte bestätigen Sie Ihre Anmeldung bei uns', { timeout: 4000 });
    await page.waitForTimeout(2500);
    await settle(page);
    await record(page, { ...at, state: 'changed' });
    for (const frame of page.frames()) {
      if (frame !== page.mainFrame() && await frame.evaluate(lineUnderHeader).catch(() => false)) lineFound(at, 'reader-mail-pending--changed');
    }
    // Only a saved change that is not taken over yet raises the notice in the list.
    await page.getByRole('button', { name: 'Speichern', exact: true }).first().click({ timeout: 4000 });
    await page.waitForTimeout(1000);
    await settle(page);
    await openPage(page, 'reader-mails');
    await record(page, { ...at, state: 'list with a pending change' });
  });
  await flow('settings-categories', async (at) => {
    await openPage(page, 'settings');
    const categories = page.getByRole('navigation', { name: 'Kategorien' }).getByRole('link');
    const n = await categories.count();
    assert.ok(n > 1, 'no categories');
    for (let i = 0; i < n; i++) {
      const label = (await categories.nth(i).innerText()).split('\n')[0];
      const before = await page.evaluate(() => window.__transitions);
      await categories.nth(i).click({ timeout: 4000 });
      await settle(page);
      await record(page, { ...at, state: `category ${label}` });
      if (i && (await page.evaluate(() => window.__transitions)) > before) {
        add({ rule: 'category-switches-page', what: 'choosing a category runs a page transition instead of only swapping the content', text: 'Einstellungen' }, { ...at, scheme: SCHEMES[0], image: `${at.browser}/${at.width}/settings-categories--${slug(`category ${label}`)}--${SCHEMES[0]}.jpg` });
      }
      if (!(await categories.count())) await openPage(page, 'settings');
    }
  });
}

/** Films the movements between pages; needs the menu, so phones open it first. */
async function movements(page, where) {
  const film = async (name, start, act) => {
    try {
      await openPage(page, start);
      let shot = 0;
      const result = await filmMovement(page, () => act(page), async (i) => {
        const file = `${where.browser}/${where.width}/movement-${name}--${String(i).padStart(2, '0')}.jpg`;
        await page.screenshot({ path: `${OUT}/${file}`, type: 'jpeg', quality: 70 });
        shot++;
        return file;
      });
      counts.movements++;
      counts.frames += shot;
      counts.images += shot;
      for (const f of result.findings) add(f, { ...where, page: `movement-${name}`, state: 'moving', scheme: SCHEMES[0] });
      await openPage(page, start);
      const gap = await longestFrame(page, () => act(page));
      if (gap > 100) add({ rule: 'stutter', what: 'the movement stands still for more than 100 ms', text: `${gap} ms` }, { ...where, page: `movement-${name}`, state: 'moving', scheme: SCHEMES[0], image: result.frames[0] });
    } catch (e) {
      notChecked.add(`${where.browser} ${where.width}px movement "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`);
    }
  };
  const go = (label) => async (p) => { await openMenu(p); await menuLink(p, label).click({ timeout: 4000 }); };
  await film('overview-to-drafts', '', go('Entwürfe'));
  await film('drafts-to-overview', 'drafts', go('Übersicht'));
  await film('recipients-to-settings', 'recipients', go('Einstellungen'));
  await film('open-draft', 'drafts', (p) => p.getByRole('link', { name: /Weihnachtsfeier/ }).first().click({ timeout: 4000 }));
  await film('open-dialog', 'newsletter', (p) => p.getByRole('button', { name: / bearbeiten$/ }).first().click({ timeout: 4000 }));
}

/** A rule, border or thin bar between the logo or sender name and the first heading of a mail. */
function lineUnderHeader() {
  const heading = document.querySelector('h1, h2');
  if (!heading) return false;
  const limit = heading.getBoundingClientRect().top;
  const head = document.querySelector('img');
  const from = head && head.getBoundingClientRect().top < limit ? head.getBoundingClientRect().bottom : 0;
  return !!from && [...document.body.querySelectorAll('*')].some((e) => {
    const r = e.getBoundingClientRect(), s = getComputedStyle(e);
    if (r.width < 200 || r.bottom > limit + 1 || r.bottom < from) return false;
    const bar = r.height >= 2 && r.height <= 6 && !['rgba(0, 0, 0, 0)', 'rgb(255, 255, 255)'].includes(s.backgroundColor);
    return e.tagName === 'HR' || parseFloat(s.borderBottomWidth) >= 2 || parseFloat(s.borderTopWidth) >= 2 || bar;
  });
}
const lineFound = (at, image) => add({ rule: 'line-under-header', what: 'a line is drawn between the header of the mail and its text', text: 'Bestätigungs-Mail' },
  { ...at, state: 'mail', scheme: SCHEMES[0], image: `${at.browser}/${at.width}/${image}--${SCHEMES[0]}.jpg` });

/** The mails readers get, as a mail program shows them. */
async function readerMails(page, where) {
  const { mail } = postfach(MAILPIT_API);
  try {
    await mail('person01.beispiel@example.test', 'Bitte bestätigen');
    const found = await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent('subject:"bestätigen"')}`)).json();
    const message = await (await fetch(`${MAILPIT_API}/api/v1/message/${found.messages[0].ID}`)).json();
    // Embedded pictures (the logo) travel as attachments; a mail program shows them in place.
    let html = message.HTML;
    for (const part of message.Inline ?? []) {
      const bytes = await (await fetch(`${MAILPIT_API}/api/v1/message/${message.ID}/part/${part.PartID}`)).arrayBuffer();
      html = html.replaceAll(`cid:${part.ContentID}`, `data:${part.ContentType};base64,${Buffer.from(bytes).toString('base64')}`);
    }
    await page.setContent(html);
    await record(page, { ...where, page: 'confirmation-mail', state: 'mail' }, { full: true });
    counts.mails++;
    if (await page.evaluate(lineUnderHeader)) lineFound({ ...where, page: 'confirmation-mail' }, 'confirmation-mail--mail');
  } catch (e) {
    notChecked.add(`${where.browser} ${where.width}px confirmation mail: ${String(e.message).split('\n')[0].slice(0, 120)}`);
  }
}

const versions = {};
for (const browserName of BROWSERS) {
  const browser = await playwright[browserName].launch();
  versions[browserName] = browser.version();
  for (const width of WIDTHS) {
    const context = await browser.newContext({
      locale: 'de-DE', timezoneId: 'Europe/Berlin', storageState, viewport: { width, height: HEIGHT[width] ?? 900 },
      ...(width < 1024 ? { hasTouch: true } : {}),
    });
    await context.addInitScript(holdTransitions);
    let page;
    let current = 'start';
    const fresh = async () => {
      page = await context.newPage();
      // Leaving an unsaved draft asks first; the click-through always leaves.
      page.on('dialog', (d) => (d.type() === 'beforeunload' ? d.accept() : d.dismiss()).catch(() => {}));
      page.on('popup', (p) => p.close().catch(() => {}));
      // WebKit reports requests it dropped on leaving a page as errors; those are not the program's.
      page.on('pageerror', (e) => /access control checks|AbortError|Load failed|NetworkError/i.test(String(e.message))
        || add({ rule: 'script-error', what: String(e.message).slice(0, 160), text: '' }, { browser: browserName, width, page: current, state: 'load', scheme: SCHEMES[0], image: '' }));
      page.on('crash', () => notChecked.add(`${browserName} ${width}px: the browser page crashed on "${current}", it went on in a fresh one`));
    };
    await fresh();
    mkdirSync(`${OUT}/${browserName}/${width}`, { recursive: true });
    const at = { browser: browserName, width };
    const started = Date.now();
    for (const [name, path] of PAGES) {
      current = name;
      try {
        // A crashed or closed page must not cost every page after it.
        if (page.isClosed() || await page.evaluate(() => 1).then(() => false, () => true)) { await page.close().catch(() => {}); await fresh(); }
        await openPage(page, path);
        counts.pages.add(name);
        await record(page, { ...at, page: name, state: 'loaded' }, { full: true });
        await clickThrough(page, { ...at, page: name }, path);
      } catch (e) {
        notChecked.add(`${browserName} ${width}px page "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`);
      }
    }
    for (const [name, run] of [['flows', flows], ['movements', movements], ['mails', readerMails]]) {
      current = name;
      await page.close().catch(() => {});
      await fresh();
      await run(page, at);
    }
    await context.close();
    console.log(`${browserName} ${width}px done in ${Math.round((Date.now() - started) / 1000)}s: ${findings.size} findings, ${counts.images} pictures so far`);
  }
  await browser.close();
}

writeFileSync(`${OUT}/findings-${BROWSERS.join('-')}-${WIDTHS.join('-')}.json`, JSON.stringify({
  browsers: versions, widths: WIDTHS, schemes: SCHEMES,
  counts: { ...counts, pages: [...counts.pages], dialogs: [...counts.dialogs] },
  notChecked: [...notChecked], findings: [...findings.values()],
}, null, 1));
console.log(`written: ${findings.size} findings, ${counts.images} pictures, ${notChecked.size} not checked`);
