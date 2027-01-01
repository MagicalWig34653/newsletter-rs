// Browser E2E: the overview with its two charts and the comparison of the sends (cards BB3B43B3, E8A95BD2). Started by scripts/e2e.sh (own instance; sets BASE,
// SMTP_ADDR, MAILPIT_API, ADMIN_LINK, DB_CONTAINER, DB_NAME). It checks
//  - the standard overview fits 1280x800 without scrolling (also in a wide font), empty and with data,
//  - what the charts, the large view, the table and the tooltip show equals the series endpoint,
//  - the states loading, empty and error (nothing jumps between them),
//  - nothing scrolls sideways on a phone.
// With OVERVIEW_IMAGES=<dir> it also writes the images (390 px and 1280x800, light and dark) with a caption below.
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, useWideFont, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, OVERVIEW_IMAGES: IMAGES, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement]).toString();
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const de = (n) => n.toLocaleString('de-DE');

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await ctx.newPage();
// 4xx/5xx are produced on purpose in the error case.
p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|5\d\d)/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post, get } = await verwaltungsApi(ctx, BASE);

const tile = (which) => p.getByTestId(`chart-${which}`);
const settle = async (page = p) => {
  await page.locator('main h1').first().waitFor();
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]') &&
    !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
};
const openOverview = async (page = p) => {
  await page.goto(`${BASE}/admin/`);
  await settle(page);
  // Everything is open on arrival (card BA80B97A).
  await page.getByTestId('tiles').waitFor();
  await settle(page);
};

const misfits = [];
/** The standard overview needs no scrolling: neither the page nor the long part inside it. */
async function assertFits(name, { mayScroll = false } = {}) {
  await p.setViewportSize(DESKTOP);
  const sheets = await p.evaluate(() => document.adoptedStyleSheets.length);
  for (const wide of [false, true]) {
    if (wide) await useWideFont(p);
    const m = await p.evaluate(() => {
      const inner = document.querySelector('.page-scroll');
      return {
        page: document.documentElement.scrollHeight - window.innerHeight,
        inner: inner ? inner.scrollHeight - inner.clientHeight : -1,
        side: document.documentElement.scrollWidth - window.innerWidth,
      };
    });
    console.log(`  fit ${name}${wide ? ' (wide font)' : ''}: page ${m.page}, inside ${m.inner}, sideways ${m.side}`);
    if (m.inner < 0) misfits.push(`${name}: the page part is missing`);
    if (m.page > 0) misfits.push(`${name}: the page scrolls by ${m.page} px${wide ? ' (wide font)' : ''}`);
    // Something on top of the tiles (help for the empty start, opened list, warnings) may make the part below the
    // head scroll inside since everything is open (card BA80B97A); the page itself never scrolls.
    if (m.inner > 1 && !mayScroll) misfits.push(`${name}: the overview scrolls inside by ${m.inner} px${wide ? ' (wide font)' : ''}`);
    if (m.side > 0) misfits.push(`${name}: scrolls sideways${wide ? ' (wide font)' : ''}`);
  }
  // The pictures that follow show the real font again.
  await p.evaluate((n) => (document.adoptedStyleSheets = document.adoptedStyleSheets.slice(0, n)), sheets);
}

