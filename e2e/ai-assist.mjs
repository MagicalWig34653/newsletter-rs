// Browser E2E: AI help in the mail editor (card C9C4F5F2). Locked without a key (button + hint), set up on the page
// „Server“, then the three functions (write a mail, rework a text, repair HTML) as proposals with before and after,
// apply and discard, plain-words errors (server error, timeout), the daily limit. Claude is a fake
// (`e2e/claude-mock.mjs`); no real API call. Run through scripts/e2e.sh (sets BASE, VERWALTER_LINK, CLAUDE_MOCK, DB_*).
// With AI_ASSIST_IMAGES=<dir> it also writes the pictures of every state, light and dark, computer and phone.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { mailView, setScreenshotColorScheme } from '../scripts/browser-hilfen.mjs';

const { BASE, VERWALTER_LINK, CLAUDE_MOCK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', AI_ASSIST_IMAGES: IMAGES } = process.env;
assert.ok(BASE && VERWALTER_LINK && CLAUDE_MOCK && DB_CONTAINER && DB_NAME, 'BASE, VERWALTER_LINK, CLAUDE_MOCK, DB_CONTAINER or DB_NAME missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-N', '-e', statement]).toString().trim();
const DESKTOP = { width: 1440, height: 900 };
const PHONE = { width: 390, height: 844 };
const FAKE_KEY = 'sk-ant-fake-0123456789abcdefghij';

// The fake Claude: queue what the next call answers, read what it was asked.
const queue = (reply) => fetch(`${CLAUDE_MOCK}/__next`, { method: 'POST', body: JSON.stringify(reply) });
const asked = async () => (await fetch(`${CLAUDE_MOCK}/__requests`)).json();
const result = (text) => ({ text: `<result>${text}</result>` });

