// Images and control counts of the way "write, check, send" (card BB05585F): every page and state on a computer
// and a phone, light and dark, against a running build. Run through scripts/write-send-images.sh (fresh database;
// sets BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, OUT). The counts go to <OUT>/counts.json.
import { chromium } from './node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi, warte } from './browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', OUT, ONLY } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME && OUT, 'environment incomplete');
mkdirSync(OUT, { recursive: true });

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-N', '-e', statement]).toString().trim();
const { mail, bekannte } = postfach(API);
const EDITOR = 'redaktion@example.test';
const SIZES = { desktop: { width: 1280, height: 800 }, tablet: { width: 820, height: 1180 }, phone: { width: 390, height: 844 } };

const browser = await chromium.launch({ args: ['--lang=de-DE'] });
const prompt = mailJa(browser);
const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: SIZES.desktop, reducedMotion: 'reduce' });
const p = await context.newPage();
const errors = [];
p.on('pageerror', (e) => errors.push(String(e)));
await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const api = await verwaltungsApi(context, BASE);

const counts = {};

/** Visible controls of the page content (buttons, links, fields), without the menu; and how many look primary. */
const count = () =>
  p.evaluate(() => {
    const root = document.querySelector('#inhalt') ?? document.querySelector('main');
    const probe = document.body.appendChild(document.createElement('div'));
    probe.className = 'bg-primary';
    const primary = getComputedStyle(probe).backgroundColor;
    probe.remove();
    const visible = (e) => {
      const r = e.getBoundingClientRect();
      if (r.width < 2 || r.height < 2 || e.closest('.sr-only')) return false;
      for (let n = e; n && n !== document.body; n = n.parentElement) {
        const s = getComputedStyle(n);
        if (s.display === 'none' || s.visibility === 'hidden' || s.opacity === '0') return false;
      }
      return true;
    };
    const all = [...root.querySelectorAll('button, a[href], input, textarea, select, [role=button]')].filter(
      (e) => visible(e) && !e.parentElement.closest('button, a[href]'),
    );
    return {
      controls: all.length,
      primary: all.filter((e) => getComputedStyle(e).backgroundColor === primary && !e.disabled).map((e) => (e.textContent || e.value).trim()),
      height: (root.querySelector('.page-scroll') ? root.querySelector('.page-scroll').scrollHeight : 0) || document.documentElement.scrollHeight,
    };
  });

/**
 * One state of one page in all four looks. `open` brings the page into the state (after `goto`), `block` is a list
 * of [pattern, handler] routes that last as long as the pictures of this state.
 */
async function state(name, path, { open = async () => {}, routes = [], settle = 600 } = {}) {
  if (ONLY && !new RegExp(ONLY).test(name)) return;
  for (const [pattern, handler] of routes) await p.route(pattern, handler);
  for (const [device, size] of Object.entries(SIZES)) {
    await p.setViewportSize(size);
    await p.goto(`${BASE}/admin${path}`);
    await p.waitForTimeout(settle);
    await open(device);
    await p.waitForTimeout(500);
    const c = await count();
    if (device === 'desktop') counts[name] = c;
    else counts[name][`${device}Height`] = c.height;
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, scheme);
      await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
      await p.mouse.move(size.width - 2, size.height - 2);
      await p.screenshot({ path: `${OUT}/${name}-${device}-${scheme}.png`, animations: 'disabled' });
    }
    await setScreenshotColorScheme(p, 'light');
    console.log(`  ${name} ${device}: ${JSON.stringify(c)}`);
  }
  for (const [pattern, handler] of routes) await p.unroute(pattern, handler);
  await p.setViewportSize(SIZES.desktop);
}

