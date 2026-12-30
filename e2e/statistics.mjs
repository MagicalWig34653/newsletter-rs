// Browser E2E: statistics "Einfach" or "Einfach und ausführlich", per person (card 52DE217A). Started by
// scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK, SECOND_LINK, DB_CONTAINER, DB_NAME). It checks
//  - "simple": a few numbers in sentences on overview, send report and bot protection, no switch, no charts, no
//    addresses, no tabs; warnings stay,
//  - "detailed": the same switch on every statistics page, the choice stays from page to page,
//  - the level is set on the page of the person, and nobody sets their own,
//  - the states loading, empty and error; nothing scrolls sideways on a phone.
// With STATISTICS_IMAGES=<dir> it also writes the images (390 px, 820 px and 1280x800, light and dark) with a caption below.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, SECOND_LINK, STATISTICS_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && SECOND_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '--default-character-set=utf8mb4', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement]).toString();
const DESKTOP = { width: 1280, height: 800 };
const TABLET = { width: 820, height: 1180 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function signIn(link) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const page = await ctx.newPage();
  // 4xx/5xx are produced on purpose in the error cases.
  page.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|5\d\d)/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  await passkeyEinrichten(page, link);
  await page.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await page.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
  return { ctx, page, ...(await verwaltungsApi(ctx, BASE)) };
}

const chef = await signIn(ADMIN_LINK);
const paula = await signIn(SECOND_LINK);

const settle = async (page) => {
  await page.locator('main h1').first().waitFor();
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"], [aria-busy="true"]') && !document.querySelector('main')?.textContent.includes('Wird geladen') &&
    !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
};
const open = async (page, path) => {
  await page.goto(`${BASE}/admin${path}`);
  await settle(page);
};
const text = (page) => page.locator('main').innerText().then((t) => t.replace(/\s+/g, ' '));
/** The six tiles of the simple overview: title, number, sentence and where the tile stands. */
const tiles = (page) => page.getByTestId('simple-overview').locator('a.relative').evaluateAll((links) => links.map((a) => ({
  title: a.querySelector('span').textContent, value: a.querySelector('b').textContent.trim(), ...a.getBoundingClientRect().toJSON(),
})));
const switcher = (page) => page.getByRole('group', { name: 'Ansicht der Statistik' });

/** On tablet and desktop the switch stands in the title row at the right edge, in both views (draft B). */
async function switchTopRight(page, name) {
  if (!(await switcher(page).count())) return;
  await settle(page); // the side menu still moves right after a change of the window size
  const [s, h] = await Promise.all([switcher(page), page.locator('main h1')].map((l) => l.first().boundingBox()));
  // Right edge of the page's content: the narrow column of overview and report, else the whole main area.
  const right = await page.locator('main').evaluate((main) => {
    const column = [...main.querySelectorAll('[class*="max-w-[880px]"]')].find((el) => el.offsetParent);
    return column ? column.getBoundingClientRect().right : main.getBoundingClientRect().right - parseFloat(getComputedStyle(main).paddingRight);
  });
  const overlaps = s.y < h.y + h.height && h.y < s.y + s.height;
  assert.ok(overlaps && s.x > h.x && Math.abs(right - (s.x + s.width)) <= 2, `${name}: switch not top right ${JSON.stringify({ s, h, right })}`);
}

/** Desktop and phone, light and dark, with a line below the picture; also checks that nothing scrolls sideways. */
async function images(page, name, caption) {
  // 200 % zoom of a 1280 px window.
  await page.setViewportSize({ width: 640, height: 400 });
  await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth, null, { timeout: 2000 }).catch(() => {});
  assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways at 200 % zoom`);
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) {
    await page.setViewportSize(viewport);
    await page.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth, null, { timeout: 2000 }).catch(() => {});
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (device !== 'phone') await switchTopRight(page, `${name} on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(page, mode);
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, {
        voll: device === 'phone', handy: device === 'phone',
        caption: `${{ desktop: 'Rechner', tablet: 'Tablet', phone: 'Handy' }[device]}, ${mode === 'dark' ? 'dunkel' : 'hell'}. ${caption}`,
      });
    }
  }
  await page.emulateMedia({ colorScheme: 'light' });
  await page.setViewportSize(DESKTOP);
}

