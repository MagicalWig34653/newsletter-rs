// Browser E2E: a pasted mail into blocks (card 06C0B994). Someone pastes a mail from Mailchimp into a draft, opens
// „In Bausteine umwandeln …“, sees before and after side by side (on a phone one at a time), cancels without a
// change, then takes it: the draft saves the blocks, and the test mail in Mailpit shows the same words and links as
// the pasted mail. A mail with nothing to recognise gets a plain message. Computer and phone.
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK, DB_*).
// With CONVERT_IMAGES=<dir> it also writes the pictures of every state, light and dark, computer and phone.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { createHash, randomBytes } from 'node:crypto';
import { mkdirSync, readdirSync, readFileSync } from 'node:fs';
import { deflateSync } from 'node:zlib';
import { fromMenu, mailView, mailWidth, menuEntries, plainVersion, mailJa, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, CLAUDE_MOCK, DB_ROOT_PW = 'testpw', CONVERT_IMAGES: IMAGES } =
  process.env;
assert.ok(BASE && API && VERWALTER_LINK && CLAUDE_MOCK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK, CLAUDE_MOCK, DB_CONTAINER or DB_NAME missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-N', '-e', statement]).toString().trim();
const EDITOR = 'redaktion@example.test';
const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };
const SUBJECT = 'Neuigkeiten aus der Beispielpraxis';
// What the dialog promises about pictures: those from „Medien“ become image blocks, all others stay HTML pieces.
const PICTURES =
  'Bilder aus „Medien“ werden zu „Bild“-Bausteinen. Andere Bilder und alles, was sich nicht sicher als Baustein nachbauen lässt, bleiben als HTML-Stück, wie sie waren.';
const PASTED = readFileSync(new URL('../tests/fixtures/mail_convert/mailchimp-practice.html', import.meta.url), 'utf8');

// Pictures of the pasted mail, drawn here: a logo (blue bar with a white cross) and a waiting room (wall and floor).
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
const LOGO = png(300, 80, (x, y) => {
  const cross = (Math.abs(x - 40) < 8 && Math.abs(y - 40) < 24) || (Math.abs(y - 40) < 8 && Math.abs(x - 40) < 24);
  return cross ? [255, 255, 255] : [0, 84, 163];
});
const ROOM = png(352, 220, (x, y) => (y > 150 ? [196, 164, 120] : x % 88 < 6 ? [214, 222, 230] : [232, 238, 244]));

