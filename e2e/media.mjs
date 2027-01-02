// Browser E2E: page „Medien“ (card C239C2E6). Upload with before/after and description, copy the link, replace with
// the question for sent mail and back again, delete with the question, view only without the right to edit.
// Started by scripts/e2e.sh (own instance). With MEDIA_IMAGES=<dir> it also writes the images (390 px and desktop,
// light and dark). All pictures are drawn by this script.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { statusPictures } from './status-appearance.mjs';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, link, mailJa, passkeyEinrichten, postfach, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, ADMIN_LINK, MAILPIT_API, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', MEDIA_IMAGES: IMAGES } = process.env;
assert.ok(BASE && ADMIN_LINK && MAILPIT_API && DB_CONTAINER && DB_NAME, 'environment incomplete');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);

const browser = await chromium.launch();
mailJa(browser);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };

/** A drawn example picture as PNG; `transparent` keeps the background empty. */
async function picture(body, width, height, transparent = false) {
  const page = await (await browser.newContext({ viewport: { width, height } })).newPage();
  await page.setContent(`<body style="margin:0;font:600 64px system-ui,sans-serif">${body}</body>`);
  // Grain over the picture makes it as large as a photo, so the reduction is visible.
  await page.evaluate(() => {
    const canvas = document.getElementById('grain');
    if (!canvas) return;
    const c = canvas.getContext('2d');
    const d = c.createImageData(canvas.width, canvas.height);
    for (let i = 0; i < d.data.length; i += 4) { const v = Math.random() * 255; d.data[i] = d.data[i + 1] = d.data[i + 2] = v; d.data[i + 3] = 6; }
    c.putImageData(d, 0, 0);
  });
  const png = await page.screenshot({ omitBackground: transparent });
  await page.context().close();
  return png;
}
const room = (wall, sofa, title) => `<div style="position:relative;width:1600px;height:1200px;background:${wall};color:#123">
  <div style="position:absolute;left:0;right:0;bottom:0;height:330px;background:#c9b18c"></div>
  <div style="position:absolute;left:180px;top:140px;width:520px;height:420px;background:#eaf6ff;border:24px solid #fff"></div>
  <div style="position:absolute;left:760px;top:600px;width:640px;height:300px;border-radius:60px;background:${sofa}"></div>
  <div style="position:absolute;left:820px;top:220px;width:520px">${title}<br><span style="font-size:36px;font-weight:400">Beispielpraxis</span></div>
  <canvas id="grain" width="1600" height="1200" style="position:absolute;left:0;top:0"></canvas></div>`;
/** A colourful two-frame GIF written without compression (a clear code often enough keeps the code size at 9 bits). */
function bigGif(width, height) {
  const out = [];
  const u16 = (n) => out.push(n & 255, n >> 8);
  out.push(...Buffer.from('GIF89a'));
  u16(width); u16(height); out.push(0xf7, 0, 0);
  for (let i = 0; i < 256; i++) out.push(i, (i * 3) & 255, 255 - i);
  out.push(0x21, 0xff, 0x0b, ...Buffer.from('NETSCAPE2.0'), 3, 1, 0, 0, 0);
  for (let frame = 0; frame < 2; frame++) {
    out.push(0x21, 0xf9, 4, 0, 50, 0, 0, 0, 0x2c, 0, 0, 0, 0);
    u16(width); u16(height); out.push(0, 8);
    const bytes = [];
    let bits = 0, count = 0;
    const put = (code) => {
      bits |= code << count; count += 9;
      while (count >= 8) { bytes.push(bits & 255); bits >>= 8; count -= 8; }
    };
    put(256);
    let run = 0;
    for (let y = 0; y < height; y++) {
      for (let x = 0; x < width; x++) {
        if (run === 250) { put(256); run = 0; }
        put(((x >> 2) ^ (y >> 2)) * 3 + frame * 90 & 255); run++;
      }
    }
    put(257);
    if (count) bytes.push(bits & 255);
    for (let i = 0; i < bytes.length; i += 255) { const part = bytes.slice(i, i + 255); out.push(part.length, ...part); }
    out.push(0);
  }
  out.push(0x3b);
  return Buffer.from(out);
}

const files = {
  gif: { name: 'Praxis-Rundgang.gif', mimeType: 'image/gif', buffer: bigGif(1000, 1000) },
  room: { name: 'Wartezimmer neu.png', mimeType: 'image/png', buffer: await picture(room('#dbe8f5', '#0054a3', 'Neues Wartezimmer'), 1600, 1200) },
  logo: {
    name: 'logo-beispielpraxis.png', mimeType: 'image/png',
    buffer: await picture('<div style="width:1600px;height:1600px;border-radius:800px;background:#0054a3;color:#fff;display:flex;align-items:center;justify-content:center;font-size:580px">BP</div>', 1600, 1600, true),
  },
  newRoom: { name: 'wartezimmer-herbst.png', mimeType: 'image/png', buffer: await picture(room('#f6e3cd', '#a4501f', 'Herbst im Wartezimmer'), 1600, 1200) },
  heic: { name: 'IMG_0815.HEIC', mimeType: 'image/heic', buffer: Buffer.concat([Buffer.from([0, 0, 0, 24]), Buffer.from('ftypheic'), Buffer.alloc(64)]) },
};

