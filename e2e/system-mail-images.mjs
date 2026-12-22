// Images of the four system mails and four reader pages (card 055890AC): phone and desktop, light and dark.
// Run through scripts/system-mail-images.sh (sets BASE, MAILPIT_API, ADMIN_LINK, OUT, VARIANT). Only example.test.
// VARIANT: filled (contact details and a wide logo), tall (tall logo), long (very long wordmark), empty (nothing set).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, ADMIN_LINK, OUT, VARIANT = 'filled' } = process.env;
assert.ok(BASE && API && ADMIN_LINK && OUT, 'environment incomplete');
mkdirSync(OUT, { recursive: true });
const VIEWS = [['desktop', { width: 1280, height: 800 }], ['phone', { width: 390, height: 844 }]];
const SCHEMES = ['light', 'dark'];
const browser = await chromium.launch();
const context = (extra = {}) => browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', ...extra });

const admin = await context();
const page = await admin.newPage();
await passkeyEinrichten(page, ADMIN_LINK);
const { post } = await verwaltungsApi(admin, BASE);
const filled = VARIANT !== 'empty';
await post('einstellungen', {
  impressum_url: filled ? 'https://praxis.example.test/impressum' : '',
  datenschutz_url: filled ? 'https://praxis.example.test/datenschutz' : '',
  contact_name: filled ? 'Beispielpraxis am Markt' : '',
  contact_street: filled ? 'Musterstraße 12' : '',
  contact_city: filled ? '12345 Musterstadt' : '',
  contact_phone: filled ? '+49 30 1234567' : '',
  contact_email: filled ? 'kontakt@praxis.example.test' : '',
  contact_website: filled ? 'https://praxis.example.test' : '',
});

/** A drawn sample logo as PNG (base64), transparent background. */
async function logo(width, height, text) {
  const p = await admin.newPage();
  await p.setViewportSize({ width, height });
  await p.setContent(`<body style="margin:0"><div style="width:${width}px;height:${height}px;display:flex;align-items:center;justify-content:center;gap:${height / 8}px;background:#0054a3;color:#fff;font:bold ${Math.min(height, width) * 0.34}px Arial;flex-wrap:wrap;text-align:center;white-space:nowrap"><span style="border:${Math.max(2, height / 24)}px solid #fff;border-radius:50%;width:${height * 0.34}px;height:${height * 0.34}px"></span>${text}</div></body>`);
  const data = (await p.screenshot()).toString('base64');
  await p.close();
  return data;
}
const SHAPES = { filled: [320, 128, 'Beispiel'], empty: [320, 128, 'Beispiel'], tall: [200, 300, 'Praxis'], long: [900, 128, 'Beispielpraxis am Markt'] };
if (process.env.WITH_LOGO === '1' && SHAPES[VARIANT]) {
  const [w, h, text] = SHAPES[VARIANT];
  const medium = await post('media', { filename: `logo-${VARIANT}.png`, data: await logo(w, h, text), alt_text: 'Logo Beispielpraxis' });
  await post('einstellungen', { logo_media_id: String(medium.medium?.id ?? medium.id) });
}

const messages = async () => (await (await fetch(`${API}/api/v1/messages?limit=50`)).json()).messages ?? [];
const seen = new Set();
async function nextMail(address) {
  for (let i = 0; i < 300; i++) {
    const m = (await messages()).find((x) => !seen.has(x.ID) && x.To?.[0]?.Address === address);
    if (m) {
      seen.add(m.ID);
      return (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
    }
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`no mail for ${address}`);
}
const linkIn = (mail, path) => mail.Text.match(new RegExp(`${BASE}[^\\s)>\\]]*${path}\\?token=[A-Za-z0-9_\\-]+`))[0];
const publicPost = async (path, data) => {
  const r = await fetch(`${BASE}${path}`, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(data) });
  assert.ok(r.ok, `${path}: ${r.status} ${await r.text()}`);
};