const browser = await chromium.launch();
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP });
const p = await context.newPage();
p.on('console', (m) => {
  if (m.type() !== 'error' || /status of (4|5)\d\d/.test(m.text())) return;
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
// A recipient exists: its address must never reach Claude.
sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('anna@example.test','subscribed','website',NOW(),UUID())`);

async function image(name) {
  if (!IMAGES) return;
  const before = p.viewportSize();
  for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE]]) {
    await p.setViewportSize(size);
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, scheme);
      await p.waitForTimeout(400);
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
  }
  await setScreenshotColorScheme(p, 'light');
  await p.setViewportSize(before);
}

const editor = p.getByTestId('mail-editor');
const canvas = p.getByTestId('mail-canvas');
const blocks = canvas.getByTestId('mail-block');
const mode = (name) => mailView(p, name);
const dialog = p.getByTestId('ai-assist');
// "KI-Hilfe" is one of the tools in "⋯" (card BB05585F).
const open = () => p.getByTestId('more-menu').getByTestId('ai-open');
const showMenu = async () => {
  if (!(await open().isVisible())) await p.getByRole('button', { name: 'Mehr', exact: true }).click();
  await open().waitFor();
};
const action = (name) => dialog.getByRole('group', { name: 'Was soll Claude tun?' }).getByRole('button', { name, exact: true });
const shows = (text) => canvas.getByText(text).first().waitFor();

// ---------------------------------------------------------------- Without a key: locked, with the hint
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByTestId('mail-empty').waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Sommerfest in der Beispielpraxis');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await showMenu();
assert.equal(await open().getAttribute('data-locked'), 'true', 'the button is locked without a key');
await open().getByText('In den Einstellungen einrichten').waitFor();
await image('gesperrt');
await showMenu();
await open().click();
await dialog.getByTestId('ai-locked').getByText(/In den Einstellungen einrichten/).first().waitFor();
await dialog.getByRole('link', { name: /Einstellungen „Server“ öffnen/ }).waitFor();
await image('gesperrt-dialog');
assert.equal((await asked()).length, 0, 'nothing is sent without a key');
await p.keyboard.press('Escape');

// ---------------------------------------------------------------- Set the key up on the page „Server“
await p.goto(`${BASE}/admin/server`);
const card = p.getByTestId('claude-settings');
const keyDialog = p.getByTestId('claude-dialog');
await card.getByText('Noch kein Schlüssel').waitFor();
await card.getByRole('button', { name: 'Einrichten …' }).click();
await keyDialog.getByLabel('Schlüssel von Claude').waitFor();
await image('einrichten-leer');
await keyDialog.getByLabel('Schlüssel von Claude').fill(FAKE_KEY);
await keyDialog.getByLabel('Vorschläge pro Person und Tag').fill('4');
await keyDialog.getByRole('button', { name: 'Speichern' }).click();
await keyDialog.waitFor({ state: 'detached' });
await card.getByText('Schlüssel gespeichert').waitFor();
await card.getByText(/· 4 Vorschläge pro Person am Tag/).waitFor();
await p.getByText(/Gespeichert\./).waitFor();
await card.getByRole('button', { name: 'Ändern …' }).click();
assert.equal(await keyDialog.getByLabel(/Neuer Schlüssel/).inputValue(), '', 'the key is never shown again');
await p.keyboard.press('Escape');
await keyDialog.waitFor({ state: 'detached' });
assert.ok(!(await p.content()).includes(FAKE_KEY), 'the key is nowhere on the page');
const stored = sql(`SELECT wert FROM einstellungen WHERE name = 'claude_api_key'`);
assert.ok(stored.startsWith('v1:') && !stored.includes(FAKE_KEY), 'the key is stored encrypted');
assert.equal(sql(`SELECT wert FROM einstellungen WHERE name = 'claude_daily_limit'`), '4');
await image('einrichten-gespeichert');

// ---------------------------------------------------------------- Write a mail: proposal, discard, then apply
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByTestId('mail-empty').waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Sommerfest in der Beispielpraxis');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await blocks.nth(0).click();
await p.getByLabel('Überschrift', { exact: true }).fill('Alte Überschrift');
await shows('Alte Überschrift');
await showMenu();
assert.equal(await open().getAttribute('data-locked'), null, 'the button is open with a key');
await showMenu();
await open().click();
await dialog.getByTestId('ai-usage').getByText('Heute genutzt: 0 von 4').waitFor();
await action('Mail neu schreiben').click();
await dialog.getByLabel('Was soll in der Mail stehen?').fill('Einladung zum Sommerfest am Samstag, freundlich und kurz, mit Knopf zur Anmeldung');
await image('formular');
const generated = [
  { type: 'heading', text: 'Wir laden Sie zum Sommerfest ein', align: 'left' },
  { type: 'text', text: 'Am Samstag feiern wir im Garten der Praxis.\n\nÜber **Ihren Besuch** freuen wir uns sehr.', align: 'left' },
  { type: 'button', label: 'Jetzt anmelden', url: 'https://example.test/sommerfest', align: 'center' },
];
await queue(result(JSON.stringify(generated)));
await dialog.getByTestId('ai-ask').click();
const after = dialog.getByTestId('ai-after');
await after.getByText('Wir laden Sie zum Sommerfest ein').waitFor();
await dialog.getByTestId('ai-before').getByText('Alte Überschrift').waitFor();
await image('vorschlag');
// Nothing changed yet: neither in the editor nor in the database.
assert.equal(await blocks.count(), 2);
await dialog.getByTestId('ai-discard').click();
await dialog.waitFor({ state: 'detached' });
await canvas.getByText('Alte Überschrift').first().waitFor();
assert.equal(await canvas.getByText('Wir laden Sie zum Sommerfest ein').count(), 0, 'discarded: nothing changed');

await showMenu();
await open().click();
await action('Mail neu schreiben').click();
await dialog.getByLabel('Was soll in der Mail stehen?').fill('Einladung zum Sommerfest');
await queue(result(JSON.stringify(generated)));
await dialog.getByTestId('ai-ask').click();
await after.getByText('Jetzt anmelden').waitFor();
await dialog.getByTestId('ai-apply').click();
await dialog.waitFor({ state: 'detached' });
await shows('Wir laden Sie zum Sommerfest ein');
assert.equal(await blocks.count(), 3, 'the proposal is in the mail');
await image('uebernommen');
await editor.getByRole('button', { name: 'Rückgängig' }).click();
await shows('Alte Überschrift');
assert.equal(await blocks.count(), 2, 'undo brings the old mail back');
await editor.getByRole('button', { name: 'Wiederholen' }).click();
await shows('Wir laden Sie zum Sommerfest ein');

// ---------------------------------------------------------------- Rework a text block: shorten
await blocks.nth(1).click();
await showMenu();
await open().click();
await dialog.getByTestId('ai-source').getByText(/Text: „Am Samstag feiern wir/).waitFor();
await dialog.getByRole('radio', { name: /Kürzen/ }).check();
await queue(result('Am Samstag feiern wir im Garten.'));
await dialog.getByTestId('ai-ask').click();
await dialog.getByTestId('ai-after').getByText('Am Samstag feiern wir im Garten.').waitFor();
await image('vorschlag-kuerzen');
await dialog.getByTestId('ai-apply').click();
await dialog.waitFor({ state: 'detached' });
await shows('Am Samstag feiern wir im Garten.');
assert.equal(await blocks.count(), 3, 'only the one text changed');

// ---------------------------------------------------------------- Errors in plain words, and nothing is used up
await showMenu();
await open().click();
await dialog.getByTestId('ai-usage').getByText('Heute genutzt: 3 von 4').waitFor();
await queue({ status: 500 });
await dialog.getByTestId('ai-ask').click();
await dialog.getByRole('alert').getByText(/nicht erreichbar/).waitFor();
assert.ok(!(await dialog.textContent()).includes('internal details'), 'no raw API text');
await image('fehler');
await dialog.getByTestId('ai-usage').getByText('Heute genutzt: 3 von 4').waitFor();
await queue({ status: 200, delay: 8000, text: result('zu spät').text });
await dialog.getByTestId('ai-ask').click();
await dialog.getByRole('alert').getByText(/nicht rechtzeitig/).waitFor({ timeout: 20000 });
await p.keyboard.press('Escape');

// ---------------------------------------------------------------- Repair HTML: only for pasted HTML
await mode('HTML');
await p.getByRole('button', { name: 'HTML bearbeiten …' }).click();
await p.getByRole('button', { name: 'In HTML umwandeln' }).click();
await p.locator('#mail-html').fill('<table><tr><td><h1 style="color:#0054a3">Hallo<p>Das Fest ist am Samstag');
await showMenu();
await open().click();
await action('HTML reparieren').click();
const fixed = '<table role="presentation" width="100%"><tr><td><h1 style="color:#0054a3">Hallo</h1><p>Das Fest ist am Samstag</p></td></tr></table>';
await queue(result(fixed));
await dialog.getByTestId('ai-ask').click();
await dialog.getByTestId('ai-after').getByText(/<\/table>/).waitFor();
await dialog.getByTestId('ai-before').getByText(/Das Fest ist am Samstag/).waitFor();
await image('vorschlag-html');
await dialog.getByTestId('ai-apply').click();
await dialog.waitFor({ state: 'detached' });
assert.equal(await p.locator('#mail-html').inputValue(), fixed);

// ---------------------------------------------------------------- Daily limit reached: asked 4 of 4
await showMenu();
await open().click();
await dialog.getByTestId('ai-usage').getByText(/Heute genutzt: 4 von 4\. Morgen geht es wieder\./).waitFor();
assert.ok(await dialog.getByTestId('ai-ask').isDisabled(), 'no more questions today');
await image('limit');
await p.keyboard.press('Escape');

// ---------------------------------------------------------------- What reached Claude: the key, the content, no recipients
const calls = await asked();
assert.equal(calls.length, 6, 'one call per answer, nothing else');
for (const c of calls) {
  assert.equal(c.key, FAKE_KEY);
  const text = JSON.stringify(c.body);
  assert.ok(!text.includes('anna@example.test') && !text.includes('redaktion@example.test'), 'no recipient data');
}
assert.equal(calls[0].body.model, 'claude-sonnet-5-6');
assert.ok(JSON.stringify(calls[0].body).includes('Sommerfest'));

// ---------------------------------------------------------------- Every offered model, chosen on „Server“, answers
// A value saved by an older version moves on to the successor.
sql(`INSERT INTO einstellungen (name,wert,geaendert_am) VALUES ('claude_model','claude-opus-5-5',NOW()) ON DUPLICATE KEY UPDATE wert=VALUES(wert)`);
await p.goto(`${BASE}/admin/server`);
await card.getByText(/· Opus 5\.6 ·/).waitFor();
for (const [model, short] of [['claude-sonnet-5-6', 'Sonnet 5.6'], ['claude-opus-5-6', 'Opus 5.6'], ['claude-haiku-5-5', 'Haiku 5.5']]) {
  await p.goto(`${BASE}/admin/server`);
  await card.getByRole('button', { name: 'Ändern …' }).click();
  const select = keyDialog.getByLabel('Modell');
  assert.deepEqual(await select.locator('option').evaluateAll((o) => o.map((e) => e.value)), ['claude-sonnet-5-6', 'claude-opus-5-6', 'claude-haiku-5-5']);
  await select.selectOption(model);
  await keyDialog.getByLabel('Vorschläge pro Person und Tag').fill('20');
  await image(`modell-wahl-${model}`);
  await keyDialog.getByRole('button', { name: 'Speichern' }).click();
  await keyDialog.waitFor({ state: 'detached' });
  await card.getByText(new RegExp(`· ${short.replace('.', '\\.')} ·`)).waitFor();
  await image(`modell-gespeichert-${model}`);
  await p.goto(`${BASE}/admin/drafts/new`);
  await p.getByTestId('mail-empty').waitFor();
  await showMenu();
await open().click();
  await action('Mail neu schreiben').click();
  await dialog.getByLabel('Was soll in der Mail stehen?').fill('Einladung zum Sommerfest');
  await queue(result(JSON.stringify([{ type: 'heading', text: `Antwort mit ${short}`, align: 'left' }])));
  await dialog.getByTestId('ai-ask').click();
  await dialog.getByTestId('ai-after').getByText(`Antwort mit ${short}`).waitFor();
  assert.equal((await asked()).at(-1).body.model, model);
  await image(`modell-antwort-${model}`);
  await p.keyboard.press('Escape');
}

// ---------------------------------------------------------------- An answer for a closed window is discarded (card DB4F2490)
// The request whose answer is still on its way: `arrived()` says whether it is already there.
async function askSlowly() {
  const sent = p.waitForRequest((r) => r.method() === 'POST' && r.url().endsWith('/ai-assist'));
  await dialog.getByTestId('ai-ask').click();
  const request = await sent;
  let there = false;
  const response = request.response().then((r) => ((there = true), r));
  return { arrived: () => there, done: async () => { await (await response).finished(); await p.waitForTimeout(1000); } };
}
const close = async () => {
  await p.keyboard.press('Escape');
  await dialog.waitFor({ state: 'detached' });
};
const reopen = async () => {
  await showMenu();
  await open().click();
  await dialog.waitFor();
};
const oldMail = [{ type: 'heading', text: 'Alte Antwort, die niemand mehr will', align: 'left' }];
const noOldAnswer = async (why) => {
  assert.equal(await dialog.getByTestId('ai-result').count(), 0, why);
  assert.ok(!(await dialog.textContent()).includes('Alte Antwort'), why);
};

await p.goto(`${BASE}/admin/drafts/new`);
await p.getByTestId('mail-empty').waitFor();
await p.getByRole('textbox', { name: 'Betreff' }).fill('Sommerfest in der Beispielpraxis');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
await reopen();
await action('Mail neu schreiben').click();
await dialog.getByLabel('Was soll in der Mail stehen?').fill('Einladung zum Sommerfest');
await queue(result(JSON.stringify(generated)));
await dialog.getByTestId('ai-ask').click();
await dialog.getByTestId('ai-apply').click();
await dialog.waitFor({ state: 'detached' });
await shows('Wir laden Sie zum Sommerfest ein');
const mailText = await canvas.innerText();

// The case of the card: ask for a whole mail, close while Claude works, choose a paragraph, open again.
await reopen();
await action('Mail neu schreiben').click();
await dialog.getByLabel('Was soll in der Mail stehen?').fill('Bitte alles neu, mit Hinweis auf den Parkplatz');
await queue({ ...result(JSON.stringify(oldMail)), delay: 3000 });
let slow = await askSlowly();
await dialog.getByTestId('ai-waiting').waitFor();
await close();
await blocks.nth(1).click();
await reopen();
assert.ok(!slow.arrived(), 'the window is open again before the old answer is there');
await dialog.getByTestId('ai-source').getByText(/Text: „Am Samstag feiern wir/).waitFor();
await slow.done();
await noOldAnswer('the old answer does not appear in the new window');
await dialog.getByTestId('ai-source').getByText(/Text: „Am Samstag feiern wir/).waitFor();
assert.equal(await canvas.innerText(), mailText, 'the mail is as it was');
await image('neu-geoeffnet');
// What was typed into the window is still there, too.
await action('Mail neu schreiben').click();
assert.equal(await dialog.getByLabel('Was soll in der Mail stehen?').inputValue(), 'Bitte alles neu, mit Hinweis auf den Parkplatz');

// A new question while the old one still runs: the old answer must not take its place.
await queue({ ...result(JSON.stringify(oldMail)), delay: 1500 });
slow = await askSlowly();
await close();
await reopen();
await action('Mail neu schreiben').click();
await queue({ ...result(JSON.stringify([{ type: 'heading', text: 'Neue Antwort', align: 'left' }])), delay: 3000 });
const fresh = await askSlowly();
assert.ok(!slow.arrived(), 'the new question is out before the old answer is there');
await slow.done();
await dialog.getByTestId('ai-waiting').waitFor();
await noOldAnswer('the old answer does not replace the waiting of the new question');
await fresh.done();
await dialog.getByTestId('ai-after').getByText('Neue Antwort').waitFor();
await close();

// A late error belongs to the closed window as well.
await reopen();
await action('Mail neu schreiben').click();
await queue({ status: 500, delay: 2000 });
slow = await askSlowly();
await close();
await reopen();
assert.ok(!slow.arrived(), 'the window is open again before the old error is there');
await slow.done();
assert.equal(await dialog.getByRole('alert').count(), 0, 'no old error in the new window');

// The answer is there, only its preview is still being built: closing discards it, too.
await action('Mail neu schreiben').click();
let release;
const held = new Promise((done) => (release = done));
let building;
const asksPreview = new Promise((done) => (building = done));
await p.route('**/mail-blocks/render', async (route) => {
  if (!route.request().postData()?.includes('Alte Antwort')) return route.continue();
  building();
  await held;
  await route.continue();
});
await queue(result(JSON.stringify(oldMail)));
await dialog.getByTestId('ai-ask').click();
await asksPreview;
await close();
await reopen();
const built = p.waitForResponse((r) => r.url().endsWith('/mail-blocks/render') && r.request().postData()?.includes('Alte Antwort'));
release();
await (await built).finished();
await p.waitForTimeout(1000);
await noOldAnswer('the old preview does not appear in the new window');
await p.unroute('**/mail-blocks/render');
await close();
assert.equal(await canvas.innerText(), mailText, 'the mail is as it was');

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
console.log('Browser E2E AI help: green');
