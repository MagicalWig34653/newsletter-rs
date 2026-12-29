// Browser E2E: a confirmation mail that did not arrive, in the administration (card 82918C5C). Started by the Rust
// tests `bn_…` in tests/e2e_teile/bounces.rs, which send the mails and put the bounces into the mailbox; MODE names
// the state they have prepared. With UNDELIVERABLE_IMAGES=<dir> it also writes the images (phone, tablet and desktop,
// light and dark, each with a caption). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, SESSION, MODE = 'returned', READONLY_SESSION, UNDELIVERABLE_IMAGES: IMAGES, CHROMIUM } = process.env;
assert.ok(BASE && SESSION, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch(CHROMIUM ? { executablePath: CHROMIUM } : {});
const errors = [];
const SIZES = [['desktop', 1280, 800, 'Rechner'], ['tablet', 820, 1180, 'Tablet'], ['phone', 390, 844, 'Handy']];

async function signedIn(session) {
  const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 } });
  await context.addCookies([{ name: 'nl_verwaltung', value: session, url: BASE }]);
  const page = await context.newPage();
  page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
  page.on('pageerror', (e) => errors.push(String(e)));
  return page;
}
const p = await signedIn(SESSION);

const box = (page = p) => page.getByTestId('undeliverable');
const open = async (id, page = p) => {
  await page.goto(`${BASE}/admin/recipients/${id}`);
  await page.getByRole('heading', { level: 1 }).waitFor();
};

async function images(name, check, page = p) {
  if (!IMAGES) return;
  for (const [device, width, height, label] of SIZES) {
    await page.setViewportSize({ width, height });
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(page, scheme);
      const caption = `${label}, ${scheme === 'light' ? 'hell' : 'dunkel'}. Hier prüfen: ${check}`;
      await foto(page, `${IMAGES}/${name}-${device}-${scheme}.png`, { handy: device === 'phone', behalten: true, caption });
    }
  }
  await page.setViewportSize({ width: 1280, height: 800 });
  await setScreenshotColorScheme(page, 'light');
}

