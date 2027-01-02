// Browser E2E: the mail editor in a draft (cards 7B5355B7 and 9BBD31B3). Blocks come in by dragging and by tapping,
// are changed in their settings and show in the mail at once; an image comes from „Medien“, by link or embedded;
// a broken link names the block; HTML stays for experts and turns the mail into pasted HTML only after asking;
// the test mail shows the blocks and waits for an image description. Computer and phone.
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK, DB_*).
// With MAIL_EDITOR_IMAGES=<dir> it also writes the pictures of every state, light and dark, computer and phone.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import { randomBytes } from 'node:crypto';
import { verwaltungsApi, plainVersion, mailJa, setScreenshotColorScheme, blockPalette, fromMenu, mailView } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', MAIL_EDITOR_IMAGES: IMAGES } =
  process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER or DB_NAME missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-N', '-e', statement]).toString().trim();
const EDITOR = 'redaktion@example.test';
const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };

// ---------------------------------------------------------------- A real picture for „Medien“: PNG, drawn here
function crc32(buf) {
  let c = ~0;
  for (const b of buf) {
    c ^= b;
    for (let k = 0; k < 8; k++) c = c & 1 ? (c >>> 1) ^ 0xedb88320 : c >>> 1;
  }
  return ~c >>> 0;
}
function png(width, height, pixel) {
  const chunk = (type, data) => {
    const len = Buffer.alloc(4);
    len.writeUInt32BE(data.length);
    const body = Buffer.concat([Buffer.from(type), data]);
    const crc = Buffer.alloc(4);
    crc.writeUInt32BE(crc32(body));
    return Buffer.concat([len, body, crc]);
  };
  const head = Buffer.alloc(13);
  head.writeUInt32BE(width, 0);
  head.writeUInt32BE(height, 4);
  head.set([8, 2, 0, 0, 0], 8);
  const rows = Buffer.alloc((width * 3 + 1) * height);
  for (let y = 0; y < height; y++)
    for (let x = 0; x < width; x++) rows.set(pixel(x, y), y * (width * 3 + 1) + 1 + x * 3);
  return Buffer.concat([Buffer.from([137, 80, 78, 71, 13, 10, 26, 10]), chunk('IHDR', head), chunk('IDAT', deflateSync(rows)), chunk('IEND', Buffer.alloc(0))]);
}
// A window with a sky and a hill: plain shapes, so the file stays small.
const picture = png(800, 400, (x, y) => {
  const hill = y > 260 + 40 * Math.sin(x / 120);
  const sun = (x - 600) ** 2 + (y - 120) ** 2 < 55 ** 2;
  if (sun) return [255, 209, 102];
  if (hill) return [46, 125, 80];
  const t = y / 400;
  return [Math.round(0 + 120 * t), Math.round(84 + 120 * t), Math.round(163 + 70 * t)];
});
function medium(filename, alt) {
  const token = randomBytes(32).toString('base64url');
  sql(`INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, alt_text, data, created_at)
       VALUES (1, '${token}', '${filename}', 'image/png', 800, 400, ${picture.length}, '${alt}', X'${picture.toString('hex')}', UTC_TIMESTAMP(3))`);
  return token;
}
const describedToken = medium('praxis-garten.png', 'Garten hinter der Praxis');
const bareToken = medium('ohne-beschreibung.png', '');

