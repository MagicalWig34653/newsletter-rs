// Browser E2E: while a page loads, nothing jumps (card C2E11FB9). Started by scripts/e2e.sh after page-loading.mjs
// (own instance and database; sets BASE, ADMIN_LINK, SMTP_ADDR, MAILPIT_API). Every page of the administration is
// opened with its answers held back, measured with the placeholder, released and measured again:
//  - the heading stays where it was,
//  - the first box of the content lands where the first box of the placeholder stood (top and left edge),
//  - on the tile pages (drafts, campaigns, templates, media) it also has the same width and height,
//  - every section title and every name the placeholder shows on the screen stays where it was,
//  - every button that is there while loading (outside the placeholder) is still there, in the same place.
// The list pages are measured twice: empty (heading and position only), then with data for every page, so the rows,
// groups and notes that only come with data are on the screen.
import { chromium, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, SMTP_ADDR, MAILPIT_API } = process.env;
assert.ok(BASE && ADMIN_LINK && SMTP_ADDR && MAILPIT_API, 'environment incomplete');
const SIZES = { desktop: { width: 1280, height: 800 }, phone: { width: 390, height: 844 } };
const MAX = 6;
const EDITOR = 'chef@example.test';

const browser = await chromium.launch();
mailJa(browser);
const context = { locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: SIZES.desktop };
const ctx = await browser.newContext(context);
const p = await ctx.newPage();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();

// ---------------------------------------------------------------- Measuring
/** Heading and first box (reading order) of the page on screen; boxes are the rounded cards, tables and tiles. */
const measure = (s) =>
  s.evaluate(() => {
    const main = document.querySelector('main');
    const shown = (e) => e.getClientRects().length > 0 && !e.closest('.sr-only, .page-pending') && getComputedStyle(e).visibility === 'visible';
    const rect = (e) => {
      if (!e) return null;
      const r = e.getBoundingClientRect();
      return { top: Math.round(r.top), left: Math.round(r.left), width: Math.round(r.width), height: Math.round(r.height), what: (e.innerText || '').replace(/\s+/g, ' ').slice(0, 60) };
    };
    const boxes = [...main.querySelectorAll('.rounded-xl')].filter(shown);
    boxes.sort((a, b) => a.getBoundingClientRect().top - b.getBoundingClientRect().top || a.getBoundingClientRect().left - b.getBoundingClientRect().left);
    const titles = [...main.querySelectorAll('h2, h3, strong')].filter(shown).map((e) => ({ title: e.textContent.trim(), ...rect(e) }));
    const buttons = [...main.querySelectorAll('[data-slot="button"]')]
      .filter((e) => shown(e) && !e.closest('[data-testid="platzhalter"]'))
      .map((e) => ({ label: e.textContent.trim(), ...rect(e) }));
    return { titles, buttons, head: rect([...main.querySelectorAll('h1')].find(shown)), box: rect(boxes[0]), placeholder: [...main.querySelectorAll('[data-testid="platzhalter"]')].some(shown), broken: /Nicht freigegeben|gibt es nicht|konnte nicht geladen/.test(main.innerText) };
  });

const webkitBrowser = await webkit.launch();
const only = process.env.JUMP_PAGES?.split(',');
const jumps = [];

/** Opens every page with its answers held back and compares the placeholder with the content. */
async function compare(label, paths, tiles) {
  const storageState = await ctx.storageState();
  for (const engine of [browser, webkitBrowser]) {
    for (const [device, viewport] of Object.entries(SIZES)) {
      for (const path of only ? paths.filter((x) => only.includes(x)) : paths) {
        const c = await engine.newContext({ ...context, viewport, storageState });
        const s = await c.newPage();
        let release;
        const gate = new Promise((ok) => (release = ok));
        await s.route('**/admin/api/**', async (route) => {
          if (!/\/admin\/api\/session(\?|$)/.test(route.request().url())) await gate;
          await route.continue().catch(() => {});
        });
        await s.goto(`${BASE}/admin${path}`);
        // The placeholder shows after 200 ms; a page without requests has none and is complete at once.
        await s.locator('main [data-testid="platzhalter"]').first().waitFor({ timeout: 3000 }).catch(() => {});
        await s.waitForTimeout(300);
        const loading = await measure(s);
        release();
        await s.waitForFunction(() => !document.querySelector('main [data-loading], main [data-testid="platzhalter"]'), null, { timeout: 10000 }).catch(() => {});
        await s.waitForTimeout(500);
        const done = await measure(s);
        const where = `${label} ${engine === browser ? 'chromium' : 'webkit'} ${device} ${path}`;
        if (done.placeholder) jumps.push(`${where}: still loading`);
        // A mistyped address shows a refusal that trivially does not jump: that is not the page under test.
        if (done.broken) jumps.push(`${where}: shows an error instead of the page`);
        for (const [name, a, b, keys] of [
          ['heading', loading.head, done.head, ['top', 'left']],
          ['first box', loading.box, done.box, tiles.includes(path) ? ['top', 'left', 'width', 'height'] : ['top', 'left']],
        ]) {
          if (!loading.placeholder || !a) continue;
          if (!b) jumps.push(`${where}: ${name} is gone`);
          else {
            const off = keys.filter((k) => Math.abs(a[k] - b[k]) > MAX);
            if (off.length) jumps.push(`${where}: ${name} ${off.map((k) => `${k} ${a[k]} → ${b[k]}`).join(', ')} („${b.what}“)`);
          }
        }
        for (const a of loading.placeholder ? loading.titles.filter((t) => t.top < viewport.height) : []) {
          const b = done.titles.find((t) => t.title === a.title);
          if (b && (Math.abs(a.top - b.top) > MAX || Math.abs(a.left - b.left) > MAX))
            jumps.push(`${where}: title „${a.title}“ top ${a.top} → ${b.top}, left ${a.left} → ${b.left}`);
        }
        for (const a of loading.placeholder ? loading.buttons.filter((b) => b.top < viewport.height) : []) {
          if (!done.buttons.some((b) => b.label === a.label && Math.abs(a.top - b.top) <= MAX && Math.abs(a.left - b.left) <= MAX))
            jumps.push(`${where}: button „${a.label}“ at top ${a.top}, left ${a.left} is gone or elsewhere`);
        }
        if (process.env.JUMP_DEBUG) console.log(where, JSON.stringify({ loading, done }));
        await c.close();
      }
    }
  }
}

