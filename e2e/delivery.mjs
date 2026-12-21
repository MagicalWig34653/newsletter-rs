// Browser E2E: the page "Zustellung" (card FBE7AD78, package 1): what was handed over to the outgoing mail server and why
// the rest did not arrive, with "Was tun?". Started by scripts/e2e.sh (own instance; sets BASE, ADMIN_LINK, MEMBER_LINK).
// With DELIVERY_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MEMBER_LINK, DELIVERY_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-N', '-B', '-e', statement]).toString().trim();
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx/500 are produced on purpose in the error cases.
  page.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return [ctx, page];
}
const [ctx, p] = await newPage();

const h1 = (text, page = p) => page.locator('h1').filter({ hasText: text }).first().waitFor();
const message = (text, page = p) => page.getByText(text).filter({ visible: true }).first().waitFor().catch(async (e) => {
  console.error(`--- page at failure (${page.url()}):\n${await page.locator('body').innerText().catch(() => '?')}`);
  throw e;
});
const settled = (page = p) =>
  page.waitForFunction(() => !document.body.innerText.includes('wird geladen') && !document.querySelector('[data-testid="platzhalter"]')
    && ![...document.querySelectorAll('[role="status"]')].some((e) => /wird geladen/i.test(e.textContent)), null, { timeout: 10000 });
const reason = (key) => p.locator(`[data-reason="${key}"]`);

// One line under each image: where it is and what to judge (Bildnutzen).
const CAPTIONS = {
  empty: 'Zustellung, noch nichts verschickt · Hier prüfen: Die Seite sagt, was hier stehen wird, und bietet den ersten Schritt an.',
  result: 'Zustellung, Dezember-Brief · Hier prüfen: Wie viele Mails übergeben wurden, warum die anderen nicht angekommen sind und zu jedem Grund „Was tun?“; keine Servertexte.',
  'no-refusals': 'Zustellung, anderer Versand gewählt · Hier prüfen: Ohne Ablehnungen steht „Keine Ablehnungen“; die Auswahl oben wechselt den Versand.',
  loading: 'Zustellung beim Laden · Hier prüfen: Platzhalter in der Form des Inhalts, nichts springt beim Eintreffen.',
  error: 'Zustellung, Laden fehlgeschlagen · Hier prüfen: Meldung in Alltagssprache mit „Erneut versuchen“.',
  'unknown-send': 'Zustellung, Versand gibt es nicht · Hier prüfen: Die Meldung sagt, was los ist; kein Knopf zum Wiederholen, aber der Weg zum neuesten Versand.',
  unclear: 'Zustellung, Versand mit unklaren Sendungen · Hier prüfen: „nicht angekommen“ und „unklar“ stehen getrennt; „Spam“ erscheint nicht, nur weil ein Adressteil so heißt.',
  'report-unclear': 'Bericht desselben Versands · Hier prüfen: Dieselben Zahlen wie auf der Zustellung: „Nicht angekommen“ ohne die unklaren, „Unklar“ eigene Kachel.',
  'list-unclear': 'Liste der Versände · Hier prüfen: In der Zeile des Versands stehen „nicht angekommen“ und „unklar“ getrennt, mit denselben Zahlen.',
  'still-running': 'Zustellung, Versand läuft noch · Hier prüfen: Die Seite behauptet nicht, der Postausgang habe alles angenommen, solange noch nichts übergeben ist.',
  'no-rights': 'Zustellung ohne Berechtigung (Mia Muster) · Hier prüfen: Kein Menüpunkt „Zustellung“, die Seite nennt den Grund und den Weg.',
};

/** The current state in four versions; also checks that nothing scrolls sideways or, on a laptop, down the window. */
async function images(name, { page = p, loading = false, tall = false } = {}) {
  for (const wide of [false, true]) {
    for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
      await page.setViewportSize(viewport);
      assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
      if (device === 'desktop' && !tall)
        await page.waitForFunction(() => document.documentElement.scrollHeight <= window.innerHeight, null, { timeout: 5000 })
          .catch(() => assert.fail(`${name} needs vertical scrolling at 1280x800`));
      if (!loading) await settled(page);
      if (!IMAGES || wide) continue;
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(page, mode);
        await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: device === 'phone', handy: device === 'phone', caption: CAPTIONS[name] });
      }
    }
    // Linux fonts are wider; the images are taken first, then the same checks with them.
    if (!wide) await useWideFont(page);
  }
  await page.evaluate(() => (document.adoptedStyleSheets = document.adoptedStyleSheets.slice(0, -1)));
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht');
const { post, get } = await verwaltungsApi(ctx, BASE);
const [memberContext, m] = await newPage();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1('Übersicht', m);