const context = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
await context.grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
const p = await context.newPage();
// Uploads run one after the other on a shared CI machine.
p.setDefaultTimeout(60_000);
const errors = [];
p.on('pageerror', (e) => errors.push(e.message));

/** No sideways scrolling on desktop and phone; with MEDIA_IMAGES the four images of this state. */
async function shoot(name, { page = p, target, caption } = {}) {
  const devices = [['desktop', DESKTOP], ['phone', PHONE]];
  // The PDF states are also checked on a tablet.
  if (name.startsWith('pdf-')) devices.splice(1, 0, ['tablet', TABLET]);
  for (const [device, viewport] of devices) {
    await page.setViewportSize(viewport);
    assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    if (!IMAGES) continue;
    await page.waitForFunction(() => [...document.images].every((i) => i.complete) &&
      !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
    for (const mode of ['light', 'dark']) {
      // A mail view is not the administration: it has no theme to wait for.
      if (page === p) await setScreenshotColorScheme(page, mode);
      else await page.emulateMedia({ colorScheme: mode });
      await page.evaluate(() => window.scrollTo(0, 0));
      if (target) await target.evaluate((e) => e.scrollIntoView({ block: 'center' }));
      await foto(page, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: false, handy: device === 'phone', caption });
    }
  }
  await setScreenshotColorScheme(page, 'light');
  await page.setViewportSize(DESKTOP);
}

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const admin = await verwaltungsApi(context, BASE);

// ---------------------------------------------------------------- loading, error, empty
let release;
const held = new Promise((done) => (release = done));
await p.route('**/admin/api/media', async (r) => { await held; await r.continue(); });
await p.getByRole('navigation').getByRole('link', { name: 'Medien' }).first().click();
await p.getByTestId('platzhalter').waitFor();
await shoot('media-loading');
release();
await p.getByText('Noch keine Medien.').waitFor();
await p.unroute('**/admin/api/media');
await shoot('media-empty');
await p.route('**/admin/api/media', (r) => r.fulfill({ status: 500, contentType: 'application/json', body: '{}' }));
await p.reload();
await p.getByText('Die Medien konnten nicht geladen werden.').waitFor();
await shoot('media-load-error');
await p.unroute('**/admin/api/media');
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch keine Medien.').waitFor();
await p.getByText('Die Links laufen über die Adresse dieses Systems.').waitFor();

// ---------------------------------------------------------------- upload: drop one image, choose two more (one is a HEIC)
await p.getByRole('button', { name: 'Hochladen', exact: true }).click();
const dialog = p.getByRole('dialog');
const dropArea = dialog.getByTestId('drop-area');
await dropArea.getByText('Bilder und PDFs hierher ziehen oder auswählen').waitFor();
await shoot('media-upload-start');
await dropArea.dispatchEvent('dragover', { dataTransfer: await p.evaluateHandle(() => new DataTransfer()) });
await dropArea.getByText('Zum Hochladen loslassen').waitFor();
await shoot('media-upload-drag');
// The server answers only when released, so the progress of every file can be seen.
let releaseUpload;
const heldUpload = new Promise((done) => (releaseUpload = done));
await p.route('**/admin/api/media', async (r) => {
  if (r.request().method() === 'POST') await heldUpload;
  await r.continue();
});
const dropped = await p.evaluateHandle(({ data, name, type }) => {
  const transfer = new DataTransfer();
  transfer.items.add(new File([Uint8Array.from(atob(data), (c) => c.charCodeAt(0))], name, { type }));
  return transfer;
}, { data: files.room.buffer.toString('base64'), name: files.room.name, type: files.room.mimeType });
await dropArea.dispatchEvent('drop', { dataTransfer: dropped });
await dialog.locator('input[type=file]').setInputFiles([files.logo, files.heic]);
await dialog.getByText('Wird hochgeladen …').waitFor();
await dialog.getByText('Wartet', { exact: false }).first().waitFor();
assert.equal(await dropArea.getByText('Bilder und PDFs hierher ziehen oder auswählen').count(), 1, 'the drop area is back after the drop');
await shoot('media-upload-running');
releaseUpload();
await dialog.getByText('Maximale Kompatibilität', { exact: false }).waitFor();
await dialog.getByLabel('Beschreibung für logo-beispielpraxis.png').waitFor();
await p.unroute('**/admin/api/media');
await dialog.getByLabel('Beschreibung für Wartezimmer neu.png').fill('Unser neues Wartezimmer mit blauem Sofa');
await dialog.getByLabel('Beschreibung für logo-beispielpraxis.png').waitFor();
// Before and after, what changed, and the name in the link.
const roomItem = dialog.getByRole('listitem').filter({ hasText: 'Wartezimmer neu.png' });
const roomText = await roomItem.innerText();
assert.match(roomText, /Hochgeladen: [\d,.]+ (MB|KB) → [\d,.]+ KB · JPEG, 1200 px breit/, roomText);
assert.ok(roomText.includes('Umgewandelt von PNG in JPEG.') && roomText.includes('Verkleinert von 1600 × 1200 auf 1200 × 900 Pixel.'), roomText);
assert.ok(roomText.includes('Im Link heißt die Datei „wartezimmer-neu.jpg“'), roomText);
const logoText = await dialog.getByRole('listitem').filter({ hasText: 'logo-beispielpraxis.png' }).innerText();
assert.match(logoText, /→ .* · PNG, 1200 px breit/, logoText);
assert.ok(logoText.includes('Verkleinert von 1600 × 1600 auf 1200 × 1200 Pixel.'), logoText);
assert.ok(logoText.includes('Transparenz bleibt erhalten.') && !logoText.includes('Im Link heißt'), logoText);
// The failed file is on top; „Fertig“ stays on screen, also on the phone.
assert.ok((await dialog.getByRole('listitem').first().innerText()).includes('IMG_0815.HEIC'));
await p.setViewportSize(PHONE);
const done = await dialog.getByRole('button', { name: 'Fertig' }).boundingBox();
assert.ok(done && done.y + done.height <= PHONE.height, '„Fertig“ is below the window');
await shoot('media-upload');
await dialog.getByRole('button', { name: 'Fertig' }).click();
await p.getByText('2 Dateien', { exact: false }).waitFor();
const tiles = p.getByRole('main').getByRole('listitem');
assert.equal(await tiles.count(), 2);
assert.equal(await tiles.filter({ hasText: 'wartezimmer-neu.jpg' }).getByText('Beschreibung fehlt').count(), 0, 'description saved');
assert.equal(await tiles.filter({ hasText: 'logo-beispielpraxis.png' }).getByText('Beschreibung fehlt').count(), 1);
await statusPictures(p, 'medien-liste', 'Beim Logo zeigt das rote Symbol die fehlende Beschreibung.', tiles.filter({ hasText: 'logo-beispielpraxis.png' }));

