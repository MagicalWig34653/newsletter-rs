// Browser E2E: domain cards on „Domains & Website“ (card 3E4351D2): add a domain, copy its DNS entries, check now,
// see the state per entry; a name service that does not answer; a used domain cannot be removed. The program asks
// the name service of this script. Started by scripts/e2e.sh (own instance with NEWSLETTER_DNS_SERVER and
// NEWSLETTER_LINK_CHECK_LOCAL; sets BASE, ADMIN_LINK, DNS_PORT). With DOMAIN_IMAGES=<dir> it also writes the images
// (390 px and desktop, light and dark). Only example.test and documentation addresses.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync, unlinkSync, writeFileSync } from 'node:fs';
import { fakeDns, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, DNS_PORT, MAILPIT_API, SMTP_ADDR, DOMAIN_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && DNS_PORT && MAILPIT_API && SMTP_ADDR, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };

const records = {};
const dns = await fakeDns(DNS_PORT, records);

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
await ctx.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
const p = await ctx.newPage();
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const dialog = p.getByRole('dialog');
const card = (domain) => p.locator(`[data-testid="domain-card"][data-domain="${domain}"]`);
const entry = (domain, id) => card(domain).getByTestId(`domain-entry-${id}`);
const is = (locator, value) => locator.and(p.locator(`[data-state="${value}"]`)).waitFor({ timeout: 20000 });
const checkNow = (domain) => card(domain).getByRole('button', { name: 'Jetzt prüfen' }).click();

// The repository takes no pictures above 200 KB: every screenshot is stored as WebP.
const converter = await (await browser.newContext()).newPage();
async function webp(png) {
  const data = await converter.evaluate(async (src) => {
    const img = new Image();
    img.src = src;
    await img.decode();
    const c = document.createElement('canvas');
    c.width = img.naturalWidth;
    c.height = img.naturalHeight;
    c.getContext('2d').drawImage(img, 0, 0);
    return c.toDataURL('image/webp', 0.8);
  }, `data:image/png;base64,${readFileSync(png).toString('base64')}`);
  writeFileSync(png.replace(/png$/, 'webp'), Buffer.from(data.split(',')[1], 'base64'));
  unlinkSync(png);
}