// ---------------------------------------------------------------- Sign in
const browser = await chromium.launch();
mailJa(browser);
const errors = [];
// While the test lets the server fail on purpose, the browser reports that failed request.
let failing = false;
// Pictures only: production serves „Medien“ over https; over plain http the preview would show them broken.
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP, bypassCSP: Boolean(IMAGES) });
// The invented mail loads its pictures from Mailchimp's (invented) image host; the test serves them itself.
await context.route('https://mcusercontent.example.test/**', (route) =>
  route.fulfill({ contentType: 'image/png', body: route.request().url().endsWith('logo.png') ? LOGO : ROOM }),
);
const p = await context.newPage();
p.on('console', (m) => {
  if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
  if (failing && /status of 50[23]/.test(m.text())) return;
  // The preview loads images over https only; this test serves them over plain http.
  if (/Loading the image 'http:\/\/localhost:\d+\/media\/.*"img-src https:"/.test(m.text())) return;
  if (/Blocked script execution in .*\/admin\/preview\/.*sandboxed/.test(m.text())) return;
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
const mode = (name) => mailView(p, name);
const textEditing = () => p.getByRole('region', { name: 'Text ändern' }).waitFor();
/** The offer to make blocks of a pasted mail is one of the entries in "⋯" (card BB05585F). */
const convert = () => fromMenu(p, 'In Bausteine umwandeln …');
const dialog = p.getByTestId('convert-dialog');
const saved = () => p.getByTestId('save-state').filter({ hasText: /^Gespeichert/ }).waitFor();

async function image(name, { phoneToo = true, desktopToo = true, focus = null } = {}) {
  if (!IMAGES) return;
  const before = p.viewportSize();
  for (const [device, size] of [...(desktopToo ? [['rechner', DESKTOP]] : []), ...(phoneToo ? [['tablet', { width: 820, height: 1180 }], ['handy', PHONE]] : [])]) {
    await p.setViewportSize(size);
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, scheme);
      // On a phone the subject of the picture may sit further down the page.
      if (focus)
        await focus.evaluate((el) => {
          el.scrollIntoView({ block: 'start' });
          // Below the sticky page header: move back in whatever element scrolls.
          let box = el.parentElement;
          while (box && box.scrollHeight <= box.clientHeight) box = box.parentElement;
          (box ?? document.scrollingElement).scrollBy(0, -96);
        });
      await p.waitForTimeout(500); // frames and layout settle
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
  }
  await setScreenshotColorScheme(p, 'light');
  await p.setViewportSize(before);
}

/** Words a reader sees and link targets, in order, as the browser reads the mail. */
async function readable(html) {
  return p.evaluate((h) => {
    const doc = new DOMParser().parseFromString(h, 'text/html');
    for (const el of doc.querySelectorAll('head, style, script, title')) el.remove();
    for (const el of doc.querySelectorAll('[style]'))
      if (/display\s*:\s*none/i.test(el.getAttribute('style') ?? '')) el.remove();
    for (const el of doc.body.querySelectorAll('*')) el.prepend(' '), el.append(' ');
    return {
      words: (doc.body.textContent ?? '').split(/\s+/).filter(Boolean),
      links: [...doc.querySelectorAll('a[href]')].map((a) => a.getAttribute('href').trim()),
    };
  }, html);
}

// ---------------------------------------------------------------- A pasted mail
await p.goto(`${BASE}/admin/drafts/new`);
await editor.waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill(SUBJECT);
await p.getByRole('button', { name: 'Fertige Mail einfügen' }).click();
await p.locator('#mail-html').fill(PASTED);
// Pasted HTML has no text version of its own: people write it (Mailchimp offers one to copy).
await (await plainVersion(p)).fill('Neuigkeiten aus der Beispielpraxis: Sprechzeiten zwischen den Jahren.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/, { timeout: 15000 }).catch(async (e) => {
  await p.screenshot({ path: `${process.env.TMPDIR ?? '/tmp'}/convert-blocks-failed.png`, fullPage: true });
  throw e;
});
const id = Number(new URL(p.url()).pathname.split('/').pop());
await saved();
// A pasted mail opens in „Text ändern“; no second hint stands above it, the way to blocks is in "⋯".
const hint = { waitFor: async () => { await textEditing(); assert.ok((await menuEntries(p)).includes('In Bausteine umwandeln …')); } };
await hint.waitFor();
assert.equal(await p.getByTestId('convert-hint').count(), 0, 'a hint stands above the mail');
await mode('HTML');
await mode('Text ändern');
await hint.waitFor();
await image('hinweis', { phoneToo: false });

// Opened on a phone the mail stands at phone width: whole, nothing cut off on the right.
await p.setViewportSize(PHONE);
await p.reload();
await hint.waitFor();
const textFrame = p.locator('iframe[title="Mail zum Ändern"]');
await p.frameLocator('iframe[title="Mail zum Ändern"]').getByText('Termin online buchen').waitFor();
await p.waitForTimeout(500);
assert.ok((await menuEntries(p)).includes('Ansicht am Rechner'), 'a phone starts at phone width');
const cut = await textFrame.evaluate((f) => ({
  box: f.parentElement.scrollWidth - f.parentElement.clientWidth,
  mail: f.contentDocument.documentElement.scrollWidth - f.clientWidth,
}));
assert.ok(cut.box <= 0 && cut.mail <= 0, `the mail is cut off on the right: ${JSON.stringify(cut)}`);
if (IMAGES) {
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(p, scheme);
    await p.getByRole('region', { name: 'Text ändern' }).evaluate((el) => {
      el.scrollIntoView({ block: 'start' });
      let box = el.parentElement;
      while (box && box.scrollHeight <= box.clientHeight) box = box.parentElement;
      (box ?? document.scrollingElement).scrollBy(0, -96);
    });
    await p.waitForTimeout(500);
    await p.screenshot({ path: `${IMAGES}/hinweis-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
  }
  await setScreenshotColorScheme(p, 'light');
}
await p.setViewportSize(DESKTOP);
await p.reload();
await hint.waitFor();

// ---------------------------------------------------------------- Before and after; cancel changes nothing
await convert();
await dialog.getByTestId('convert-summary').waitFor();
assert.equal(
  await dialog.getByTestId('convert-summary').textContent(),
  'Erkannt: 1 Überschrift, 3 Texte, 1 Knopf, 1 Trennlinie. 3 HTML-Stücke bleiben, wie sie waren.',
);
await dialog.getByTestId('convert-before').locator('iframe').waitFor();
await dialog.getByTestId('convert-after').locator('iframe').waitFor();
const frameText = async (which) =>
  (await p.frameLocator(`[data-testid="convert-${which}"] iframe`).locator('body').textContent()) ?? '';
await p.waitForFunction(() => document.querySelectorAll('[data-testid="convert-dialog"] iframe').length === 2);
assert.ok((await frameText('after')).includes('Termin online buchen'), 'the after side shows the mail with blocks');
assert.ok((await frameText('before')).includes('Termin online buchen'), 'the before side shows the pasted mail');
await image('vergleich');
// On a phone one side at a time, with a switch.
await p.setViewportSize(PHONE);
assert.ok(await dialog.getByTestId('convert-after').isVisible());
assert.ok(!(await dialog.getByTestId('convert-before').isVisible()));
// The mail is shown whole, scaled to the width of the phone, not cut off on the right.
await p.waitForTimeout(300);
for (const which of ['after', 'before']) {
  if (which === 'before') await dialog.getByRole('button', { name: 'Vorher', exact: true }).click();
  const fit = await dialog.getByTestId(`convert-${which}`).evaluate((fig) => {
    const frame = fig.querySelector('iframe').getBoundingClientRect();
    const box = fig.querySelector('iframe').parentElement.getBoundingClientRect();
    const take = fig.closest('[data-testid="convert-dialog"]').querySelector('[data-testid="convert-take"]').getBoundingClientRect();
    return { right: frame.right, boxRight: box.right, bottom: frame.bottom, boxBottom: box.bottom, buttons: take.top };
  });
  assert.ok(fit.right <= fit.boxRight + 1 && fit.bottom <= fit.boxBottom + 1, `the ${which} mail fits its frame: ${JSON.stringify(fit)}`);
  assert.ok(fit.boxBottom <= fit.buttons, `the ${which} mail ends above the buttons: ${JSON.stringify(fit)}`);
}
assert.ok(await dialog.getByTestId('convert-before').isVisible());
assert.ok(await dialog.getByTestId('convert-take').isVisible(), '„Übernehmen“ stays visible on a phone');
assert.ok(
  (await dialog.getByTestId('convert-intro').innerText()).includes('Oben zwischen Vorher und Nachher wechseln'),
  'on a phone the dialog does not speak of left and right',
);
// Pictures of a pasted mail stay in the HTML piece; the dialog says so and that they show in the editor.
assert.ok((await dialog.getByTestId('convert-intro').innerText()).includes(PICTURES), 'the dialog says where the pictures go');
if (IMAGES) {
  for (const scheme of ['light', 'dark']) {
    await setScreenshotColorScheme(p, scheme);
    await p.waitForTimeout(500);
    await p.screenshot({ path: `${IMAGES}/vergleich-vorher-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
  }
  await setScreenshotColorScheme(p, 'light');
}
await p.setViewportSize(DESKTOP);
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await dialog.waitFor({ state: 'detached' });
assert.equal(sql(`SELECT blocks IS NULL FROM campaigns WHERE id = ${id}`), '1', 'cancel saves nothing');
assert.equal(sql(`SELECT MD5(body_html) FROM campaigns WHERE id = ${id}`), createHash('md5').update(PASTED).digest('hex'), 'the pasted mail is unchanged');

// ---------------------------------------------------------------- Loading, and a server that does not answer
const CONVERT = '**/admin/api/mail-blocks/convert';
let release;
const held = new Promise((r) => (release = r));
await p.route(CONVERT, async (route) => {
  await held;
  await route.continue();
});
await convert();
await dialog.getByText('Die Mail wird umgewandelt …').waitFor();
await dialog.getByTestId('platzhalter').waitFor();
// The placeholder stays in its place: above the buttons and inside the dialog, on a computer and on a phone.
for (const size of [DESKTOP, PHONE]) {
  await p.setViewportSize(size);
  await p.waitForTimeout(300);
  const fit = await dialog.evaluate((d) => {
    const platz = d.querySelector('[data-testid="platzhalter"]');
    let bottom = platz.getBoundingClientRect().bottom;
    for (let el = platz.parentElement; el && el !== d; el = el.parentElement) {
      if (getComputedStyle(el).overflowY !== 'visible') bottom = Math.min(bottom, el.getBoundingClientRect().bottom);
    }
    return { bottom, buttons: d.querySelector('[data-testid="convert-take"]').getBoundingClientRect().top, dialog: d.getBoundingClientRect().bottom };
  });
  assert.ok(fit.bottom <= fit.buttons && fit.bottom <= fit.dialog, `the placeholder ends above the buttons (${size.width} px): ${JSON.stringify(fit)}`);
}
await p.setViewportSize(DESKTOP);
await image('laden');
release();
await dialog.getByTestId('convert-summary').waitFor();
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await dialog.waitFor({ state: 'detached' });
await p.unroute(CONVERT);
failing = true;
await p.route(CONVERT, (route) => route.fulfill({ status: 503, contentType: 'application/json', body: '{"fehler":"x"}' }));
await convert();
await dialog.getByText('Die Mail lässt sich gerade nicht umwandeln. Sie bleibt, wie sie ist.').waitFor();
assert.equal(await dialog.getByTestId('convert-take').count(), 0, 'nothing to take after a failure');
await image('fehler');
await p.unroute(CONVERT);
failing = false;
await dialog.getByRole('button', { name: 'Erneut versuchen' }).click();
await dialog.getByTestId('convert-summary').waitFor();
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await dialog.waitFor({ state: 'detached' });
assert.equal(sql(`SELECT blocks IS NULL FROM campaigns WHERE id = ${id}`), '1', 'a failure saves nothing');

// ---------------------------------------------------------------- Take it: blocks in the editor, saved by the draft
await convert();
await dialog.getByTestId('convert-summary').waitFor();
await dialog.getByTestId('convert-take').click();
await dialog.waitFor({ state: 'detached' });
await p.getByTestId('mail-canvas').waitFor(); // after taking, the mail opens on the canvas
await p.waitForFunction(() => document.querySelectorAll('[data-testid="mail-block"]').length === 9);
await p.getByTestId('mail-canvas').getByText('Termin online buchen').first().waitFor();
await saved();
const stored = JSON.parse(sql(`SELECT JSON_EXTRACT(blocks, '$[*].type') FROM campaigns WHERE id = ${id}`) || 'null');
assert.deepEqual(
  stored,
  ['page', 'html', 'heading', 'text', 'text', 'divider', 'button', 'html', 'text', 'html'],
  'the draft saved the blocks',
);
assert.equal(
  sql(`SELECT COUNT(*) FROM campaign_versions WHERE campaign_id = ${id} AND blocks IS NULL AND MD5(body_html) = '${createHash('md5').update(PASTED).digest('hex')}'`),
  '1',
  'the pasted mail stays among the earlier versions',
);
// The pictures of the pasted mail show in the editor too (they stay on their own https address).
await p.waitForFunction(() => {
  const imgs = [...document.querySelectorAll('[data-testid="mail-canvas"] img')];
  return imgs.length >= 2 && imgs.every((i) => i.complete && i.naturalWidth > 0);
});
// On a phone the pictures stay inside the white mail area.
await p.setViewportSize(PHONE);
await p.waitForTimeout(300);
const overhang = await p.evaluate(() => {
  const card = document.querySelector('[data-testid="mail-canvas"] .mail-card').getBoundingClientRect();
  return [...document.querySelectorAll('[data-testid="mail-canvas"] img')]
    .map((i) => i.getBoundingClientRect())
    .filter((r) => r.right > card.right + 1 || r.left < card.left - 1)
    .map((r) => ({ left: r.left, right: r.right, card: [card.left, card.right] }));
});
assert.deepEqual(overhang, [], 'pictures stay inside the mail on a phone');
await p.setViewportSize(DESKTOP);
await image('nachher-gestalten', { focus: p.getByTestId('mail-canvas') });
// The HTML piece is chosen like any block and says where it comes from.
await p.getByTestId('mail-block').nth(8).click();
await p.getByText('Dieser Teil stammt aus der eingefügten Mail; seine Gestaltung bleibt, wie sie war.').waitFor();
await image('html-stueck', { phoneToo: false });

// ---------------------------------------------------------------- Test mail: same words and links as the pasted mail
// An open block takes the place of the send card; "Fertig" brings it back.
await p.getByTestId('block-panel').getByRole('button', { name: 'Fertig' }).click();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Geschickt an .*\./).waitFor();
let sent = null;
for (let i = 0; i < 100 && !sent; i++) {
  const r = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
  const m = (r.messages ?? []).find((x) => x.Subject.includes(SUBJECT));
  if (m) sent = await (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
  else await new Promise((r) => setTimeout(r, 100));
}
assert.ok(sent, 'test mail in Mailpit');
const want = await readable(PASTED);
const got = await readable(sent.HTML);
const at = got.words.findIndex((_, i) => want.words.every((w, j) => got.words[i + j] === w));
assert.ok(at >= 0, `the test mail shows the words of the pasted mail\nwant ${want.words.join(' ')}\ngot ${got.words.join(' ')}`);
assert.deepEqual(got.links.slice(0, want.links.length), want.links, 'and its links, in the same order');

// ---------------------------------------------------------------- Both ways back show the old mail, not an empty one
const oldMailShows = async (way, name) => {
  await p.getByRole('region', { name: 'Text ändern' }).waitFor({ timeout: 10000 }).catch(() => assert.fail(`${way}: the old mail does not open in „Text ändern“`));
  assert.equal(await p.getByTestId('mail-empty').count(), 0, `${way}: no empty canvas`);
  await p.frameLocator('iframe[title="Mail zum Ändern"]').getByText('Termin online buchen').waitFor();
  await saved();
  assert.equal(
    sql(`SELECT CONCAT(blocks IS NULL, ' ', MD5(body_html)) FROM campaigns WHERE id = ${id}`),
    `1 ${createHash('md5').update(PASTED).digest('hex')}`,
    `${way}: the pasted mail is stored again`,
  );
  await image(name, { phoneToo: false, focus: editor });
  await p.setViewportSize(PHONE);
  await mailWidth(p, 'Handy');
  await p.waitForTimeout(500);
  await p.frameLocator('iframe[title="Mail zum Ändern"]').getByText('Termin online buchen').waitFor();
  await image(name, { desktopToo: false, focus: editor });
  await p.setViewportSize(DESKTOP);
  await mailWidth(p, 'Rechner');
};
await editor.getByRole('button', { name: 'Rückgängig', exact: true }).click();
await oldMailShows('undo', 'nach-rueckgaengig');
await editor.getByRole('button', { name: 'Wiederholen', exact: true }).click();
await p.waitForFunction(() => document.querySelectorAll('[data-testid="mail-block"]').length === 9);
await saved();
await fromMenu(p, 'Frühere Fassungen');
const versions = p.getByTestId('version-history');
// The oldest version is the pasted mail.
await versions.getByRole('button', { name: /^Fassung / }).last().click();
await versions.getByRole('button', { name: 'Wiederherstellen …' }).click();
await versions.getByRole('button', { name: 'Wiederherstellen', exact: true }).click();
await versions.waitFor({ state: 'detached' });
await oldMailShows('restored version', 'nach-wiederherstellen');

// ---------------------------------------------------------------- Nothing to recognise: a plain message
await p.goto(`${BASE}/admin/drafts/new`);
await editor.waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Nur ein Bild');
await mode('HTML');
await p.locator('#mail-html').fill('<img src="https://mcusercontent.example.test/beispielpraxis/anzeige.png" alt="Anzeige">');
await mode('Text ändern');
await convert();
await dialog.getByText(/keine Überschrift, kein Text, kein Bild und kein Knopf sicher zu erkennen/).waitFor();
assert.equal(await dialog.getByTestId('convert-take').count(), 0, 'nothing to take');
assert.equal(await dialog.getByRole('button', { name: 'Erneut versuchen' }).count(), 0, 'a second try would give the same answer');
assert.equal((await dialog.innerText()).split('bleibt, wie sie ist').length - 1, 1, 'said once, not twice');
await image('nichts-erkannt');
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await dialog.waitFor({ state: 'detached' });

// ---------------------------------------------------------------- A picture from „Medien“ becomes an image block
const token = randomBytes(32).toString('base64url');
sql(`INSERT INTO media (customer_id, token, filename, mime, width, height, original_bytes, alt_text, data, created_at)
     VALUES (1, '${token}', 'wartezimmer.png', 'image/png', 352, 220, ${ROOM.length}, 'Unser Wartezimmer', X'${ROOM.toString('hex')}', UTC_TIMESTAMP(3))`);
const WITH_MEDIA = `<h1>Neues Wartezimmer</h1><p>Schauen Sie vorbei.</p><img src="${BASE}/media/${token}/wartezimmer.png" alt="Unser Wartezimmer" width="352">`;
await p.goto(`${BASE}/admin/drafts/new`);
await editor.waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Neues Wartezimmer');
await mode('HTML');
await p.locator('#mail-html').fill(WITH_MEDIA);
await mode('Text ändern');
await convert();
await dialog.getByTestId('convert-summary').waitFor();
assert.equal(await dialog.getByTestId('convert-summary').textContent(), 'Erkannt: 1 Überschrift, 1 Text, 1 Bild. Nichts bleibt als HTML-Stück.');
assert.ok((await dialog.getByTestId('convert-intro').innerText()).includes(PICTURES), 'and the sentence above agrees');
await image('medien-bild');
await dialog.getByTestId('convert-take').click();
await dialog.waitFor({ state: 'detached' });
await p.getByTestId('mail-canvas').locator(`img[src*="/media/${token}/"]`).waitFor();

// ---------------------------------------------------------------- Claude only at the button, after saying what it gets
const asked = async () => (await fetch(`${CLAUDE_MOCK}/__requests`)).json();
const INVITE =
  '<table width="100%" bgcolor="#eef2ff"><tr><td align="center"><table width="600" bgcolor="#ffffff"><tr><td style="padding:24px">' +
  '<h1 style="color:#1e3a8a">Tag der offenen Tür</h1><p>Kommen Sie <a href="https://beispielpraxis.example.test/tag">gern vorbei</a>.</p>' +
  '</td></tr></table></td></tr></table>';
const openInvite = async () => {
  await p.goto(`${BASE}/admin/drafts/new`);
  await editor.waitFor();
  await p.getByRole('textbox', { name: 'Betreff' }).fill('Tag der offenen Tür');
  await mode('HTML');
  await p.locator('#mail-html').fill(INVITE);
  await mode('Text ändern');
  await convert();
  await dialog.getByTestId('convert-summary').waitFor();
};
const claude = dialog.getByTestId('convert-claude');
/** Height of the words from the first to the last, and where the first one starts inside the card. */
const measure = (card, words) =>
  card.evaluate((el, selector) => {
    const all = [...el.querySelectorAll(selector)].filter((e) => !e.closest('.nl-footer') && e.getClientRects().length);
    const [top, bottom] = [all[0].getBoundingClientRect().top, all.at(-1).getBoundingClientRect().bottom];
    return { height: bottom - top, start: top - el.getBoundingClientRect().top };
  }, words);
await openInvite();
assert.ok(await claude.isDisabled(), 'without a key the button is locked');
await dialog.getByText('Dafür fehlt der Schlüssel von Claude: in den Einstellungen unter „Server“ eintragen.').waitFor();
await image('claude-gesperrt');
// On a tablet the hint has the whole line, and the two buttons keep the height of a button beside it.
await p.setViewportSize({ width: 768, height: 1024 });
const [takeBox, hintBox] = [await dialog.getByTestId('convert-take').boundingBox(), await dialog.getByTestId('convert-claude-hint').boundingBox()];
assert.ok(takeBox.height <= 48, `„Übernehmen“ is stretched to ${Math.round(takeBox.height)} px`);
assert.ok(takeBox.y >= hintBox.y + hintBox.height, 'the hint shares its line with the buttons and is squeezed');
await p.setViewportSize(DESKTOP);
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await p.goto(`${BASE}/admin/server`);
await p.getByTestId('claude-settings').getByRole('button', { name: 'Einrichten …' }).click();
const keyDialog = p.getByTestId('claude-dialog');
await keyDialog.getByLabel('Schlüssel von Claude').fill('sk-ant-test-not-a-real-key-0000');
await keyDialog.getByRole('button', { name: 'Speichern' }).click();
await keyDialog.waitFor({ state: 'detached' });
await openInvite();
await dialog.getByText('Dabei geht der Inhalt dieser Mail an Claude (Anthropic).').waitFor();
assert.equal((await asked()).length, 0, 'opening the dialog sends nothing to Claude');
await image('claude-knopf');
await fetch(`${CLAUDE_MOCK}/__next`, {
  method: 'POST',
  body: JSON.stringify({
    text: '<result>[{"type":"page","background":"#eef2ff"},{"type":"heading","text":"Tag der offenen Tür","look":{"color":"#1e3a8a"}},{"type":"text","text":"Kommen Sie [gern vorbei](https://beispielpraxis.example.test/tag)."}]</result>',
  }),
});
await claude.click();
await dialog.getByTestId('convert-summary').filter({ hasText: 'Von Claude nachgebaut, Wörter und Links geprüft.' }).waitFor();
assert.equal((await asked()).length, 1, 'one click, one request');
await image('claude-ergebnis');
await dialog.getByTestId('convert-take').click();
await dialog.waitFor({ state: 'detached' });
await p.getByTestId('mail-canvas').getByText('Tag der offenen Tür').waitFor();

// While Claude works, everyone can read that it takes a while; when it fails, the dialog says that nothing changed.
await openInvite();
await fetch(`${CLAUDE_MOCK}/__next`, { method: 'POST', body: JSON.stringify({ delay: IMAGES ? 20000 : 3000, status: 500 }) });
failing = true;
await claude.click();
const busy = dialog.getByTestId('convert-busy');
await busy.waitFor();
assert.equal(await busy.innerText(), 'Claude baut die Mail mit Bausteinen nach. Das kann eine Minute dauern.');
assert.ok((await busy.boundingBox()).height > 10, 'the note about the time is visible, not only read aloud');
await image('claude-arbeitet');
await dialog.getByRole('alert').or(dialog.getByTestId('convert-claude-failed')).first().waitFor({ timeout: 40000 });
await busy.waitFor({ state: 'detached' });
await image('claude-fehler');
failing = false;
await dialog.getByRole('button', { name: 'Abbrechen' }).click();

// ---------------------------------------------------------------- Ten designed mails: before and after, then in the editor
const LOOKS = new URL('../tests/fixtures/mail_convert/looks/', import.meta.url);
// Their (invented) pictures are served by the test too.
await context.route('https://bilder.example.test/**', (route) => route.fulfill({ contentType: 'image/png', body: ROOM }));
// One picture each, on a computer in light: what a person sees at that step.
const shot = async (name) => {
  if (!IMAGES) return;
  await p.waitForTimeout(500);
  await p.screenshot({ path: `${IMAGES}/${name}.png` });
};
const canvas = p.getByTestId('mail-canvas');
for (const file of readdirSync(LOOKS).filter((f) => f.endsWith('.html')).sort()) {
  const name = file.replace('.html', '');
  await p.goto(`${BASE}/admin/drafts/new`);
  await editor.waitFor();
  await p.getByRole('textbox', { name: 'Betreff' }).fill(`Beispiel ${name}`);
  await mode('HTML');
  await p.locator('#mail-html').fill(readFileSync(new URL(file, LOOKS), 'utf8'));
  await mode('Text ändern');
  await convert();
  await dialog.getByTestId('convert-summary').waitFor();
  await shot(`dialog-${name}`);
  const after = dialog.frameLocator('[data-testid="convert-after"] iframe');
  // A picture that is still loading would move the words below it.
  const picturesIn = (body) => body.evaluate((el) => [...el.querySelectorAll('img')].every((i) => i.complete));
  for (let i = 0; i < 100 && !(await picturesIn(after.locator('body'))); i++) await p.waitForTimeout(100);
  const inDialog = await measure(after.locator('body > table table').first(), 'h1, h2, p');
  assert.equal(await dialog.getByTestId('convert-phone-note').count(), name === '08-klassen' ? 1 : 0, `${name}: note about rules for phones`);
  assert.ok((await dialog.getByTestId('convert-intro').boundingBox()).width <= 720, 'the introduction keeps lines short');
  if (name === '06-dunkel') {
    const footer = await after.locator('.nl-footer a').first().evaluate((a) => [getComputedStyle(a).color, getComputedStyle(a.parentElement).backgroundColor]);
    assert.deepEqual(footer, ['rgb(29, 78, 216)', 'rgb(255, 255, 255)'], 'the unsubscribe link can be read under a dark mail');
    // Both sides scrolled to the footer, for the picture.
    for (const side of ['before', 'after'])
      await dialog.frameLocator(`[data-testid="convert-${side}"] iframe`).locator('.nl-footer').scrollIntoViewIfNeeded();
    await shot('fusszeile-06-dunkel');
  }
  await dialog.getByTestId('convert-take').click();
  await dialog.waitFor({ state: 'detached' });
  await canvas.getByTestId('mail-block').first().waitFor();
  // The blocks are drawn by the server a moment later; until then the canvas shows placeholders.
  await p.waitForFunction(() => {
    const blocks = [...document.querySelectorAll('[data-testid="mail-block"]')];
    return blocks.length > 0 && blocks.every((b) => b.querySelector(':scope > .contents') && [...b.querySelectorAll('img')].every((i) => i.complete));
  });
  await p.mouse.move(0, 0);
  await shot(`editor-${name}`);
  // The editor shows the words as far apart as the mail does, with nothing added above them.
  // Wide enough for the card to have the width of the mail: else lines wrap earlier.
  await p.setViewportSize({ width: 1700, height: 900 });
  const inEditor = await measure(canvas.locator('.mail-card'), '[data-testid="mail-block"] :is(h1, h2, p)');
  await p.setViewportSize(DESKTOP);
  // `start` is strict: a few pixels there show as a white strip above a coloured head.
  for (const [key, slack] of [['height', 6], ['start', 2]])
    assert.ok(Math.abs(inEditor[key] - inDialog[key]) <= slack, `${name}: ${key} in the editor ${inEditor[key]}, in the mail ${inDialog[key]}`);
}

// ---------------------------------------------------------------- The new settings: schedule, look of a block and of the whole mail
await p.goto(`${BASE}/admin/drafts/new`);
await editor.waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Zeitplan ändern');
await mode('HTML');
await p.locator('#mail-html').fill(readFileSync(new URL('05-zeitplan.html', LOOKS), 'utf8'));
await mode('Text ändern');
await convert();
await dialog.getByTestId('convert-take').click();
await dialog.waitFor({ state: 'detached' });
await canvas.getByTestId('mail-block').filter({ hasText: 'Begrüßung und Kaffee' }).click();
await p.getByRole('textbox', { name: 'Uhrzeit, Zeile 1' }).fill('08:45 Uhr');
await canvas.getByText('08:45 Uhr').waitFor();
await image('einstellungen-zeitplan', { focus: p.getByRole('textbox', { name: 'Uhrzeit, Zeile 1' }) });
// A link added later can be seen: the link colour of the mail is not the white of its button.
await canvas.getByRole('button', { name: 'Baustein am Ende einfügen' }).click();
await canvas.getByRole('button', { name: 'Text', exact: true }).click();
await p.getByRole('textbox', { name: 'Text', exact: true }).fill('Neu: [Anfahrt](https://beispielpraxis.example.test/anfahrt)');
const added = canvas.locator('a', { hasText: 'Anfahrt' });
await added.waitFor();
assert.notEqual(await added.evaluate((a) => getComputedStyle(a).color), 'rgb(255, 255, 255)');
await image('neuer-link', { focus: added });
await canvas.getByTestId('mail-block').filter({ hasText: 'Begrüßung und Kaffee' }).click();
const look = p.getByTestId('look-settings');
await look.locator('summary').click();
await look.getByLabel('Schriftgröße').waitFor();
await image('einstellungen-aussehen', { focus: look });
await fromMenu(p, 'Aussehen der ganzen Mail');
await p.locator('#page-background').fill('#fef3c7');
await image('einstellungen-ganze-mail', { focus: p.locator('#page-background') });
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await saved();
const planned = sql(`SELECT blocks FROM campaigns WHERE id = ${Number(new URL(p.url()).pathname.split('/').pop())}`);
assert.ok(planned.includes('08:45 Uhr') && planned.includes('#fef3c7') && planned.includes('"schedule"'), `the changes are saved: ${planned}`);

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
console.log('Browser E2E convert blocks: green');
