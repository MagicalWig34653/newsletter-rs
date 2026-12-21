// Concept mockups for "Schutz vor Bots" (card 93BCF6BA): the real admin UI with mockup.patch applied and built,
// served with a faked API. Run from the repository root:
//   git apply docs/konzept/bot-protection/mockup.patch && (cd frontend && npm run build)
//   node docs/konzept/bot-protection/mockups.mjs [output-dir]
import { chromium } from '../../../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { existsSync, mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';

const OUT = process.argv[2] ?? 'target/bot-protection';
const DIST = 'frontend/dist';
const BASE = 'https://news.example.test';
mkdirSync(OUT, { recursive: true });

const days = (passed, rejected, spike = 0) =>
  Array.from({ length: 30 }, (_, i) => ({
    day: new Date(Date.UTC(2026, 10, 22 + i)).toISOString().slice(0, 10),
    passed: Math.round(passed * (1 + 0.6 * Math.sin(i * 1.7))),
    rejected: Math.round(rejected * (1 + 0.5 * Math.cos(i * 2.3))) + (i === 21 ? spike : i === 22 ? spike / 2 : 0),
  }));
const way = (key, label, series, shares) => {
  const rejected = series.reduce((s, d) => s + d.rejected, 0);
  let left = rejected;
  const reasons = shares.map(([k, share], i) => {
    const count = i === shares.length - 1 ? left : Math.round(rejected * share);
    left -= count;
    return { key: k, count };
  });
  return { key, label, passed: series.reduce((s, d) => s + d.passed, 0), rejected, days: series, reasons };
};
const WAYS = [
  way('system', 'Anmeldeseite, Systemadresse', days(2, 1), [['no_solution', 0.7], ['expired', 0.3]]),
  way('forms', 'Formulare mit Torwache', days(6, 4, 90), [['no_solution', 0.38], ['rate_limited', 0.5], ['used', 0.06], ['too_early', 0.04], ['bad_origin', 0.02]]),
  way('turnstile', 'Formulare mit Turnstile', days(3, 1), [['turnstile', 1]]),
  way('php', 'PHP-Bibliothek ohne Formular', days(1, 0), [['no_solution', 1]]),
];
const form = (id, name, protection, integration = 'domain', confirmation_mail = true) => ({
  id, name, protection, integration, confirmation_mail, tag_id: null, tag_name: null,
  turnstile: protection === 'turnstile', turnstile_site_key: protection === 'turnstile' ? '0x4AAAAAAAexample' : null,
  turnstile_secret_set: protection === 'turnstile', snippet: '<form></form>', install_instructions: '', status: 'published',
  test_email: null, tested: true, link_host: null, link_page: null,
});
const FORMS = [
  form(1, 'Startseite', 'torwache'),
  form(2, 'Kartenverkauf', 'turnstile', 'php'),
  form(3, 'Kontaktseite', 'none'),
  form(4, 'Gewinnspiel', 'torwache', 'domain', false),
];
const DATA = {
  ways: WAYS, forms: FORMS, php_direct: 'torwache', system_page: true, domain_page: false, has_domain: false,
  system_url: `${BASE}/anmelden`, form_hosts: ['www.example.test'],
  sensitivity: { system: 'normal', domain: 'normal', forms: 'custom' },
  exempt: ['203.0.113.7'], blocked: ['198.51.100.0/24'], lists: { tor: true, spamhaus: true, datacenter: false },
};
const EMPTY = { ...DATA, ways: WAYS.map((w) => ({ ...w, passed: 0, rejected: 0, days: days(0, 0), reasons: [] })) };
const session = {
  all_contacts: true, superadmin: true, csrf: 'x', rechte_namen: [],
  rechte: ['kontakte.lesen', 'newsletter.verwalten', 'versand.lesen', 'import.ausfuehren', 'benutzer.verwalten', 'mailserver.verwalten', 'einstellungen.lesen', 'kunde.verwalten'],
  benutzer: { id: 1, email: 'admin@example.test', name: 'Alex Beispiel', gesperrt: false, gruppen: [], letzte_anmeldung: null, angelegt: '2026-12-01T10:00:00Z', eingerichtet: true },
  mandant: { id: 1, name: 'Beispielpraxis' }, mandanten: [{ id: 1, name: 'Beispielpraxis' }],
};