// ---------------------------------------------------------------- Sign in
const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP });
const p = await context.newPage();
p.on('console', (m) => {
  if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
  if (/Blocked script execution in .*\/admin\/preview\/.*sandboxed/.test(m.text())) return;
  // The preview loads images over https only; this test serves them over plain http.
  if (/Loading the image 'http:\/\/localhost:\d+\/media\/.*"img-src https:"/.test(m.text())) return;
  errors.push(m.text());
});
p.on('pageerror', (e) => errors.push(String(e)));
const cdp = await context.newCDPSession(p);
await cdp.send('WebAuthn.enable');
await cdp.send('WebAuthn.addVirtualAuthenticator', {
  options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
});
await p.goto(VERWALTER_LINK);
await p.getByRole('button', { name: 'Passkey einrichten' }).click();
await p.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('anna@example.test','subscribed','website',NOW(),UUID())`);

const editor = p.getByTestId('mail-editor');
const canvas = p.getByTestId('mail-canvas');
const blocks = canvas.getByTestId('mail-block');
const palette = p.getByTestId('block-palette');
/** Adds a block of the kind at the end of the mail, out of the choice behind "+ Baustein" (card BB05585F). */
const addKind = async (label) => {
  await closeBlock();
  await (await blockPalette(p)).getByRole('button', { name: new RegExp(`^${label}`) }).click();
};
/** An open block takes the place of the send card (on a phone it is a sheet); "Fertig" closes it. */
const closeBlock = async () => {
  const done = p.getByTestId('block-panel').getByRole('button', { name: 'Fertig' });
  if (await done.isVisible()) await done.click();
};
const mode = (name) => mailView(p, name);
/** Keeps or saves the draft with the entry in "⋯". */
const press = () => fromMenu(p, /^(Speichern|Fassung festhalten|Fassung gesichert)$/);
const keptShown = (options) => p.getByTestId('save-state').filter({ hasText: /Als Fassung gesichert/ }).waitFor(options);
const settings = p.getByTestId('block-settings');
const state = p.getByTestId('save-state');
const saved = () => state.filter({ hasText: /^Gespeichert/ }).waitFor();
const block = (n) => blocks.nth(n);
/** Waits until the mail in the editor shows `text` (it is rebuilt by the program after a short pause). */
const shows = (text) => canvas.getByText(text).first().waitFor();

/** IMAGES_ONLY=<regular expression>: only these pictures. */
const ONLY = new RegExp(process.env.IMAGES_ONLY ?? '');
/** Images of the current state; on the phone the page is first scrolled to `focus` (the part the state is about). */
async function image(name, focus = editor) {
  if (!IMAGES || !ONLY.test(name)) return;
  const before = p.viewportSize();
  for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE]]) {
    await p.setViewportSize(size);
    if (device === 'handy' && focus) await focus.first().evaluate((el) => el.scrollIntoView({ block: 'start' }));
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, scheme);
      await p.waitForTimeout(400); // the mail is rebuilt after a short pause
      await p.waitForFunction(() => !document.body.textContent.includes('Vorschau wird geladen …')); // the comparison shows two
      // Content fades in (0.2 s): the picture waits until it is fully there.
      await p.waitForFunction(() =>
        !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
  }
  await setScreenshotColorScheme(p, 'light');
  await p.setViewportSize(before);
}

// ---------------------------------------------------------------- Empty mail: two ways to start
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByTestId('mail-empty').waitFor();
assert.equal(await p.getByRole('button', { name: 'Zurück zur Mail' }).count(), 0, 'a new draft starts on the canvas');
await image('leer');
await p.getByRole('textbox', { name: 'Betreff' }).fill('Neues aus der Beispielpraxis');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
assert.equal(await blocks.count(), 2);

/** The settings of the block just chosen are on screen, without scrolling by hand. */
async function settingsInView(where, panel = settings) {
  const box = await panel.boundingBox();
  const view = p.viewportSize();
  assert.ok(box && box.y >= 0 && (box.y < view.height - 120 || box.y + box.height <= view.height), `${where}: settings out of view ${JSON.stringify(box)}`);
}

// ---------------------------------------------------------------- Change a block: the mail follows
await p.setViewportSize({ width: 1280, height: 800 });
await block(1).click();
await settingsInView('1280×800');
await p.setViewportSize(DESKTOP);
await block(0).click();
await p.getByLabel('Überschrift', { exact: true }).fill('Unser Garten ist fertig');
await shows('Unser Garten ist fertig');
await block(1).click();
await p.locator('#block-text').fill('Liebe Leserinnen und Leser,\n\nab Montag können Sie im **Garten** warten.\n\n- Bänke im Schatten\n- Wasser für Hunde');
await shows('Bänke im Schatten');
assert.equal(await canvas.locator('strong', { hasText: 'Garten' }).count(), 1, 'bold text in the mail');
{
  // Nobody types: the editor asks for the mail no more, and what stands on the canvas is not replaced.
  await p.waitForLoadState('networkidle', { timeout: 3000 }).catch(() => {});
  let asked = 0;
  const count = (r) => r.url().endsWith('/mail-blocks/render') && asked++;
  p.on('request', count);
  await p.waitForTimeout(2000);
  p.off('request', count);
  assert.equal(asked, 0, 'an open mail is built again and again');
}

// ---------------------------------------------------------------- A block between heading and text: „+ Baustein“ there
await closeBlock();
await canvas.getByRole('button', { name: 'Baustein hier einfügen' }).first().click();
await palette.getByRole('button', { name: /^Knopf/ }).click();
await p.waitForFunction(() => document.querySelectorAll('[data-testid="mail-block"]').length === 3);
assert.match(await block(1).getAttribute('aria-label'), /^Knopf, Baustein 2 von 3/);
await p.getByLabel('Beschriftung').fill('Termin buchen');
await p.getByLabel('Link', { exact: true }).fill('javascript:alert(1)');
await p.getByText('Baustein 2 (Knopf)').first().waitFor();
// The text version waits for the block and says so, instead of showing an old state.
await plainVersion(p);
await p.getByTestId('text-version').getByText('Sie folgt der Mail, sobald alle Bausteine vollständig sind.').waitFor();
await image('fehler-link', canvas);
await p.getByLabel('Link', { exact: true }).fill('https://example.test/termine');
await shows('Termin buchen');
assert.equal(await canvas.locator('.broken').count(), 0, 'the block is fine again');
assert.equal(await p.getByText('Sie folgt der Mail, sobald alle Bausteine vollständig sind.').count(), 0, 'the text version follows again');
// The mail's own styles hold in the editor although the page forbids style attributes.
assert.equal(await canvas.getByText('Termin buchen').evaluate((a) => getComputedStyle(a).color), 'rgb(255, 255, 255)');

// ---------------------------------------------------------------- Move, copy, delete, undo
await block(1).click();
await block(1).getByRole('button', { name: 'Nach unten' }).click();
assert.match(await block(2).getAttribute('aria-label'), /^Knopf/);
await block(2).getByRole('button', { name: 'Kopieren' }).click();
assert.equal(await blocks.count(), 4);
await block(3).getByRole('button', { name: 'Löschen' }).click();
assert.equal(await blocks.count(), 3);
await editor.getByRole('button', { name: 'Rückgängig' }).click();
assert.equal(await blocks.count(), 4, 'undo brings the copy back');
await editor.getByRole('button', { name: 'Rückgängig' }).click();
assert.equal(await blocks.count(), 3);

// ---------------------------------------------------------------- HTML of a mail from blocks: read-only, beside the preview
// The image is taken before images join the mail: the preview loads images over https only, this test serves http.
await mode('HTML');
await p.locator('#mail-html').waitFor();
await image('html-mit-bausteinen', p.getByRole('region', { name: 'Vorschau' }));
await mode('Gestalten');

// ---------------------------------------------------------------- Image from „Medien“, by link
// A new block's settings show with their button on screen, also in a low window.
await p.setViewportSize({ width: 1280, height: 800 });
await addKind('Zwei Spalten');
const choose = p.getByTestId('image-settings').getByRole('button', { name: 'Bild wählen' });
await choose.waitFor();
await p.waitForTimeout(500);
{
  const own = await choose.boundingBox();
  assert.ok(own.y >= 0 && own.y + own.height <= 800, `two columns: „Bild wählen“ is not on screen: ${JSON.stringify(own)}`);
}
// Nothing lies over the settings: their top is what a click there hits.
assert.ok(await p.getByTestId('block-panel').evaluate((panel) => {
  const box = panel.getBoundingClientRect();
  return box.top >= 0 && panel.contains(document.elementFromPoint(box.left + box.width / 2, box.top + 6));
}), 'two columns: the top of the settings is covered');
await editor.getByRole('button', { name: 'Rückgängig' }).click();
await p.setViewportSize(DESKTOP);
await addKind('Bild');
assert.equal(await blocks.count(), 4);
const imageSettings = p.getByTestId('image-settings');
await imageSettings.getByText('Noch kein Bild gewählt.').waitFor();
await image('bild-leer', imageSettings);
await imageSettings.getByRole('button', { name: 'Bild wählen' }).click();
const picker = p.getByTestId('media-picker');
await picker.getByText('praxis-garten.png').waitFor();
await picker.getByText('Beschreibung fehlt').waitFor();
await image('bild-waehlen', null);
await picker.getByRole('button', { name: /praxis-garten\.png/ }).click();
await p.getByLabel('Beschreibung', { exact: true }).waitFor();
assert.equal(await p.getByLabel('Beschreibung', { exact: true }).inputValue(), 'Garten hinter der Praxis');
await canvas.locator(`img[src*="/media/${describedToken}/"]`).waitFor();
{
  const shift = await p.locator('.draft-edit').evaluate((col) => {
    const edge = col.getBoundingClientRect().right + col.scrollLeft;
    const wide = [...col.querySelectorAll('*')]
      .filter((el) => el.getBoundingClientRect().right + col.scrollLeft > edge + 1)
      .slice(0, 5)
      .map((el) => `${el.tagName}.${el.className}`.slice(0, 120));
    return { left: col.scrollLeft, scrollWidth: col.scrollWidth, clientWidth: col.clientWidth, wide };
  });
  assert.equal(shift.left, 0, `the editor never shifts sideways: ${JSON.stringify(shift)}`);
}
await image('bild-link', canvas.locator('img'));

// The draft saves itself once it exists.
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/, { timeout: 10000 }).catch(async (e) => {
  await p.screenshot({ path: `${process.env.TMPDIR ?? '/tmp'}/mail-editor-failed.png`, fullPage: true });
  throw e;
});
const id = p.url().match(/drafts\/(\d+)$/)[1];
await saved();

// ---------------------------------------------------------------- Test mail: the blocks, the image by its link
await closeBlock();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Geschickt an .*\./).waitFor();
const sent = await (async () => {
  for (let i = 0; i < 100; i++) {
    const r = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
    const m = (r.messages ?? []).find((x) => x.Subject.includes('Neues aus der Beispielpraxis'));
    if (m) return (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
    await new Promise((d) => setTimeout(d, 100));
  }
  throw new Error('test mail not found');
})();
assert.match(sent.HTML, />Unser Garten ist fertig<\/h1>/);
assert.match(sent.HTML, /href="https:\/\/example\.test\/termine"/);
assert.ok(sent.HTML.includes(`/media/${describedToken}/praxis-garten.png`), 'image by link');
assert.match(sent.Text, /Termin buchen: https:\/\/example\.test\/termine/);

// ---------------------------------------------------------------- Embedded image without description: test mail waits
await block(3).click();
await imageSettings.getByRole('button', { name: 'Anderes Bild wählen' }).click();
await picker.getByRole('button', { name: /ohne-beschreibung\.png/ }).click();
await imageSettings.getByLabel('In die Mail einbetten').check();
await imageSettings.getByText('Die Test-Mail geht erst raus, wenn das Bild eine Beschreibung hat.').waitFor();
// Embedded in the mail, but the editor shows it by its link: a page has no mail parts.
await canvas.locator(`img[src*="/media/${bareToken}/"]`).waitFor();
await saved();
await closeBlock();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
// The refusal comes as a message; the spam assessment names the same image as a hint.
await p.getByRole('alert').filter({ hasText: /Das Bild in Baustein 4 hat noch keine Beschreibung/ }).waitFor();
// The settings are long; while they scroll, the mail stays in view, so the block being set stays visible.
await block(3).click();
await imageSettings.getByLabel('In die Mail einbetten').scrollIntoViewIfNeeded();
{
  const box = await block(3).boundingBox();
  assert.ok(box && box.y < DESKTOP.height && box.y + box.height > 120, `image block out of view: ${JSON.stringify(box)}`);
}
await image('bild-ohne-beschreibung', p.getByRole('alert').filter({ hasText: /Baustein 4/ }));
await p.getByLabel('Beschreibung', { exact: true }).fill('Der neue Garten');
await p.getByLabel('Beschreibung', { exact: true }).press('Enter');
await imageSettings.getByText('Die Test-Mail geht erst raus, wenn das Bild eine Beschreibung hat.').waitFor({ state: 'detached' });
await canvas.locator('img[alt="Der neue Garten"]').waitFor();
assert.equal(sql(`SELECT alt_text FROM media WHERE token = '${bareToken}'`), 'Der neue Garten');
await closeBlock();
await p.getByRole('button', { name: /Erneut senden|Test-Mail an mich/ }).click();
await p.getByText(/Geschickt an .*\./).waitFor();
const html = sql(`SELECT body_html FROM campaigns WHERE id = ${id}`);
assert.ok(html.includes(`cid:media-${bareToken}@newsletter`) && html.includes('Der neue Garten'), html);

// The received test mail as a mail program shows it: the embedded image comes with the mail.
const received = await (async () => {
  for (let i = 0; i < 100; i++) {
    const r = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
    const m = (r.messages ?? []).filter((x) => x.Subject.includes('Neues aus der Beispielpraxis'));
    if (m.length >= 2) return m[0]; // newest first
    await new Promise((d) => setTimeout(d, 100));
  }
  throw new Error('second test mail not found');
})();
const inbox = await p.context().newPage();
await inbox.goto(`${API}/view/${received.ID}.html`);
const embedded = inbox.locator('img[alt="Der neue Garten"]');
await embedded.waitFor();
await inbox.waitForFunction((img) => img.complete && img.naturalWidth > 0, await embedded.elementHandle());
if (IMAGES) {
  for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE]]) {
    await inbox.setViewportSize(size);
    await inbox.screenshot({ path: `${IMAGES}/test-mail-angekommen-${device}.png`, fullPage: true });
  }
}
await inbox.close();

// ---------------------------------------------------------------- HTML: for experts, after asking
await mode('HTML');
const code = p.locator('#mail-html');
await code.waitFor();
assert.equal(await code.getAttribute('readonly'), '', 'blocks keep the HTML read-only');
await p.getByRole('button', { name: 'HTML bearbeiten …' }).click();
await p.getByRole('dialog', { name: 'In HTML umwandeln?' }).waitFor();
await image('html-umwandeln-fragen');
await p.getByRole('button', { name: 'Abbrechen' }).click();
await mode('Gestalten');
assert.equal(await blocks.count(), 4, 'nothing changed after „Abbrechen“');

// ---------------------------------------------------------------- Phone: tapping adds a block, settings below the mail
await p.setViewportSize(PHONE);
await addKind('Trennlinie');
assert.equal(await blocks.count(), 5);
// A long mail on the phone: the settings of the last block come into view.
await closeBlock();
await block(0).click();
await closeBlock();
await block(4).click();
await settingsInView('phone, last block');
await image('bausteine', canvas);
// "Baustein gewählt" in the long mail, at 1280×800 and on the phone: the text block chosen, its settings on screen.
for (const [device, size] of [['1280', { width: 1280, height: 800 }], ['handy', PHONE]]) {
  await p.setViewportSize(size);
  await p.evaluate(() => window.scrollTo(0, 0));
  await closeBlock();
  await block(4).click();
  await closeBlock();
  await block(1).click();
  await settingsInView(`chosen block, ${device}`);
  {
    // The bar of the chosen block does not cover „+ Baustein“ above it.
    const slot = p.locator('.mail-slot').nth(1);
    const [bar, add] = await Promise.all([slot.locator('.block-bar').boundingBox(), slot.locator('.add-between').boundingBox()]);
    const apart = bar.x >= add.x + add.width || add.x >= bar.x + bar.width || bar.y >= add.y + add.height || add.y >= bar.y + bar.height;
    assert.ok(apart, `${device}: the bar of the chosen block covers „+ Baustein“: ${JSON.stringify({ bar, add })}`);
  }
  if (!IMAGES) continue;
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(p, scheme);
    await p.waitForTimeout(400);
    await p.screenshot({ path: `${IMAGES}/baustein-gewaehlt-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
  }
  await setScreenshotColorScheme(p, 'light');
}
await p.setViewportSize(PHONE);
await closeBlock();
// Saved by itself: the stored blocks follow.
let stored = [];
for (let i = 0; i < 100 && stored.length !== 5; i++) {
  stored = JSON.parse(sql(`SELECT blocks FROM campaigns WHERE id = ${id}`) || '[]');
  await new Promise((d) => setTimeout(d, 100));
}
assert.deepEqual(stored.map((b) => b.type), ['heading', 'text', 'button', 'image', 'divider']);
assert.equal(await p.getByText(/inzwischen geändert/).count(), 0, 'the test mail is no change by somebody else');
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Earlier versions: German time, wherever the computer is
{
  sql(`UPDATE campaign_versions SET edited_at = '2026-01-15 23:30:00' WHERE campaign_id = ${id}`);
  const abroad = await browser.newContext({ locale: 'de-DE', timezoneId: 'America/New_York', viewport: DESKTOP, storageState: await context.storageState() });
  const q = await abroad.newPage();
  await q.goto(p.url());
  await fromMenu(q, 'Frühere Fassungen');
  const list = q.getByTestId('version-history');
  await list.getByRole('button', { name: /^Fassung / }).first().waitFor();
  assert.match(await list.innerText(), /16\.01\.2026, 00:30/, 'German time in a browser set to New York');
  await abroad.close();
}