const hold = (pattern) => [pattern, () => {}];
const fail = (pattern, method) => [
  pattern,
  (route) => (method && route.request().method() !== method ? route.fallback() : route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Der Server ist gerade nicht erreichbar."}' })),
];
const rights = (keep) => [
  (url) => url.pathname.endsWith('/api/session'),
  async (route) => {
    const response = await route.fetch();
    const s = await response.json();
    s.rechte = keep;
    s.superadmin = false;
    if (s.benutzer) s.benutzer.superadmin = false;
    await route.fulfill({ response, json: s });
  },
];
const READ = ['kontakte.lesen', 'versand.lesen'];
const api_ = (path) => new RegExp(`/admin/api/${path}(\\?.*)?$`);
const testButton = () => p.getByRole('button', { name: 'Test-Mail an mich' });

// ---------------------------------------------------------------- Empty installation
await state('overview-empty', '/');
await state('drafts-empty', '/drafts');
await state('sends-empty', '/campaigns');
await state('new-empty', '/drafts/new');

const blocks = [
  { type: 'heading', text: 'Frohe Feiertage', align: 'left' },
  { type: 'text', text: 'Guten Tag,\n\nvom **27. bis 30. Dezember** sind wir vormittags für Sie da.\n\nIhr Praxisteam', align: 'left' },
];
const create = async (betreff, content = blocks) => (await api.post('campaigns', { betreff, text: '', blocks: content, text_manual: false, html: null })).id;
/** Test mail, code and release through the administration's own requests. */
async function release(id, sendAt = null) {
  const subject = (await api.get(`campaigns/${id}`)).versand.betreff;
  const before = await bekannte(EDITOR, subject);
  await api.post(`campaigns/${id}/test`);
  const code = (await mail(EDITOR, subject, before)).match(/\b(\d{6})\b/)[1];
  await api.post(`campaigns/${id}/release`, { code, ...(sendAt ? { send_at: sendAt } : {}) });
}

const emptyDraft = await create('Noch ohne Empfänger');
await state('draft-empty', `/drafts/${emptyDraft}`, { settle: 1500 });
await api.post('drafts/delete', { ids: [emptyDraft], confirm: true });

// ---------------------------------------------------------------- With recipients, one sent newsletter and a draft
sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ${Array.from({ length: 21 }, (_, i) => `('leser${i + 1}@example.test','subscribed','website',NOW(),UUID())`).join(',')}`);
for (const [name, status] of [['dora', 'unsubscribed'], ['emil', 'pending'], ['finn', 'cleaned']])
  sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('${name}@example.test','${status}','website',NOW(),UUID())`);
sql('UPDATE mailserver SET pro_minute = 0, pro_stunde = 0, pro_tag = 0');
const sent = await create('Unser Praxisurlaub im Oktober');
await release(sent);
for (let i = 0; i < 100 && sql(`SELECT status FROM campaigns WHERE id = ${sent}`) !== 'done'; i++) await warte(200);
const draft = await create('Unsere Sprechzeiten zwischen den Jahren');
await state('overview-full', '/');
await state('overview-loading', '/', { routes: [hold(api_('overview'))] });
await state('overview-error', '/', { routes: [fail(api_('overview'))] });
await state('overview-norights', '/', { routes: [rights(READ)] });
await state('drafts-full', '/drafts');
await state('drafts-loading', '/drafts', { routes: [hold(api_('campaigns'))] });
await state('drafts-error', '/drafts', { routes: [fail(api_('campaigns'))] });
await state('drafts-norights', '/drafts', { routes: [rights(READ)] });
await state('new-full', '/drafts/new');
await state('new-error', '/drafts/new', { routes: [fail(api_('campaigns/tags'))] });
await state('new-norights', '/drafts/new', { routes: [rights(READ)] });
await state('draft-full', `/drafts/${draft}`, { settle: 1500 });
await state('draft-loading', `/drafts/${draft}`, { routes: [hold(api_(`campaigns/${draft}`))] });
await state('draft-loaderror', `/drafts/${draft}`, { routes: [fail(api_(`campaigns/${draft}`))] });
await state('draft-unsaved', `/drafts/${draft}`, {
  settle: 1500,
  routes: [fail(api_(`campaigns/${draft}`), 'POST')],
  open: async () => {
    await p.getByRole('textbox', { name: 'Betreff' }).pressSequentially(' und');
    await p.getByText('Ihre letzte Änderung ist noch nicht gespeichert').first().waitFor();
  },
});
await state('draft-norights', `/drafts/${draft}`, { settle: 1500, routes: [rights(READ)] });
await state('draft-norelease', `/drafts/${draft}`, { settle: 1500, routes: [rights([...READ, 'versand.bearbeiten'])] });