// ---------------------------------------------------------------- Nothing sent yet, reached over the menu
await p.getByRole('link', { name: 'Zustellung', exact: true }).filter({ visible: true }).first().click();
await h1('Zustellung');
await message('Noch nichts verschickt');
await images('empty');

// ---------------------------------------------------------------- Two sends: one with refusals, one without
const addresses = Array.from({ length: 14 }, (_, i) => `leser${String(i + 1).padStart(2, '0')}@example.test`);
await post('import', { ausfuehren: true, dateien: [{ art: 'angemeldet', name: 'x.csv', inhalt: `Email Address\n${addresses.join('\n')}\n` }] });
const contactId = (email) => sql(`SELECT id FROM contacts WHERE email = '${email}'`);
function send(subject, hoursAgo, status = 'done') {
  sql(`INSERT INTO campaigns (mandant_id, newsletter_id, subject, body_text, status, approved_at)
    VALUES (1, (SELECT id FROM newsletters WHERE mandant_id = 1 AND standard = 1), '${subject}', 'x', '${status}', NOW() - INTERVAL ${hoursAgo} HOUR)`);
  return sql(`SELECT id FROM campaigns WHERE subject = '${subject}'`);
}
function delivery(campaign, email, status, error = null) {
  sql(`INSERT INTO deliveries (campaign_id, contact_id, status, attempts, next_attempt_at, last_error, sent_at)
    VALUES (${campaign}, ${contactId(email)}, '${status}', 1, NOW(3), ${error ? `'${error}'` : 'NULL'}, ${status === 'sent' ? 'NOW(3)' : 'NULL'})`);
}
const december = send('Dezember-Brief', 30);
const november = send('November-Brief', 800);
for (const a of addresses.slice(0, 8)) delivery(december, a, 'sent');
delivery(december, addresses[8], 'failed', 'SMTP: permanent error (550): 5.1.1 The email account that you tried to reach does not exist');
delivery(december, addresses[9], 'failed', 'SMTP: permanent error (550): 5.1.1 User unknown');
delivery(december, addresses[10], 'failed', 'SMTP: permanent error (552): 5.2.2 Mailbox full');
delivery(december, addresses[11], 'failed', 'SMTP: permanent error (554): 5.7.1 Message rejected as spam by our filter');
delivery(december, addresses[12], 'failed', 'SMTP: transient error (451): 4.7.1 Please try again later');
delivery(december, addresses[13], 'skipped');
for (const a of addresses.slice(0, 4)) delivery(november, a, 'sent');
// January: unclear mails, and an address that merely contains "spam" (the server only says "user unknown").
const january = send('Januar-Brief', 100);
for (const a of addresses.slice(0, 3)) delivery(january, a, 'sent');
delivery(january, addresses[3], 'failed', 'SMTP: permanent error (550): 5.1.1 <spamfrei@example.test>: user unknown');
delivery(january, addresses[4], 'failed', 'Versand unterbrochen (Programm beendet); Zustellung unklar, nicht erneut gesendet');
delivery(january, addresses[5], 'failed', 'SMTP: response error: unreadable');
delivery(january, addresses[6], 'failed', 'SMTP: permanent error (552): 5.2.2 Mailbox full');
// February: still running, nothing handed over yet.
const february = send('Februar-Brief', 2000, 'sending');
delivery(february, addresses[0], 'pending');
delivery(february, addresses[1], 'pending');

await p.reload();
await h1('Zustellung');
await message('8 von 14 an den Postausgang übergeben');
const text = await p.locator('main').innerText();
assert.doesNotMatch(text, /abgeholt\.Unten/, 'two sentences run together');
assert.match(text, /5 nicht angekommen · 0 unklar · 1 übersprungen · 0 noch offen/);
assert.doesNotMatch(text, /zugestellt|ohne Fehlermeldung|Abruf einrichten|Domain/, 'wording of a later package');
assert.match(await reason('mailbox_missing').innerText(), /2 × Postfach gibt es nicht[\s\S]*Was tun\?[\s\S]*leser09@example\.test/);
assert.match(await reason('mailbox_full').innerText(), /1 × Postfach ist voll[\s\S]*Was tun\?/);
assert.match(await reason('spam').innerText(), /1 × Als Spam abgelehnt/);
assert.match(await reason('temporary').innerText(), /1 × Nur vorübergehend abgelehnt/);
assert.ok(!text.includes('5.1.1') && !text.includes('SMTP'), 'a raw server text on the page');
await images('result');