await compare('empty', ['/drafts', '/campaigns', '/templates', '/media', '/tags', '/forms', '/recipients', '/senders', '/mail-servers'], []);

// ---------------------------------------------------------------- Data, so that every page has something to show
const { post, get } = await verwaltungsApi(ctx, BASE);
const { mail, bekannte } = postfach(MAILPIT_API);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
const server = (await get('mail-servers')).mailserver[0].id;
await post('senders', { name: 'Beispielpraxis Aktuell', address: 'aktuell@example.test', reply_to: '', mail_server: server, standard: false });
const sender = (await get('senders')).senders[0].id;
for (const name of ['Kartenverkauf', 'Impfaktion', 'Sommerfest']) await post('tags', { name });
const readers = ['anna@example.test', 'ben@example.test', 'clara@example.test'];
for (const email of readers) await post('recipients', { email });
for (const email of readers) {
  const token = (await mail(email, 'Bitte bestätigen')).match(/\/confirm\?token=([A-Za-z0-9_-]+)/)?.[1];
  assert.ok((await ctx.request.post(`${BASE}/api/confirm`, { data: { token } })).ok(), `confirm ${email}`);
}
const recipient = (await get('recipients')).empfaenger.find((r) => r.email === readers[0]).id;
const text = 'Guten Tag,\n\nzwischen den Jahren sind wir vormittags für Sie da.\n\nIhre Beispielpraxis';
const drafts = [];
for (const betreff of ['Öffnungszeiten zwischen den Jahren', 'Impftermine im Januar', 'Neues aus der Praxis', 'Urlaub im Februar'])
  drafts.push((await post('campaigns', { betreff, text })).id);
const sent = drafts.shift();
const before = await bekannte(EDITOR, 'Öffnungszeiten zwischen den Jahren');
await post(`campaigns/${sent}/test`);
const code = (await mail(EDITOR, 'Öffnungszeiten zwischen den Jahren', before)).match(/\b(\d{6})\b/)[1];
await post(`campaigns/${sent}/release`, { code });
await post('templates', { campaign: drafts[0], name: 'Monatsbrief' });
const picture = await p.screenshot({ clip: { x: 0, y: 0, width: 320, height: 240 } });
const medium = (await post('media', { filename: 'empfang.png', data: picture.toString('base64') })).id;
// Every way a newsletter list can look: a group without a newsletter (first by name), one with a newsletter, and a
// newsletter without a group. The long name makes rows and subject lines wrap on the phone.
const newsletter = (await get('session')).mandant.id;
await post(`customers/${newsletter}`, { name: 'Neues aus der Beispielpraxis am Marktplatz für Patientinnen und Patienten' });
await post('newsletter-groups', { name: 'Region Nord' });
const group = (await post('newsletter-groups', { name: 'Region Süd' })).id;
const second = (await post('customers', { name: 'Kursprogramm' })).id;
await post(`customers/${second}/group`, { group });
const person = (await post('users', { name: 'Kim Beispiel', email: 'kim@example.test', roles: ['Adresspflege'], send_mail: false })).id;

const PAGES = [
  '/', '/recipients', `/recipients/${recipient}`, '/tags', '/forms', '/import', '/drafts', '/drafts/new', `/drafts/${drafts[0]}`,
  '/campaigns', `/campaigns/${sent}`, '/templates', '/media', `/media/${medium}`, '/reader-mails',
  `/reader-mails/newsletter-${newsletter}-confirm`, `/reader-mails/newsletter-${newsletter}-page_signup`,
  '/senders', `/senders/${sender}`, '/people', `/people/person/${person}`, '/people/roles', '/mail-servers', '/newsletter', '/server',
  '/audit-log', '/bot-protection', '/settings', '/settings/signup', '/settings/sending', '/domains-and-website', '/account',
];
const TILES = ['/drafts', '/campaigns', '/templates', '/media'];
await compare('filled', PAGES, TILES);
await webkitBrowser.close();
await browser.close();
assert.ok(!jumps.length, `content jumps while a page loads:\n${jumps.join('\n')}`);
console.log('Loading without jumps: green.');
process.exit(0);
