// Browser E2E: scheduled send (card 5DF8E4E1). A person plans in the administration, changes the time, cancels,
// plans again, and the newsletter then goes out by itself (real clock, real program, Mailpit).
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER, DB_NAME).
// With SCHEDULE_IMAGES=<dir> it also writes the pictures, light and dark, computer and phone, with a caption.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { plainVersion, foto, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi, warte } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', SCHEDULE_IMAGES: IMAGES } = process.env;
assert.ok(BASE && API && VERWALTER_LINK, 'BASE, MAILPIT_API or VERWALTER_LINK missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const { mail, bekannte } = postfach(API);
const EDITOR = 'redaktion@example.test';
const READERS = ['anna@example.test', 'ben@example.test', 'clara@example.test'];
const SUBJECT = 'Öffnungszeiten zwischen den Jahren';
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };

// The native date and time fields follow the browser's own language, not the context locale.
assert.ok(DB_CONTAINER && DB_NAME, 'DB_CONTAINER or DB_NAME missing');
const browser = await chromium.launch({ args: ['--lang=de-DE'], env: { ...process.env, LANG: 'de_DE.UTF-8', LANGUAGE: 'de' } });
mailJa(browser);
const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const p = await context.newPage();
const errors = [];
p.on('pageerror', (e) => errors.push(String(e)));
await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();

const api = await verwaltungsApi(context, BASE);
for (const email of READERS) await api.post('recipients', { email });
// Added recipients are pending until they confirm through the link in their mail.
for (const email of READERS) {
  const token = (await mail(email, 'Bitte bestätigen')).match(/\/confirm\?token=([A-Za-z0-9_-]+)/)?.[1];
  assert.ok(token, `no confirmation link for ${email}`);
  const answer = await context.request.post(`${BASE}/api/confirm`, { data: { token } });
  assert.ok(answer.ok(), `confirm ${email}: ${answer.status()}`);
}
async function image(name, check, { full = false, devices = ['rechner', 'handy'], target } = {}) {
  if (!IMAGES) return;
  for (const device of devices) {
    await p.setViewportSize(device === 'handy' ? PHONE : DESKTOP);
    for (const [scheme, word] of [['light', 'hell'], ['dark', 'dunkel']]) {
      await setScreenshotColorScheme(p, scheme);
      if (target) await target().evaluate((e) => e.scrollIntoView({ block: 'center' }));
      await p.waitForTimeout(600);
      const where = device === 'handy' ? 'Handy' : 'Rechner';
      await foto(p, `${IMAGES}/${name}-${device}-${word}.png`, { voll: full, handy: device === 'handy', caption: `${where}, ${word}. Hier prüfen: ${check}` });
    }
  }
  await setScreenshotColorScheme(p, 'light');
  await p.setViewportSize(DESKTOP);
}

const releaseBar = p.getByRole('region', { name: 'Test und Senden' });
const later = p.getByRole('radio', { name: 'Zur Wunschzeit' });
const day = p.getByLabel('Tag', { exact: true });
const time = p.getByLabel('Uhrzeit', { exact: true });
const planned = p.getByTestId('planned-send');
const germanParts = (date) => new Intl.DateTimeFormat('sv-SE', { dateStyle: 'short', timeStyle: 'short', timeZone: 'Europe/Berlin' }).format(date).split(' ');

async function testAndCode() {
  const before = await bekannte(EDITOR, SUBJECT);
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  const code = (await mail(EDITOR, SUBJECT, before)).match(/\b(\d{6})\b/)[1];
  await p.getByLabel('Code aus der Test-Mail').fill(code);
}

await p.goto(`${BASE}/admin/drafts/new`);
await p.getByRole('textbox', { name: 'Betreff' }).fill(SUBJECT);
await (await plainVersion(p)).fill('Guten Tag,\n\nzwischen den Jahren sind wir vormittags für Sie da.\n\nIhre Beispielpraxis');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const id = p.url().match(/drafts\/(\d+)$/)[1];
await testAndCode();