// ---------------------------------------------------------------- one medium: copy the link
await tiles.filter({ hasText: 'wartezimmer-neu.jpg' }).getByRole('link').click();
await p.locator('h1').filter({ hasText: 'wartezimmer-neu.jpg' }).waitFor();
const address = await p.getByLabel('Link zum Bild').inputValue();
assert.match(address, /\/media\/[A-Za-z0-9_-]{43}\/wartezimmer-neu\.jpg$/);
await p.getByRole('button', { name: 'Link kopieren' }).click();
await p.getByRole('button', { name: 'Kopiert' }).waitFor();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), address);
await p.getByText('Noch in keinem Newsletter.').waitFor();
const detail = p.url();
// A description typed and not saved is not dropped silently: leaving asks first.
const typed = p.getByRole('main').locator('textarea');
const described = await typed.inputValue();
await typed.fill('Noch nicht gespeichert');
let question = '';
p.once('dialog', (d) => { question = d.message(); void d.dismiss(); });
await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Übersicht', exact: true }).click();
assert.match(question, /noch nicht gespeichert/);
assert.equal(await typed.inputValue(), 'Noch nicht gespeichert');
// The newsletter switcher reloads the page: agreeing once is enough, the browser does not ask a second time.
// A second newsletter, only so that the switcher shows.
await p.route('**/admin/api/session', async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  // After the switch the remembered newsletter does not exist; that answer has no list.
  session.mandanten?.push({ id: 999999, name: 'Zweiter Newsletter', gruppe: null });
  await route.fulfill({ response, json: session });
});
await typed.fill(described); // nothing to lose: this reload must not ask
await p.reload();
await typed.fill('Noch nicht gespeichert');
const questions = [];
const agree = (d) => { questions.push(d.type()); void d.accept(); };
p.on('dialog', agree);
// The switch loads the page, the unknown newsletter makes it load once more: wait for the session of that second load.
await Promise.all([
  p.waitForResponse((r) => r.url().endsWith('/admin/api/session') && r.status() === 200),
  p.getByRole('combobox', { name: 'Newsletter' }).selectOption('999999'),
]);
await p.waitForLoadState('networkidle');
assert.deepEqual(questions, ['confirm'], 'switching the newsletter does not ask exactly once');
p.off('dialog', agree);
await p.unrouteAll({ behavior: 'wait' }); // the session request after the switch may still be in flight
await p.evaluate(() => sessionStorage.clear());
await p.goto(detail);

// ---------------------------------------------------------------- used in a sent newsletter and a draft
const html = `<p><img src="${address}" alt="Wartezimmer" width="600"></p>`;
const sent = (await admin.post('campaigns', { betreff: 'Unser neues Wartezimmer', text: 'Mit Bild.', html })).id;
await admin.post('campaigns', { betreff: 'Herbstzeit in der Praxis', text: 'Mit Bild.', html });
sql(`UPDATE campaigns SET status = 'done', finished_at = UTC_TIMESTAMP(3) WHERE id = ${Number(sent)}`);
await p.reload();
await p.getByRole('link', { name: 'Unser neues Wartezimmer' }).waitFor();
await shoot('media-detail');

