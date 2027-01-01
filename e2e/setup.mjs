import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { passkeyEinrichten } from '../scripts/browser-hilfen.mjs';

const { VERWALTER_LINK } = process.env;
assert.ok(VERWALTER_LINK, 'VERWALTER_LINK is required');
const browser = await chromium.launch();
try {
  const page = await browser.newPage({ viewport: { width: 390, height: 844 } });
  await passkeyEinrichten(page, VERWALTER_LINK);
  await page.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  const setup = page.getByRole('region', { name: 'Noch offen' });
  const primary = setup.getByRole('link', { name: 'Mailserver einrichten' });
  await primary.waitFor();
  const box = await primary.boundingBox();
  assert.ok(box.y + box.height <= 844, 'Mail server setup is outside the first screen');
  // One main action per page: writing is there, but only the mail server is orange.
  const background = (link) => link.evaluate((e) => getComputedStyle(e).backgroundColor);
  // The colour fades over a moment once the page knows that the mail server is missing.
  await page.waitForFunction(() => !document.getAnimations().some((a) => a instanceof CSSTransition && a.playState === 'running'));
  assert.notEqual(await background(page.getByRole('link', { name: 'Neuen Newsletter schreiben' })), await background(primary), 'two main buttons');
  assert.equal(await page.getByRole('region', { name: 'Noch offen' }).count(), 1);
  await primary.click();
  await page.getByRole('heading', { name: 'Mailserver', exact: true }).waitFor();
  await page.getByRole('button', { name: 'Ersten Mailserver anlegen' }).click();
  await page.getByRole('dialog', { name: 'Mailserver anlegen' }).waitFor();
} finally {
  await browser.close();
}