async function returned() {
  const { GONE_ID, DOMAIN_ID, CHANGED_ID, LEFT_ID } = process.env;
  assert.ok(GONE_ID && DOMAIN_ID && CHANGED_ID && LEFT_ID && READONLY_SESSION, 'environment incomplete');
  await open(DOMAIN_ID);
  await box().getByText('Diese Domain gibt es nicht.').waitFor();
  await images('domain', 'Seite einer Adresse, deren Domain es nicht gibt. Ist klar, was los ist und was zu tun ist?');

  await open(GONE_ID);
  await box().getByText('Dieses Postfach gibt es nicht.').waitFor();
  await box().getByText(/Die Bestätigungs-Mail kam nicht an \(\d{2}\.\d{2}\.\d{4}/).waitFor();
  await box().getByText('Bitte prüfen Sie die Schreibweise').waitFor();
  assert.equal(await p.getByRole('button', { name: 'Adresse ändern' }).count(), 1, 'one way to change the address');
  assert.equal(await resendButtons().count(), 1, 'one way to send the mail again');
  await images('mailbox', 'Seite einer Adresse, deren Postfach es nicht gibt. Ist klar, was los ist und was zu tun ist?');

  await box().getByRole('button', { name: 'Adresse ändern' }).click();
  await p.getByRole('dialog').getByText('wird sofort ersetzt').waitFor();
  await p.keyboard.press('Escape');
  await p.getByRole('dialog').waitFor({ state: 'detached' });

  // Right after the first mail: the pause between two mails holds, and the page says so.
  await box().getByRole('button', { name: 'Bestätigungs-Mail erneut senden' }).click();
  await p.getByRole('alert').getByText('mindestens 15 Minuten').waitFor();
  await images('pause', 'Meldung nach „erneut senden“ kurz nach dem letzten Versuch.');

  await open(CHANGED_ID);
  await p.getByText('Dieses Postfach gibt es nicht. Die Bestätigungs-Mail kam nicht an').waitFor();
  await images('new-address', 'Angemeldete Person, deren neue Adresse nicht ankam. Die bisherige läuft weiter.');

  await open(LEFT_ID);
  await box().getByText('Sie müssen nichts tun').waitFor();
  assert.equal(await box().getByText('Schreibweise').count(), 0, 'no advice without a way to follow it');
  assert.equal(await box().getByRole('button').count(), 0);
  assert.equal(await resendButtons().count(), 0);
  await images('unsubscribed', 'Abgemeldete Person, deren Mail zur Wiederanmeldung nicht ankam.');

  await p.goto(`${BASE}/admin/recipients?statuses=undeliverable`);
  await p.getByRole('button', { name: /^Status: unzustellbar/ }).first().waitFor();
  const gone = p.getByRole('button', { name: 'Status: unzustellbar · abgemeldet', exact: true }).first();
  await gone.locator('svg.lucide-mail-x').waitFor();
  await gone.locator('svg.lucide-circle-minus').waitFor();
  await images('list', 'Liste mit Filter „unzustellbar“; die abgemeldete Adresse ist als solche erkennbar.');

  await p.goto(`${BASE}/admin/`);
  await p.getByTestId('figures-toggle').click();
  await p.getByText('letzte Mail kam nicht an').waitFor();
  await images('overview', 'Übersicht, Kachel „Unzustellbar“.');

  const reader = await signedIn(READONLY_SESSION);
  await open(GONE_ID, reader);
  await box(reader).getByText('Dieses Postfach gibt es nicht.').waitFor();
  assert.equal(await box(reader).getByRole('button').count(), 0, 'no actions without the right');
  await images('read-only', 'Dieselbe Seite für jemanden, der nur ansehen darf: Grund ja, keine Knöpfe.', reader);
}

/** Every mail from the administration is asked for first („Jetzt geht eine E-Mail an … raus“). */
async function confirmMail() {
  const question = p.getByRole('dialog').filter({ hasText: 'Jetzt geht eine E-Mail' });
  await question.getByRole('button', { name: /senden/ }).click();
  await question.waitFor({ state: 'detached' });
}

/** After the pause: sending again works and says so. */
async function resent() {
  await open(process.env.GONE_ID);
  await box().getByRole('button', { name: 'Bestätigungs-Mail erneut senden' }).click();
  await confirmMail();
  await p.getByRole('status').getByText('ist noch einmal raus').waitFor();
  await box().waitFor({ state: 'detached' });
  await images('resent', 'Meldung nach erfolgreichem „erneut senden“; der Hinweis „unzustellbar“ ist weg.');
}

/** The mail server refuses the address at once. */
async function refused() {
  const address = 'unbekannt-neu@example.test';
  await p.goto(`${BASE}/admin/recipients`);
  await p.getByRole('button', { name: 'Empfänger hinzufügen' }).first().click();
  await p.getByRole('dialog').getByRole('textbox').fill(address);
  await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
  await confirmMail();
  await p.getByText('ist eingetragen, aber unzustellbar: Dieses Postfach gibt es nicht').waitFor();
  await images('refused-add', 'Meldung beim Hinzufügen einer Adresse, die der Mailserver sofort ablehnt.');

  await open(process.env.GONE_ID);
  await box().getByRole('button', { name: 'Bestätigungs-Mail erneut senden' }).click();
  await confirmMail();
  await p.getByRole('alert').getByText('wieder sofort abgelehnt').waitFor();
  await images('refused-again', 'Meldung, wenn auch der neue Versuch sofort abgelehnt wird.');
}

/** The mail server refuses for a reason of its own: a failed send, said as such. */
async function general() {
  await open(process.env.READER_ID);
  await p.getByRole('button', { name: 'Adresse ändern' }).click();
  await p.getByRole('dialog').getByRole('textbox').fill('relayed-neu@example.test');
  await p.getByRole('dialog').locator('button[type="submit"]').click();
  await confirmMail();
  await p.getByRole('alert').getByText('ließ sich nicht verschicken').waitFor();
  assert.equal(await box().count(), 0);
  await images('general-refusal', 'Der eigene Mailserver lehnt ab: Die Meldung sagt das, die Adresse gilt nicht als unzustellbar.');
}

const RESEND = 'Bestätigungs-Mail erneut senden';
const resendButtons = () => p.getByRole('button', { name: RESEND });

/** An address added by hand, no mail came back: exactly one button; confirmed and unsubscribed ones have none. */
async function waiting() {
  const { WAITING_ID, CONFIRMED_ID, LEFT_ID } = process.env;
  await open(WAITING_ID);
  await resendButtons().waitFor();
  assert.equal(await resendButtons().count(), 1);
  assert.equal(await box().count(), 0);
  await images('waiting', 'Unbestätigte Adresse: oben der Knopf „Bestätigungs-Mail erneut senden“.');
  await resendButtons().click();
  await p.getByRole('alert').getByText('mindestens 15 Minuten').waitFor();
  await images('waiting-pause', 'Klick kurz nach der letzten Mail: Die Meldung erklärt die Wartezeit.');
  for (const id of [CONFIRMED_ID, LEFT_ID]) {
    await open(id);
    await p.getByRole('heading', { name: 'Verlauf' }).waitFor();
    assert.equal(await resendButtons().count(), 0);
  }
}

async function waitingSent() {
  await open(process.env.WAITING_ID);
  await resendButtons().click();
  await confirmMail();
  await p.getByRole('status').getByText('ist noch einmal raus. Angemeldet ist die Adresse erst nach dem Klick').waitFor();
  assert.equal(await p.getByText('Kommt sie wieder zurück').count(), 0, 'nothing ever came back');
  await images('waiting-sent', 'Meldung nach dem Klick: Die Mail ist noch einmal raus.');
}

/** Several newsletters: one button; with two waiting ones the person chooses, else it names the only one. */
async function waitingSeveral() {
  await open(process.env.BOTH_ID);
  await resendButtons().waitFor();
  assert.equal(await resendButtons().count(), 1);
  await resendButtons().click();
  const choice = p.getByRole('dialog').filter({ hasText: 'Für welchen Newsletter?' });
  await choice.waitFor();
  await images('waiting-choice', 'Die Person wartet bei zwei Newslettern: Auswahl, für welchen die Mail rausgeht.');
  await choice.getByRole('button', { name: 'Zweiter Newsletter' }).click();
  await confirmMail();
  await p.getByRole('status').getByText('für „Zweiter Newsletter“ ist noch einmal raus').waitFor();
  await open(process.env.MIXED_ID);
  await resendButtons().click();
  await confirmMail();
  await p.getByRole('status').getByText('für „Zweiter Newsletter“ ist noch einmal raus').waitFor();
}

await { returned, resent, refused, general, waiting, 'waiting-sent': waitingSent, 'waiting-several': waitingSeveral }[MODE]();
assert.deepEqual(errors, []);
await browser.close();
