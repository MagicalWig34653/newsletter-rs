// Click-through of the whole administration (card CDB61E53, rule: every page, dialog and button before a release).
// Started by scripts/ui-check.sh, which provides the program, MariaDB and Mailpit. Environment: BASE, MAILPIT_API,
// SMTP_HOST, SMTP_PORT, ADMIN_LINK, OUT; BROWSERS, WIDTHS, SCHEMES (comma lists); ONLY (page names, for debugging).
// Writes OUT/findings-<browser>-<widths>.json and one picture per state. It never fails on a finding: report.mjs
// sums up and scripts/release-gate.mjs refuses a release with open findings. With STRICT=1 it does fail when test data
// is missing or a whole step could not run, after writing the result.
import { mkdirSync, writeFileSync } from 'node:fs';
import assert from 'node:assert/strict';
import * as playwright from '../../scripts/node_modules/playwright/index.mjs';
import { link, passkeyEinrichten, postfach } from '../../scripts/browser-hilfen.mjs';
import { draftCardShowsMail, measure, switchScheme } from './rules.mjs';
import { filmMovement, holdTransitions, longestFrame } from './motion.mjs';
import { LOW_RIGHTS, MARKER, seed } from './seed.mjs';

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
// WebKit does not send a "Secure" cookie over http://localhost.
const session = async (context) => {
  const state = await context.storageState();
  for (const cookie of state.cookies) cookie.secure = false;
  return state;
};
const storageState = await session(setupContext);
// A second person who may only read the recipients: what they see is checked too.
let lowState = null;
try {
  const context = await setup.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin' });
  const page = await context.newPage();
  await passkeyEinrichten(page, link(await postfach(MAILPIT_API).mail(LOW_RIGHTS, 'Zugang'), '/admin/setup'));
  await page.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await page.locator('h1').first().waitFor();
  lowState = await session(context);
} catch (e) {
  data.missed.push(`sign-in of the person with few rights: ${String(e.message).split('\n')[0]}`);
}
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
const notChecked = new Set([
  'dialogs, menus and unfolded parts: their buttons are pressed one level deep (a dialog opened from a menu too); what lies deeper is only photographed',
  'movements: page changes, opening a draft, menu and dialog are filmed; hover, toasts, folding sections and dropdowns are not',
  'slow network and server errors: only while a page loads, not after pressing a button',
  'few rights: one role (read recipients), loaded pages only',
  'mails: only the ones this run sends, shown in the browser engine, not in a mail program; the real Safari app',
]);
const failed = new Set();
const parts = [];
// Deleting and the like empties the test data, so these buttons are pressed last.
const destructive = [];
const DESTRUCTIVE = /lösch|entfern|archivier|sperr|zurücksetzen|zurückziehen|widerruf|trennen|verwerfen|abbestell|versand abbrechen/i;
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
async function record(page, where, { full = false, mail = false } = {}) {
  counts.states++;
  for (const scheme of SCHEMES) {
    if (!await switchScheme(page, scheme)) failed.add(`${where.browser} ${where.width}px "${where.page}" ${where.state}: the administration did not switch to ${scheme}`);
    const image = `${where.browser}/${where.width}/${where.page}--${slug(where.state)}--${scheme}.jpg`;
    await page.screenshot({ path: `${OUT}/${image}`, type: 'jpeg', quality: 70, fullPage: full }).then(() => counts.images++);
    for (const f of await page.evaluate(measure, { mail })) add(f, { ...where, scheme, image });
  }
  await switchScheme(page, SCHEMES[0]);
}