// ---------------------------------------------------------------- Who gets what: set on the page of the person
const paulaId = Number(sql("SELECT id FROM users WHERE email = 'paula@example.test'").trim());
await open(chef.page, `/people/person/${paulaId}`);
const card = chef.page.getByRole('group', { name: 'Statistiken' });
await card.getByRole('radio', { name: 'Einfach', exact: true }).check();
await chef.page.getByText('Gespeichert. Gilt ab sofort.').waitFor();
await open(chef.page, `/people/person/${paulaId}`);
assert.ok(await card.getByRole('radio', { name: 'Einfach', exact: true }).isChecked(), 'the choice is saved');
await images(chef.page, 'person', 'Hier prüfen: Karte „Statistiken“ auf der Seite einer Person, mit „Einfach“ oder „Einfach und ausführlich“.');
const chefId = Number(sql("SELECT id FROM users WHERE email = 'chef@example.test'").trim());
await open(chef.page, `/people/person/${chefId}`);
assert.ok(await card.getByRole('radio', { name: 'Einfach', exact: true }).isDisabled(), 'nobody sets their own');
assert.match(await text(chef.page), /Die eigenen Statistiken stellt jemand anderes für Sie um\./);

// ---------------------------------------------------------------- Empty
await open(paula.page, '/');
const t0 = await tiles(paula.page);
assert.deepEqual(t0.map((tile) => tile.value), ['0', '0', '0', '0', '0', '0'], 'six tiles also with nobody');
assert.match(await text(paula.page), /Letzter Versand Noch kein Newsletter gesendet Nach dem ersten Versand steht hier, wie viele ihn bekommen haben\./);
assert.equal(await paula.page.getByRole('link', { name: 'Code für Ihre Website ansehen' }).count(), 1);
assert.equal(await switcher(paula.page).count(), 0, 'simple only: no switch');
await images(paula.page, 'overview-empty', 'Hier prüfen: Noch niemand angemeldet; sechs Kacheln mit 0, „Letzter Versand“ und der nächste Schritt.');
await open(paula.page, '/bot-protection');
assert.match(await text(paula.page), /Noch keine Anmeldeversuche\. Sobald jemand ein Formular benutzt, stehen hier die Zahlen\./);
await images(paula.page, 'bots-empty', 'Hier prüfen: Schutz vor Bots ohne Zahlen.');