const browser = await chromium.launch();
const errors = [];
async function open(path, { phone = false, dark = false, data = DATA, rights = session.rechte, api = 'ok' } = {}) {
  const ctx = await browser.newContext({
    locale: 'de-DE', colorScheme: dark ? 'dark' : 'light', reducedMotion: 'reduce', deviceScaleFactor: phone ? 2 : 1,
    viewport: phone ? { width: 390, height: 844 } : { width: 1280, height: 900 },
  });
  await ctx.route(`${BASE}/**`, (route) => {
    const p = new URL(route.request().url()).pathname;
    if (p.startsWith('/verwaltung/api/')) {
      const name = p.slice('/verwaltung/api/'.length);
      if (name === 'bot-protection' && api === 'error') return route.fulfill({ status: 500, json: {} });
      if (name === 'bot-protection' && api === 'slow') return; // stays loading
      const body = { sitzung: { ...session, rechte: rights, superadmin: rights === session.rechte }, 'bot-protection': data, ways: FORMS, tags: [], 'link-address': { mode: 'system', host: null, website_url: null, system_url: BASE, website_key: false } }[name] ?? {};
      return route.fulfill({ json: body });
    }
    const file = join(DIST, p.replace(/^\/verwaltung\/icon\//, "/icon/"));
    if (p.includes('.') && existsSync(file)) return route.fulfill({ path: file });
    if (p.endsWith('.css') || p.endsWith('.js')) return route.fulfill({ body: '', contentType: p.endsWith('.css') ? 'text/css' : 'text/javascript' });
    return route.fulfill({ body: readFileSync(join(DIST, 'verwaltung.html')), contentType: 'text/html' });
  });
  const page = await ctx.newPage();
  page.on('pageerror', (e) => errors.push(String(e)));
  await page.goto(BASE + path);
  await page.evaluate(() => document.fonts.ready);
  return { ctx, page };
}
async function shot(name, path, ready, opts = {}) {
  const { ctx, page } = await open(path, opts);
  await page.locator(ready).first().waitFor();
  if (opts.dialog) await page.setViewportSize({ width: page.viewportSize().width, height: 1900 });
  if (opts.act) await opts.act(page);
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways`);
  if (!opts.dialog) {
    const height = await page.evaluate(() => document.documentElement.scrollHeight);
    if (height > page.viewportSize().height) await page.setViewportSize({ width: page.viewportSize().width, height });
  }
  await page.evaluate(() => document.activeElement?.blur());
  await page.waitForTimeout(400);
  const target = opts.dialog ? page.getByRole('dialog') : page;
  await target.screenshot({ path: `${OUT}/${name}.png`, animations: 'disabled' });
  console.log(`${OUT}/${name}.png`);
  await ctx.close();
}

// Walk-through: open the page, go to the forms, change one form, choose Turnstile.
{
  const { ctx, page } = await open('/verwaltung/bot-protection');
  await page.getByRole('tab', { name: 'Formulare und Seiten' }).click();
  await page.getByRole('link', { name: 'Ändern' }).first().click();
  const dialog = page.getByRole('dialog');
  await dialog.getByRole('radio', { name: /^Torwache/ }).waitFor();
  assert.ok(await dialog.getByRole('radio', { name: /^Torwache/ }).isChecked());
  await dialog.getByRole('radio', { name: /^Cloudflare Turnstile/ }).check();
  assert.ok(!(await dialog.getByRole('radio', { name: /^Torwache/ }).isChecked()), 'the two exclude each other');
  await dialog.getByRole('textbox', { name: 'Site Key' }).waitFor();
  console.log('walk-through ok');
  await ctx.close();
}

for (const [mode, dark] of [['light', false], ['dark', true]]) {
  for (const [device, phone] of [['desktop', false], ['phone', true]]) {
    const v = { phone, dark };
    const s = `${device}-${mode}`;
    await shot(`overview-${s}`, '/verwaltung/bot-protection', '[data-testid=overview] svg', v);
    await shot(`forms-${s}`, '/verwaltung/bot-protection?tab=forms', '[data-testid=forms-and-pages]', v);
    await shot(`choice-${s}`, '/verwaltung/formulare?protection=2', '#form-protection', {
      ...v, dialog: true,
    });
    await shot(`sensitivity-${s}`, '/verwaltung/bot-protection?tab=sensitivity', '[data-testid=sensitivity]', v);
    await shot(`addresses-${s}`, '/verwaltung/bot-protection?tab=addresses', '[data-testid=addresses]', v);
  }
}
for (const [mode, dark] of [['light', false], ['dark', true]]) {
  await shot(`history-phone-${mode}`, '/verwaltung/bot-protection', '[data-testid=overview] svg', {
    phone: true, dark, act: (p) => p.getByText('Zahlen je Tag').click(),
  });
}
await shot('empty-desktop-light', '/verwaltung/bot-protection', '[data-testid=overview]', { data: EMPTY });
const readOnly = session.rechte.filter((r) => r !== 'kunde.verwalten');
for (const [mode, dark] of [['light', false], ['dark', true]]) {
  await shot(`no-mail-phone-${mode}`, '/verwaltung/formulare?protection=4', '#form-protection', {
    phone: true, dark, dialog: true,
    act: async (p) => {
      assert.ok(await p.getByRole('radio', { name: /^Kein Bot-Schutz/ }).isDisabled());
      assert.ok(await p.getByRole('radio', { name: /^Cloudflare Turnstile/ }).isDisabled());
    },
  });
}
await shot('read-only-desktop-light', '/verwaltung/bot-protection?tab=forms', '[data-testid=forms-and-pages]', { rights: readOnly });
await shot('error-desktop-light', '/verwaltung/bot-protection', '[role=alert]', { api: 'error' });
await shot('loading-desktop-light', '/verwaltung/bot-protection', '[role=tablist]', { api: 'slow' });
assert.deepEqual(errors.filter((e) => !e.includes('500')), []);
await browser.close();
