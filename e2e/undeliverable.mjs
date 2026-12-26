// Browser E2E: a returned confirmation mail on the address page (card 82918C5C). Started by the Rust test
// `bn_returned_confirmation_mail_marks_the_address`, which has sent the mails and put the bounces into the mailbox.
// With UNDELIVERABLE_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Only example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, SESSION, GONE_ID, DOMAIN_ID, CHANGED_ID, UNDELIVERABLE_IMAGES: IMAGES, CHROMIUM } = process.env;
assert.ok(BASE && SESSION && GONE_ID && DOMAIN_ID && CHANGED_ID, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch(CHROMIUM ? { executablePath: CHROMIUM } : {});
const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: { width: 1280, height: 800 } });
await context.addCookies([{ name: 'nl_verwaltung', value: SESSION, url: BASE }]);
const p = await context.newPage();
const errors = [];
p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && errors.push(m.text()));
p.on('pageerror', (e) => errors.push(String(e)));

const box = () => p.getByTestId('undeliverable');
const open = async (id) => {
  await p.goto(`${BASE}/admin/recipients/${id}`);
  await p.getByRole('heading', { level: 1 }).waitFor();
};

async function images(name) {
  if (!IMAGES) return;
  for (const [device, width, height] of [['desktop', 1280, 800], ['phone', 390, 844]]) {
    await p.setViewportSize({ width, height });
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, scheme);
      await foto(p, `${IMAGES}/${name}-${device}-${scheme}.png`, { handy: device === 'phone' });
    }
  }
  await p.setViewportSize({ width: 1280, height: 800 });
  await setScreenshotColorScheme(p, 'light');
}

await open(DOMAIN_ID);
await box().getByText('Diese Domain gibt es nicht.').waitFor();
await images('domain');

await open(GONE_ID);
await box().getByText('Dieses Postfach gibt es nicht.').waitFor();
await box().getByText(/Die Bestätigungs-Mail kam nicht an \(\d{2}\.\d{2}\.\d{4}/).waitFor();
assert.equal(await p.getByRole('button', { name: 'Adresse ändern' }).count(), 1, 'one way to change the address');
await images('mailbox');

await box().getByRole('button', { name: 'Adresse ändern' }).click();
await p.getByRole('dialog').getByText('wird sofort ersetzt').waitFor();
await p.keyboard.press('Escape');
await p.getByRole('dialog').waitFor({ state: 'detached' });

// Right after the first mail: the pause between two mails holds, and the page says so.
await box().getByRole('button', { name: 'Bestätigungs-Mail erneut senden' }).click();
await p.getByRole('alert').getByText('mindestens 15 Minuten').waitFor();

await open(CHANGED_ID);
await p.getByText('Dieses Postfach gibt es nicht. Die Bestätigungs-Mail kam nicht an').waitFor();
await images('new-address');

await p.goto(`${BASE}/admin/recipients?statuses=undeliverable`);
await p.getByText('unzustellbar').first().waitFor();
await images('list');

assert.deepEqual(errors, []);
await browser.close();