// ---------------------------------------------------------------- Earlier versions: the draft as it was created comes back
await fromMenu(p, 'Frühere Fassungen');
const versions = p.getByTestId('version-history');
await versions.getByRole('button', { name: /^Fassung / }).first().waitFor();
await image('fruehere-fassungen', null);
const count = await versions.getByRole('button', { name: /^Fassung / }).count();
assert.ok(count >= 1, 'at least the draft as created');
await versions.getByRole('button', { name: /^Fassung / }).nth(count - 1).click();
await versions.getByRole('button', { name: 'Wiederherstellen …' }).click();
await image('fruehere-fassung-fragen', null);
await versions.getByRole('button', { name: 'Wiederherstellen', exact: true }).click();
await versions.waitFor({ state: 'detached' });
await p.waitForFunction(() => document.querySelectorAll('[data-testid="mail-block"]').length === 4);
stored = JSON.parse(sql(`SELECT blocks FROM campaigns WHERE id = ${id}`) || '[]');
assert.deepEqual(stored.map((b) => b.type), ['heading', 'text', 'button', 'image'], 'the draft as created, without the divider');
// What was there before the restore is an earlier version now.
await fromMenu(p, 'Frühere Fassungen');
await versions.getByRole('button', { name: /^Fassung / }).first().waitFor();
assert.ok((await versions.getByRole('button', { name: /^Fassung / }).count()) > count);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });

// ---------------------------------------------------------------- Two columns: image from „Medien“ beside a text
await addKind('Zwei Spalten');
await p.waitForFunction(() => document.querySelectorAll('[data-testid="mail-block"]').length === 5);
await imageSettings.getByRole('heading', { name: 'Zwei Spalten einstellen' }).waitFor().catch(async (e) => {
  await p.screenshot({ path: `${process.env.TMPDIR ?? '/tmp'}/mail-editor-failed.png`, fullPage: true });
  throw e;
});
await settingsInView('two columns', imageSettings);
{
  // The mail is rebuilt by the program after a short pause; the new block may settle a moment later.
  let added = null;
  for (let i = 0; i < 30; i++) {
    added = await block(4).boundingBox();
    if (added && added.y >= 0 && added.y + 40 < p.viewportSize().height) break;
    await p.waitForTimeout(100);
  }
  if (!(added && added.y >= 0 && added.y + 40 < p.viewportSize().height)) {
    await p.screenshot({ path: `${process.env.TMPDIR ?? '/tmp'}/mail-editor-failed.png` });
    assert.fail(`the new block is in view beside its settings: ${JSON.stringify(added)}`);
  }
}
await imageSettings.getByRole('button', { name: 'Bild wählen' }).click();
await picker.getByRole('button', { name: /praxis-garten\.png/ }).click();
await p.locator('#columns-text').fill('**Neu:** Bänke im Schatten, Wasser für Hunde.');
await shows('Bänke im Schatten, Wasser für Hunde.');
const columns = block(4);
await columns.locator(`img[src*="/media/${describedToken}/"]`).waitFor();
const [columnImage, columnText] = await Promise.all([columns.locator('img').boundingBox(), columns.getByText('Bänke im Schatten, Wasser für Hunde.').boundingBox()]);
assert.ok(columnImage.x < columnText.x && Math.abs(columnImage.y - columnText.y) < 60, 'image left of the text');
await imageSettings.getByRole('button', { name: 'Rechts', exact: true }).click();
await p.waitForFunction(() => {
  const b = document.querySelectorAll('[data-testid="mail-block"]')[4];
  const img = b?.querySelector('img');
  const td = b?.querySelector('td');
  return img && td && !td.contains(img);
});
await image('zwei-spalten', columns);
await saved();
stored = JSON.parse(sql(`SELECT blocks FROM campaigns WHERE id = ${id}`) || '[]');
assert.equal(stored[4].type, 'columns');
assert.equal(stored[4].image_right, true);

// ---------------------------------------------------------------- Workspace (card 8F14B715): save button, width, fullscreen, versions
const saveState = p.getByTestId('save-state');
const storedSubject = () => sql(`SELECT subject FROM campaigns WHERE id = ${id}`);
const isStored = async (subject) => {
  for (let i = 0; i < 100 && storedSubject() !== subject; i++) await new Promise((d) => setTimeout(d, 100));
  assert.equal(storedSubject(), subject);
};
const subjectField = p.getByRole('textbox', { name: 'Betreff' });
await closeBlock();
await mode('Gestalten');
await p.getByRole('button', { name: 'Mehr', exact: true }).click();
assert.ok(await p.getByTestId('more-menu').getByRole('button', { name: 'Fassung festhalten' }).isEnabled(), 'a saved draft can still be pressed: it keeps this state as a version');
await p.keyboard.press('Escape');
// Ctrl/Cmd+S saves at once, without waiting for the pause after typing.
await subjectField.fill('Sprechzeiten ab Januar');
await saveState.filter({ hasText: 'Noch nicht gespeichert' }).waitFor();
await Promise.all([
  p.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith(`/campaigns/${id}`), { timeout: 600 }),
  p.keyboard.press('ControlOrMeta+s'),
]);
await isStored('Sprechzeiten ab Januar');
await saved();
await image('speichern-gespeichert', null);
await subjectField.fill('Sprechzeiten ab Februar');
await press();
await isStored('Sprechzeiten ab Februar');