// ---------------------------------------------------------------- Another send, chosen in the list, kept in the address
await p.getByLabel('Versand').selectOption(november);
await message('4 von 4 an den Postausgang übergeben');
assert.equal(new URL(p.url()).searchParams.get('campaign'), november);
await message('Keine Ablehnungen');
await images('no-refusals');
await p.goBack();
await message('8 von 14 an den Postausgang übergeben');

// ---------------------------------------------------------------- From the report of the send to the reasons
await p.goto(`${BASE}/verwaltung/campaigns/${december}`);
await h1('Dezember-Brief');
await p.getByRole('link', { name: 'Gründe und was zu tun ist' }).click();
await message('Warum nicht?');
assert.equal(new URL(p.url()).searchParams.get('campaign'), december);

// ---------------------------------------------------------------- Unclear mails: the same numbers on the page, the report and the list
await p.goto(`${BASE}/verwaltung/delivery?campaign=${january}`);
await message('3 von 7 an den Postausgang übergeben');
assert.match(await p.locator('main').innerText(), /2 nicht angekommen · 2 unklar · 0 übersprungen · 0 noch offen/);
assert.equal(await reason('spam').count(), 0, '"spam" in an address is not the server naming spam');
assert.match(await reason('mailbox_missing').innerText(), /1 × Postfach gibt es nicht/);
assert.equal(await reason('unclear').count(), 1, 'the unclear mails are a group of their own');
await images('unclear');
await p.goto(`${BASE}/verwaltung/campaigns/${january}`);
await h1('Januar-Brief');
const tile = (label) => p.locator('dl > div').filter({ hasText: label }).first();
await tile('Nicht angekommen').waitFor();
assert.match(await tile('Nicht angekommen').innerText(), /Nicht angekommen\s*2/);
assert.match(await tile('Unklar').innerText(), /Unklar\s*2/);
assert.match(await tile('Übergeben').innerText(), /Übergeben\s*3/);
await images('report-unclear', { tall: true });
await p.goto(`${BASE}/verwaltung/campaigns`);
const row = p.getByRole('link').filter({ hasText: 'Januar-Brief' }).first();
await row.waitFor();
assert.match(await row.innerText(), /3 übergeben[\s\S]*2 nicht angekommen[\s\S]*2 unklar/);
await images('list-unclear', { tall: true });

// ---------------------------------------------------------------- A send that still runs says nothing it cannot know
await p.goto(`${BASE}/verwaltung/delivery?campaign=${february}`);
await message('0 von 2 an den Postausgang übergeben');
await message('Der Versand läuft noch');
const running = await p.locator('main').innerText();
assert.doesNotMatch(running, /jede Mail angenommen/, 'claims all mails were accepted although none was due');
assert.doesNotMatch(running, /Unten stehen die Ablehnungen/, 'points to refusals that are not there');
await images('still-running');

// ---------------------------------------------------------------- Loading and error
let release;
const gate = new Promise((done) => (release = done));
await p.route('**/api/delivery*', async (route) => {
  await gate;
  await route.continue();
});
await p.goto(`${BASE}/verwaltung/delivery`);
await p.getByTestId('platzhalter').first().waitFor();
await images('loading', { loading: true });
release();
await message('8 von 14 an den Postausgang übergeben');
await p.unrouteAll({ behavior: 'wait' });
await p.route('**/api/delivery*', (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Die Zustellung konnte nicht geladen werden."}' }));
await p.reload();
await message('Die Zustellung konnte nicht geladen werden.');
await images('error');
await p.unrouteAll({ behavior: 'wait' });
await p.getByRole('button', { name: 'Erneut versuchen', exact: true }).filter({ visible: true }).first().click();
await message('8 von 14 an den Postausgang übergeben');

// ---------------------------------------------------------------- A send that does not exist
await p.goto(`${BASE}/verwaltung/delivery?campaign=999999`);
await message('Diesen Versand gibt es nicht');
await images('unknown-send');
await p.getByRole('link', { name: 'Neuesten Versand zeigen' }).click();
await message('8 von 14 an den Postausgang übergeben');

// ---------------------------------------------------------------- Without the right: no menu item, no numbers
const { post: adminPost, get: adminGet } = { post, get };
const user = (await adminGet('benutzer')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await adminPost(`benutzer/${user.id}/gruppen`, { gruppen: ['Adresspflege'] });
await m.goto(`${BASE}/verwaltung/`);
await h1('Übersicht', m);
assert.equal(await m.getByRole('link', { name: 'Zustellung', exact: true }).count(), 0);
await m.goto(`${BASE}/verwaltung/delivery`);
await message(/Berechtigung|nicht freigegeben/i, m);
assert.equal(await m.getByText('Dezember-Brief').count(), 0);
await images('no-rights', { page: m });

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E delivery green.');