/** The current state in four versions (desktop and phone, light and dark), with a line below the picture. */
async function images(name, caption, { voll = true, before = null } = {}) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await p.setViewportSize(viewport);
    // The charts take their new width one frame after the window changed; what is still too wide then really is.
    await p.waitForFunction(() => document.documentElement.scrollWidth <= window.innerWidth, null, { timeout: 2000 }).catch(() => {});
    const wide = await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth ? [] :
      [...document.querySelectorAll('body *')].filter((e) => e.getBoundingClientRect().right > window.innerWidth + 0.5).map((e) => `${e.tagName} ${e.getAttribute('class') ?? ''} ${e.textContent.trim().slice(0, 40)}`));
    assert.deepEqual(wide, [], `${name} scrolls sideways on ${device}`);
    // Nothing on the page ends in "…" (a text cut off by the width), on any device and in any state.
    const cut = await p.locator('main .truncate:visible').evaluateAll((els) => els.filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent.trim().slice(0, 40)));
    assert.deepEqual(cut, [], `${name} on ${device}: text is cut off`);
    // The line of today's numbers never starts or ends a visual line with a lonely separator on a phone.
    if (device === 'phone' && (await p.getByTestId('today-line').count())) assert.ok(!(await p.getByTestId('today-line').innerText()).includes('·'), `${name}: hanging separator on the phone`);
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      if (before) await before();
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: voll && device === 'phone', handy: device === 'phone', caption, behalten: Boolean(before) });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// ---------------------------------------------------------------- Empty: nothing set up, nobody signed up
await openOverview();
for (const which of ['subscribers', 'changes']) {
  await tile(which).getByTestId('chart-empty').waitFor({ timeout: 10000 }).catch(() => {});
  assert.equal(await tile(which).getByTestId('chart-empty').count(), 1, `${which}: empty state is missing: ${await tile(which).innerText()}`);
  assert.equal(await tile(which).getByTestId(`chart-open-${which}`).count(), 0, `${which}: nothing to open when empty`);
}
assert.match(await tile('subscribers').innerText(), /Noch niemand angemeldet/);
assert.match(await p.getByTestId('last-send').innerText(), /Noch kein Newsletter gesendet/);
assert.equal(await p.getByTestId('chart-open-sends').count(), 0, 'nothing to compare before the first send');
// First start: "Noch offen" is one line (with the first step as a button), so the charts stay in view without scrolling.
const setupRegion = p.getByRole('region', { name: 'Noch offen' });
assert.equal(await setupRegion.count(), 1, 'the list of open steps is shown on a first start');
const setupToggle = setupRegion.getByRole('button', { name: 'Alle anzeigen' });
assert.equal(await setupToggle.getAttribute('aria-expanded'), 'false', 'the open steps start closed');
assert.equal(await setupRegion.getByRole('link', { name: 'Mailserver einrichten' }).count(), 1, 'the first step stays reachable in the closed line');
assert.equal(await setupRegion.getByRole('listitem').count(), 0, 'closed: no single steps are listed');
// The help for the empty start stands above the tiles (card BA80B97A), so this one state may scroll inside.
await p.getByTestId('no-recipients').waitFor();
await assertFits('empty (first start, steps closed)', { mayScroll: true });
await images('empty', 'Hier prüfen: Leere Übersicht. „Noch offen“ ist eine Zeile mit dem ersten Schritt, darunter die Hilfe für den Anfang, Zahlen und Diagramme.');
// Opening shows every step with its action; closing returns to the single line.
await setupToggle.click();
await setupRegion.getByRole('button', { name: 'Zuklappen' }).waitFor();
assert.equal(await setupRegion.getByRole('listitem').count(), 4, 'opened: all four steps are listed');
assert.equal(await setupRegion.getByRole('link', { name: 'Mailserver einrichten' }).count(), 1, 'the first step appears once when opened');
await assertFits('empty (first start, steps open)', { mayScroll: true });
await images('setup-open', 'Hier prüfen: „Noch offen“ aufgeklappt, jeder Schritt mit seinem Knopf. „Zuklappen“ macht wieder eine Zeile daraus.');
await setupRegion.getByRole('button', { name: 'Zuklappen' }).click();
await setupRegion.getByRole('button', { name: 'Alle anzeigen' }).waitFor();
assert.equal(await setupRegion.getByRole('listitem').count(), 0);

// ---------------------------------------------------------------- Seed: a year of sign-ups, five sends, one failure
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Praxis-Postfach', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
const emails = Array.from({ length: 40 }, (_, i) => `person${String(i + 1).padStart(2, '0')}.beispiel@example.test`);
for (const email of emails) await post('recipients', { email });
const ids = sql('SELECT id FROM contacts ORDER BY id').trim().split('\n').map(Number);
assert.equal(ids.length, 40);
const recent = [1, 2, 3, 5, 6, 8, 9, 12, 14, 17, 20, 27];
ids.forEach((id, i) => {
  let confirmed = null;
  let left = null;
  if (i < recent.length) confirmed = recent[i];
  else if (i < 36) confirmed = 35 + (i - recent.length) * 15;
  else if (i === 38) [confirmed, left] = [100, 5];
  else if (i === 39) [confirmed, left] = [300, 90];
  if (confirmed === null) return; // stays unconfirmed
  sql(`UPDATE contacts SET status = '${left === null ? 'subscribed' : 'unsubscribed'}', signup_at = NOW(3) - INTERVAL ${confirmed} DAY,
       confirmed_at = NOW(3) - INTERVAL ${confirmed} DAY, unsubscribed_at = ${left === null ? 'NULL' : `NOW(3) - INTERVAL ${left} DAY`} WHERE id = ${id}`);
});
const sends = [];
for (const [betreff, daysAgo] of [['Frühlingsfest', 40], ['Neue Kurse', 28], ['Sommerzeiten', 19], ['Aktionstag', 9], ['Herbstprogramm', 2]]) {
  const { id } = await post('campaigns', { betreff, text: 'Neues aus der Beispielpraxis.' });
  sql(`UPDATE campaigns SET status = 'done', approved_at = NOW(3) - INTERVAL ${daysAgo} DAY, finished_at = NOW(3) - INTERVAL ${daysAgo} DAY WHERE id = ${id}`);
  sql(`INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, sent_at)
       SELECT ${id}, c.id, 'sent', NOW(3), NOW(3) - INTERVAL ${daysAgo} DAY FROM contacts c WHERE c.confirmed_at < NOW(3) - INTERVAL ${daysAgo} DAY`);
  sends.push(id);
}
// The latest one was approved shortly before midnight UTC: in Germany that is the next day.
sql(`UPDATE campaigns SET approved_at = TIMESTAMP(UTC_DATE() - INTERVAL 2 DAY, '23:30:00') WHERE id = ${sends[4]}`);
const nightly = new Date();
nightly.setUTCDate(nightly.getUTCDate() - 1);
sql(`UPDATE deliveries SET status = 'failed', last_error = 'Postfach voll' WHERE campaign_id = ${sends[3]} ORDER BY id LIMIT 2`);