// The question before the test mail, then a test mail that does not go out, and the same page opened again.
prompt.zeigen = true;
await state('draft-testmail-question', `/drafts/${draft}`, {
  settle: 1500,
  open: async () => {
    await testButton().click();
    await p.getByRole('button', { name: 'Test-Mail senden' }).waitFor();
  },
});
prompt.zeigen = false;
const port = sql('SELECT port FROM mailserver ORDER BY id LIMIT 1');
sql('UPDATE mailserver SET port = 1');
await state('draft-testmail-failed', `/drafts/${draft}`, {
  settle: 1500,
  open: async () => {
    await testButton().click();
    await p.getByText('Die Test-Mail ist nicht rausgegangen.').waitFor();
  },
});
sql(`UPDATE mailserver SET port = ${port}`);
await state('draft-testmail-failed-reloaded', `/drafts/${draft}`, { settle: 1500, open: () => testButton().waitFor() });

// After the test mail: the next step is the code.
let tested = false;
const afterTest = async () => {
  if (!tested) {
    await testButton().click();
    tested = true;
  }
  await p.getByLabel('Code aus der Test-Mail').waitFor();
  await p.waitForTimeout(1200);
};
await state('draft-code', `/drafts/${draft}`, { settle: 1500, open: afterTest });
await state('draft-wrongcode', `/drafts/${draft}`, {
  settle: 1500,
  open: async () => {
    await p.getByLabel('Code aus der Test-Mail').fill('000000');
    await p.getByRole('button', { name: /freigeben und versenden|Personen? senden/i }).click();
    await p.getByRole('alert').filter({ hasText: /Code/ }).first().waitFor();
  },
});

// ---------------------------------------------------------------- A send that runs, a planned one, the list, the report
const running = await create('Unsere neuen Öffnungszeiten');
const later = new Date(Date.now() + 3 * 86400000).toISOString().slice(0, 10);
await release(running, `${later}T08:00`);
sql(`UPDATE deliveries SET next_attempt_at = NOW() + INTERVAL 2 DAY WHERE campaign_id = ${running}`);
sql(`UPDATE deliveries SET status = 'sent', sent_at = NOW() WHERE campaign_id = ${running} ORDER BY id LIMIT 12`);
sql(`UPDATE campaigns SET status = 'sending', scheduled_at = NULL WHERE id = ${running}`);
await state('sending-full', `/campaigns/${running}`, { settle: 1500 });
await state('sending-loading', `/campaigns/${running}`, { routes: [hold(api_(`campaigns/${running}`))] });
await state('sending-error', `/campaigns/${running}`, { routes: [fail(api_(`campaigns/${running}`))] });
await state('sending-norights', `/campaigns/${running}`, { settle: 1500, routes: [rights(READ)] });
const planned = await create('Einladung zum Infoabend');
await release(planned, `${later}T08:00`);
await state('planned-full', `/campaigns/${planned}`, { settle: 1500 });
await state('planned-norights', `/campaigns/${planned}`, { settle: 1500, routes: [rights(READ)] });
await state('sends-full', '/campaigns');
await state('sends-loading', '/campaigns', { routes: [hold(api_('campaigns'))] });
await state('sends-error', '/campaigns', { routes: [fail(api_('campaigns'))] });
await state('report-full', `/campaigns/${sent}`, { settle: 1500 });
await state('report-loading', `/campaigns/${sent}`, { routes: [hold(api_(`campaigns/${sent}`))] });
await state('report-error', `/campaigns/${sent}`, { routes: [fail(api_(`campaigns/${sent}`))] });
await state('report-norights', `/campaigns/${sent}`, { settle: 1500, routes: [rights(READ)] });

// Every other page of the menu, for the count of what each one shows.
for (const page of ['recipients', 'tags', 'forms', 'import', 'templates', 'media', 'reader-mails', 'senders', 'people', 'mail-servers', 'domains-and-website', 'newsletter', 'server', 'audit-log', 'bot-protection', 'settings'])
  await state(`page-${page}`, `/${page}`, { settle: 1500 });

writeFileSync(`${OUT}/counts.json`, JSON.stringify(counts, null, 1));
assert.deepEqual(errors, []);
await browser.close();
console.log('Images of write and send written.');