// ---------------------------------------------------------------- fetches: none yet, then a few days of them
const fetchesSection = p.getByRole('region', { name: 'Abrufe' });
await fetchesSection.getByText('Keine Abrufe.', { exact: false }).waitFor();
assert.ok((await fetchesSection.innerText()).includes('kein Öffnen'), 'says that a fetch is no open');
await shoot('media-no-fetches', { target: fetchesSection });
const mediumId = Number(String(sql("SELECT id FROM media WHERE filename = 'wartezimmer-neu.jpg'")).trim().split('\n').pop());
for (const [back, count] of [[1, 3], [2, 1], [3, 5], [5, 2], [6, 8], [9, 4], [10, 2], [14, 6], [15, 1], [19, 3], [24, 2]]) {
  sql(`INSERT INTO media_fetches (media_id, day, fetches, last_at) VALUES (${mediumId}, CURDATE() - INTERVAL ${back} DAY, ${count}, UTC_TIMESTAMP(3) - INTERVAL ${back} DAY)`);
}
assert.equal((await p.request.get(address)).status(), 200);
await p.reload();
await fetchesSection.getByText('Abrufe insgesamt', { exact: false }).waitFor();
assert.match(await fetchesSection.innerText(), /^Abrufe\s+38 Abrufe insgesamt/);
await shoot('media-fetches', { target: fetchesSection });

// ---------------------------------------------------------------- replace asks, the previous version comes back
const file = p.getByRole('main').locator('input[type=file]');
await file.setInputFiles(files.newRoom);
await dialog.getByText('Bild in verschickten Mails ersetzen?').waitFor();
assert.ok((await dialog.innerText()).includes('Unser neues Wartezimmer'));
await shoot('media-replace-confirm');
await dialog.getByRole('button', { name: 'Trotzdem ersetzen' }).click();
await p.getByText('Ersetzt. Der Link ist gleich geblieben.', { exact: false }).waitFor();
await p.getByText('Test-Mail neu', { exact: false }).waitFor();
assert.equal(await p.getByLabel('Link zum Bild').inputValue(), address, 'same link');
await shoot('media-replaced', { target: p.getByRole('button', { name: 'Frühere Fassung zurückholen' }) });
await p.getByRole('button', { name: 'Frühere Fassung zurückholen' }).click();
await p.getByText('Die frühere Fassung ist zurück.', { exact: false }).waitFor();

// The way back breaks off half way (the database refuses the last write): picture and previous version stay.
const served = async () => (await (await p.request.get(address)).body()).toString('base64');
const beforeAbort = await served();
// The delimiter keeps the client from cutting the trigger at its semicolons.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '--delimiter=//', '-e',
  "CREATE TRIGGER abort_media BEFORE UPDATE ON media FOR EACH ROW BEGIN IF NOT (NEW.replaced_at <=> OLD.replaced_at) THEN SIGNAL SQLSTATE '45000' SET MESSAGE_TEXT = 'abort'; END IF; END"]);
const refused = p.waitForResponse((r) => r.url().endsWith('/restore') && r.request().method() === 'POST');
await p.getByRole('button', { name: 'Frühere Fassung zurückholen' }).click();
assert.equal((await refused).status(), 503);
sql('DROP TRIGGER abort_media');
assert.equal(await served(), beforeAbort, 'the picture is unchanged after the broken way back');
await shoot('media-restore-aborted', { target: p.getByRole('button', { name: 'Frühere Fassung zurückholen' }) });
await p.reload();
await p.getByRole('button', { name: 'Frühere Fassung zurückholen' }).waitFor();
assert.equal(await served(), beforeAbort);

// A file that does not work is explained at the file section.
await file.setInputFiles(files.heic);
await p.getByText('Maximale Kompatibilität', { exact: false }).waitFor();
await shoot('media-replace-error', { target: p.getByText('Maximale Kompatibilität', { exact: false }) });

// ---------------------------------------------------------------- delete asks and names the newsletters
await p.getByRole('button', { name: 'Löschen', exact: true }).click();
await dialog.getByRole('button', { name: 'Trotzdem löschen' }).waitFor();
const text = await dialog.innerText();
assert.ok(text.includes('Unser neues Wartezimmer') && text.includes('Herbstzeit in der Praxis'), text);
await shoot('media-delete-confirm');
await dialog.getByRole('button', { name: 'Behalten' }).click();

await p.goto(`${BASE}/admin/media`);
await tiles.filter({ hasText: 'In 2 Newslettern' }).waitFor();
await shoot('media-tiles');