// The HTML field takes the whole width of the editor.
await mode('HTML');
const htmlField = p.locator('#mail-html');
await htmlField.waitFor();
const widths = async () => ({ field: (await htmlField.boundingBox()).width, editor: (await editor.boundingBox()).width });
let w = await widths();
assert.ok(w.field > w.editor * 0.9, `HTML field uses ${w.field} of ${w.editor} px`);
await image('html-breite', htmlField);

// Fullscreen: only the editor, over the whole window, Escape leads back.
await fromMenu(p, 'Vollbild');
let box = await editor.boundingBox();
assert.deepEqual([box.x, box.y, box.width, box.height], [0, 0, DESKTOP.width, DESKTOP.height], 'the editor fills the window');
assert.ok(await p.locator('#leiste').evaluate((el) => el.closest('[inert]') !== null), 'navigation behind the editor is inert');
assert.ok(await subjectField.evaluate((el) => el.closest('[inert]') !== null), 'the page behind the editor is inert');
w = await widths();
const shown = await editor.getByRole('region', { name: 'Vorschau' }).boundingBox();
assert.ok(w.field > DESKTOP.width * 0.4 && shown.x > (await htmlField.boundingBox()).x + w.field, 'code and preview side by side');
await p.keyboard.press('Escape');
await editor.getByRole('button', { name: 'Vollbild beenden' }).waitFor({ state: 'detached' });
assert.equal(await p.locator('[inert] #betreff').count(), 0);
await mode('Gestalten');
await fromMenu(p, 'Vollbild');
await image('vollbild-gestalten', null);
await editor.getByRole('button', { name: 'Vollbild beenden' }).click();
assert.ok((await editor.boundingBox()).width < DESKTOP.width);

// Card 7A0B5C05: pressing the button confirms visibly, then offers the same again.
await saved();
await press();
await keptShown();
await image('fassung-festgehalten', null);
await saved();
// The newest entry is what is there now: marked so, and nothing to bring back.
const history = () => fromMenu(p, 'Frühere Fassungen');
const entries = versions.getByRole('button', { name: /^Fassung / });
const restoreAsk = versions.getByRole('button', { name: 'Wiederherstellen …' });
await history();
await entries.first().filter({ hasText: 'Jetziger Stand' }).waitFor();
{
  // A long subject ends with "…" in the list and does not push it over the edge of a phone (card 2E274AA8).
  const before = p.viewportSize();
  await p.setViewportSize({ width: 390, height: 844 });
  const all = versions.getByRole('button', { name: 'Alle Fassungen' });
  if (await all.isVisible()) await all.click();
  const cut = await entries.first().evaluate((e) => {
    e.querySelector('.truncate').textContent = 'Ein sehr langer Betreff, der auf keinem Handy in eine Zeile passt und deshalb gekürzt wird';
    const box = e.closest('[data-testid="version-history"]');
    return box.scrollWidth - box.clientWidth;
  });
  assert.equal(cut, 0, 'the list of versions is cut off on a phone');
  await p.setViewportSize(before);
}
await entries.first().click();
await versions.getByRole('region', { name: 'Diese Fassung' }).locator('iframe').waitFor();
assert.equal(await restoreAsk.count(), 0, 'the current state cannot be restored onto itself');
await image('fassung-aktuell', null);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });
// Only an image changes: the comparison says so with a preview, never with addresses or keys.
await blocks.nth(3).click();
const embed = imageSettings.getByLabel('In die Mail einbetten');
await embed.click();
await saveState.filter({ hasText: /^Gespeichert/ }).waitFor();
await press();
await keptShown();
await closeBlock();
await history();
await entries.nth(1).click();
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
const stepDiff = versions.getByTestId('version-diff');
await stepDiff.locator('del, ins').filter({ hasText: 'in die Mail eingebettet' }).first().waitFor();
await entries.filter({ hasText: 'Danach geändert: Bild' }).first().waitFor();
await image('fassung-vergleich-bild', null);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });

// Version history: preview of an older version, comparison with what is there now, restore.
await blocks.first().click();
await p.getByLabel('Überschrift', { exact: true }).fill('Neue Sprechzeiten');
await saveState.filter({ hasText: /^Gespeichert/ }).waitFor();
await closeBlock();
await fromMenu(p, 'Frühere Fassungen');
await versions.getByRole('button', { name: /^Fassung / }).last().click();
await versions.getByRole('region', { name: 'Diese Fassung' }).locator('iframe').waitFor();
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
await versions.getByRole('region', { name: 'Diese Fassung' }).locator('iframe').waitFor();
await versions.getByRole('region', { name: 'Jetzt' }).locator('iframe').waitFor();
const diff = versions.getByTestId('version-diff');
await diff.locator('del').filter({ hasText: 'Neue Sprechzeiten' }).first().waitFor();
assert.ok((await diff.locator('ins').count()) > 0, 'what comes back is marked');
await image('fassung-vergleich', null);
const before = JSON.parse(sql(`SELECT blocks FROM campaigns WHERE id = ${id}`));
await versions.getByRole('button', { name: 'Wiederherstellen …' }).click();
await image('fassung-wiederherstellen-fragen', null);
await versions.getByRole('button', { name: 'Wiederherstellen', exact: true }).click();
await versions.waitFor({ state: 'detached' });
await p.waitForFunction(() => !document.querySelector('[data-testid="mail-canvas"]')?.textContent.includes('Neue Sprechzeiten'));
assert.notDeepEqual(JSON.parse(sql(`SELECT blocks FROM campaigns WHERE id = ${id}`)), before);