// ---------------------------------------------------------------- Invented data
const [host, port] = SMTP_ADDR.split(':');
await chef.post('mail-servers', { bezeichnung: 'Praxis-Postfach', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
const person = (from, to, status, confirmedDaysAgo, leftDaysAgo = null) =>
  sql(`INSERT INTO contacts (email, status, signup_at, confirmed_at, unsubscribed_at)
       SELECT CONCAT('leser', seq, '@example.test'), '${status}', NOW(3) - INTERVAL (${confirmedDaysAgo}) DAY,
              ${status === 'pending' ? 'NULL' : `NOW(3) - INTERVAL (${confirmedDaysAgo}) DAY`},
              ${leftDaysAgo === null ? 'NULL' : `NOW(3) - INTERVAL ${leftDaysAgo} DAY`} FROM seq_${from}_to_${to}`);
person(1, 1173, 'subscribed', 90);
person(1174, 1242, 'subscribed', '4 + MOD(seq * 7, 26)');
person(1243, 1259, 'pending', 3);
person(1260, 1319, 'unsubscribed', 200, 100);
const { id } = await chef.post('campaigns', { betreff: 'Advent in der Praxis', text: 'Liebe Leserin, lieber Leser,\n\nunsere Öffnungszeiten zum Jahresende.' });
sql(`UPDATE campaigns SET status = 'done', approved_at = NOW(3) - INTERVAL 3 DAY, finished_at = NOW(3) - INTERVAL 3 DAY WHERE id = ${id}`);
sql(`INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at)
     SELECT ${id}, c.id, 'sent', NOW(3), NOW(3) - INTERVAL 3 DAY FROM contacts c WHERE c.status = 'subscribed' AND c.confirmed_at < NOW(3) - INTERVAL 3 DAY ORDER BY c.id LIMIT 1228`);
sql(`INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, last_error)
     SELECT ${id}, c.id, 'failed', NOW(3), 'SMTP: permanent error (550): 5.1.1 Postfach unbekannt' FROM contacts c
     WHERE c.status = 'subscribed' AND c.id NOT IN (SELECT contact_id FROM deliveries WHERE campaign_id = ${id}) ORDER BY c.id LIMIT 4`);
sql(`UPDATE contacts SET status = 'unsubscribed', unsubscribed_at = NOW(3) - INTERVAL 1 DAY WHERE id IN
     (SELECT contact_id FROM (SELECT contact_id FROM deliveries WHERE campaign_id = ${id} AND status = 'sent' ORDER BY contact_id LIMIT 3) x)`);
sql(`UPDATE mandanten SET pruefadressen = 'test@example.test', rueckmeldung_an = 'bericht@example.test'`);
sql(`INSERT INTO audit_log (at, user_id, actor, action, object_type, object_id, details)
     SELECT NOW(3), NULL, 'user', 'mailserver.test', 'mailserver', id, '' FROM mailserver`);
sql(`INSERT INTO passkeys (user_id, credential_id, public_key, name, created_at)
     SELECT user_id, CONCAT(credential_id, 'x'), public_key, 'Zweites Gerät', created_at FROM passkeys`);

// ---------------------------------------------------------------- Simple: tiles, warnings, no details
await open(paula.page, '/');
let t = await text(paula.page);
const expected = [
  ['Empfänger', '1.239', 'Status: angemeldet, auch unzustellbar'],
  ['Neu dabei', '69', 'Dazugekommen ab '],
  ['Noch offen', '17', 'Status: unbestätigt'],
  ['Abgemeldet', '63', 'Status: abgemeldet'],
  ['Unzustellbar', '4', 'Status: unzustellbar'],
  ['Alle Adressen', '1.319', null],
];
assert.deepEqual((await tiles(paula.page)).map((tile) => [tile.title, tile.value]), expected.map(([title, value]) => [title, value]));
assert.match(t, /Advent in der Praxis Bei 1\.228 Personen angekommen, bei 4 nicht\. 3 haben sich danach abgemeldet\./);
assert.match(t, /Hinweise?: Sendungen gescheitert/, 'warnings stay');
assert.doesNotMatch(t, /Zustellquote|12 Monate|Anpassen/);
assert.equal(await switcher(paula.page).count(), 0);
assert.equal(await paula.page.locator('main [data-testid^="chart-"]').count(), 0, 'no charts');
// Three tiles side by side on a computer, two on a phone.
for (const [viewport, columns] of [[DESKTOP, 3], [PHONE, 2]]) {
  await paula.page.setViewportSize(viewport);
  const boxes = await tiles(paula.page);
  assert.equal(boxes.filter((tile) => Math.abs(tile.y - boxes[0].y) < 2).length, columns, `${viewport.width} px`);
}
await paula.page.setViewportSize(DESKTOP);
// Every tile opens the list that holds exactly its number; a set filter is named.
for (const [title, value, filter] of expected) {
  await open(paula.page, '/');
  await paula.page.getByTestId('simple-overview').getByRole('link', { name: new RegExp(`^${title}`) }).click();
  await paula.page.getByText(`${value} Empfänger`, { exact: true }).waitFor();
  if (filter) assert.match(await text(paula.page), new RegExp(filter), title);
  if (title === 'Neu dabei') await images(paula.page, 'list-new', 'Hier prüfen: Die Liste hinter „Neu dabei“ mit derselben Zahl (69) und dem Filter oben.');
  if (title === 'Empfänger') await images(paula.page, 'list-recipients', 'Hier prüfen: Die Liste hinter „Empfänger“ mit derselben Zahl (1.239), auch unzustellbare.');
}
await open(paula.page, '/');
await images(paula.page, 'overview-simple', 'Hier prüfen: Übersicht „Einfach“ mit sechs Kacheln und dem letzten Versand; kein Umschalter, der Hinweis oben bleibt.');

await paula.page.getByRole('link', { name: 'Bericht ansehen' }).click();
await paula.page.getByTestId('simple-report').waitFor();
await settle(paula.page);
t = await text(paula.page);
assert.match(t, /1\.228 Personen haben den Newsletter bekommen\. Bei 4 Adressen kam er nicht an\. 3 Personen haben sich danach abgemeldet\./);
assert.match(t, /Sie müssen nichts tun\./);
assert.doesNotMatch(t, /@example\.test|Postfach|Fortschritt|Nicht zustellbar|Vorschau/);
assert.equal(await switcher(paula.page).count(), 0);
await images(paula.page, 'report-simple', 'Hier prüfen: Versandbericht in drei Sätzen, ohne Adressen und Gründe.');

// Bot protection: the numbers are invented; the ones of the built-in check come from its own store, so they are put in
// through the counters this program keeps itself.
await chef.post('signup-protection', { enabled: true, system: true, domain: false, forms: true, form_hosts: ['www.example.test'] });
// Spread over the last 24 days with quiet and busy ones; the sum is exactly `total`.
const count = (way, name, total) => {
  const weights = Array.from({ length: 24 }, (_, day) => 3 + ((day * 7 + name.length) % 11));
  const sum = weights.reduce((a, b) => a + b, 0);
  // Cumulative rounding: no day takes the whole remainder.
  const upTo = (days) => Math.round((total * weights.slice(0, days).reduce((a, b) => a + b, 0)) / sum);
  const rows = weights.map((_, day) => {
    const n = upTo(day + 1) - upTo(day);
    return n && `('day', UNIX_TIMESTAMP(UTC_DATE() - INTERVAL ${day} DAY) * 1000, 'c1-${way}', '${name}', ${n})`;
  }).filter(Boolean);
  sql(`INSERT INTO signup_guard_counts (resolution, time_ms, integration, name, count) VALUES ${rows.join(', ')}
       ON DUPLICATE KEY UPDATE count = count + VALUES(count)`);
};
// A form uses Turnstile, so the entry with the numbers counts as used.
await chef.post('ways', { name: 'Website', tag_id: null, integration: 'php', confirmation_mail: true });
sql(`UPDATE optin_ways SET bot_protection = 'turnstile'`);
count('turnstile', 'passed', 412);
count('turnstile', 'turnstile', 132);
await open(paula.page, '/bot-protection');
t = await text(paula.page);
assert.match(t, /In den letzten 30 Tagen wurden 412 Anmeldungen angenommen\. 132 Versuche hat der Schutz abgewiesen\./);
assert.match(t, /Der Schutz ist an\. Sie müssen nichts tun\./);
assert.equal(await paula.page.getByRole('tab').count(), 0, 'no tabs in the simple view');
await images(paula.page, 'bots-simple-ok', 'Hier prüfen: Alles in Ordnung, zwei Zahlen in einem Satz.');
// A form without protection is a warning, and warnings are red.
sql(`UPDATE optin_ways SET bot_protection = 'none'`);
await open(paula.page, '/bot-protection');
const unprotected = paula.page.getByText('Achtung: Mindestens ein Formular läuft ohne Schutz.');
await unprotected.waitFor();
const [red, green] = await unprotected.evaluate((el) => {
  const ctx = document.createElement('canvas').getContext('2d');
  ctx.fillStyle = getComputedStyle(el).color;
  ctx.fillRect(0, 0, 1, 1);
  return ctx.getImageData(0, 0, 1, 1).data;
});
assert.ok(red > 120 && red > green * 2, `the warning is not red (${red}, ${green})`);
await images(paula.page, 'bots-simple-unprotected', 'Hier prüfen: Ein Formular ohne Schutz; der Warnsatz ist rot.');
sql(`UPDATE optin_ways SET bot_protection = 'turnstile'`);
count('turnstile', 'bad_origin', 13);
await open(paula.page, '/bot-protection');
t = await text(paula.page);
assert.match(t, /Bitte prüfen Von Websites, die Sie nicht erlaubt haben, kamen 13 Anmeldeversuche\. Sie sind nicht angekommen\./);
assert.match(t, /Bitte geben Sie der Person Bescheid, die Ihre Formulare betreut\./);
assert.doesNotMatch(t, /Sie müssen nichts tun/);
assert.equal(await paula.page.getByRole('button', { name: 'Websites ansehen' }).count(), 0);
await images(paula.page, 'bots-simple-check', 'Hier prüfen: Anmeldungen sind nicht angekommen; „Bitte prüfen“ sagt, was zu tun ist.');

// ---------------------------------------------------------------- Detailed: one switch, same place, choice stays
const view = (name) => switcher(chef.page).getByRole('button', { name, exact: true });
for (const path of ['/', `/campaigns/${id}`, '/bot-protection']) {
  await open(chef.page, path);
  assert.equal(await switcher(chef.page).count(), 1, `${path}: one switch`);
  assert.equal(await view('Ausführlich').getAttribute('aria-pressed'), 'true', `${path}: detailed to begin with`);
}
await chef.page.getByRole('tab', { name: 'Überblick' }).waitFor();
await open(chef.page, '/');
// The figures are folded until asked for (card BB05585F).
await chef.page.getByTestId('figures-toggle').click();
await chef.page.getByTestId('chart-open-subscribers').waitFor();
await images(chef.page, 'overview-detailed', 'Hier prüfen: Umschalter oben rechts (Handy: unter der Überschrift), Verläufe wie bisher.');
await view('Einfach').click();
assert.deepEqual((await tiles(chef.page)).map((tile) => tile.value), expected.map(([, value]) => value));
await images(chef.page, 'overview-switch-simple', 'Hier prüfen: dieselbe Person nach dem Umschalten auf „Einfach“.');
await open(chef.page, `/campaigns/${id}`);
assert.equal(await view('Einfach').getAttribute('aria-pressed'), 'true', 'the choice stays from page to page');
assert.doesNotMatch(await text(chef.page), /@example\.test/);
await view('Ausführlich').click();
await chef.page.getByRole('heading', { name: 'Nicht zustellbar' }).waitFor();
assert.match(await text(chef.page), /leser\d+@example\.test/);
await chef.page.getByText(/unsere Öffnungszeiten/).first().waitFor();
await images(chef.page, 'report-detailed', 'Hier prüfen: ausführlicher Bericht mit Fortschritt und nicht zustellbaren Adressen.');
await open(chef.page, '/bot-protection');
await view('Einfach').click();
await chef.page.getByTestId('please-check').waitFor();
await images(chef.page, 'bots-check-both', 'Hier prüfen: dieselbe Warnung mit beiden Stufen; „Websites ansehen“ wechselt zu „Ausführlich“.');
assert.match(await text(chef.page), /Sie sind nicht angekommen\. Gehört eine der Websites Ihnen\?/);
// Draft B, B6: the button switches to "Ausführlich", where the reasons show the foreign website.
await chef.page.getByRole('button', { name: 'Websites ansehen' }).click();
await chef.page.getByTestId('reasons').getByText('Von einer fremden Website').waitFor();
assert.equal(await view('Ausführlich').getAttribute('aria-pressed'), 'true');
await images(chef.page, 'bots-detailed', 'Hier prüfen: Schutz vor Bots ausführlich mit Reitern, Verlauf und Gründen.');

// ---------------------------------------------------------------- Still sending: nothing to say yet
// Deliveries first: a "sending" campaign with nothing pending is closed by the send worker at once.
sql(`UPDATE deliveries SET status = 'pending', sent_at = NULL, next_attempt_at = NOW(3) + INTERVAL 1 DAY WHERE campaign_id = ${id}`);
sql(`UPDATE campaigns SET status = 'sending', finished_at = NULL WHERE id = ${id}`);
await open(paula.page, `/campaigns/${id}`);
assert.match(await text(paula.page), /Noch keine Zahlen\. Der Versand hat gerade erst begonnen\./);
await paula.page.getByRole('button', { name: 'Aktualisieren' }).waitFor();
await images(paula.page, 'report-empty', 'Hier prüfen: Der Versand hat gerade erst begonnen.');

// ---------------------------------------------------------------- Loading and error
for (const [path, endpoint, name, message] of [
  ['/', /\/admin\/api\/overview(\?|$)/, 'overview', 'Die Zahlen konnten nicht geladen werden. Ihr Newsletter arbeitet weiter.'],
  [`/campaigns/${id}`, /\/admin\/api\/campaigns\/\d+$/, 'report', 'Der Bericht konnte nicht geladen werden. Der Versand ist davon nicht betroffen.'],
  ['/bot-protection', /\/admin\/api\/signup-protection$/, 'bots', 'Die Zahlen konnten nicht geladen werden. Der Schutz arbeitet weiter.'],
]) {
  let release;
  const held = new Promise((done) => (release = done));
  await paula.page.route(endpoint, async (route) => {
    await held;
    await route.fulfill({ status: 500, json: { fehler: 'kaputt' } });
  });
  await paula.page.goto(`${BASE}/admin${path}`);
  await paula.page.locator('main [aria-busy="true"], main [data-testid="platzhalter"]').first().waitFor();
  await images(paula.page, `${name}-loading`, 'Hier prüfen: Platzhalter, solange die Zahlen laden.');
  release();
  await paula.page.getByText(message).waitFor();
  await paula.page.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
  assert.equal(await paula.page.locator('main h1').count(), 1, `${name}: the error state keeps a heading`);
  await images(paula.page, `${name}-error`, 'Hier prüfen: ein Satz, was los ist, und „Erneut versuchen“.');
  await paula.page.unroute(endpoint);
}

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E statistics levels green.');