// ---------------------------------------------------------------- without the right to edit: view and copy only
await admin.post('roles', {
  name: 'Nur ansehen', description: 'Versände und Medien ansehen', rights: ['kontakte.lesen', 'versand.lesen'],
});
await admin.post('users', { email: 'paula@example.test', name: 'Paula Pflege', roles: ['Nur ansehen'] });
const viewerContext = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
const viewer = await viewerContext.newPage();
viewer.on('pageerror', (e) => errors.push(e.message));
await passkeyEinrichten(viewer, link(await postfach(MAILPIT_API).mail('paula@example.test', 'Zugang'), '/admin/setup'));
await viewer.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await viewer.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
await viewer.goto(`${BASE}/admin/media`);
await viewer.getByText('Sie dürfen Bilder und PDFs ansehen und ihren Link kopieren', { exact: false }).waitFor();
assert.equal(await viewer.getByRole('button', { name: 'Hochladen' }).count(), 0);
await shoot('media-view-only', { page: viewer });
await viewer.goto(detail);
await viewer.getByRole('button', { name: 'Link kopieren' }).waitFor();
for (const name of ['Ersetzen', 'Löschen', 'Speichern']) assert.equal(await viewer.getByRole('button', { name, exact: true }).count(), 0, name);
await shoot('media-detail-view-only', { page: viewer });

// ---------------------------------------------------------------- delete an unused image, then a missing one
await p.locator('a').filter({ hasText: 'logo-beispielpraxis.png' }).click();
const logo = p.url();
await p.getByRole('button', { name: 'Löschen', exact: true }).click();
await dialog.getByRole('button', { name: 'Löschen', exact: true }).click();
await p.getByText('„logo-beispielpraxis.png“ ist gelöscht.').waitFor();
assert.equal(await tiles.count(), 1);
await shoot('media-deleted');
await p.goto(logo);
await p.getByText('Diese Datei gibt es nicht (mehr).').waitFor();
await shoot('media-missing');

// ---------------------------------------------------------------- a large animation keeps only its first picture
assert.ok(files.gif.buffer.length > 1024 * 1024, `the GIF is ${files.gif.buffer.length} bytes`);
await p.goto(`${BASE}/admin/media`);
await p.getByRole('button', { name: 'Hochladen', exact: true }).click();
await dialog.locator('input[type=file]').setInputFiles(files.gif);
await dialog.getByText('übernommen ist nur das erste Bild', { exact: false }).waitFor();
assert.match(await dialog.innerText(), /Hochgeladen: [\d,.]+ MB → [\d,.]+ KB · JPEG, 1000 px breit/);
assert.ok(!/Umgewandelt|Unverändert/.test(await dialog.innerText()), 'the animation note is the one that counts');
await shoot('media-upload-gif');
await dialog.getByRole('button', { name: 'Fertig' }).click();

// ---------------------------------------------------------------- an image of logo and link preview (card 6E3E358F)
// The page „Medien“ names both uses, and deleting through the page works: it asks once and names what changes.
const lastId = Number(String(sql('SELECT MAX(id) FROM media')).trim().split('\n').pop());
await p.goto(`${BASE}/admin/media/${lastId}`);
await p.getByRole('button', { name: 'Löschen', exact: true }).waitFor();
// Chosen after the page was loaded: the first „Löschen“ comes back with the question instead of doing nothing.
await admin.post('settings', { logo_media_id: String(lastId), share_media_id: String(lastId) });
await p.getByRole('button', { name: 'Löschen', exact: true }).click();
await dialog.getByRole('button', { name: 'Löschen', exact: true }).click();
await dialog.getByRole('button', { name: 'Trotzdem löschen' }).waitFor();
assert.match(await dialog.innerText(), /Vorschaubild beim Teilen von Links/);
await dialog.getByRole('button', { name: 'Behalten' }).click();
await p.reload();
const uses = p.getByRole('region', { name: 'Verwendet in' });
await uses.getByText('Bild der Vorschau beim Teilen von Links.', { exact: false }).waitFor();
// One use, one wording: the same as in the delete question.
await uses.getByText('Logo in den E-Mails und auf den Seiten für Leser.', { exact: false }).waitFor();
assert.equal(await uses.getByText('keinem Newsletter', { exact: false }).count(), 0, 'named as unused');
await shoot('media-detail-branding', {
  target: uses,
  caption: 'Medien → ein Bild. Hier prüfen: Unter „Verwendet in“ stehen die Link-Vorschau und das Logo.',
});
await p.goto(`${BASE}/admin/media`);
const branded = tiles.filter({ hasText: 'Logo · Vorschaubild für Links' });
await branded.waitFor();
assert.equal(await branded.getByText('Noch nicht verwendet').count(), 0);
await shoot('media-tiles-branding', {
  target: branded,
  caption: 'Medien. Hier prüfen: Beim Bild steht „Logo · Vorschaubild für Links“ statt „Noch nicht verwendet“.',
});
await branded.getByRole('link').click();
await p.getByRole('button', { name: 'Löschen', exact: true }).click();
const brandingQuestion = await dialog.innerText();
assert.ok(brandingQuestion.includes('Logo in den E-Mails') && brandingQuestion.includes('Vorschaubild beim Teilen von Links'), brandingQuestion);
// The logo goes with this image, so the link preview cannot fall back to it.
assert.ok(!brandingQuestion.includes('wieder das Logo'), brandingQuestion);
await shoot('media-delete-branding', {
  caption: 'Medien → Löschen. Hier prüfen: Die Nachfrage nennt Logo und Vorschaubild; „Trotzdem löschen“ löscht.',
});
await dialog.getByRole('button', { name: 'Trotzdem löschen' }).click();
await p.getByText('ist gelöscht.', { exact: false }).waitFor();

