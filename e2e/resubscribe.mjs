// Browser E2E: resubscribing addresses that unsubscribed, from the list (several) and from the page of one recipient
// (card 3E487ABA): with a confirmation mail (only the click subscribes) and, with the right, without one. Started by
// scripts/e2e.sh (own instance; sets BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, DB_CONTAINER, DB_NAME).
// With RESUBSCRIBE_IMAGES=<dir> it also writes the images (phone, tablet and desktop, light and dark). Addresses only under
// example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, postfach, link, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, RESUBSCRIBE_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement])
    .toString()
    .trim();
const DESKTOP = { width: 1280, height: 800 };
const TABLET = { width: 820, height: 1180 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const { mail } = postfach(API);
const errors = [];
async function page() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const p = await ctx.newPage();
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}
const p = await page();

const h1 = (s, text) => s.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = (s = p) => s.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const tick = (s, email) => s.getByRole('checkbox', { name: `${email} auswählen`, exact: true }).filter({ visible: true });
const bar = (s = p) => s.getByTestId('selection-bar');
/** The tick that the people asked for it; without it nothing goes out. */
const asked = async (send, s = p) => {
  assert.equal(await button(send, dialog(s)).isDisabled(), true, 'nothing without the tick');
  await dialog(s).getByRole('checkbox', { name: /ha(t|ben) mich gebeten, sie wieder anzumelden/ }).click();
};
const status = (email) => sql(`SELECT status FROM contacts WHERE email_norm = '${email}'`);

/** The current state per device, light and dark; also checks that nothing scrolls sideways and that the buttons of a
 *  dialog are in sight. */
async function images(name, s = p, desktop = DESKTOP) {
  for (const [device, viewport] of [['desktop', desktop], ['tablet', TABLET], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await dialog(s).count()) > 0;
    if (open) assert.ok(await dialog(s).evaluate((d) => d.scrollWidth <= d.clientWidth + 1), `${name}: dialog scrolls sideways on ${device}`);
    if (open) {
      // The dialog takes its new height in a short transition.
      await s.waitForTimeout(300);
      const hidden = await dialog(s).locator('[data-slot=dialog-footer] button').evaluateAll((all) => all.filter((b) => {
        const r = b.getBoundingClientRect();
        const box = b.closest('[role=dialog]').getBoundingClientRect();
        return r.top < box.top || r.bottom > Math.min(box.bottom, innerHeight) + 1;
      }).map((b) => b.textContent.trim()));
      assert.deepEqual(hidden, [], `${name}: buttons out of sight on ${device}`);
    }
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(s, mode);
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'phone' });
    }
  }
  await s.emulateMedia({ colorScheme: 'light' });
  await s.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(p.context(), BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
const mia = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${mia.id}/roles`, { roles: ['Adresspflege'] });

// Three unsubscribed, one subscribed, one undeliverable.
const [anna, bernd, carla, david, emma] = ['anna.berger', 'bernd.krause', 'carla.schmidt', 'david.yilmaz', 'emma.wagner'].map((n) => `${n}@example.test`);
const states = [[anna, 'unsubscribed'], [bernd, 'unsubscribed'], [carla, 'unsubscribed'], [david, 'subscribed'], [emma, 'cleaned']];
sql(`INSERT INTO contacts (email, status, source, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token, consent_text_version)
  VALUES ${states.map(([e, s], i) => `('${e}', '${s}', 'website', NOW() - INTERVAL ${i + 20} DAY, NOW() - INTERVAL ${i + 20} DAY, ${s === 'unsubscribed' ? `NOW() - INTERVAL ${i + 2} DAY` : 'NULL'}, UUID(), 'v1')`).join(', ')}`);
const standard = sql('SELECT id FROM newsletters WHERE standard = 1');
sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token)
  SELECT id, ${standard}, IF(status = 'cleaned', 'unsubscribed', status), signup_at, confirmed_at, unsubscribed_at, UUID() FROM contacts`);

// ---------------------------------------------------------------- Before: the list of unsubscribed addresses
await p.goto(`${BASE}/admin/recipients?statuses=unsubscribed`);
await h1(p, 'Empfänger');
await tick(p, anna).waitFor();
await images('list-before');

// The unsubscribe dialog names the way back that this page offers.
await p.goto(`${BASE}/admin/recipients`);
await p.getByRole('link', { name: new RegExp(`^${david.replace(/[.]/g, '\\.')}`) }).filter({ visible: true }).click();
await h1(p, david);
await button('Empfänger abmelden').click();
await dialog().getByText('Über „Wieder anmelden“ geht das später', { exact: false }).waitFor({ timeout: 10_000 });
assert.equal(await dialog().getByText('nur selbst', { exact: false }).count(), 0, 'no contradiction with the button');
await images('dialog-unsubscribe');
await button('Abbrechen', dialog()).click();
await p.goto(`${BASE}/admin/recipients?statuses=unsubscribed`);
await h1(p, 'Empfänger');
await tick(p, anna).waitFor();
for (const email of [anna, bernd, carla]) await tick(p, email).click();
await bar().getByText('3 ausgewählt', { exact: true }).waitFor();
await images('list-three-ticked');