// ---------------------------------------------------------------- The numbers of the endpoint are the truth
const api = { '30d': await get('overview/series?range=30d'), '12m': await get('overview/series?range=12m'), all: await get('overview/series?range=all') };
const last = (s) => s.subscribers[s.subscribers.length - 1].value;
const subscribed = Number(sql("SELECT COUNT(*) FROM contacts WHERE status = 'subscribed'").trim());
assert.equal(last(api['30d']), subscribed, 'the last point is today\'s number');
assert.equal(last(api['12m']), subscribed);
assert.equal(last(api.all), subscribed);
assert.equal(api['30d'].sends.length, 4, 'four sends in 30 days');
assert.equal(api.all.sends.length, 5);

// Everything is set up, as on an installation in use: the list "Noch offen" is gone.
sql(`UPDATE mandanten SET pruefadressen = 'test@example.test', rueckmeldung_an = 'bericht@example.test'`);
sql(`INSERT INTO audit_log (at, user_id, actor, action, object_type, object_id, details)
     SELECT NOW(3), NULL, 'user', 'mailserver.test', 'mailserver', id, '' FROM mailserver`);
sql(`INSERT INTO passkeys (user_id, credential_id, public_key, name, created_at)
     SELECT user_id, CONCAT(credential_id, 'x'), public_key, 'Zweites Gerät', created_at FROM passkeys LIMIT 1`);
await openOverview();
await p.getByTestId('chart-open-subscribers').waitFor();
assert.equal(await p.getByRole('region', { name: 'Noch offen' }).count(), 0, 'nothing is left to set up');
await assertFits('with data');

// The tiles show the same numbers as the endpoint.
assert.equal((await p.getByTestId('tiles').getByTestId('zahl-angemeldet').innerText()).trim(), de(subscribed));
for (const which of ['subscribers', 'changes']) {
  await tile(which).locator('svg').first().waitFor();
  assert.ok((await p.locator(`#chart-text-${which}`).innerText()).length > 40, `${which}: the text for screen readers is missing`);
}
const s30 = api['30d'];
const delta = last(s30) - s30.subscribers[0].value;
assert.match(await tile('subscribers').innerText(), new RegExp(`${delta < 0 ? '−' : '\\+'}${de(Math.abs(delta))} in 30 Tagen`));
const signups = s30.changes.reduce((n, c) => n + c.signups, 0);
const leaves = s30.changes.reduce((n, c) => n + c.unsubscribes, 0);
assert.match(await tile('changes').innerText(), new RegExp(`${de(signups)} neu · ${de(leaves)} abgemeldet`));
const nightlyDay = nightly.toLocaleDateString('de-DE', { day: 'numeric', month: 'short', timeZone: 'UTC' });
// Pointing at a tile shows the numbers of that day in its head; leaving it brings back the sum.
const head = tile('subscribers').getByTestId('chart-readout');
const summary = await head.innerText();
const tileBox = await tile('subscribers').boundingBox();
await p.mouse.move(tileBox.x + tileBox.width - 26, tileBox.y + tileBox.height / 2);
await head.getByText(new RegExp(`: ${de(last(s30))}$`)).waitFor();
await p.mouse.move(2, 2);
await head.getByText(summary, { exact: true }).waitFor();
// Unsubscribes stand below the base line, sign-ups above it: tellable apart without colours.
const sides = await tile('changes').locator('svg').evaluate((svg) => {
  const zero = Number([...svg.querySelectorAll('line')].at(-1).getAttribute('y1'));
  const of = (n) => [...svg.querySelectorAll(`rect[fill="var(--chart-${n})"]`)].map((r) => [Number(r.getAttribute('y')), Number(r.getAttribute('height'))]);
  return { zero, up: of(1), down: of(2) };
});
assert.ok(sides.up.length && sides.up.every(([y, h]) => y + h <= sides.zero + 1), 'sign-ups above the base line');
assert.ok(sides.down.length && sides.down.every(([y]) => y >= sides.zero), 'unsubscribes below the base line');
// Whole numbers on the axes of the sign-up columns (no "0,5" people).
const axisNumbers = await tile('changes').locator('svg text').allTextContents();
assert.ok(axisNumbers.every((t) => !/,\d/.test(t)), `fractions on the axis: ${axisNumbers}`);
// Sign-ups stand as real columns (not hairlines) in the tile, even with 30 days next to each other.
const barWidths = await tile('changes').locator('svg rect[rx]').evaluateAll((els) => els.map((e) => Number(e.getAttribute('width'))));
assert.ok(barWidths.length > 0 && Math.min(...barWidths) >= 6, `columns are too thin: ${barWidths}`);
assert.match(await p.locator('#chart-text-subscribers').innerText(), new RegExp(de(last(s30))));