// ---------------------------------------------------------------- PDF: upload, its own tile, link, never attached
// A real PDF, printed by the browser from an invented flyer.
const flyer = await (async () => {
  const page = await (await browser.newContext()).newPage();
  await page.setContent('<h1>Sommerfest in der Beispielpraxis</h1><p>Samstag ab 14 Uhr im Garten.</p>');
  const buffer = await page.pdf({ format: 'A5' });
  await page.context().close();
  return { name: 'Flyer Sommerfest.pdf', mimeType: 'application/pdf', buffer };
})();
await p.goto(`${BASE}/admin/media`);
await p.getByRole('button', { name: 'Hochladen', exact: true }).click();
await dialog.locator('input[type=file]').setInputFiles([
  flyer, { name: 'notiz.pdf', mimeType: 'application/pdf', buffer: Buffer.from('keine PDF-Datei') },
]);
// Why it was refused and what to do next.
await dialog.getByText('Ihr Inhalt ist weder ein PDF noch ein Bild', { exact: false }).waitFor();
await dialog.getByText('laden Sie sie noch einmal hoch', { exact: false }).waitFor();
await dialog.getByText('Unverändert übernommen.', { exact: false }).waitFor();
assert.equal(await dialog.getByLabel(/Beschreibung für Flyer/).count(), 0, 'a PDF needs no description');
await shoot('pdf-upload');
await dialog.getByRole('button', { name: 'Fertig' }).click();
const pdfTile = tiles.filter({ hasText: 'flyer-sommerfest.pdf' });
await pdfTile.getByText('PDF ·', { exact: false }).waitFor();
assert.equal(await pdfTile.getByText('Beschreibung fehlt').count(), 0);
await shoot('pdf-tiles');
await pdfTile.getByRole('link').click();
await p.locator('h1').filter({ hasText: 'flyer-sommerfest.pdf' }).waitFor();
const pdfDetail = p.url();
const pdfLink = await p.getByLabel('Link zum PDF').inputValue();
const got = await p.request.get(pdfLink);
assert.equal(got.headers()['content-type'], 'application/pdf');
assert.ok((await got.body()).equals(flyer.buffer), 'byte for byte');
assert.equal(await p.getByRole('heading', { name: 'Beschreibung' }).count(), 0);
await shoot('pdf-detail');

// In a draft it is a link target of the text and the button block.
const blocks = [
  { type: 'heading', text: 'Sommerfest am Samstag' },
  { type: 'text', text: 'Alle Infos stehen im Flyer.' },
  { type: 'button', label: 'Flyer ansehen', url: 'https://example.test/sommerfest' },
];
const draftId = (await admin.post('campaigns', { betreff: 'Einladung zum Sommerfest', text: '', blocks })).id;
await p.goto(`${BASE}/admin/drafts/${draftId}`);
const mailBlocks = p.getByTestId('mail-canvas').getByTestId('mail-block');
const blockSettings = p.getByTestId('block-settings');
const picker = p.locator('[data-testid="media-picker"][data-state="open"]');
await mailBlocks.nth(2).click();
await blockSettings.getByRole('button', { name: 'PDF aus „Medien“ wählen' }).click();
await picker.getByRole('button', { name: /flyer-sommerfest\.pdf/ }).waitFor();
assert.equal(await picker.getByRole('listitem').count(), 1, 'only PDFs to choose from');
await shoot('pdf-picker');
await picker.getByRole('button', { name: /flyer-sommerfest\.pdf/ }).click();
const pdfAddress = await blockSettings.getByLabel('Link', { exact: true }).inputValue();
assert.match(pdfAddress, /\/media\/[\w-]+\/flyer-sommerfest\.pdf$/);
await blockSettings.getByText('Verlinkt ist „flyer-sommerfest.pdf“', { exact: false }).waitFor();
await shoot('pdf-button-block', { target: blockSettings });
await mailBlocks.nth(1).click();
const field = blockSettings.getByLabel('Text', { exact: true });
await field.evaluate((e) => e.setSelectionRange(e.value.indexOf('im Flyer'), e.value.indexOf('im Flyer') + 8));
await blockSettings.getByRole('button', { name: 'PDF verlinken' }).click();
await picker.getByRole('button', { name: /flyer-sommerfest\.pdf/ }).click();
assert.equal(await field.inputValue(), `Alle Infos stehen [im Flyer](${pdfAddress}).`);
await shoot('pdf-text-block', { target: blockSettings });
// The image block offers no PDF.
await p.getByTestId('save-state').filter({ hasText: /^Gespeichert/ }).waitFor();
// An open block hides the send column on the computer.
const panelDone = p.getByTestId('block-panel').getByRole('button', { name: 'Fertig' });
if (await panelDone.isVisible()) await panelDone.click();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Geschickt an .*\./).waitFor();
const mail = await (async () => {
  for (let i = 0; i < 100; i++) {
    const r = await (await fetch(`${MAILPIT_API}/api/v1/search?query=${encodeURIComponent('subject:"Einladung zum Sommerfest"')}`)).json();
    if (r.messages?.length) return (await fetch(`${MAILPIT_API}/api/v1/message/${r.messages[0].ID}`)).json();
    await new Promise((d) => setTimeout(d, 100));
  }
  throw new Error('test mail not found');
})();
assert.equal(mail.Attachments.length + mail.Inline.length, 0, 'never attached');
assert.equal(mail.HTML.split(`href="${pdfAddress}"`).length - 1, 2, mail.HTML);
const inbox = await context.newPage();
await inbox.goto(`${MAILPIT_API}/view/${mail.ID}.html`);
await inbox.getByRole('link', { name: 'Flyer ansehen' }).waitFor();
await shoot('pdf-mail', { page: inbox });
await inbox.close();