/** Everything that can be clicked, one per kind (the rows of a list count once). Marks them with data-ui-check. */
function candidates() {
  const dialog = [...document.querySelectorAll('[role="dialog"], [role="alertdialog"], dialog[open], [role="menu"], [role="listbox"]')]
    .filter((d) => d.getBoundingClientRect().height > 1).at(-1);
  for (const el of document.querySelectorAll('[data-ui-check]')) el.removeAttribute('data-ui-check');
  const list = [];
  const seen = new Set();
  const sel = 'button, [role="button"], [role="menuitem"], [role="option"], [role="tab"], [role="switch"], [role="checkbox"], input[type="checkbox"], input[type="radio"], summary, a[href], [aria-haspopup]';
  for (const el of (dialog ?? document.body).querySelectorAll(sel)) {
    const r = el.getBoundingClientRect();
    if (r.width < 2 || r.height < 2 || !el.checkVisibility({ checkVisibilityCSS: true })) continue; // also inside a closed <details>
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

/** Opens `path` and clicks the buttons of `trail` one after another (found by their keys, which survive a reload). A
 *  button that is gone was one that stays open once pressed. */
async function follow(page, path, trail) {
  await openPage(page, path);
  for (const step of trail) await clickByKey(page, step.key);
}

async function clickByKey(page, key) {
  const at = (await page.evaluate(candidates)).findIndex((c) => c.key === key);
  if (at < 0) return false;
  await page.locator(`[data-ui-check="${at}"]`).first().click({ timeout: 2500 });
  await page.waitForTimeout(350);
  await settle(page);
  return true;
}

async function pressInDialog(page, { where, path, trail, inner }) {
  const outer = trail.at(-1);
  const state = `dialog ${outer.label.slice(0, 20)} then ${inner.label}`;
  try {
    await follow(page, path, trail);
    const before = await page.evaluate(snapshot);
    if (!(await clickByKey(page, inner.key))) return;
    counts.clicks++;
    const after = await page.evaluate(snapshot);
    if (after.url === before.url && after.dialog === before.dialog && after.text === before.text) {
      // Nothing on the page changed, the dialog itself may have (a message, a next step).
      if (!after.dialog) return;
    }
    await record(page, { ...where, state });
  } catch (e) {
    notChecked.add(`${where.browser} ${where.width}px ${where.page}: "${inner.label}" in "${outer.label}" could not be clicked (${String(e.message).split('\n')[0].slice(0, 100)})`);
  }
}

/** Presses everything on the page. What a press unfolds ("⋯", "Zahlen und Verlauf anzeigen") or puts in place of the
 *  first question of a new draft is pressed as well: `opened` is that press, `known` what was seen on this page before. */
async function clickThrough(page, where, path, opened = null, known = new Set()) {
  const trail = opened ? [opened] : [];
  await follow(page, path, trail);
  const list = await page.evaluate(candidates);
  const todo = [...list.entries()].filter(([, item]) => !known.has(item.key));
  for (const [, item] of todo) known.add(item.key);
  for (const [place, item] of todo) {
    const index = opened ? `${opened.index}${String(place).padStart(3, '0')}` : place;
    if (item.external) { notChecked.add(`${where.page}: "${item.label}" leaves the program (link or download)`); continue; }
    if (/seitenleiste/i.test(item.label)) continue;
    if (SKIP.test(item.label)) { notChecked.add(`${where.page}: "${item.label}" (would end the session or needs a device or file)`); continue; }
    try {
      await follow(page, path, trail);
      const again = await page.evaluate(candidates);
      const at = again.findIndex((c) => c.key === item.key);
      if (at < 0) continue;
      const before = await page.evaluate(snapshot);
      const target = page.locator(`[data-ui-check="${at}"]`).first();
      const unfolds = where.page === 'draft-new' || await target.getAttribute('aria-expanded') !== null;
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
        for (const inner of await page.evaluate(candidates)) {
          if (inner.external) { notChecked.add(`${where.page}: "${inner.label}" leaves the program (link or download)`); continue; }
          if (SKIP.test(inner.label)) { notChecked.add(`${where.page}: "${inner.label}" (would end the session or needs a device or file)`); continue; }
          const press = { where, path, trail: [...trail, item], inner };
          if (DESTRUCTIVE.test(inner.label)) destructive.push(press);
          else await pressInDialog(page, press);
        }
        // The presses above reloaded the page: open the dialog again before closing it with the keyboard.
        await follow(page, path, [...trail, item]);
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
        if (unfolds && !opened) await clickThrough(page, where, path, { ...item, index }, known);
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
    try { await run({ ...where, page: name, state: 'flow' }); counts.pages.add(name); } catch (e) { failed.add(`${where.browser} ${where.width}px flow "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`); }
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
    // Ticks show only after „Auswählen“ (card BB05585F).
    await page.getByRole('button', { name: 'Auswählen', exact: true }).click({ timeout: 4000 });
    await page.locator('main input[type="checkbox"], main [role="checkbox"]').nth(1).click({ timeout: 4000 });
    await settle(page);
    await record(page, at);
  });
  await flow('draft-previews', async (at) => {
    await openPage(page, 'drafts');
    // The card of the draft made from HTML has to show that mail, not only its subject.
    const shows = await draftCardShowsMail(page, MARKER, 'Einladung zur Weihnachtsfeier');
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

/** Films the movements between pages and of the menu and a dialog, in every colour scheme. */
async function movements(page, where) {
  const film = async (name, start, act, prepare = async () => {}) => {
    for (const scheme of SCHEMES) {
      try {
        await page.emulateMedia({ colorScheme: scheme });
        await openPage(page, start);
        await prepare(page);
        let shot = 0;
        const result = await filmMovement(page, () => act(page), async (i) => {
          const file = `${where.browser}/${where.width}/movement-${name}-${scheme}--${String(i).padStart(2, '0')}.jpg`;
          await page.screenshot({ path: `${OUT}/${file}`, type: 'jpeg', quality: 70 });
          shot++;
          return file;
        });
        counts.movements++;
        counts.frames += shot;
        counts.images += shot;
        for (const f of result.findings) add(f, { ...where, page: `movement-${name}`, state: 'moving', scheme });
        if (scheme !== SCHEMES[0]) continue;
        await openPage(page, start);
        await prepare(page);
        const gap = await longestFrame(page, () => act(page));
        if (gap > 100) add({ rule: 'stutter', what: 'the movement stands still for more than 100 ms', text: `${gap} ms` }, { ...where, page: `movement-${name}`, state: 'moving', scheme, image: result.frames[0] });
      } catch (e) {
        failed.add(`${where.browser} ${where.width}px movement "${name}" ${scheme}: ${String(e.message).split('\n')[0].slice(0, 120)}`);
      }
    }
    await page.emulateMedia({ colorScheme: SCHEMES[0] });
  };
  const go = (label) => async (p) => { await openMenu(p); await menuLink(p, label).click({ timeout: 4000 }); };
  const edit = (p) => p.getByRole('button', { name: / bearbeiten$/ }).first().click({ timeout: 4000 });
  await film('overview-to-drafts', '', go('Entwürfe'));
  await film('drafts-to-overview', 'drafts', go('Übersicht'));
  await film('recipients-to-settings', 'recipients', go('Einstellungen'));
  await film('open-draft', 'drafts', (p) => p.getByRole('link', { name: /Weihnachtsfeier/ }).first().click({ timeout: 4000 }));
  await film('open-dialog', 'newsletter', edit);
  await film('close-dialog', 'newsletter', (p) => p.keyboard.press('Escape'), async (p) => { await edit(p); await settle(p); });
  // Pointing with the mouse (desktop only). Messages that pop up do not exist, folded parts open without movement and
  // the list of a <select> is drawn by the operating system, not by the page: nothing more to film there.
  if (where.width >= 1024) {
    const away = async (p) => { await p.mouse.move(0, 0); await settle(p); };
    await film('hover-button', 'recipients', (p) => p.getByRole('button', { name: /Empfänger hinzufügen/ }).first().hover({ timeout: 4000 }), away);
    const collapse = async (p) => {
      const button = p.getByRole('button', { name: 'Seitenleiste einklappen' });
      if (await button.isVisible().catch(() => false)) await button.click({ timeout: 4000 });
      await away(p);
    };
    await film('hover-collapsed-menu', '', async (p) => {
      await menuLink(p, 'Entwürfe').hover({ timeout: 4000 });
      await p.getByRole('tooltip').first().waitFor({ timeout: 4000 });
    }, collapse);
    await openPage(page, '');
    await page.getByRole('button', { name: 'Seitenleiste ausklappen' }).click({ timeout: 4000 }).catch(() => {});
  }
  if (where.width < 1024) {
    await film('open-menu', '', (p) => p.getByRole('button', { name: 'Navigation öffnen' }).click({ timeout: 4000 }));
    await film('close-menu', '', (p) => p.keyboard.press('Escape'), openMenu);
  }
}

/** What a person must never read: status numbers, raw data, names from inside the program. */
function rawError() {
  const text = document.body.innerText;
  return text.match(/\b(500|502|503)\b|Internal Server|\{"|\[object |TypeError|Failed to fetch|undefined|NaN\b/)?.[0] ?? '';
}

/** Every page while the server is slow, while it fails, and as a person with few rights sees it. */
async function hardTimes(page, where, context) {
  const check = async (page, name, state) => {
    const at = { ...where, page: name, state };
    await record(page, at);
    const image = `${where.browser}/${where.width}/${name}--${slug(state)}--${SCHEMES[0]}.jpg`;
    const raw = await page.evaluate(rawError);
    if (raw) add({ rule: 'raw-error', what: `the page shows "${raw}"`, text: state }, { ...at, scheme: SCHEMES[0], image });
    if (await page.getByTestId('platzhalter').first().isVisible().catch(() => false)) add({ rule: 'stuck-loading', what: 'the page stays in its loading state', text: state }, { ...at, scheme: SCHEMES[0], image });
  };
  const each = async (p, state, visit) => {
    for (const [name, path] of PAGES) {
      try { await visit(p, path); await check(p, name, state); } catch (e) { failed.add(`${where.browser} ${where.width}px ${state} "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`); }
    }
  };
  const api = '**/admin/api/**';
  const later = async (route) => { await new Promise((r) => setTimeout(r, 1500)); await route.continue().catch(() => {}); };
  await page.route(api, later);
  await each(page, 'slow network', async (p, path) => {
    await p.goto(`${BASE}/admin/${path}`);
    await p.waitForTimeout(600);
    await record(p, { ...where, page: PAGES.find((x) => x[1] === path)[0], state: 'still loading' });
    await p.waitForLoadState('networkidle', { timeout: 20000 }).catch(() => {});
    await p.locator('[data-testid="platzhalter"]').first().waitFor({ state: 'detached', timeout: 15000 }).catch(() => {});
  });
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  await page.route(api, (route) => (new URL(route.request().url()).pathname.endsWith('/session')
    ? route.continue() : route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"stoerung"}' })));
  await each(page, 'server error', async (p, path) => { await openPage(p, path); await p.waitForTimeout(1500); });
  await page.unrouteAll({ behavior: 'ignoreErrors' });
  if (!lowState) return;
  const low = await context(lowState);
  const other = await low.newPage();
  await each(other, 'few rights', openPage);
  await low.close();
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
const lineFound = (at, image) => add({ rule: 'line-under-header', what: 'a line is drawn between the header of the mail and its text', text: image },
  { ...at, state: 'mail', scheme: SCHEMES[0], image: `${at.browser}/${at.width}/${image}--${SCHEMES[0]}.jpg` });

/** Every kind of mail this run sent (one per subject), as a mail program shows it. */
async function mails(page, where) {
  try {
    const list = await (await fetch(`${MAILPIT_API}/api/v1/messages?limit=500`)).json();
    const kinds = new Map(list.messages.map((m) => [m.Subject.replace(/\d+/g, '#'), m]));
    assert.ok(kinds.size, 'no mail was sent');
    for (const { ID, Subject } of kinds.values()) {
      const message = await (await fetch(`${MAILPIT_API}/api/v1/message/${ID}`)).json();
      // Embedded pictures (the logo) travel as attachments; a mail program shows them in place.
      let html = message.HTML || `<pre style="white-space:pre-wrap;overflow-wrap:anywhere">${message.Text.replace(/&/g, '&amp;').replace(/</g, '&lt;')}</pre>`;
      for (const part of message.Inline ?? []) {
        const bytes = await (await fetch(`${MAILPIT_API}/api/v1/message/${ID}/part/${part.PartID}`)).arrayBuffer();
        html = html.replaceAll(`cid:${part.ContentID}`, `data:${part.ContentType};base64,${Buffer.from(bytes).toString('base64')}`);
      }
      // A mail without dark colours of its own stands on white in a mail program, not on the browser's dark canvas.
      if (!/color-scheme/i.test(html)) html = `<style>:root{color-scheme:light;background:#fff;color:#000}</style>${html}`;
      // Each mail in its own tab: Chromium keeps the colour scheme of the document before.
      const view = await page.context().newPage();
      await view.setContent(html);
      const state = slug(Subject.replace(/\d+/g, ''));
      await record(view, { ...where, page: 'mail', state }, { full: true, mail: true });
      counts.mails++;
      if (await view.evaluate(lineUnderHeader)) lineFound({ ...where, page: 'mail' }, `mail--${state}`);
      await view.close();
    }
  } catch (e) {
    failed.add(`${where.browser} ${where.width}px mails: ${String(e.message).split('\n')[0].slice(0, 120)}`);
  }
}

const versions = {};
const open = async (browser, width, state) => {
  const context = await browser.newContext({
    locale: 'de-DE', timezoneId: 'Europe/Berlin', storageState: state, viewport: { width, height: HEIGHT[width] ?? 900 },
    ...(width < 1024 ? { hasTouch: true } : {}),
  });
  await context.addInitScript(holdTransitions);
  // The click-through also presses "Dunkel"; the next page load is back to the emulated scheme.
  // (Sandboxed preview frames have no storage.)
  await context.addInitScript(() => { try { localStorage.removeItem('nl-darstellung'); } catch { /* no storage */ } });
  return context;
};
let current = 'start';
const newPage = async (context, browserName, width) => {
  const page = await context.newPage();
  // Leaving an unsaved draft asks first; the click-through always leaves.
  page.on('dialog', (d) => (d.type() === 'beforeunload' ? d.accept() : d.dismiss()).catch(() => {}));
  page.on('popup', (p) => p.close().catch(() => {}));
  // WebKit reports requests it dropped on leaving a page as errors; those are not the program's.
  page.on('pageerror', (e) => /access control checks|AbortError|Load failed|NetworkError/i.test(String(e.message))
    || add({ rule: 'script-error', what: String(e.message).slice(0, 160), text: '' }, { browser: browserName, width, page: current, state: 'load', scheme: SCHEMES[0], image: '' }));
  page.on('crash', () => notChecked.add(`${browserName} ${width}px: the browser page crashed on "${current}", it went on in a fresh one`));
  return page;
};
for (const browserName of BROWSERS) {
  const browser = await playwright[browserName].launch();
  versions[browserName] = browser.version();
  for (const width of WIDTHS) {
    const context = await open(browser, width, storageState);
    let page;
    const fresh = async () => { page = await newPage(context, browserName, width); };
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
        failed.add(`${browserName} ${width}px page "${name}": ${String(e.message).split('\n')[0].slice(0, 120)}`);
      }
    }
    const rest = [['flows', flows], ['movements', movements], ['mails', mails], ['hard times', (p, w) => hardTimes(p, w, (state) => open(browser, width, state))]];
    for (const [name, run] of rest) {
      current = name;
      await page.close().catch(() => {});
      await fresh();
      await run(page, at);
    }
    await context.close();
    parts.push(`${browserName}/${width}`);
    console.log(`${browserName} ${width}px done in ${Math.round((Date.now() - started) / 1000)}s: ${findings.size} findings, ${counts.images} pictures so far`);
  }
  await browser.close();
}
current = 'destructive';
for (const press of destructive) {
  const browser = await playwright[press.where.browser].launch();
  const context = await open(browser, press.where.width, storageState);
  await pressInDialog(await newPage(context, press.where.browser, press.where.width), press);
  await browser.close();
}

writeFileSync(`${OUT}/findings-${BROWSERS.join('-')}-${WIDTHS.join('-')}.json`, JSON.stringify({
  browsers: versions, widths: WIDTHS, schemes: SCHEMES, parts,
  counts: { ...counts, pages: [...counts.pages], dialogs: [...counts.dialogs] },
  seedMissed: data.missed, failed: [...failed], notChecked: [...notChecked], findings: [...findings.values()],
}, null, 1));
console.log(`written: ${findings.size} findings, ${counts.images} pictures, ${notChecked.size} not checked, ${data.missed.length} seed steps missed, ${failed.size} steps failed`);
for (const line of [...data.missed, ...failed]) console.log(`  ${line}`);
if (process.env.STRICT && (data.missed.length || failed.size)) process.exit(1);