// ---------------------------------------------------------------- Default: with a confirmation mail, and it says so
await button('Wieder anmelden', bar()).click();
await dialog().getByRole('heading', { name: 'Wieder anmelden: 3 Adressen' }).waitFor();
assert.equal(await dialog().getByRole('radio', { name: /Mit Bestätigungs-Mail/ }).isChecked(), true, 'mail is the default');
await dialog().getByText('Beim Absenden gehen 3 Mails raus. Angemeldet sind die Personen erst nach dem Klick auf den Link.').waitFor();
await dialog().getByRole('radio', { name: /Ohne Bestätigung/ }).waitFor();
assert.equal(await dialog().getByText('empfohlen', { exact: false }).count(), 0, 'no way is recommended');
await dialog().getByText('Ohne diese Bitte kann schon die Mail unerlaubte Werbung sein.', { exact: false }).waitFor();
await images('dialog-with-mail');
await asked('3 Mails senden');
await images('dialog-with-mail-ticked');
const known = await Promise.all([anna, bernd].map((e) => postfach(API).bekannte(e, 'Bitte bestätigen Sie')));
await button('3 Mails senden', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await p.getByText('3 Bestätigungs-Mails sind unterwegs.', { exact: false }).waitFor();
assert.equal(status(anna), 'unsubscribed', 'nothing changes before the click');
await images('done-with-mail');

// ---------------------------------------------------------------- The click subscribes
const text = await mail(anna, 'Bitte bestätigen Sie', known[0]);
const confirm = await page();
await confirm.goto(link(text, '/confirm'));
await confirm.locator('button[type=submit]').click();
await confirm.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
for (let i = 0; i < 50 && status(anna) !== 'subscribed'; i++) await p.waitForTimeout(100);
assert.equal(status(anna), 'subscribed', 'the click subscribes');
assert.equal(status(bernd), 'unsubscribed', 'who did not click stays unsubscribed');
assert.equal(Number(sql("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.wieder_anmelden_bestaetigung' AND details LIKE '%auf Bitte der Person%'")), 3);
// The proof does not claim the text of the form: the person never saw it again.
assert.equal(sql(`SELECT consent_text_version IS NULL FROM contacts WHERE email_norm = '${anna}'`), '1');
await p.goto(`${BASE}/admin/recipients`);
await p.getByRole('link', { name: new RegExp(`^${anna.replace(/[.]/g, '\\.')}`) }).filter({ visible: true }).click();
await h1(p, anna);
await p.getByText('Bestätigung per Mail nach Wiederanmeldung durch die Verwaltung', { exact: false }).first().waitFor();
const kept = p.getByTestId('confirmation-mail').first();
await kept.locator('summary').click();
await kept.getByText('/confirm?token=…', { exact: false }).waitFor();
assert.equal((await kept.innerText()).includes(new URL(link(text, '/confirm')).searchParams.get('token')), false, 'no secret in the kept mail');
await images('person-confirmed-again');

// ---------------------------------------------------------------- One person, without confirmation (with the right)
await p.goto(`${BASE}/admin/recipients`);
await p.getByRole('link', { name: new RegExp(`^${bernd.replace(/[.]/g, '\\.')}`) }).filter({ visible: true }).click();
await h1(p, bernd);
await p.getByText('· unbestätigt', { exact: false }).first().waitFor();
await images('person-unsubscribed');
await button('Wieder anmelden').click();
await dialog().getByRole('heading', { name: `Wieder anmelden: ${bernd}` }).waitFor();
await dialog().getByRole('radio', { name: /Ohne Bestätigung/ }).check();
await dialog().getByText('Es wird protokolliert:', { exact: false }).waitFor();
await dialog().getByText('mit Datum.', { exact: false }).waitFor();
await asked('Ohne Mail wieder anmelden');
await images('dialog-without-confirmation');
await button('Ohne Mail wieder anmelden', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await p.getByText(`${bernd} ist wieder angemeldet, ohne Mail. Das steht im Protokoll.`, { exact: true }).waitFor();
assert.equal(status(bernd), 'subscribed');
assert.equal(sql(`SELECT ohne_bestaetigung FROM contacts WHERE email_norm = '${bernd}'`), '0', 'the earlier confirmation stays the proof');
await p.getByText('Anmeldeseite', { exact: false }).first().waitFor();
assert.equal(await p.getByText('Ohne Bestätigung zugeordnet', { exact: false }).count(), 0, 'the history keeps the real origin');
assert.equal(sql(`SELECT confirmed_at IS NOT NULL AND unsubscribed_at IS NULL FROM contacts WHERE email_norm = '${bernd}'`), '1', 'the earlier confirmation stays');
assert.equal(Number(sql("SELECT COUNT(*) FROM audit_log WHERE action = 'kontakt.wieder_anmelden_ohne_bestaetigung' AND details LIKE '%ohne Bestätigung%'")), 1);
await images('person-after', p, { width: 1280, height: 1500 });

// ---------------------------------------------------------------- Nobody to resubscribe: subscribed and undeliverable are left out
await p.goto(`${BASE}/admin/recipients`);
await h1(p, 'Empfänger');
for (const email of [david, emma]) await tick(p, email).click();
await button('Wieder anmelden', bar()).click();
await dialog().getByText('Keine dieser Adressen lässt sich wieder anmelden.', { exact: false }).waitFor();
assert.equal(await button('Mails senden', dialog()).isDisabled(), true);
await images('dialog-nobody');
await button('Abbrechen', dialog()).click();

// ------------------------------------------------------------- Without the right for "ohne Bestätigung": only the mail
const m = await page();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.locator('h1').first().waitFor();
// Carla already has a mail on its way, so another person who left takes her place.
const frank = 'frank.richter@example.test';
sql(`INSERT INTO contacts (email, status, source, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token, consent_text_version)
  VALUES ('${frank}', 'unsubscribed', 'website', NOW() - INTERVAL 30 DAY, NOW() - INTERVAL 30 DAY, NOW() - INTERVAL 3 DAY, UUID(), 'v1')`);
sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token)
  SELECT id, ${standard}, status, signup_at, confirmed_at, unsubscribed_at, UUID() FROM contacts WHERE email_norm = '${frank}'`);
await m.goto(`${BASE}/admin/recipients?statuses=unsubscribed`);
await h1(m, 'Empfänger');
await tick(m, frank).click();
await button('Wieder anmelden', bar(m)).click();
await dialog(m).getByRole('heading', { name: `Wieder anmelden: ${frank}` }).waitFor();
assert.equal(await dialog(m).getByRole('radio', { name: /Ohne Bestätigung/ }).count(), 0, 'no option without the right');
await dialog(m).getByText('Beim Absenden', { exact: false }).waitFor();
await images('dialog-no-right', m);

// ---------------------------------------------------------------- A second newsletter: the same way works there
const south = (await post('customers', { name: 'Praxis Süd' })).id;
assert.ok(south, 'second newsletter created');
const gina = 'gina.sommer@example.test';
sql(`INSERT INTO contacts (mandant_id, email, status, source, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token, consent_text_version)
  VALUES (${south}, '${gina}', 'unsubscribed', 'website', NOW() - INTERVAL 40 DAY, NOW() - INTERVAL 40 DAY, NOW() - INTERVAL 5 DAY, UUID(), 'v1')`);
sql(`INSERT INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribed_at, unsubscribe_token)
  SELECT c.id, n.id, c.status, c.signup_at, c.confirmed_at, c.unsubscribed_at, UUID() FROM contacts c
  JOIN newsletters n ON n.mandant_id = c.mandant_id WHERE c.email_norm = '${gina}'`);
await p.evaluate((id) => sessionStorage.setItem('nl-kunde', String(id)), south);
await p.goto(`${BASE}/admin/recipients?statuses=unsubscribed`);
await h1(p, 'Empfänger');
await tick(p, gina).click();
assert.equal(await tick(p, anna).count(), 0, 'only the addresses of the chosen newsletter');
await button('Wieder anmelden', bar()).click();
await dialog().getByText('Beim Absenden', { exact: false }).waitFor();
await asked('1 Mail senden');
await images('second-newsletter-dialog');
const knownGina = await postfach(API).bekannte(gina, 'Bitte bestätigen Sie');
await button('1 Mail senden', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await p.getByText('Bestätigungs-Mail', { exact: false }).first().waitFor();
await images('second-newsletter-done');
const ginaConfirm = await page();
await ginaConfirm.goto(link(await mail(gina, 'Bitte bestätigen Sie', knownGina), '/confirm'));
await ginaConfirm.locator('button[type=submit]').click();
await ginaConfirm.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
for (let i = 0; i < 50 && status(gina) !== 'subscribed'; i++) await p.waitForTimeout(100);
assert.equal(status(gina), 'subscribed', 'the click subscribes in the second newsletter');

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('Browser E2E (resubscribe) green.');