// ---------------------------------------------------------------- PDF: replace and delete say what happens
await p.goto(pdfDetail);
await p.locator('h1').filter({ hasText: 'flyer-sommerfest.pdf' }).waitFor();
const pdfFile = p.getByRole('main').locator('input[type=file]');
const restore = p.getByRole('button', { name: 'Frühere Fassung zurückholen' });
const secondFlyer = { ...flyer, buffer: Buffer.concat([flyer.buffer, Buffer.from('\n% second version\n')]) };
await pdfFile.setInputFiles(secondFlyer);
await p.getByText('Ersetzt. Der Link ist gleich geblieben. Schicken Sie für Entwürfe mit diesem PDF die Test-Mail neu.', { exact: true }).waitFor();
await shoot('pdf-replaced', { target: restore });
sql(`UPDATE campaigns SET status = 'done', finished_at = UTC_TIMESTAMP(3) WHERE id = ${Number(draftId)}`);
await p.reload();
await pdfFile.setInputFiles(flyer);
await dialog.getByText('PDF in verschickten Mails ersetzen?').waitFor();
await shoot('pdf-replace-confirm');
await dialog.getByRole('button', { name: 'Abbrechen' }).click();
await p.getByRole('button', { name: 'Löschen', exact: true }).click();
await dialog.getByText('Die Datei wird verwendet. Nach dem Löschen fehlt sie dort', { exact: false }).waitFor();
await shoot('pdf-delete-confirm');
await dialog.getByRole('button', { name: 'Trotzdem löschen' }).click();
await p.getByText('„flyer-sommerfest.pdf“ ist gelöscht.').waitFor();

// ---------------------------------------------------------------- PDF to choose from: loading, failed, none yet
const next = (await admin.post('campaigns', {
  betreff: 'Noch ohne PDF', text: '', blocks: [{ type: 'button', label: 'Flyer ansehen', url: 'https://example.test/flyer' }],
})).id;
await p.goto(`${BASE}/admin/drafts/${next}`);
await mailBlocks.nth(0).click();
let releasePicker;
const heldPicker = new Promise((done) => (releasePicker = done));
await p.route('**/admin/api/media', async (r) => { await heldPicker; await r.fulfill({ status: 500, contentType: 'application/json', body: '{}' }); });
await blockSettings.getByRole('button', { name: 'PDF aus „Medien“ wählen' }).click();
await picker.getByTestId('platzhalter').waitFor();
await shoot('pdf-picker-loading');
releasePicker();
await picker.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
await shoot('pdf-picker-error');
await p.unroute('**/admin/api/media');
await picker.getByRole('button', { name: 'Erneut versuchen' }).click();
await picker.getByText('Unter „Medien“ gibt es noch kein PDF.', { exact: false }).waitFor();
await shoot('pdf-picker-empty');
await p.keyboard.press('Escape');

// ---------------------------------------------------------------- storage (card 18296090): bar, almost full, full
const filler = (name, bytes) => {
  const buffer = Buffer.alloc(bytes, ' ');
  buffer.write('%PDF-1.4\n');
  return { filename: name, data: buffer.toString('base64') };
};
const storageUse = async () => (await (await p.request.get(`${BASE}/admin/api/media`)).json());
const firstNewsletter = Number(String(sql('SELECT MIN(id) FROM mandanten')).trim().split('\n').pop());
sql(`UPDATE mandanten SET storage_limit_mb = 5 WHERE id = ${firstNewsletter}`);
for (const name of ['preisliste.pdf', 'hausordnung.pdf']) await admin.post('media', filler(name, 1_200_000));
await p.goto(`${BASE}/admin/media`);
const storage = p.getByTestId('storage');
const meter = storage.getByRole('meter', { name: 'Belegter Speicher' });
const uploadButton = p.getByRole('button', { name: 'Hochladen', exact: true });
await storage.getByText('von 5 MB belegt', { exact: false }).waitFor();
assert.ok(Number(await meter.getAttribute('aria-valuenow')) < 90);
assert.equal(await storage.getByText('fast voll', { exact: false }).count(), 0, 'no hint below 90 %');
assert.ok(await uploadButton.isEnabled());
await shoot('media-storage', { caption: 'Medien. Hier prüfen: Der Balken oben zeigt den belegten Speicher.' });