// Phone: keeping a version, fullscreen and the history are there too, nothing is wider than the screen.
await p.setViewportSize(PHONE);
await press();
await keptShown();
await setScreenshotColorScheme(p, 'dark');
await setScreenshotColorScheme(p, 'light');
await image('fassung-festgehalten-handy', null);
await fromMenu(p, 'Vollbild');
box = await editor.boundingBox();
assert.deepEqual([box.x, box.y, box.width], [0, 0, PHONE.width]);
await image('vollbild-handy', null);
await editor.getByRole('button', { name: 'Vollbild beenden' }).click();
await fromMenu(p, 'Frühere Fassungen');
await versions.getByRole('button', { name: /^Fassung / }).first().click();
await versions.getByRole('region', { name: 'Diese Fassung' }).waitFor();
assert.ok(await versions.evaluate((el) => el.scrollWidth <= el.clientWidth), 'the history fits the phone');
await p.keyboard.press('Escape');
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Acceptance findings (f-14abd82c): refused save in fullscreen,
// comparison of HTML mails, toolbar below the page bar on the phone, texts on the buttons, saves that are pressed
await p.setViewportSize({ width: 1280, height: 800 });
await p.goto(`${BASE}/admin/drafts/new`);
await subjectField.fill('Wortlaut im HTML');
await mode('HTML');
await p.locator('#mail-html').fill('<p>Erster Wortlaut</p>');
// Texts stay on the buttons at laptop width, not only icons.
for (const name of ['Vollbild', 'Speichern', 'Entwurf anlegen']) {
  const named = editor.getByRole('button', { name, exact: true });
  if (await named.count()) assert.match(await named.innerText(), new RegExp(name), `${name} has its text at 1280 px`);
}
// Refused in fullscreen (no text version yet): fullscreen ends, the reason is on the page.
await fromMenu(p, 'Vollbild');
await editor.getByRole('button', { name: 'Vollbild beenden' }).waitFor();
await editor.getByRole('button', { name: 'Entwurf anlegen' }).click();
await editor.getByRole('button', { name: 'Vollbild beenden' }).waitFor({ state: 'detached' });
assert.equal(await editor.getByRole('button', { name: 'Vollbild beenden' }).count(), 0, 'fullscreen is left when the draft is not created');
await p.getByText('Bitte einen Text eingeben.').first().waitFor();
assert.equal(await p.locator('[inert] #betreff, [inert] #leiste, #leiste[inert]').count(), 0, 'nothing stays locked behind the editor');
await image('vollbild-anlegen-fehler', null);
await (await plainVersion(p)).fill('Erster Wortlaut');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const htmlId = p.url().match(/drafts\/(\d+)$/)[1];
await mode('HTML');
// Saving with the button keeps the saved state as a version, also within two minutes and after the draft saved itself.
const pressSave = async (text) => {
  await p.locator('#mail-html').fill(text);
  await Promise.all([p.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith(`/campaigns/${htmlId}`), { timeout: 3000 }), press()]);
  for (let i = 0; i < 100 && !sql(`SELECT body_html FROM campaigns WHERE id = ${htmlId}`).includes(text); i++) await new Promise((d) => setTimeout(d, 100));
};
await fromMenu(p, 'Vollbild');
await editor.getByRole('region', { name: 'Vorschau' }).locator('iframe').waitFor();
await image('vollbild-html', null);
await p.keyboard.press('Escape');
await pressSave('<p>Zweiter Wortlaut</p>');
await pressSave('<p>Dritter Wortlaut</p>');
const versionCount = () => Number(sql(`SELECT COUNT(*) FROM campaign_versions WHERE campaign_id = ${htmlId}`));
// The version is written after the draft itself: wait for it.
for (let i = 0; i < 100 && versionCount() < 3; i++) await new Promise((d) => setTimeout(d, 100));
assert.equal(versionCount(), 3, 'the draft as created and both pressed states');
await fromMenu(p, 'Frühere Fassungen');
const first = versions.getByRole('button', { name: /^Fassung / }).last();
await first.waitFor();
assert.match(await versions.getByRole('list', { name: 'Fassungen' }).innerText(), /Fassung 1[\s\S]*Fassung 2|Fassung 2[\s\S]*Fassung 1/, 'versions are numbered');
await first.click();
await versions.getByRole('region', { name: 'Diese Fassung' }).locator('iframe').waitFor();
await image('fassung-vorschau', null);
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
const htmlDiff = versions.getByTestId('version-diff');
await htmlDiff.locator('ins').filter({ hasText: 'Erster Wortlaut' }).first().waitFor();
await htmlDiff.locator('del').filter({ hasText: 'Dritter Wortlaut' }).first().waitFor();
assert.equal(await htmlDiff.getByText(/sind gleich/).count(), 0, 'different words are not called equal');
assert.equal(await htmlDiff.locator('del, ins').filter({ hasText: 'Textfassung' }).count(), 0, 'an unchanged text version is neither added nor dropped');
await image('fassung-vergleich-html', null);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });
// The draft saved itself, a few seconds pass, then „Speichern“: this state is in the history all the same.
await p.locator('#mail-html').fill('<p>Vierter Wortlaut</p>');
await saveState.filter({ hasText: /^Gespeichert/ }).waitFor();
await p.waitForTimeout(3000);
await Promise.all([p.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith(`/campaigns/${htmlId}`), { timeout: 3000 }), press()]);
for (let i = 0; i < 100 && versionCount() < 4; i++) await new Promise((d) => setTimeout(d, 100));
assert.equal(versionCount(), 4, 'pressing save after the automatic save keeps this state');
assert.match(sql(`SELECT body_html FROM campaign_versions WHERE campaign_id = ${htmlId} ORDER BY id DESC LIMIT 1`), /Vierter Wortlaut/);
// Only a link changed: the comparison finds it.
await pressSave('<p><a href="https://example.test/alt">Termin</a></p>');
await pressSave('<p><a href="https://example.test/neu">Termin</a></p>');
await fromMenu(p, 'Frühere Fassungen');
await versions.getByRole('button', { name: /^Fassung / }).nth(1).click();
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
await htmlDiff.locator('ins').filter({ hasText: 'example.test/alt' }).first().waitFor();
await htmlDiff.locator('del').filter({ hasText: 'example.test/neu' }).first().waitFor();
await versions.getByRole('button', { name: /^Fassung / }).filter({ hasText: 'Danach geändert: Link' }).first().waitFor();
assert.equal(await htmlDiff.getByText(/Nur Farben/).count(), 0, 'a changed link is not called a change of looks');
await image('fassung-vergleich-link', null);
// The list tells HTML versions apart by their words.
assert.match(await versions.getByRole('list', { name: 'Fassungen' }).innerText(), /Vierter Wortlaut/);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });
// ---------------------------------------------------------------- Comparison names images, pressing „Gespeichert“ answers
const secondToken = medium('praxis-eingang.png', 'Eingang der Praxis');
await p.goto(`${BASE}/admin/drafts/new`);
await subjectField.fill('Bilder im Vergleich');
const chooseImage = async (filename) => {
  await addKind('Bild');
  await p.getByTestId('image-settings').getByRole('button', { name: 'Bild wählen' }).click();
  await p.getByTestId('media-picker').getByRole('button', { name: filename }).click();
};
// A new mail starts with one of three ways; more blocks come with "+ Baustein" after that.
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await block(1).click();
await block(1).getByRole('button', { name: 'Löschen' }).click();
await block(0).click();
await p.getByLabel('Überschrift', { exact: true }).fill('Unsere Räume');
await chooseImage(/praxis-garten\.png/);
await chooseImage(/praxis-eingang\.png/);
await canvas.locator(`img[src*="/media/${secondToken}/"]`).waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const imagesId = p.url().match(/drafts\/(\d+)$/)[1];
const imageVersions = () => Number(sql(`SELECT COUNT(*) FROM campaign_versions WHERE campaign_id = ${imagesId}`));
// The draft is saved: pressing says on the button that this state is kept, and then it goes back.
await closeBlock();
await saved();
await press();
await keptShown({ timeout: 3000 });
for (let i = 0; i < 100 && imageVersions() < 1; i++) await new Promise((d) => setTimeout(d, 100));
assert.equal(imageVersions(), 1);
await saved();
// A change takes the answer back at once.
await press();
await keptShown({ timeout: 3000 });
await canvas.locator(`img[src*="/media/${describedToken}/"]`).click();
await p.getByTestId('image-settings').getByLabel('In die Mail einbetten').check();
assert.equal(await saveState.filter({ hasText: /Als Fassung gesichert/ }).count(), 0, 'changed content is not called kept');
await closeBlock();
await saved();
await press();
await keptShown({ timeout: 3000 });
for (let i = 0; i < 100 && imageVersions() < 2; i++) await new Promise((d) => setTimeout(d, 100));
assert.equal(imageVersions(), 2);
await fromMenu(p, 'Frühere Fassungen');
await versions.getByRole('button', { name: /^Fassung / }).last().click();
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
const imageDiff = versions.getByTestId('version-diff');
await imageDiff.locator('del').filter({ hasText: 'in die Mail eingebettet' }).first().waitFor({ timeout: 10_000 });
const compared = await imageDiff.innerText();
assert.doesNotMatch(compared, /cid:|\/media\/|@newsletter|https?:\/\//, 'no internal addresses in the comparison');
assert.match(compared, /\[Bild: praxis-garten\.png, „Garten hinter der Praxis“, in die Mail eingebettet\]/, 'embedding is named');
assert.match(await imageDiff.locator('ins').filter({ hasText: 'praxis-garten' }).innerText(), /\[Bild: praxis-garten\.png, „Garten hinter der Praxis“\]/);
assert.match(await imageDiff.locator('span').filter({ hasText: 'praxis-eingang' }).innerText(), /^\[Bild: praxis-eingang\.png, „Eingang der Praxis“\]$/);
await image('fassung-vergleich-bilder', imageDiff);
await p.keyboard.press('Escape');
await versions.waitFor({ state: 'detached' });
await p.goto(`${BASE}/admin/drafts/${htmlId}`);
await mode('HTML');
await p.locator('#mail-html').waitFor();
// Phone: scrolled down, the toolbar stays right under the bar at the top, never behind it.
await p.setViewportSize(PHONE);
await editor.evaluate((el) => window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY + 250));
await p.waitForTimeout(300);
const bar = await p.locator('.app-topbar').boundingBox();
const tabs = await editor.getByRole('button', { name: 'Zurück zur Mail' }).boundingBox();
assert.ok(tabs.y <= bar.y + bar.height + 16, `the switch between design and HTML sticks under the bar (${tabs.y})`);
assert.ok(tabs.y >= bar.y + bar.height - 1, `the switch between design and HTML is below the bar (${tabs.y} vs ${bar.y + bar.height})`);
if (IMAGES) {
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(p, scheme);
    await p.waitForTimeout(300);
    await p.screenshot({ path: `${IMAGES}/handy-leiste-gescrollt-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
  }
  await setScreenshotColorScheme(p, 'light');
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Leaving right after typing keeps the input
// The page saves a moment after typing. Leaving within that moment saves to this draft, not to the next page's address,
// and the list waits for that save. The save is slowed down so that the order does not depend on luck.
const slowSave = `**/admin/api/campaigns/${htmlId}`;
await p.route(slowSave, async (route) => {
  if (route.request().method() === 'POST') await new Promise((done) => setTimeout(done, 1500));
  await route.continue();
});
await p.goto(`${BASE}/admin/drafts/${htmlId}`);
const subject = p.getByRole('textbox', { name: 'Betreff' });
await subject.waitFor();
await saved();
await subject.fill('Kurz vor dem Gehen getippt');
// Not even for a moment may the list be read before the save is answered: it would show the former subject.
let answered = false;
const tooEarly = [];
const watchRead = (r) => { if (!answered && r.method() === 'GET' && /\/admin\/api\/campaigns(\?|$)/.test(r.url())) tooEarly.push(r.url()); };
const watchSave = (r) => { if (r.request().method() === 'POST' && r.url().endsWith(`/admin/api/campaigns/${htmlId}`)) answered = true; };
p.on('request', watchRead);
p.on('response', watchSave);
const lateSave = p.waitForResponse((r) => r.request().method() === 'POST' && /\/admin\/api\/campaigns\/(\d+|undefined)$/.test(r.url()));
await p.getByRole('main').getByRole('link', { name: 'Entwürfe', exact: true }).click();
const answer = await lateSave;
assert.ok(answer.url().endsWith(`/admin/api/campaigns/${htmlId}`), `saved to ${answer.url()}`);
assert.equal(answer.status(), 200);
await p.getByText('Kurz vor dem Gehen getippt').waitFor();
assert.deepEqual(tooEarly, [], 'the draft list was read before the save was answered');
p.off('request', watchRead);
p.off('response', watchSave);
await p.unrouteAll({ behavior: 'wait' });

// ---------------------------------------------------------------- A save that gets no answer does not hold up other pages
const held = [];
await p.route(slowSave, async (route) => {
  if (route.request().method() === 'POST') held.push(route);
  else await route.continue();
});
await p.goto(`${BASE}/admin/drafts/${htmlId}`);
await subject.waitFor();
await saved();
await subject.fill('Das Speichern hängt');
await p.getByRole('main').getByRole('link', { name: 'Entwürfe', exact: true }).click();
await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Medien', exact: true }).click();
await p.getByText('praxis-garten.png').first().waitFor({ timeout: 25_000 });
assert.equal(held.length, 1, 'the save is still unanswered');
await held[0].continue();
await p.unrouteAll({ behavior: 'wait' });

// ---------------------------------------------------------------- An image deleted in „Medien“ can be replaced
await p.goto(`${BASE}/admin/drafts/new`);
await subject.fill('Mit Bild aus „Medien“');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await addKind('Bild');
await imageSettings.getByRole('button', { name: 'Bild wählen' }).click();
await picker.getByRole('button', { name: /praxis-garten\.png/ }).click();
await p.getByLabel('Beschreibung', { exact: true }).waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await saved();
sql(`DELETE FROM media WHERE token = '${describedToken}'`);
await p.reload();
await canvas.locator('[data-testid="mail-block"][aria-label^="Bild,"]').click();
await imageSettings.getByText('Dieses Bild gibt es unter „Medien“ nicht mehr.').first().waitFor();
await imageSettings.getByRole('button', { name: 'Bild wählen' }).click();
await picker.getByRole('button', { name: /ohne-beschreibung\.png/ }).click();
await canvas.locator(`img[src*="/media/${bareToken}/"]`).waitFor();
await saved();

// ---------------------------------------------------------------- The footer is part of the mail (card 7B2A7130)
const footerMail = async (title) => {
  await p.getByRole('button', { name: /Erneut senden|Test-Mail an mich/ }).click();
  await p.getByText(/Geschickt an .*\./).waitFor();
  for (let i = 0; i < 100; i++) {
    const r = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
    const m = (r.messages ?? []).find((x) => x.Subject.includes(title));
    if (m) return (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
    await new Promise((d) => setTimeout(d, 100));
  }
  throw new Error(`test mail „${title}“ not found`);
};
/** The received mail on computer and phone, light and dark. */
const mailImage = async (m, name) => {
  if (!IMAGES || !ONLY.test(name)) return;
  const view = await p.context().newPage();
  await view.goto(`${API}/view/${m.ID}.html`);
  for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE]])
    for (const scheme of ['light', 'dark']) {
      await view.setViewportSize(size);
      await view.emulateMedia({ colorScheme: scheme });
      await view.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, fullPage: true });
    }
  await view.close();
};
const footerLines = canvas.getByTestId('footer-lines');
await p.goto(`${BASE}/admin/drafts/new`);
await subject.fill('Fußzeile geändert');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await footerLines.getByText(/Newsletter abbestellen|abmelden/i).first().waitFor();
await image('footer-usual', footerLines);
await footerLines.getByRole('button', { name: 'Grund der Mail, Fußzeile' }).click();
// A line without the link to unsubscribe: the editor says so, and the mail still gets it.
await p.locator('#block-small').fill('Diese Mail bekommen Sie, weil Sie sie bestellt haben.');
await p.getByTestId('footer-link-missing').first().waitFor();
// Seen while typing: the hint stands beside the field or at the footer, never out of sight above the mail (card 7B2A7130).
const hint = await p.getByTestId('footer-link-missing').boundingBox();
const field = await p.locator('#block-small').boundingBox();
const view = p.viewportSize();
assert.ok(hint.y >= 0 && hint.y + hint.height <= view.height && hint.y >= field.y, `the hint is out of sight: ${JSON.stringify({ hint, field, view })}`);
// The footer stands below the mail as a strip of its own, as it goes out.
assert.equal(await canvas.locator('.mail-card').getByTestId('footer-lines').count(), 0, 'the footer is drawn inside the mail card');
const card = await canvas.locator('.mail-card').boundingBox();
assert.ok((await footerLines.boundingBox()).y >= card.y + card.height + 16, 'no gap between the mail and its footer');
await image('footer-link-missing', p.getByTestId('footer-link-missing'));
await p.locator('#block-small').fill('Diese Mail bekommen Sie, weil Sie sie bestellt haben. [Nicht mehr bekommen]({{unsubscribe_link}})');
await p.getByTestId('footer-link-missing').waitFor({ state: 'detached' });
await closeBlock();
await footerLines.getByText('Nicht mehr bekommen').waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await saved();
await image('footer-changed', footerLines);
const changedFooter = await footerMail('Fußzeile geändert');
assert.match(changedFooter.HTML, /weil Sie sie bestellt haben/);
assert.match(changedFooter.Text, /weil Sie sie bestellt haben/);
assert.match(changedFooter.HTML, />Nicht mehr bekommen</);
await mailImage(changedFooter, 'footer-changed-mail');
// Canvas beside the sent mail in one picture: the footer stands and looks the same (card 7B2A7130).
if (IMAGES && ONLY.test('footer-side-by-side')) {
  for (const scheme of ['light', 'dark']) {
    await p.setViewportSize({ width: 1280, height: 1100 });
    await p.emulateMedia({ colorScheme: scheme });
    const card = await canvas.locator('.mail-card').boundingBox();
    const strip = await canvas.getByTestId('footer-strip').boundingBox();
    const left = await p.screenshot({ fullPage: true, clip: { x: card.x, y: card.y, width: card.width, height: strip.y + strip.height - card.y } });
    const view = await p.context().newPage();
    await view.setViewportSize({ width: 640, height: 600 });
    await view.emulateMedia({ colorScheme: scheme });
    await view.goto(`${API}/view/${changedFooter.ID}.html`);
    const right = await view.screenshot({ fullPage: true });
    const colours = scheme === 'light' ? 'background:#fff;color:#111' : 'background:#111;color:#eee';
    const column = (title, shot) => `<figure style="margin:0;width:620px"><figcaption style="margin:0 0 8px;font-weight:700">${title}</figcaption><img style="max-width:100%;border:1px solid #888" src="data:image/png;base64,${shot.toString('base64')}"></figure>`;
    await view.setViewportSize({ width: 1300, height: 600 });
    await view.setContent(`<body style="margin:0;padding:16px;font:16px system-ui;${colours}"><p style="margin:0 0 12px">Hier prüfen: Die Fußzeile steht in beiden unter der Mail, mit Abstand und Trennlinie.</p><div style="display:flex;gap:24px;align-items:flex-start">${column('Im Editor', left)}${column('Verschickte Test-Mail', right)}</div></body>`);
    await view.locator('img').last().evaluate((i) => i.decode());
    await view.screenshot({ path: `${IMAGES}/footer-side-by-side-rechner-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, fullPage: true });
    await view.close();
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

// Own HTML: the usual footer is written out into it and then belongs to the person.
const footerApi = await verwaltungsApi(p.context(), BASE);
const own = await footerApi.post('campaigns', { betreff: 'Eigenes HTML mit Fuß', html: '<h1>Neues im Januar</h1><p>Wir haben wieder geöffnet.</p>', text: 'Wir haben wieder geöffnet.' });
await p.goto(`${BASE}/admin/drafts/${own.id}`);
await p.getByTestId('footer-offer').waitFor();
await image('footer-html-offer', p.getByTestId('footer-offer'));
await p.getByRole('button', { name: 'Fußzeile bearbeiten' }).click();
await p.getByTestId('footer-offer').waitFor({ state: 'detached' });
await saved();
await image('footer-html-written', editor);
const written = await footerMail('Eigenes HTML mit Fuß');
// The footer stands in the mail once; the personal link exists only in the real newsletter.
assert.equal(written.HTML.match(/Vom Newsletter abmelden/g)?.length, 1, written.HTML);
assert.doesNotMatch(written.HTML, /\{\{/);
await mailImage(written, 'footer-html-mail');

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
console.log('Browser E2E mail editor: green');