// "Now" is preselected; a time in the past locks the button.
await image('freigeben-jetzt', '„Wann versenden?“ mit „Jetzt“ vorausgewählt, unter dem Code.', { target: () => releaseBar });
assert.equal(await p.getByRole('radio', { name: 'Sofort', exact: true }).isChecked(), true);
await later.check();
await day.fill(germanParts(new Date(Date.now() - 86_400_000))[0]);
await releaseBar.getByText('Diese Zeit ist schon vorbei').waitFor();
assert.equal(await releaseBar.getByRole('button', { name: 'Für später planen' }).isDisabled(), true);
await image('zeit-vorbei', 'Eine vergangene Zeit sperrt den Knopf und sagt warum.', { target: () => releaseBar });
// A time the change to summer time skips: the message says why (card CC2CC8EC). The last Sunday of March ahead.
const lastSundayOfMarch = (year) => {
  const d = new Date(Date.UTC(year, 2, 31));
  d.setUTCDate(31 - d.getUTCDay());
  return d.toISOString().slice(0, 10);
};
const year = new Date().getUTCFullYear();
const skipped = lastSundayOfMarch(year) > germanParts(new Date())[0] ? lastSundayOfMarch(year) : lastSundayOfMarch(year + 1);
const [y, m, dd] = skipped.split('-');
await day.fill(skipped);
await time.fill('02:30');
await releaseBar.getByRole('button', { name: /planen$/ }).click();
const explanation = p.getByText(`Diese Uhrzeit gibt es nicht: Am ${dd}.${m}.${y} springt die Uhr von 2 auf 3 Uhr. Bitte eine andere Uhrzeit wählen.`);
await explanation.waitFor({ timeout: 10_000 });
await image('uhrzeit-gibt-es-nicht', 'Nachts zur Zeitumstellung: Die Meldung sagt, dass die Uhr von 2 auf 3 springt.', { target: () => explanation });
const [nextDay] = germanParts(new Date(Date.now() + 5 * 86_400_000));
await day.fill(nextDay);
await time.fill('08:00');
// At 1280×800 the whole choice and its button are usable without scrolling the page.
await p.setViewportSize({ width: 1280, height: 800 });
for (const [what, part] of [['question', releaseBar.getByText('Wann senden?')], ['now', releaseBar.getByRole('radio', { name: 'Sofort', exact: true })], ['day', day], ['time', time], ['button', releaseBar.getByRole('button', { name: /planen$/ })]]) {
  assert.ok(await part.evaluate((el) => {
    const r = el.getBoundingClientRect();
    return r.bottom <= window.innerHeight && el.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2));
  }), `${what} is not on screen at 1280×800`);
}
await image('freigeben', 'Beim Freigeben „Jetzt“ oder „Am … um … Uhr“ wählen.', { target: () => releaseBar.getByRole('button', { name: /planen$/ }) });
await releaseBar.getByRole('button', { name: /^Für .*08:00 Uhr planen$/ }).click();

await p.waitForURL(new RegExp(`/admin/campaigns/${id}$`));
await p.getByText(/^Geplant\. Der Newsletter geht am .* um 08:00 Uhr an 3 Empfänger\.$/).waitFor();
await planned.getByText('Noch ist nichts gesendet.').waitFor();
await assertStatus(p, p.getByTestId('zustand'), 'warning', 'geplant');
await image('geplant', 'Seite des Versands: Wann er rausgeht; Zeit ändern oder abbrechen.');

await p.goto(`${BASE}/admin/campaigns`);
await assertStatus(p, p.getByTestId('zustand'), 'warning', /^geplant für /);
await statusPictures(p, 'versandliste-geplant', 'Versände: Die Uhr markiert den geplanten Versand, daneben steht der Termin.');
await image('liste', 'Liste „Versände“: Marke „geplant für …“.');
await p.goto(`${BASE}/admin/`);
const nextSend = p.getByTestId('next-send');
await nextSend.getByText(/^geplant für /).waitFor();
assert.match(await nextSend.innerText(), /^Nächster Versand:/);
// On a phone the subject stands on its own line: no line starts with a lonely separator.
await p.setViewportSize(PHONE);
assert.doesNotMatch(await nextSend.innerText(), /·/, 'hanging separator on the phone');
await p.setViewportSize(DESKTOP);
assert.equal(await p.locator('#last-send-title').filter({ hasText: 'geplant' }).count(), 0, 'a planned send is called the last one');
await image('uebersicht', 'Übersicht: Der geplante Versand steht als „Nächster Versand“.', { target: () => nextSend });
await p.goto(`${BASE}/admin/campaigns/${id}`);