// Warnings are one line on top; the failed deliveries show up in it.
const warnings = (await get('overview')).warnungen.filter((w) => w.art !== 'mailserver');
const line = p.getByTestId('warnings');
if (warnings.length) {
  assert.ok((await line.locator('div').first().boundingBox()).height < 64, 'the warnings are one line');
  assert.match(await line.innerText(), new RegExp(`${warnings.length} ${warnings.length === 1 ? 'Hinweis' : 'Hinweise'}`));
  await line.getByRole('button', { name: 'Ansehen' }).click();
  await line.getByText(warnings[0].text).waitFor();
  await line.getByRole('button', { name: 'Schließen' }).click();
} else {
  // Nothing to warn about: nothing stands there (card BB05585F).
  assert.equal(await line.count(), 0);
}
await images('overview', 'Hier prüfen: Warnungen in einer Zeile oben, darunter die Zahlen von heute und die zwei Diagramme; alles ohne Scrollen auf dem Rechner. Orange: Hauptknopf, wichtigste Zahl, Diagramme. Petrol: Abmeldungen.');

// ---------------------------------------------------------------- The warnings line with real warnings (closed and opened)
// The data of the overview gets two warnings (the page itself is real): the line says how many, the list opens with "Ansehen".
const WARNINGS = [
  { art: 'unzustellbar', text: '2 Empfänger sind zurzeit nicht erreichbar.' },
  { art: 'wartet', text: 'Der Versand „Newsletter Dezember“ wartet. Die Freigabe fehlt noch, der Versand läuft danach von selbst weiter.', versand: s30.sends[0].id },
];
await p.route(/\/admin\/api\/overview(\?|$)/, async (route) => {
  const response = await route.fetch();
  await route.fulfill({ response, json: { ...(await response.json()), warnungen: WARNINGS } });
});
await openOverview();
const warnLine = p.getByTestId('warnings');
await warnLine.getByText('2 Hinweise').waitFor();
// A phone names the reason too, not only the number.
await p.setViewportSize(PHONE);
assert.ok(await warnLine.getByText('2 Empfänger nicht erreichbar').isVisible(), 'the phone shows only the number of warnings');
assert.ok((await warnLine.locator('div').first().boundingBox()).height < 64, 'the warnings are one line high on the phone');
await p.setViewportSize(DESKTOP);
// The charts take their lower height one frame after the window changed; what is still too tall then really is.
await p.waitForFunction(() => { const e = document.querySelector('.page-scroll'); return e.scrollHeight - e.clientHeight <= 1; }, null, { timeout: 2000 }).catch(() => {});
assert.match(await warnLine.innerText(), /2 Hinweise/);
// The closed line says the same number as the opened list (both come from the warning), never "0".
assert.match(await warnLine.innerText(), /2 Hinweise: 2 Empfänger nicht erreichbar/);
assert.doesNotMatch(await warnLine.innerText(), /\b0 /);
await assertFits('two warnings, closed', { mayScroll: true });
// Two domains to check are named, not the same words twice.
const usual = WARNINGS.splice(
  0,
  2,
  { art: 'domain', text: 'Bei der Domain praxis.example.test fehlt ein DNS-Eintrag oder er ist falsch.' },
  { art: 'domain', text: 'Bei der Domain kurse.example.test fehlen 2 DNS-Einträge oder sind falsch.' },
);
await openOverview();
await warnLine.getByText('2 Hinweise').waitFor();
assert.match(await warnLine.innerText(), /2 Hinweise: praxis\.example\.test prüfen · kurse\.example\.test prüfen/);
WARNINGS.splice(0, 2, ...usual);
await openOverview();
await warnLine.getByText('2 Empfänger nicht erreichbar').waitFor();
const lastSendTitle = p.getByTestId('last-send').getByRole('heading', { name: /Letzter Versand/ });
await assertStatus(p, warnLine.locator('div').first(), 'warning', '2 Hinweise');
await assertStatus(p, lastSendTitle, 'success', 'fertig gesendet');
await statusPictures(p, 'uebersicht-hinweise', 'Die Übersicht nennt oben zwei Hinweise.');
await statusPictures(p, 'uebersicht-letzter-versand', '„Letzter Versand“ zeigt den Abschluss mit grünem Haken.', lastSendTitle);
await images('warnings', 'Hier prüfen: Zwei Hinweise stehen in einer Zeile oben; die Diagramme darunter bleiben an ihrem Platz. „Ansehen“ öffnet die Liste.');
await warnLine.getByRole('button', { name: 'Ansehen' }).click();
for (const w of WARNINGS) await warnLine.getByText(w.text).waitFor();
// Opened, the list carries the details: "2 Empfänger" stands there once, not also in the line above it.
assert.equal((await warnLine.innerText()).split('2 Empfänger').length - 1, 1, 'the open warnings repeat the details of the line');
await images('warnings-open', 'Hier prüfen: Die Liste der Hinweise ist aufgeklappt, jeder Hinweis steht mit seinem Text da, „Schließen“ klappt sie wieder zu.');
await p.unroute(/\/admin\/api\/overview(\?|$)/);