const esc = (s) => s.replace(/[&<>]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;' })[c]);
/** The received mail as a mail program shows it: HTML part (embedded images as data) or the plain text. */
async function mailDocument(mail) {
  if (mail.HTML) {
    let html = mail.HTML;
    for (const part of mail.Inline ?? []) {
      const bytes = await (await fetch(`${API}/api/v1/message/${mail.ID}/part/${part.PartID}`)).arrayBuffer();
      html = html.replaceAll(`cid:${part.ContentID}`, `data:${part.ContentType};base64,${Buffer.from(bytes).toString('base64')}`);
    }
    return html;
  }
  return `<!doctype html><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><body style="margin:0;padding:16px;font:15px/1.5 -apple-system,Arial,sans-serif;white-space:pre-wrap;overflow-wrap:anywhere">${esc(mail.Text)}</body>`;
}

async function shootMail(name, mail) {
  const html = await mailDocument(mail);
  for (const [device, viewport] of VIEWS) {
    for (const colorScheme of SCHEMES) {
      const ctx = await context({ viewport, colorScheme });
      const p = await ctx.newPage();
      await p.setContent(html, { waitUntil: 'load' });
      await p.screenshot({ path: `${OUT}/mail-${name}-${device}-${colorScheme}.png`, fullPage: true });
      await ctx.close();
    }
  }
}
async function shootPage(name, p) {
  for (const [device, viewport] of VIEWS) {
    for (const colorScheme of SCHEMES) {
      await p.setViewportSize(viewport);
      await p.emulateMedia({ colorScheme });
      await p.waitForTimeout(150);
      const wide = await p.evaluate(() => document.documentElement.scrollWidth > window.innerWidth);
      assert.ok(!wide, `page ${name} overflows on ${device}`);
      await p.screenshot({ path: `${OUT}/page-${name}-${device}-${colorScheme}.png`, fullPage: true });
    }
  }
}

const reader = await (await context({ viewport: VIEWS[0][1] })).newPage();
const address = 'leserin@example.test';
await reader.goto(`${BASE}/anmelden`);
await reader.getByRole('textbox', { name: /E-Mail/ }).fill(address);
await reader.getByRole('checkbox').click();
await reader.getByRole('button', { name: 'Anmelden' }).click();
await reader.locator('.reader-page').waitFor();
await shootPage('pending', reader);

const confirm = await nextMail(address);
await shootMail('confirm', confirm);
await reader.goto(linkIn(confirm, '/bestaetigen'));
await reader.getByRole('button', { name: /bestätigen/i }).click();
await reader.locator('.reader-page').waitFor();
await shootPage('confirmed', reader);

const welcome = await nextMail(address);
await shootMail('welcome', welcome);
// This mail only goes out for a tag form; the test mail of the administration is the same frame and text.
const { mails } = await (await admin.request.get(`${BASE}/verwaltung/api/signup-mails`)).json();
await post(`signup-mails/${mails.find((m) => m.kind === 'already_subscribed').key}/test`);
await shootMail('already-subscribed', await nextMail('chef@example.test'));
await publicPost('/api/abmeldelink', { email: address, website: '', kunde: '' });
const unsubscribe = await nextMail(address);
await shootMail('unsubscribe-link', unsubscribe);
await reader.goto(linkIn(unsubscribe, '/abmelden'));
await reader.getByRole('button', { name: /abmelden/i }).first().click();
await reader.locator('.reader-page').waitFor();
await shootPage('unsubscribed', reader);
await reader.goto(`${BASE}/bestaetigen?token=abgelaufen`);
await reader.locator('.reader-page').waitFor();
await shootPage('link-expired', reader);

if (VARIANT === 'filled') {
  // A mail with its own HTML and its own dark design keeps both and gets the fixed footer below.
  const welcomeKey = mails.find((x) => x.kind === 'welcome').key;
  await post(`signup-mails/${welcomeKey}`, {
    subject: 'Willkommen (eigenes HTML)',
    text: 'Willkommen!',
    text_manual: true,
    blocks: null,
    html: '<!DOCTYPE html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width, initial-scale=1"><meta name="color-scheme" content="light dark"><style>@media (prefers-color-scheme: dark){body{background:#12171c!important}.card{background:#1d242b!important;color:#e9ecf0!important}}</style></head><body style="margin:0;padding:24px 12px;background:#e8eef5"><div class="card" style="max-width:600px;margin:0 auto;padding:32px;background:#ffffff;color:#1d2329;font:16px/1.6 Arial,sans-serif"><h1 style="margin:0 0 16px">Eigene Gestaltung</h1><p style="margin:0">Dieses HTML stammt von der Person selbst; das Programm setzt nur den Fuß darunter.</p></div></body></html>',
  });
  await post(`signup-mails/${welcomeKey}/test`);
  await shootMail('own-html', await nextMail('chef@example.test'));
}
await browser.close();
console.log(`images for ${VARIANT} in ${OUT}`);