/** Picture in six versions; nothing may scroll sideways. */
async function images(name, what, { whole = true, page = 'Domains & Website' } = {}) {
  for (const [device, viewport, label] of [['desktop', DESKTOP, 'Rechner'], ['tablet', { width: 820, height: 1180 }, 'Tablet'], ['phone', PHONE, 'Handy']]) {
    await p.setViewportSize(viewport);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    for (const [mode, scheme] of [['light', 'hell'], ['dark', 'dunkel']]) {
      await setScreenshotColorScheme(p, mode);
      // The page scrolls inside itself on a laptop: a window as tall as the content shows all of it.
      const height = whole ? await p.evaluate(() => Math.max(...[...document.querySelectorAll('.app-main, .app-main *')].map((e) => e.scrollHeight), document.documentElement.scrollHeight) + 220) : viewport.height;
      await p.setViewportSize({ width: viewport.width, height: Math.max(viewport.height, height) });
      await p.evaluate(() => window.scrollTo(0, 0));
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, {
        voll: false, handy: device === 'phone', caption: `„${page}“ (${label}, ${scheme}). Hier prüfen: ${what}`,
      });
      await webp(`${IMAGES}/${name}-${device}-${mode}.png`);
      await p.setViewportSize(viewport);
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// Card D811DF18: four small things on this page. Collected and judged at the end, so one run names all of them.
const findings = [];
const expect = (ok, message) => ok || findings.push(message);

/** Edge of a field against its surroundings (WCAG 1.4.11 asks 3:1), light and dark. */
async function fieldEdge(field, what) {
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(p, scheme);
    await p.mouse.move(0, 0);
    await field.blur();
    // The colours of a field change over a short transition.
    await p.waitForTimeout(400);
    const ratio = await field.evaluate((e) => {
      const canvas = document.createElement('canvas').getContext('2d', { willReadFrequently: true });
      const chain = [];
      for (let n = e.parentElement; n; n = n.parentElement) chain.unshift(getComputedStyle(n).backgroundColor);
      const paint = (...colors) => {
        for (const color of ['#fff', ...colors]) { canvas.fillStyle = color; canvas.fillRect(0, 0, 1, 1); }
        const [r, g, b] = [...canvas.getImageData(0, 0, 1, 1).data].map((v) => (v /= 255) <= 0.04045 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4);
        return 0.2126 * r + 0.7152 * g + 0.0722 * b;
      };
      const style = getComputedStyle(e);
      const [light, dark] = [paint(...chain), paint(...chain, style.borderTopColor)].sort((a, b) => b - a);
      return (light + 0.05) / (dark + 0.05);
    });
    expect(ratio >= 3, `${what}, ${scheme}: field edge ${ratio.toFixed(2)}:1`);
  }
  await setScreenshotColorScheme(p, 'light');
}

/** The buttons and links of the page filled like the main button. */
async function oneMainButton(what) {
  const names = await p.evaluate(() => {
    const probe = document.createElement('div');
    probe.style.background = 'var(--action)';
    document.body.append(probe);
    const action = getComputedStyle(probe).backgroundColor;
    probe.remove();
    return [...document.querySelectorAll('.app-main button, .app-main a, .app-topbar button')]
      .filter((e) => e.getClientRects().length && getComputedStyle(e).backgroundColor === action)
      .map((e) => e.textContent.trim());
  });
  expect(names.length === 1, `${what}: ${names.length} main buttons (${names.join(', ')})`);
}

/** Pictures of one card: the other sections of the page are left out. */
async function cardImages(domain, name, what) {
  // Set on the elements: the page's content security policy refuses an added style sheet.
  const hide = (on) => p.evaluate(([d, off]) => {
    for (const s of document.querySelectorAll('.app-main section')) if (s.dataset.domain !== d) s.style.display = off ? 'none' : '';
  }, [domain, on]);
  await hide(true);
  await images(name, what);
  await hide(false);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();

// ---------------------------------------------------------------- No domain yet
// While the list is on its way, the page shows placeholders in the shape of a card.
let release;
const held = new Promise((resolve) => (release = resolve));
await p.route('**/admin/api/domains', async (route) => {
  await held;
  await route.continue();
});
await p.goto(`${BASE}/admin/domains-and-website`);
await p.getByTestId('platzhalter').first().waitFor();
// The example values of the placeholder are bars: nothing on it reads like a real domain or state.
for (const text of ['beispielpraxis.example.test', 'eingerichtet', 'gefunden'])
  assert.equal(await p.getByTestId('platzhalter').getByText(text, { exact: true }).first().evaluate((e) => getComputedStyle(e).color), 'rgba(0, 0, 0, 0)', `placeholder shows "${text}"`);
await images('00-loading', 'Steht beim Laden schon ein Platzhalter in Kartenform da?', { whole: false });
release();
await p.getByTestId('domains-empty').waitFor();
await p.unroute('**/admin/api/domains');
await p.route('**/admin/api/domains', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{}' }));
errors.length = 0;
await p.reload();
await p.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
await images('00-load-error', 'Steht da, dass das Laden nicht geklappt hat, und was man tun kann?', { whole: false });
await p.unroute('**/admin/api/domains');
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByTestId('domains-empty').waitFor();
// The failed request above logs itself.
errors.length = 0;
// Every feature once: the button stands at the page title only, not a second time in the empty box.
const addButtons = await p.getByRole('button', { name: 'Domain hinzufügen' }).count();
if (addButtons !== 1) throw new Error(`"Domain hinzufügen" shown ${addButtons} times on the empty page`);
await images('00-empty', 'Ohne Domain steht da, was das bedeutet und was man tun kann.');
await p.getByRole('heading', { name: 'Adresse in E-Mails' }).waitFor();
await oneMainButton('empty page');

// The outgoing server and the sender of the installation, as the administration stores them.
const { post } = await verwaltungsApi(ctx, BASE);
const server = await post('mail-servers', { bezeichnung: 'Postausgang', host: '203.0.113.7', port: 587, tls: 'required' });
assert.ok(server.id, JSON.stringify(server));
const sender = await post('senders', { name: 'Beispielpraxis', address: 'news@beispielpraxis.example.test', mail_server: server.id, dkim_mode: 'own' });
assert.ok(sender.id, JSON.stringify(sender));
await post('senders/assignment', { sender: sender.id });

// ---------------------------------------------------------------- Add a domain
await p.goto(`${BASE}/admin/domains-and-website`);
await p.getByTestId('platzhalter').waitFor({ state: 'detached' });
await p.getByRole('button', { name: 'Domain hinzufügen' }).first().click();
await dialog.getByRole('textbox', { name: 'Domain' }).fill('ohne-punkt');
await dialog.getByRole('button', { name: 'DNS-Einträge zeigen' }).click();
await dialog.getByText('Bitte wählen, wofür', { exact: false }).or(dialog.getByText('keine gültige Domain', { exact: false })).first().waitFor();
await dialog.getByRole('checkbox', { name: /Absender/ }).click();
await dialog.getByRole('button', { name: 'DNS-Einträge zeigen' }).click();
await dialog.getByText('keine gültige Domain', { exact: false }).waitFor();
const DOMAIN = 'praxis-news.example.test';
await dialog.getByRole('textbox', { name: 'Domain' }).fill(DOMAIN);
assert.equal(await dialog.getByText('keine gültige Domain', { exact: false }).count(), 0, 'the old message goes with the new input');
await fieldEdge(dialog.getByRole('textbox', { name: 'Domain' }), '„Domain hinzufügen“');
await images('12-3-add', 'Reichen die drei Zwecke, und ist klar, dass erst danach die DNS-Einträge kommen?', { whole: false });
await dialog.getByRole('button', { name: 'DNS-Einträge zeigen' }).click();
await dialog.waitFor({ state: 'detached' });
for (const id of ['spf', 'dmarc', 'mx']) await is(entry(DOMAIN, id), 'missing');
await is(entry(DOMAIN, 'dkim'), 'open');
// No sender yet, so no key: there is nothing that could be confirmed.
let dkim = await entry(DOMAIN, 'dkim').innerText();
expect(dkim.includes('folgt später') && !dkim.includes('nicht bestätigt'), `DKIM line before the sender: ${dkim}`);
assert.equal(await entry(DOMAIN, 'dkim').getByRole('button').count(), 0, 'nothing to copy without the selector');
await entry(DOMAIN, 'spf').getByRole('button', { name: /^Wert .*kopieren$/ }).click();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), 'v=spf1 ip4:203.0.113.7 ~all');
await entry(DOMAIN, 'spf').getByText('Kopiert', { exact: true }).first().waitFor({ timeout: 5000 });

// ---------------------------------------------------------------- Copy, enter at the provider, check now
const dmarc = entry(DOMAIN, 'dmarc');
await dmarc.getByRole('button', { name: /^Name .*kopieren$/ }).click();
const name = await p.evaluate(() => navigator.clipboard.readText());
assert.equal(name, `_dmarc.${DOMAIN}`);
await dmarc.getByRole('button', { name: /^Wert .*kopieren$/ }).click();
const value = await p.evaluate(() => navigator.clipboard.readText());
assert.ok(value.startsWith('v=DMARC1'), value);
records[`TXT ${name}`] = [value];
await checkNow(DOMAIN);
await is(dmarc, 'found');
await is(entry(DOMAIN, 'spf'), 'missing');
// Everything else is there: the card waits for the sender, it has nothing to confirm either.
records[`TXT ${DOMAIN}`] = ['v=spf1 ip4:203.0.113.7 ~all'];
await checkNow(DOMAIN);
await is(entry(DOMAIN, 'spf'), 'found');
let head = await card(DOMAIN).locator('[role="status"]').first().innerText();
expect(head === 'wartet auf Absender', `card without sender, all else found: „${head}“`);
delete records[`TXT ${DOMAIN}`];
await checkNow(DOMAIN);
await is(entry(DOMAIN, 'spf'), 'missing');

// ---------------------------------------------------------------- The sender and the address in e-mails use domains
const LINKS = 'news.beispielpraxis.example.test';
const saved = await post('link-address', { mode: 'subdomain', host: LINKS });
assert.equal(saved.link_address.mode, 'subdomain', JSON.stringify(saved));
records['TXT beispielpraxis.example.test'] = ['v=spf1 ip4:203.0.113.7 ~all'];
records['TXT _dmarc.beispielpraxis.example.test'] = ['v=DMARC1; p=none'];
records['MX beispielpraxis.example.test'] = ['10 mail.example.test'];
records[`CNAME ${LINKS}`] = ['localhost'];
await p.goto(`${BASE}/admin/domains-and-website`);
await is(card(LINKS), 'ok');
const USED = 'beispielpraxis.example.test';
await checkNow(USED);
await is(entry(USED, 'spf'), 'found');
await is(entry(USED, 'dkim'), 'missing');
await card(USED).getByText('1 Eintrag fehlt oder ist falsch').waitFor();
// Locked, and the sentence below names what uses the domain.
assert.equal(await card(USED).getByRole('button', { name: 'Entfernen' }).isDisabled({ timeout: 5000 }), true, 'a used domain cannot be removed');
await card(USED).getByText(/Entfernen geht erst, wenn nichts mehr diese Domain nutzt: Absender /).waitFor({ timeout: 5000 });
await p.getByTestId('domain-card').getByText('Adresse in E-Mails (auch für Medien)', { exact: true }).waitFor({ timeout: 5000 });
assert.equal(await card(DOMAIN).getByRole('button', { name: 'Entfernen' }).count(), 1);
await p.getByRole('heading', { name: 'Adresse in E-Mails' }).waitFor();
await oneMainButton('own domain chosen for the address in e-mails');
const own = p.getByRole('textbox', { name: 'Eigene Domain' });
await fieldEdge(own, '„Adresse in E-Mails“');
// Technical words are said in everyday words, or explained where they are needed to set something up.
const link = await p.locator('section[aria-labelledby="link-address"]').innerText();
expect(link.includes('Diese Art heißt dort „CNAME“'), `address steps: CNAME not explained: ${link}`);
expect(link.includes('Wer den Server betreut') && !link.includes('im Reverse-Proxy (') , `address steps: ${link}`);
const cname = await card(LINKS).innerText();
expect(cname.includes('CNAME heißt:'), `card: CNAME not explained: ${cname}`);
await images('12-1-domains', 'Ist sofort klar, welcher Eintrag fehlt und wo man ihn kopiert?');

// ---------------------------------------------------------------- The name service does not answer
records.DOWN = [''];
await checkNow(USED);
await is(card(USED), 'unchecked');
for (const id of ['spf', 'dkim', 'dmarc']) await is(entry(USED, id), 'unchecked');
await card(USED).getByText('Das heißt nicht, dass Einträge fehlen', { exact: false }).waitFor();
const unchecked = await card(USED).innerText();
expect(!unchecked.includes('Namensdienst'), `not checked: ${unchecked}`);
assert.equal(await card(USED).getByText('eingerichtet', { exact: true }).count(), 0, 'never in order after a failure');
for (const id of ['spf', 'dmarc'])
  assert.equal(await entry(USED, id).getByRole('button', { name: /^Wert .*kopieren$/ }).count(), 0, `no ${id} value without an answer`);
assert.equal(await card(USED).getByRole('button', { name: 'Einträge kopieren' }).count(), 0, 'nothing to hand over without an answer');
await cardImages(USED, '12-2-not-checked', 'Ist klar, dass „nicht geprüft“ nicht „fehlt“ heißt?');
delete records.DOWN;

// ---------------------------------------------------------------- „Absender“: the state and the way to the card
// The list of entries is on the domain's card only (decision of 29.12.).
const toCard = p.getByRole('link', { name: 'DNS-Einträge unter „Domains & Website“' });
const openSender = async (id) => {
  await p.goto(`${BASE}/admin/senders/${id}`);
  await p.getByRole('button', { name: 'Erneut prüfen' }).and(p.locator(':enabled')).waitFor();
};
/** The card of the domain is what the person sees after following the link. */
const cardInView = async (domain) => {
  await card(domain).waitFor();
  await p.waitForFunction((d) => {
    const box = document.querySelector(`[data-testid="domain-card"][data-domain="${d}"]`)?.getBoundingClientRect();
    return box && box.top >= 0 && box.top < window.innerHeight / 2;
  }, domain, { timeout: 10000 });
};
await openSender(sender.id);
await p.getByTestId('sender-state').getByText('DKIM', { exact: false }).waitFor();
assert.equal(await p.locator('[data-testid^="dns-record-"]').count(), 0, 'no second list of DNS entries');
assert.equal(await p.getByRole('button', { name: /kopieren/ }).count(), 0, 'nothing to copy here');
await images('13-sender', 'Steht nur noch der Stand da, mit einem Link zur Karte der Domain?', { page: 'Absender' });
// On the phone, further cards stand above: the page has to scroll to the right one.
await p.setViewportSize(PHONE);
await toCard.click();
await p.waitForURL(`**/domains-and-website?domain=${USED}`);
await cardInView(USED);
await p.setViewportSize(DESKTOP);

// A sender this newsletter does not use has no card yet: the link offers to add exactly that one.
const other = await post('senders', { name: 'Zweite Praxis', address: 'post@zweite.example.test', mail_server: server.id, dkim_mode: 'own' });
assert.ok(other.id, JSON.stringify(other));
await openSender(other.id);
await toCard.click();
await dialog.waitFor();
assert.equal(await dialog.getByRole('textbox', { name: 'Domain' }).inputValue(), 'zweite.example.test');
assert.equal(await dialog.getByRole('checkbox', { name: /Absender/ }).isChecked(), true);
await dialog.getByRole('button', { name: 'DNS-Einträge zeigen' }).click();
await dialog.waitFor({ state: 'detached' });
await cardInView('zweite.example.test');
await is(entry('zweite.example.test', 'dkim'), 'missing');

// ---------------------------------------------------------------- From a new domain to a signed mail, all in the pages
// A wrong entry first: what is there, what has to be there.
records['TXT beispielpraxis.example.test'] = ['v=spf1 -all'];
await p.goto(`${BASE}/admin/domains-and-website`);
await checkNow(USED);
await is(entry(USED, 'spf'), 'wrong');
await cardImages(USED, '14-wrong', 'Ist beim falschen Eintrag klar, was dort steht und was hin muss?');
records['TXT beispielpraxis.example.test'] = ['v=spf1 ip4:203.0.113.7 ~all'];

const [smtpHost, smtpPort] = SMTP_ADDR.split(':');
const testServer = await post('mail-servers', { bezeichnung: 'Testausgang', host: smtpHost, port: Number(smtpPort), tls: 'none' });
assert.ok(testServer.id, JSON.stringify(testServer));
const NEW = 'neu.example.test';
await p.getByRole('button', { name: 'Domain hinzufügen' }).click();
await dialog.getByRole('textbox', { name: 'Domain' }).fill(NEW);
await dialog.getByRole('checkbox', { name: /Absender/ }).click();
await dialog.getByRole('button', { name: 'DNS-Einträge zeigen' }).click();
await dialog.waitFor({ state: 'detached' });
await is(entry(NEW, 'dkim'), 'open');
await entry(NEW, 'dkim').getByText('entsteht mit dem Absender').first().waitFor({ timeout: 5000 });
assert.equal(await entry(NEW, 'dkim').getByText('nennt Ihr Anbieter').count(), 0, 'the provider cannot name a key the newsletter makes');
for (const title of ['SPF:', 'DKIM:', 'DMARC:', 'MX:']) await card(NEW).getByText(title, { exact: false }).first().waitFor({ timeout: 5000 });
await card(NEW).getByRole('button', { name: 'Einträge kopieren' }).click();
let handover = await p.evaluate(() => navigator.clipboard.readText());
assert.ok(handover.includes(`Name: _dmarc.${NEW}`) && handover.includes('Wert: v=spf1') && handover.includes('folgt später'), handover);
await cardImages(NEW, '15-added', 'Ist klar, was als Nächstes zu tun ist (Absender anlegen)?');

await card(NEW).getByRole('link', { name: 'Absender anlegen' }).click();
await dialog.waitFor();
assert.equal(await dialog.getByRole('textbox', { name: 'E-Mail-Adresse' }).inputValue(), `news@${NEW}`);
await dialog.getByRole('textbox', { name: 'Name', exact: true }).fill('Neue Praxis');
await dialog.getByRole('combobox', { name: 'Mailserver' }).selectOption(String(testServer.id));
await dialog.getByRole('checkbox', { name: /Standard/ }).check();
// The newsletter had chosen a sender itself above: back to the default, which the new one now is.
await dialog.getByRole('button', { name: /Anlegen|Speichern/ }).click();
await p.waitForURL('**/senders/*');
await p.goto(`${BASE}/admin/senders`);
await p.getByRole('combobox', { name: /Newsletter/ }).selectOption('standard');
await p.getByText('versendet jetzt als „Neue Praxis“', { exact: false }).waitFor();
await p.goto(`${BASE}/admin/domains-and-website`);
// The card asks again by itself: the sender exists now.
await is(entry(NEW, 'dkim'), 'missing');
await card(NEW).getByTestId('domain-next-step').waitFor({ state: 'detached' });
await card(NEW).getByRole('button', { name: 'Einträge kopieren' }).click();
handover = await p.evaluate(() => navigator.clipboard.readText());
assert.ok(handover.includes('_domainkey.' + NEW) && handover.includes('v=DKIM1'), handover);
await cardImages(NEW, '16-sender-added', 'Steht jetzt der Eintrag für die Unterschrift da, zum Kopieren?');
for (const id of ['spf', 'dkim', 'dmarc']) {
  await entry(NEW, id).getByRole('button', { name: /^Name .*kopieren$/ }).click();
  const host = await p.evaluate(() => navigator.clipboard.readText());
  await entry(NEW, id).getByRole('button', { name: /^Wert .*kopieren$/ }).click();
  records[`TXT ${host}`] = [await p.evaluate(() => navigator.clipboard.readText())];
}
records[`MX ${NEW}`] = ['10 mail.example.test'];
await checkNow(NEW);
await is(card(NEW), 'ok');

await card(NEW).getByText('Absender news@neu.example.test', { exact: true }).waitFor();
await p.goto(`${BASE}/admin/senders`);
await p.getByRole('link', { name: `DNS-Prüfung von ${NEW} (Neue Praxis)` }).click();
await p.getByRole('button', { name: 'Test-Mail an mich senden' }).click();
let mail;
for (let i = 0; i < 100 && !mail; i++) {
  mail = (await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent(`from:news@${NEW}`)}`)).json()).messages?.[0];
  if (!mail) await p.waitForTimeout(200);
}
assert.ok(mail, 'no test mail arrived');
const raw = await (await fetch(`${MAILPIT_API}/api/v1/message/${mail.ID}/raw`)).text();
assert.match(raw.replace(/\r?\n[ \t]+/g, ' '), new RegExp(`DKIM-Signature:[^\\n]*\\bd=${NEW.replaceAll('.', '\\.')};`), 'signed in the name of the new domain');
await p.goto(`${BASE}/admin/domains-and-website`);

// ---------------------------------------------------------------- Remove an unused one
await card(DOMAIN).getByRole('button', { name: 'Entfernen' }).click();
await p.getByTestId('confirm').getByRole('button', { name: 'Entfernen' }).click();
await card(DOMAIN).waitFor({ state: 'detached' });

assert.deepEqual(findings, [], findings.join('\n'));
assert.deepEqual(errors, [], errors.join('\n'));
await browser.close();
dns.close();
console.log('  Domain cards: add, copy, check, not checked, from „Absender“, remove: ok');