await planned.getByRole('button', { name: 'Zeit ändern' }).click();
const dialog = p.getByRole('dialog');
assert.equal(await dialog.getByLabel('Uhrzeit').inputValue(), '08:00');
await dialog.getByRole('radio', { name: 'Sofort' }).check();
await dialog.getByRole('button', { name: 'Jetzt an 3 Personen senden' }).waitFor();
await image('jetzt-versenden', 'Der Dialog sagt vorher, dass sofort an alle verschickt wird.');
await dialog.getByRole('radio', { name: 'Zur Wunschzeit' }).check();
await dialog.getByLabel('Uhrzeit').fill('10:30');
await image('zeit-aendern', 'Zeit ändern braucht keinen neuen Code.');
await dialog.getByRole('button', { name: 'Zeit speichern' }).click();
await p.getByText(/^Zeit geändert\. .* um 10:30 Uhr raus\.$/).waitFor();

await planned.getByRole('button', { name: 'Planung abbrechen' }).click();
await image('abbrechen', 'Rückfrage vor dem Abbrechen.');
await dialog.getByRole('button', { name: 'Planung abbrechen' }).click();
await p.waitForURL(new RegExp(`/admin/drafts/${id}$`));
await p.getByText('Planung abgebrochen. Nichts wurde gesendet.').waitFor();
await image('abgebrochen', 'Wieder ein Entwurf, nichts verschickt.');

// One mail per minute from here on, so that the send can be seen while it is still going out.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', 'UPDATE mailserver SET pro_minute = 1']);

// Planned for the next full minute: it goes out by itself.
await testAndCode();
await later.check();
const due = new Date(Math.ceil((Date.now() + 45_000) / 60_000) * 60_000);
const [dueDay, dueTime] = germanParts(due);
await day.fill(dueDay);
await time.fill(dueTime);
await releaseBar.getByRole('button', { name: /planen$/ }).click();
await p.waitForURL(new RegExp(`/admin/campaigns/${id}$`));
await planned.waitFor();
const received = async () => (await Promise.all(READERS.map(async (to) => (await bekannte(to, SUBJECT)).size))).reduce((a, b) => a + b, 0);
assert.equal(await received(), 0, 'sent before the time');

// Too late: the dialog is still open when sending starts.
await planned.getByRole('button', { name: 'Zeit ändern' }).click();
await dialog.getByLabel('Tag').fill(nextDay);
while (Date.now() < due.getTime() + 3000) await warte(500);
await dialog.getByRole('button', { name: 'Zeit speichern' }).click();
await p.getByText('Der Versand hat schon begonnen.').waitFor();
// One mail per minute: it is still going out, and the rest can be stopped.
await p.getByRole('button', { name: 'Anhalten' }).waitFor();
await p.getByTestId('zustand').getByText('im Versand', { exact: true }).waitFor();
await assertStatus(p, p.getByTestId('zustand'), 'warning', 'im Versand');
await image('zu-spaet', 'Wer zu spät ändert, erfährt: Mit „Anhalten“ stoppt der Rest.');

// Without a reload the page moves on: once everything is out, the message no longer names a rest or a button.
await p.getByText('Der Versand ist schon abgeschlossen.').waitFor({ timeout: 240_000 });
assert.equal(await p.getByText('Anhalten').count(), 0, 'names a button that is not there');
await image('zu-spaet-fertig', 'War schon alles verschickt, sagt die Seite nur das.');
assert.equal(await received(), READERS.length, 'every reader got exactly one mail');
assert.ok(Date.now() >= due.getTime(), 'finished before the time');
// A fresh page: without the message from the late attempt above.
await p.reload();
await p.getByText('fertig').first().waitFor();
await assertStatus(p, p.getByTestId('zustand'), 'success', /^fertig gesendet am /);
await statusPictures(p, 'versandbericht-fertig', 'Versandbericht: Der Haken steht für den fertig verschickten Newsletter.');
await image('verschickt', `Von selbst verschickt um ${dueTime} Uhr, ohne weiteren Klick.`);

assert.deepEqual(errors, []);
await browser.close();
console.log('Scheduled send in the browser: ok.');