// ---------------------------------------------------------------- A send on its way: the line on top names it, the card shows how far it is
await p.route(/\/admin\/api\/overview(\?|$)/, async (route) => {
  const response = await route.fetch();
  const data = await response.json();
  await route.fulfill({ response, json: { ...data, warnungen: [], letzter_versand: { ...data.letzter_versand, status: 'sending', zustand: 'wird verschickt', gesendet: 30, offen: 10, fehlgeschlagen: 0 } } });
});
await openOverview();
await line.getByText(/^„.+“ wird gerade gesendet\.$/).waitFor();
assert.match(await line.getByRole('link', { name: 'Ansehen' }).getAttribute('href'), /\/admin\/campaigns\/\d+$/);
assert.match(await p.getByTestId('last-send').innerText(), /30 von 40 gesendet/);
await assertFits('a send on its way', { mayScroll: true });
await images('sending', 'Hier prüfen: Ein Newsletter ist unterwegs. Die Zeile oben nennt ihn, „Letzter Versand“ zeigt den Fortschritt in Orange.');
await p.unroute(/\/admin\/api\/overview(\?|$)/);
await openOverview();

// ---------------------------------------------------------------- The large view
async function table(which) {
  return (await p.getByTestId('chart-table').locator('tbody tr').evaluateAll((rows) => rows.map((r) => [...r.children].map((c) => c.textContent.trim()))));
}
await p.getByTestId('chart-open-subscribers').click();
const dialog = p.getByTestId('chart-dialog');
await dialog.getByTestId('chart-table').waitFor();
let rows = await table('subscribers');
assert.equal(rows.length, s30.subscribers.length, 'one row per day');
assert.deepEqual(rows.map((r) => r[1]), s30.subscribers.map((x) => de(x.value)), 'the table shows the series of the endpoint');
assert.deepEqual(rows.map((r) => r[2]), s30.changes.map((x) => de(x.signups)));
assert.deepEqual(rows.map((r) => r[3]), s30.changes.map((x) => de(x.unsubscribes)));
assert.match(await dialog.getByTestId('chart-text').innerText(), new RegExp(de(last(s30))));

// Exact numbers per day: with the keyboard (Home/End) and with the mouse.
const svg = dialog.getByTestId('chart-big').locator('svg');
await svg.focus();
await p.keyboard.press('End');
assert.match(await dialog.getByTestId('chart-tip').textContent(), new RegExp(de(last(s30))));
await p.keyboard.press('Home');
assert.match(await dialog.getByTestId('chart-tip').textContent(), new RegExp(de(s30.subscribers[0].value)));
const box = await svg.boundingBox();
await p.mouse.move(box.x + box.width * 0.62, box.y + box.height / 2);
await dialog.getByTestId('chart-tip').waitFor();
const tipText = await dialog.getByTestId('chart-tip').textContent();
assert.ok(rows.some((r) => tipText.includes(r[1])), `the tooltip shows a number of the table: ${tipText}`);
// The picture shows the tooltip: pointing (a tap on the phone) puts it on a day.
const point = async () => {
  const b = await svg.boundingBox();
  await p.mouse.move(b.x + b.width * 0.5, b.y + b.height / 2);
  await p.mouse.move(b.x + b.width * 0.62, b.y + b.height / 2);
};
await images('large-view', 'Hier prüfen: Großansicht mit den genauen Zahlen eines Tages (Tooltip), dem Zeitraum-Umschalter und der Tabelle mit denselben Zahlen darunter.', { voll: false, before: point });