let free = 5_000_000 - (await storageUse()).used_bytes;
await admin.post('media', filler('jahresprogramm.pdf', free - 300_000));
await p.reload();
await storage.getByText('Der Speicher ist fast voll.', { exact: false }).waitFor();
assert.ok(Number(await meter.getAttribute('aria-valuenow')) >= 90);
assert.ok(await uploadButton.isEnabled(), 'almost full still takes files');
await shoot('media-storage-almost-full', { caption: 'Medien. Hier prüfen: Ab 90 % steht ein gelber Hinweis unter dem Balken.' });
// A file that does not fit is explained in the upload dialog.
await uploadButton.click();
await dialog.locator('input[type=file]').setInputFiles({ name: 'fruehlingsfest.pdf', mimeType: 'application/pdf', buffer: Buffer.from(filler('x', 900_000).data, 'base64') });
await dialog.getByText('Die Datei passt nicht mehr in den Speicher', { exact: false }).waitFor();
await shoot('media-storage-does-not-fit', { caption: 'Medien → Hochladen. Hier prüfen: Die Meldung sagt, warum die Datei nicht passt und was hilft.' });
await dialog.getByRole('button', { name: 'Fertig' }).click();

free = 5_000_000 - (await storageUse()).used_bytes;
await admin.post('media', filler('rest.pdf', free));
await p.reload();
await storage.getByText('Der Speicher ist voll.', { exact: false }).waitFor();
assert.equal(await meter.getAttribute('aria-valuenow'), '100');
assert.ok(await uploadButton.isDisabled(), 'full locks the upload');
assert.ok(await storage.getByText('Gibt es keine', { exact: false }).isVisible(), 'says what helps when every file is used');
assert.ok(await storage.getByText('unter „Newsletter“ → „Bearbeiten“', { exact: false }).isVisible(), 'the operator learns where the limit is');
await shoot('media-storage-full', { caption: 'Medien. Hier prüfen: „Hochladen“ ist gesperrt, darunter steht, was hilft.' });
// Without the right to change media the page still says who can help.
await viewer.goto(`${BASE}/admin/media`);
await viewer.getByText('wer alle Newsletter verwaltet', { exact: false }).waitFor();
await shoot('media-storage-full-view-only', { page: viewer, caption: 'Medien ohne Änderungsrecht, Speicher voll. Hier prüfen: Der Satz sagt, wer helfen kann.' });
// The picker of the mail editor locks its upload the same way.
await p.goto(`${BASE}/admin/drafts/${next}`);
await mailBlocks.nth(0).click();
await blockSettings.getByRole('button', { name: 'PDF aus „Medien“ wählen' }).click();
await picker.getByText('Der Speicher ist voll.', { exact: false }).waitFor();
assert.ok(await picker.getByRole('button', { name: 'Hochladen' }).isDisabled());
await shoot('media-storage-picker-full', { caption: 'Entwurf → PDF wählen. Hier prüfen: Auch hier ist „Hochladen“ gesperrt.' });
await p.keyboard.press('Escape');

// The limit is set with the newsletter; only who manages all newsletters sees the field.
await p.goto(`${BASE}/admin/newsletter`);
await p.getByRole('button', { name: /bearbeiten$/ }).first().click();
const limit = dialog.getByLabel('Speicher für Bilder und PDFs (MB)');
assert.equal(await limit.inputValue(), '5');
await limit.fill('viel');
await dialog.getByRole('button', { name: 'Speichern' }).click();
await dialog.getByText('Bitte eine ganze Zahl von 1 bis 1.000.000 (MB) eingeben.').waitFor();
await shoot('media-storage-limit-error', { caption: 'Newsletter → Bearbeiten. Hier prüfen: Die Meldung beim Speicherfeld.' });
await limit.fill('500');
await shoot('media-storage-limit', { caption: 'Newsletter → Bearbeiten. Hier prüfen: Das Feld „Speicher für Bilder und PDFs“.' });
await dialog.getByRole('button', { name: 'Speichern' }).click();
await dialog.waitFor({ state: 'hidden' });
await p.goto(`${BASE}/admin/media`);
await storage.getByText('von 500 MB belegt', { exact: false }).waitFor();
assert.ok(await uploadButton.isEnabled());

assert.deepEqual(errors, []);
await browser.close();
console.log('Browser E2E (media) green.');
