// Browser E2E: sending a finished newsletter again to those an outage kept it from (card 8F648176). Started by the Rust
// test `ru_…` in tests/e2e_teile/resend_unreached.rs; MODE names the step. With RESEND_IMAGES=<dir> it also writes the
// images (desktop, tablet and phone, light and dark, each with a caption). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, SESSION, READONLY_SESSION, MODE, CAMPAIGN, RESEND_IMAGES: IMAGES, CHROMIUM } = process.env;
assert.ok(BASE && SESSION && MODE && CAMPAIGN, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch(CHROMIUM ? { executablePath: CHROMIUM } : {});
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 } });
await context.addCookies([{ name: 'nl_verwaltung', value: SESSION, url: BASE }]);
const page = await context.newPage();
// The refusal while the server is down is a 409 the dialog shows.
page.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
page.on('pageerror', (e) => errors.push(String(e)));

const dialog = page.getByTestId('resend');
const button = page.getByRole('button', { name: 'An die 5 nicht Erreichten senden' });

async function images(name, check) {
  if (!IMAGES) return;
  for (const [device, width, height, label] of [['desktop', 1280, 800, 'Rechner'], ['tablet', 820, 1180, 'Tablet'], ['phone', 390, 844, 'Handy']]) {
    await page.setViewportSize({ width, height });
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(page, scheme);
      const caption = `Nachher, ${label}, ${scheme === 'light' ? 'hell' : 'dunkel'}. Hier prüfen: ${check}`;
      await foto(page, `${IMAGES}/${name}-${device}-${scheme}.png`, { handy: device === 'phone', behalten: true, caption });
    }
  }
  await page.setViewportSize({ width: 1280, height: 800 });
  await setScreenshotColorScheme(page, 'light');
}

await page.goto(`${BASE}/admin/campaigns/${CAMPAIGN}`);
await page.getByRole('heading', { level: 1 }).waitFor();

if (MODE === 'outage') {
  await button.waitFor();
  assert.equal(await page.getByTestId('group-not_delivered').locator('li').count(), 5);
  assert.equal(await page.getByTestId('group-unclear').locator('li').count(), 2);
  assert.equal(await page.getByTestId('group-dead').locator('li').count(), 1);
  await images('report', 'Versand nach dem Ausfall: oben der neue Knopf, darunter drei Gruppen.');
  await button.click();
  await dialog.getByRole('button', { name: 'An 5 Personen senden' }).waitFor();
  assert.equal(await dialog.getByRole('checkbox').isChecked(), false, 'unclear ones are left out at first');
  await images('dialog', 'Rückfrage vor dem Senden: Unklare sind zunächst nicht dabei.');
  await dialog.getByRole('checkbox').click();
  await dialog.getByRole('button', { name: 'An 7 Personen senden' }).waitFor();
  await dialog.getByText('bekommen sie dann ein zweites Mal').waitFor();
  await images('dialog-unclear', 'Mit Haken: die Unklaren sind dabei und es steht eine Warnung da.');
  // Closing and opening again forgets the tick.
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();
  await button.click();
  assert.equal(await dialog.getByRole('checkbox').isChecked(), false);
  await dialog.getByRole('button', { name: 'Abbrechen' }).click();
  // "Einfach": the same button, no list of addresses.
  await page.getByRole('button', { name: 'Einfach', exact: true }).click();
  await page.getByTestId('simple-report').getByRole('button', { name: 'An die 5 nicht Erreichten senden' }).waitFor();
  await page.getByText('Bei 6 Adressen kam er nicht an, bei 2 ist das unklar.').waitFor({ timeout: 5000 });
  assert.equal(await page.getByTestId('group-unclear').count(), 0);
  await images('simple', 'Ansicht „Einfach“: derselbe Knopf, ohne Adressliste.');
  await page.getByRole('button', { name: 'Ausführlich', exact: true }).click();
  await page.getByTestId('group-unclear').waitFor();
  // Without the right to release: a sentence instead of the button.
  await context.clearCookies();
  await context.addCookies([{ name: 'nl_verwaltung', value: READONLY_SESSION, url: BASE }]);
  await page.reload();
  await page.getByText('darf eine Person mit dem Recht „Versand freigeben“').waitFor();
  assert.equal(await page.getByRole('button', { name: 'An die 5 nicht Erreichten senden' }).count(), 0);
  await images('no-right', 'Ohne Freigabe-Recht: statt des Knopfs steht, wer senden darf.');
} else if (MODE === 'down') {
  await button.click();
  await dialog.getByRole('button', { name: 'An 5 Personen senden' }).click();
  await dialog.getByText('Es wurde nichts gesendet.').waitFor();
  await images('still-down', 'Mailserver noch gestört: Meldung im Fenster, nichts wird gesendet.');
} else if (MODE === 'send') {
  await button.click();
  await dialog.getByRole('button', { name: 'An 5 Personen senden' }).click();
  await page.getByText('Wird noch einmal an 5 Personen gesendet.').waitFor();
} else if (MODE === 'after') {
  const again = page.getByRole('button', { name: 'Unklare prüfen' });
  await again.waitFor();
  await page.getByText('9 von 12 zugestellt').waitFor();
  await images('after', '9 von 12 zugestellt; übrig sind nur die 2 Unklaren und die Adresse, die nicht funktioniert.');
  await again.click();
  await dialog.getByRole('button', { name: 'Senden', exact: true }).waitFor();
  assert.equal(await dialog.getByRole('button', { name: 'Senden', exact: true }).isDisabled(), true);
  await dialog.getByText('Die 2 unklaren Adressen mitschicken', { exact: true }).waitFor({ timeout: 5000 });
  await images('only-unclear', 'Nur Unklare übrig: Senden geht erst mit Haken.');
} else throw new Error(`unknown MODE ${MODE}`);

assert.deepEqual(errors, []);
await browser.close();
console.log(`Resend ${MODE} green.`);