// The range "Alles" exists only here, and it reloads the numbers.
await dialog.getByTestId('big-range-all').click();
await p.waitForFunction((n) => document.querySelectorAll('[data-testid="chart-table"] tbody tr').length === n, api.all.subscribers.length);
rows = await table('subscribers');
assert.deepEqual(rows.map((r) => r[1]), api.all.subscribers.map((x) => de(x.value)));
await dialog.getByTestId('big-range-12m').click();
await p.waitForFunction((n) => document.querySelectorAll('[data-testid="chart-table"] tbody tr').length === n, api['12m'].subscribers.length);
await p.keyboard.press('Escape');
await dialog.waitFor({ state: 'detached' });
assert.equal(await p.getByTestId('big-range-all').count(), 0);

// Sign-ups and unsubscribes: the sums of the table are the sums of the endpoint.
await p.getByTestId('chart-open-changes').click();
await dialog.getByTestId('chart-table').waitFor();
rows = await table('changes');
const sumCol = (c) => rows.reduce((n, r) => n + Number(r[c].replace(/\./g, '')), 0);
assert.equal(sumCol(1), signups);
assert.equal(sumCol(2), leaves);
await p.keyboard.press('Escape');
await dialog.waitFor({ state: 'detached' });

// The sends: one row each, delivered and failed as in the endpoint.
await p.getByTestId('chart-open-sends').click();
await dialog.getByTestId('send-bar').first().waitFor();
assert.equal(await dialog.getByTestId('send-bar').count(), 4);
assert.ok((await dialog.getByTestId('send-bar').filter({ hasText: 'Herbstprogramm' }).innerText()).includes(nightlyDay),
  `the night send shows the German day ${nightlyDay}`);
const bars = await dialog.getByTestId('send-bar').allInnerTexts();
s30.sends.forEach((x, i) => {
  for (const part of [x.subject, `${de(x.delivered)} zugestellt`, `${de(x.failed)} gescheitert`]) assert.ok(bars[i].includes(part), `bar ${i} misses ${part}: ${bars[i]}`);
});
assert.equal(await dialog.getByTestId('chart-table').count(), 0, 'the sends stand once');
await p.keyboard.press('Escape');
await dialog.waitFor({ state: 'detached' });

// The page range changes both tiles.
await p.getByTestId('range-12m').click();
await p.getByText(/in 12 Monaten/).first().waitFor();
assert.match(await tile('subscribers').innerText(), new RegExp(`in 12 Monaten`));
await p.getByTestId('range-30d').click();
await p.getByText(/in 30 Tagen/).first().waitFor();

// ---------------------------------------------------------------- Loading: the tile row keeps its place
const place = async () => p.evaluate(() => [...document.querySelectorAll('[data-testid^="chart-"][aria-labelledby]')].map((e) => {
  const r = e.getBoundingClientRect();
  return [Math.round(r.x), Math.round(r.y), Math.round(r.width), Math.round(r.height)];
}));
await openOverview();
await p.getByTestId('chart-open-subscribers').waitFor();
const settled = await place();
assert.equal(settled.length, 2);
// One pixel is rounding of half pixels, not a jump.
const samePlace = (now, what) => assert.ok(now.length === settled.length && now.every((box, i) => box.every((n, k) => Math.abs(n - settled[i][k]) <= 1)), `${what}: ${JSON.stringify([settled, now])}`);
let release;
const hold = new Promise((r) => (release = r));
const BOTH = /\/admin\/api\/(overview\/series|uebersicht)/;
const SERIES = /\/admin\/api\/overview\/series/;
await p.route(BOTH, async (route) => { await hold; await route.continue().catch(() => {}); });
await p.goto(`${BASE}/admin/`);
await p.getByTestId('chart-subscribers').waitFor({ state: 'attached', timeout: 3000 }).catch(() => {});
await p.waitForTimeout(400);
await p.locator('.laden-wert').first().waitFor();
const loadingPlace = await place();
if (loadingPlace.length) samePlace(loadingPlace, 'the tiles jump when the numbers arrive');
await images('loading', 'Hier prüfen: Platzhalter in der Form des fertigen Inhalts; Kacheln und Diagramme liegen schon an ihrem Platz.', { voll: false });
release();
await p.getByTestId('chart-open-subscribers').waitFor();
await settle();
await p.unroute(BOTH);
samePlace(await place(), 'the tiles jump after loading');

