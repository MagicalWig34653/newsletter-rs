// Browser E2E: templates (card 40418E4C). Save a finished draft as a template, list with preview, rename, a new draft
// "Aus Vorlage" (same blocks, same test mail), delete, and what a person who may only read sees. Started by
// scripts/e2e.sh (own instance; sets BASE, MAILPIT_API, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK …). With
// TEMPLATE_IMAGES=<dir> it also writes the images (390 px and desktop, light and dark). Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { fromMenu, foto, setScreenshotColorScheme, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, MAILPIT_API, ADMIN_LINK, MEMBER_LINK, TEMPLATE_IMAGES: IMAGES } = process.env;
assert.ok(BASE && SMTP_ADDR && MAILPIT_API && ADMIN_LINK && MEMBER_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const s = await ctx.newPage();
  // 4xx are produced on purpose (name taken); the sandboxed preview frames are blocked from scripts by design.
  s.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_FAILED|blocked|sandboxed/i.test(m.text()) && errors.push(m.text()));
  s.on('pageerror', (e) => errors.push(String(e)));
  return s;
}
const p = await newPage();
const h1 = (s, text) => s.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = (s = p) => s.getByRole('dialog');

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name, s = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    await s.waitForTimeout(250);
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    const open = (await s.getByRole('dialog').count()) > 0;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(s, mode);
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open && device === 'desktop', handy: device === 'phone' });
    }
  }
  await s.emulateMedia({ colorScheme: 'light' });
  await s.setViewportSize(DESKTOP);
}