// ---------------------------------------------------------------- Error: the numbers cannot be loaded
await p.route(SERIES, (route) => route.fulfill({ status: 500, contentType: 'application/json', body: '{"fehler":"Es ging etwas schief."}' }));
await openOverview();
await tile('subscribers').getByRole('alert').waitFor();
assert.match(await tile('subscribers').innerText(), /Die Zahlen konnten nicht geladen werden/);
// The numbers of the page itself stay; only the charts say they failed.
assert.equal((await p.getByTestId('tiles').getByTestId('zahl-angemeldet').innerText()).trim(), de(subscribed));
samePlace(await place(), 'the tiles change their size on an error');
await assertFits('error');
await images('error', 'Hier prüfen: Nur die Diagramme melden den Fehler in einfachen Worten, mit „Erneut versuchen“. Die Zahlen darüber und die Seite bleiben benutzbar.');
await p.unroute(SERIES);
await tile('subscribers').getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByTestId('chart-open-subscribers').waitFor();
assert.equal(await p.getByRole('alert').filter({ hasText: 'Die Zahlen konnten nicht geladen werden' }).count(), 0, 'the error is gone after the retry');

// ---------------------------------------------------------------- Phone: charts below each other, nothing scrolls sideways
await p.setViewportSize(PHONE);
await openOverview();
await p.getByTestId('chart-open-changes').waitFor();
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'the phone scrolls sideways');
const ys = await place();
assert.ok(ys[0][1] < ys[1][1], 'the charts stand below each other on a phone');
for (const which of ['subscribers', 'changes', 'sends']) {
  await p.getByTestId(`chart-open-${which}`).click();
  const phoneDialog = p.getByTestId('chart-dialog');
  // The sends stand once, as bars with their whole names (card 84A94CEE).
  if (which === 'sends') {
    await phoneDialog.getByTestId('send-bar').first().waitFor();
    assert.equal(await phoneDialog.getByTestId('chart-table').count(), 0, 'the phone repeats the sends as a table');
    const short = await phoneDialog.getByTestId('send-bar').evaluateAll((rows) => rows.flatMap((r) => [...r.querySelectorAll('[title]')]).filter((e) => e.scrollWidth > e.clientWidth).map((e) => e.textContent));
    assert.deepEqual(short, [], 'send names are cut off on a phone');
    // A long word in a subject stays whole. Put into the page, so the tiles measured above keep their short subjects.
    const broken = await phoneDialog.getByTestId('send-bar').locator('span[title]').evaluateAll((cells) => cells.flatMap((cell) => {
      cell.textContent = 'Frühlingsfest im April';
      const node = cell.firstChild;
      return [...node.textContent.matchAll(/\p{L}{2,}/gu)].filter((word) => {
        const range = document.createRange();
        range.setStart(node, word.index);
        range.setEnd(node, word.index + word[0].length);
        return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size > 1;
      }).map((word) => word[0]);
    }));
    assert.deepEqual(broken, [], 'words broken across lines on a phone');
    await p.keyboard.press('Escape');
    await phoneDialog.waitFor({ state: 'detached' });
    continue;
  }
  await phoneDialog.getByTestId('chart-table').waitFor();
  const cut = await phoneDialog.evaluate((d) => {
    const box = d.getBoundingClientRect();
    // Description, reading text, picture and every column head must lie inside the dialog, no wiping sideways.
    const outside = [...d.querySelectorAll('p, svg, th, table, [data-testid="chart-big"]')].filter((e) => e.getBoundingClientRect().right > box.right + 1).map((e) => e.tagName + ':' + e.textContent.slice(0, 20));
    const t = d.querySelector('table');
    return { wider: d.scrollWidth - d.clientWidth, outside, dialog: Math.round(box.width), table: t && Math.round(t.getBoundingClientRect().width), cols: t && [...t.querySelectorAll('th[scope="col"]')].map((e) => Math.round(e.getBoundingClientRect().width)) };
  });
  assert.ok(cut.wider <= 1 && !cut.outside.length, `${which}: the large view is cut off on a phone: ${JSON.stringify(cut)}`);
  // A long word in a subject stays whole. Put into the page, so the tiles measured above keep their short subjects.
  const broken = await phoneDialog.getByTestId('chart-table').locator('tbody th').evaluateAll((cells) => cells.flatMap((cell) => {
    const node = [...cell.childNodes].find((n) => n.nodeType === 3 && n.textContent.trim());
    return node ? [...node.textContent.matchAll(/\p{L}{2,}/gu)].filter((word) => {
      const range = document.createRange();
      range.setStart(node, word.index);
      range.setEnd(node, word.index + word[0].length);
      return new Set([...range.getClientRects()].map((r) => Math.round(r.top))).size > 1;
    }).map((word) => word[0]) : [];
  }));
  assert.deepEqual(broken, [], `${which}: words broken across lines on a phone`);
  // Every date in the table stays on one line (it used to break into three on a phone).
  const dateHeights = await phoneDialog.getByTestId('chart-table').locator('tbody tr').evaluateAll((rows) => rows.map((r) => { const t = document.createRange(); t.selectNodeContents(r.children[0]); return Math.round(t.getBoundingClientRect().height); }));
  assert.ok(dateHeights.length > 0 && Math.max(...dateHeights) <= 24, `${which}: a date breaks into several lines on a phone: ${dateHeights}`);
  await p.keyboard.press('Escape');
  await phoneDialog.waitFor({ state: 'detached' });
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Touch: the card of the last send, down to 320 px
{
  const touch = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: PHONE, isMobile: true, hasTouch: true, storageState: await ctx.storageState() });
  const page = await touch.newPage();
  const findings = [];
  for (const width of [320, 360, 390, 768]) {
    await page.setViewportSize({ width, height: 844 });
    await openOverview(page);
    const compare = page.getByTestId('chart-open-sends');
    await compare.waitFor();
    const m = await page.getByTestId('last-send').evaluate((section) => {
      const card = section.getBoundingClientRect();
      const box = (e) => e.getBoundingClientRect();
      // The text itself: a taller button starts at the same height and still shows its text lower.
      const text = (e) => { const r = document.createRange(); r.selectNodeContents(e); return r.getBoundingClientRect(); };
      const [report, sends] = [...section.querySelectorAll('.quiet-link')].map(text);
      return {
        page: document.documentElement.scrollWidth - window.innerWidth,
        outside: [...section.querySelectorAll('*')].filter((e) => box(e).right > card.right - 8).map((e) => e.textContent.trim().slice(0, 30)),
        // Next to each other or below each other, but never a few pixels apart.
        offset: Math.abs(report.top - sends.top) > report.height ? 0 : Math.abs(report.top - sends.top),
        figureRows: new Set([...section.querySelectorAll('dd')].map((e) => Math.round(box(e).top))).size,
        brokenFigures: [...section.querySelectorAll('dd')].filter((e) => e.offsetHeight > 40).map((e) => e.textContent),
      };
    });
    if (m.page > 0) findings.push(`${width} px: the page is ${m.page} px too wide`);
    if (m.outside.length) findings.push(`${width} px: outside of the card: ${m.outside.join(' | ')}`);
    if (m.offset > 1) findings.push(`${width} px: the two links are ${m.offset} px apart in height`);
    // At 320 px a wide substitute font may move the third figure as a whole into a second row; nothing may leave the card.
    if (width >= 360 && m.figureRows !== 1) findings.push(`${width} px: the three figures stand in ${m.figureRows} rows`);
    if (m.brokenFigures.length) findings.push(`${width} px: broken figures: ${m.brokenFigures.join(' | ')}`);
    // The finger still finds a target of 44 px, although the line of text is lower.
    const target = await compare.evaluate((e) => {
      const r = e.getBoundingClientRect();
      e.scrollIntoView({ block: 'center' });
      const c = e.getBoundingClientRect();
      const hit = (y) => e.contains(document.elementFromPoint(c.left + r.width / 2, y));
      return hit(c.top + c.height / 2 - 21) && hit(c.top + c.height / 2 + 21);
    });
    if (!target) findings.push(`${width} px: the touch target of the comparison is lower than 44 px`);
    if (IMAGES && [320, 390].includes(width)) {
      for (const mode of ['light', 'dark']) {
        await setScreenshotColorScheme(page, mode);
        await foto(page, `${IMAGES}/touch-${width}-${mode}.png`, { voll: true, handy: true, caption: 'Hier prüfen: In „Letzter Versand“ stehen die Links gerade und alles bleibt in der Karte.' });
      }
      await page.emulateMedia({ colorScheme: 'light' });
    }
  }
  await touch.close();
  assert.deepEqual(findings, [], 'the card of the last send on touch devices');
}

assert.deepEqual(misfits, [], 'the overview does not fit the screen');
assert.deepEqual(errors, [], `console errors: ${errors.join(' | ')}`);
await browser.close();
console.log('Overview E2E green.');