const mails = async () => (await (await fetch(`${MAILPIT_API}/api/v1/messages?limit=200`)).json()).messages.map((m) => m.ID);
/** The test mail that arrived since `before` (HTML without the box that holds the release code, which differs per draft). */
async function newTestMail(before) {
  for (let i = 0; i < 60; i++) {
    const now = await mails();
    const fresh = now.filter((id) => !before.includes(id));
    if (fresh.length) {
      const m = await (await fetch(`${MAILPIT_API}/api/v1/message/${fresh[0]}`)).json();
      const html = m.HTML.replace(/<div style="border:2px solid #b45309[\s\S]*?<\/div>/, '');
      return { id: fresh[0], html };
    }
    await new Promise((r) => setTimeout(r, 250));
  }
  throw new Error('no test mail arrived');
}
async function sendTest(s) {
  const before = await mails();
  await s.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await s.getByText(/Geschickt an .*\./).waitFor();
  return newTestMail(before);
}

// ---------------------------------------------------------------- Setup
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(p.context(), BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('roles', { name: 'Lesende', rights: ['versand.lesen'] });
const mia = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${mia.id}/roles`, { roles: ['Lesende'] });

const blocks = [
  { type: 'heading', text: 'Neues aus der Beispielpraxis' },
  { type: 'text', text: 'Liebe Leserinnen und Leser,\n**neu** sind die [Abendtermine](https://example.test/termine).' },
  { type: 'button', label: 'Termin buchen', url: 'https://example.test/buchen', align: 'center' },
  { type: 'note', text: 'Am 24. Dezember geschlossen.' },
];

// ---------------------------------------------------------------- Empty states
await p.goto(`${BASE}/admin/templates`);
await h1(p, 'Vorlagen');
await p.getByText('Noch keine Vorlagen.').waitFor();
await images('empty');
await p.goto(`${BASE}/admin/drafts/new`);
await h1(p, 'Neuer Newsletter');
await p.getByRole('button', { name: 'Aus Vorlage' }).click();
await dialog().getByText('Noch keine Vorlage.').waitFor();
await images('pick-empty');
await p.keyboard.press('Escape');

// ---------------------------------------------------------------- Save a draft as a template
const draft = await post('campaigns', { betreff: 'Monatsbrief', text: 'Liebe Leserinnen und Leser', blocks });
await p.goto(`${BASE}/admin/drafts/${draft.id}`);
await p.getByRole('button', { name: 'Mehr', exact: true }).click();
await p.getByRole('button', { name: 'Als Vorlage speichern' }).first().waitFor();
await images('draft');
await p.keyboard.press('Escape');
const original = await sendTest(p);
await fromMenu(p, 'Als Vorlage speichern');
await dialog().getByLabel('Name der Vorlage').waitFor();
assert.equal(await dialog().getByLabel('Name der Vorlage').inputValue(), 'Monatsbrief', 'the subject is suggested as the name');
await images('save-dialog');
await dialog().getByLabel('Name der Vorlage').fill('Monatsbrief mit Terminen');
await dialog().getByRole('button', { name: 'Vorlage speichern' }).click();
await p.getByText(/Als Vorlage „Monatsbrief mit Terminen“ gespeichert/).waitFor();
await images('saved');

// The same name twice: said in plain words, nothing saved.
await fromMenu(p, 'Als Vorlage speichern');
await dialog().getByLabel('Name der Vorlage').fill('Monatsbrief mit Terminen');
await dialog().getByRole('button', { name: 'Vorlage speichern' }).click();
await dialog().getByText(/schon eine Vorlage mit diesem Namen/).waitFor();
await images('save-name-taken');
await dialog().getByRole('button', { name: 'Abbrechen' }).click();

// ---------------------------------------------------------------- List with preview, rename
await p.goto(`${BASE}/admin/templates`);
await h1(p, 'Vorlagen');
await p.getByText('Monatsbrief mit Terminen').first().waitFor();
const frame = p.frameLocator('iframe').first();
await frame.getByText('Neues aus der Beispielpraxis').waitFor();
await images('list');
await p.getByRole('button', { name: 'Vorlage Monatsbrief mit Terminen umbenennen' }).click();
await dialog().getByRole('textbox').fill('Monatsbrief');
await images('rename-dialog');
await dialog().getByRole('button', { name: 'Umbenennen' }).click();
await dialog().waitFor({ state: 'detached' });
await p.getByText('Monatsbrief', { exact: true }).first().waitFor();

// ---------------------------------------------------------------- A new draft from the template: same mail
await p.goto(`${BASE}/admin/drafts/new`);
await h1(p, 'Neuer Newsletter');
await p.getByRole('button', { name: 'Aus Vorlage' }).click();
await dialog().getByText('Monatsbrief', { exact: true }).waitFor();
await dialog().frameLocator('iframe').first().getByText('Neues aus der Beispielpraxis').waitFor();
await images('pick');
await dialog().getByRole('button', { name: 'Neuen Entwurf aus der Vorlage Monatsbrief anlegen' }).click();
await p.getByText(/Neuer Entwurf aus der Vorlage „Monatsbrief“/).waitFor();
await p.waitForURL(/\/drafts\/\d+$/);
const newId = Number(p.url().split('/').pop());
assert.notEqual(newId, draft.id, 'a new draft, not the old one');
await p.getByTestId('mail-editor').waitFor();
// The canvas shows the button as the mail does: white label on the accent colour.
const label = await p.getByTestId('mail-canvas').getByText('Termin buchen').first().evaluate((el) => { const c = getComputedStyle(el); return { color: c.color, background: getComputedStyle(el.closest('a') ?? el).backgroundColor, html: el.outerHTML.slice(0, 200) }; });
assert.equal(label.color, 'rgb(255, 255, 255)', `button label colour in the canvas: ${JSON.stringify(label)}`);
await images('new-draft');
const fromTemplate = await sendTest(p);
assert.equal(fromTemplate.html, original.html, 'the test mail of the new draft equals the one of the original');
const detail = (await get(`campaigns/${newId}`)).versand;
assert.equal(detail.betreff, 'Monatsbrief');
assert.equal(detail.blocks.filter((b) => !['reason', 'legal'].includes(b.part)).length, blocks.length, 'the blocks arrived and stay editable');
// The test mail as Mailpit shows it.
if (IMAGES) {
  const mp = await newPage();
  await mp.goto(`${MAILPIT_API}/view/${fromTemplate.id}`);
  await mp.waitForLoadState('networkidle');
  await mp.setViewportSize({ width: 1280, height: 900 });
  await mp.screenshot({ path: `${IMAGES}/test-mail-in-mailpit.png` });
  await mp.close();
}
// The new draft can be changed without touching the template.
const templates = (await get('templates')).templates;
assert.equal(templates.length, 1);
assert.equal(templates[0].name, 'Monatsbrief');

// ---------------------------------------------------------------- Delete
await p.goto(`${BASE}/admin/templates`);
await h1(p, 'Vorlagen');
await p.getByRole('button', { name: 'Vorlage Monatsbrief löschen' }).click();
await dialog().getByRole('button', { name: 'Endgültig löschen' }).waitFor();
await images('delete-dialog');
await dialog().getByRole('button', { name: 'Abbrechen' }).click();
assert.equal((await get('templates')).templates.length, 1, 'cancel deletes nothing');

// ---------------------------------------------------------------- Who may only read: sees them, changes nothing
const m = await newPage();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await m.goto(`${BASE}/admin/templates`);
await h1(m, 'Vorlagen');
await m.getByText('Monatsbrief', { exact: true }).first().waitFor();
assert.equal(await m.getByRole('button', { name: /umbenennen|löschen/ }).count(), 0, 'no change buttons without the right');
await images('read-only', m);
await m.goto(`${BASE}/admin/drafts/new`);
await h1(m, 'Neuer Newsletter');
assert.equal(await m.getByRole('button', { name: 'Aus Vorlage' }).count(), 0, 'no "from template" without the right to edit');
await m.close();

await p.getByRole('button', { name: 'Vorlage Monatsbrief löschen' }).click();
await dialog().getByRole('button', { name: 'Endgültig löschen' }).click();
await p.getByText('Noch keine Vorlagen.').waitFor();
assert.equal((await get('templates')).templates.length, 0);
// The drafts stay.
assert.equal((await get(`campaigns/${newId}`)).versand.betreff, 'Monatsbrief');
await images('deleted');

await browser.close();
assert.deepEqual(errors, [], `browser errors: ${errors.join(' | ')}`);
console.log('E2E templates (browser) green.');
