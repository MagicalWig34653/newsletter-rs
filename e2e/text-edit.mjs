// Browser E2E: "Text ändern" (card 51A9F673). A mail pasted from another program: click into a text, type, change a
// link; the test mail in Mailpit shows the new text and the rest of the HTML as it was. Typed markup stays text,
// a script address is refused, each change can be taken back, the mail's own script never runs.
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK).
// With TEXT_EDIT_IMAGES=<dir> it also writes the pictures of every state, light and dark, computer and phone.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { blockPalette, fromMenu, mailJa, mailView, mailWidth, menuEntries, plainVersion, warte } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', TEXT_EDIT_IMAGES: IMAGES } = process.env;
assert.ok(BASE && API && VERWALTER_LINK, 'BASE, MAILPIT_API or VERWALTER_LINK missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const EDITOR = 'redaktion@example.test';
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
// As another program writes it: table layout, styles, an Outlook comment, entities, and a script that must not run.
const FOREIGN = `<!DOCTYPE html>
<html><head><style>body{margin:0;background:#f4f1ea}td{font-family:Georgia,serif}</style></head>
<body><!--[if mso]><table><tr><td><![endif]-->
<table role="presentation" width="100%" style="max-width:600px;margin:0 auto;background:#ffffff"><tr><td style="padding:32px;color:#1f2937">
    <h1 style="margin:0 0 16px;font-size:26px;color:#0054a3">Sprechstunde im Winter</h1>
    <p style="font-size:16px;line-height:1.6">Liebe Patientinnen &amp; Patienten,
    ab Montag gelten neue Zeiten: vormittags 8 bis 12 Uhr.</p>
    <p style="font-size:16px;line-height:1.6">Ihr Team der Beispielpraxis</p>
    <p><a href="https://example.test/zeiten?jahr=2027&amp;ort=1" style="display:inline-block;padding:10px 18px;background:#0054a3;color:#ffffff;text-decoration:none;border-radius:4px">Alle Zeiten ansehen</a></p>
</td></tr></table><!--[if mso]></td></tr></table><![endif]--><script>document.title = 'script ran'</script></body></html>`;

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP });
const p = await context.newPage();
p.on('console', (m) => {
  if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
  // The mail's own script is blocked on purpose (no allow-scripts, policy without scripts).
  if (/Blocked script execution|Content Security Policy/.test(m.text())) return;
  errors.push(m.text());
});
p.on('pageerror', (e) => errors.push(String(e)));
// The page's own questions ("really drop this?"): answered per step.
let confirmAnswer = () => true;
p.on('dialog', (d) => void (confirmAnswer(d.message()) ? d.accept() : d.dismiss()));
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

const state = p.getByTestId('save-state');
const saved = () => state.filter({ hasText: /^Gespeichert/ }).waitFor();
const editRegion = p.getByRole('region', { name: 'Text ändern' });
const frame = p.frameLocator('iframe[title="Mail zum Ändern"]');
const place = (text) => frame.locator('[data-edit-text]').filter({ hasText: text }).first();
const changes = p.getByTestId('text-edit-changes');

async function image(name, sizes = [['rechner', DESKTOP], ['handy', PHONE]], show = null, block = 'center') {
  if (!IMAGES) return;
  const before = p.viewportSize();
  for (const [device, size] of sizes) {
    await p.setViewportSize(size);
    await mailWidth(p, device === 'handy' ? 'Handy' : 'Rechner');
    await frame.locator('[data-edit-text]').first().waitFor();
    // The part the picture is about in the middle of the screen.
    if (show) await show.evaluate((e, block) => e.scrollIntoView({ block }), block);
    for (const scheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: scheme });
      await warte(300);
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(before);
  await mailWidth(p, 'Rechner');
}

// ---------------------------------------------------------------- A draft with HTML from another program
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByRole('textbox', { name: 'Betreff' }).fill('Neue Sprechzeiten im Winter');
await (await plainVersion(p)).fill('Liebe Patientinnen und Patienten,\n\nab Montag gelten neue Zeiten: vormittags 8 bis 12 Uhr.\n\nIhr Team der Beispielpraxis');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const mode = (name) => mailView(p, name);
assert.ok(!(await menuEntries(p)).includes('Text ändern'), 'no "Text ändern" before the mail has HTML');
await mode('HTML');
await p.getByLabel('HTML der Mail').fill(FOREIGN);
await saved();

// ------------------------------------------------------------ Switch to "Text ändern": only texts and links are marked
await mode('Text ändern');
await editRegion.waitFor();
// Lino 21.12.: no bold or italics here; the page says where they are before anyone looks for them.
await editRegion.getByText('Fett und Kursiv gehen unter „HTML“.').waitFor();
await place('Sprechstunde im Winter').waitFor();
assert.equal(await frame.locator('[data-edit-text]').count(), 4, 'heading, two paragraphs and the link label');
assert.equal(await frame.locator('[data-edit-text]').first().getAttribute('contenteditable'), 'true');
assert.equal(await frame.locator('h1').evaluate((h) => getComputedStyle(h).color), 'rgb(0, 84, 163)', 'mail styles apply');
assert.equal(await place('ab Montag gelten').evaluate((e) => getComputedStyle(e).whiteSpace), 'normal', 'source line breaks stay invisible');
assert.notEqual(await frame.locator('html').evaluate((d) => d.ownerDocument.title), 'script ran', 'the mail script never runs');
// The picture starts at the hint above the mail, so the mail itself is in view on the phone too.
await image('text-aendern-offen', undefined, editRegion, 'start');

// ---------------------------------------------------------------- Type into a text; markup typed in stays text
const paragraph = place('ab Montag gelten');
await paragraph.click();
await p.keyboard.press('ControlOrMeta+A');
await p.keyboard.press('ControlOrMeta+B'); // no bold: the text stays plain text, and the page says why
const blocked = p.getByTestId('text-edit-blocked');
await blocked.filter({ hasText: 'Fett und Kursiv gehen unter „HTML“' }).waitFor();
await p.keyboard.press('ControlOrMeta+I');
await blocked.filter({ hasText: 'Fett und Kursiv gehen unter „HTML“' }).waitFor();
assert.equal(await blocked.getAttribute('role'), 'status', 'the reason is read out');
await p.keyboard.type('Liebe Patientinnen & Patienten, ab Dienstag gelten <b>neue</b> Zeiten: vormittags 8 bis 12 Uhr.');
await p.keyboard.press('Enter'); // one text stays one text
await blocked.filter({ hasText: 'Ein Text bleibt ein Absatz' }).waitFor();
assert.equal(await frame.locator('[data-edit-text] :is(br, div, b, strong, span)').count(), 0, 'neither Enter nor bold adds markup');
await changes.getByText('Geändert: 1 Text').waitFor();
await saved();
// The text version does not have this passage word for word: the page says so.
await editRegion.getByText('so nicht in der Fassung ohne Gestaltung').waitFor();
await image('text-aendern-gesperrt', undefined, editRegion, 'start');
if (IMAGES) await place('ab Dienstag gelten').click();
// Typing again clears the reason for the blocked key.
await p.keyboard.type(' ');
await p.keyboard.press('Backspace');
await p.waitForFunction(() => document.querySelector('[data-testid="text-edit-blocked"]')?.textContent === '');
// The hint leads to the field it names.
assert.equal(await editRegion.getByText('Feld „Text“').count(), 0, 'the field is called "Fassung ohne Gestaltung"');
await editRegion.getByRole('button', { name: 'Zur Fassung ohne Gestaltung' }).click();
assert.equal(await p.evaluate(() => document.activeElement?.id), 'text', 'the text version has the focus');

// ---------------------------------------------------------------- Change a heading and take it back
await place('Sprechstunde im Winter').click();
// Caret to the end of the heading (End does not move the caret on macOS).
await place('Sprechstunde im Winter').evaluate((e) => e.ownerDocument.getSelection().collapse(e, e.childNodes.length));
await p.keyboard.type(' 2027');
await changes.getByText('Geändert: 2 Texte').waitFor();
await changes.getByRole('listitem').filter({ hasText: 'Sprechstunde im Winter 2027' }).getByRole('button', { name: 'Zurücknehmen' }).click();
await changes.getByText('Geändert: 1 Text').waitFor();
assert.equal(await frame.locator('h1').innerText(), 'Sprechstunde im Winter');
await saved();

// ---------------------------------------------------------------- Change a link: a script address is refused
await frame.getByRole('link', { name: 'Alle Zeiten ansehen' }).click();
const linkField = p.getByLabel('Link-Adresse von „Alle Zeiten ansehen“');
await linkField.waitFor();
assert.equal(await linkField.inputValue(), 'https://example.test/zeiten?jahr=2027&ort=1');
await linkField.fill('javascript:alert(1)');
await p.getByRole('alert').filter({ hasText: 'keine Link-Adresse' }).waitFor();
await image('text-aendern-link-fehler', [['rechner', DESKTOP]]);
await linkField.fill('https://example.test/winter');
await changes.getByText('Geändert: 1 Text, 1 Link').waitFor();
await p.getByRole('alert').filter({ hasText: 'keine Link-Adresse' }).waitFor({ state: 'detached' });
await saved();
// A long address breaks at the edge only, never in the middle of "https".
assert.equal(
  await changes.getByRole('listitem').filter({ hasText: 'Link' }).locator('span').first().evaluate((e) => getComputedStyle(e).wordBreak),
  'normal',
);
// The list with its whole hint about the text version in view.
await image('text-aendern-geaendert', undefined, editRegion.getByRole('button', { name: 'Zur Fassung ohne Gestaltung' }));
await p.getByRole('button', { name: 'Fertig' }).click();

// ---------------------------------------------------------------- The test mail shows the new text, the rest unchanged
await mode('HTML');
const html = await p.getByLabel('HTML der Mail').inputValue();
const expected = FOREIGN.replace(
  'Liebe Patientinnen &amp; Patienten,\n    ab Montag gelten neue Zeiten: vormittags 8 bis 12 Uhr.',
  'Liebe Patientinnen &amp; Patienten, ab Dienstag gelten &lt;b&gt;neue&lt;/b&gt; Zeiten: vormittags 8 bis 12 Uhr.',
).replace('https://example.test/zeiten?jahr=2027&amp;ort=1', 'https://example.test/winter');
assert.equal(html, expected, 'only the typed text and the link changed');
await mode('Text ändern');
await place('ab Dienstag gelten').waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
let mailHtml = '';
for (let i = 0; i < 200 && !mailHtml; i++) {
  const sr = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
  const m = (sr.messages ?? []).find((x) => x.Subject.includes('Neue Sprechzeiten im Winter'));
  if (m) mailHtml = (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).HTML.replaceAll('\r\n', '\n');
  else await warte(100);
}
assert.ok(mailHtml, 'test mail in Mailpit');
const body = expected.slice(expected.indexOf('<!--[if mso]><table>'), expected.indexOf('<!--[if mso]></td>'));
assert.ok(mailHtml.includes(body), `test mail has the changed mail byte for byte:\n${mailHtml}`);

// ---------------------------------------------------------------- Phone: the same mode, the mail at phone width
await p.setViewportSize(PHONE);
await mailWidth(p, 'Handy');
await place('ab Dienstag gelten').waitFor();
// The frame is as tall as the mail: nothing to scroll inside it.
const scrollsInside = () =>
  p.locator('iframe[title="Mail zum Ändern"]').evaluate((f) => f.contentDocument.documentElement.scrollHeight - f.clientHeight);
let inner = await scrollsInside();
for (let i = 0; i < 20 && inner > 1; i++) inner = (await warte(100), await scrollsInside());
assert.ok(inner <= 1, `the mail scrolls inside its frame by ${inner} px`);
const overflow = await p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
assert.ok(overflow <= 0, `the page is wider than the phone by ${overflow} px`);

// ---------------------------------------------------------------- A mail longer than the screen: the reason stays in view
// Typing far down in the mail: the reason for a blocked key shows where one looks, not above the mail out of sight.
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByRole('textbox', { name: 'Betreff' }).fill('Jahresrückblick der Beispielpraxis');
await (await plainVersion(p)).fill('Unser Jahr in vielen Absätzen.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await mode('HTML');
const paragraphs = Array.from({ length: 24 }, (_, i) => `<p style="margin:0 0 16px">Absatz ${i + 1}: Neues aus der Praxis, Sprechzeiten, Team und Termine im Überblick.</p>`).join('\n');
await p.getByLabel('HTML der Mail').fill(`<html><body><table role="presentation" width="100%"><tr><td style="padding:24px;font-family:Georgia,serif">\n<h1>Unser Jahr</h1>\n${paragraphs}\n</td></tr></table></body></html>`);
await saved();
await mode('Text ändern');
const lastParagraph = place('Absatz 24:');
await lastParagraph.waitFor();
for (const [device, size] of [['handy', PHONE], ['rechner', DESKTOP]]) {
  await p.setViewportSize(size);
  await mailWidth(p, device === 'handy' ? 'Handy' : 'Rechner');
  const reason = p.getByTestId('text-edit-blocked').filter({ hasText: 'Ein Text bleibt ein Absatz' });
  // In the middle of the mail the line below it is far out of view: the reason stays at the bottom of the window.
  const middle = place('Absatz 12:');
  await middle.evaluate((e) => e.scrollIntoView({ block: 'center' }));
  await middle.click();
  await p.keyboard.press('Enter');
  await reason.waitFor();
  const inMiddle = await reason.boundingBox();
  assert.ok(inMiddle && inMiddle.y >= 0 && inMiddle.y + inMiddle.height <= size.height, `${device}: the reason is in view mid-mail (${JSON.stringify(inMiddle)})`);
  await p.keyboard.type('x');
  await p.keyboard.press('Backspace');
  await lastParagraph.evaluate((e) => e.scrollIntoView({ block: 'center' }));
  await lastParagraph.click();
  await p.keyboard.press('Enter');
  await reason.waitFor();
  const box = await reason.boundingBox();
  const frameTop = await p.locator('iframe[title="Mail zum Ändern"]').evaluate((f) => f.getBoundingClientRect().top);
  assert.ok(frameTop < 0, `${device}: the mail is longer than the screen and scrolled (frame top ${frameTop})`);
  assert.ok(box && box.y >= 0 && box.y + box.height <= size.height, `${device}: the reason is in view (${JSON.stringify(box)})`);
  if (IMAGES) {
    for (const scheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: scheme });
      await warte(300);
      // Desktop: only the column with the mail, so the picture stays small (the sidebar adds nothing here).
      const column = device === 'rechner' ? await editRegion.boundingBox() : null;
      const clip = column ? { x: Math.max(0, column.x - 16), y: 0, width: column.width + 32, height: size.height } : undefined;
      await p.screenshot({ path: `${IMAGES}/text-aendern-gesperrt-lang-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, clip });
    }
    await p.emulateMedia({ colorScheme: 'light' });
  }
  // Typing again clears it.
  await p.keyboard.type('x');
  await p.waitForFunction(() => document.querySelector('[data-testid="text-edit-blocked"]')?.textContent === '');
  await p.keyboard.press('Backspace');
}

// ---------------------------------------------------------------- A mail from blocks: fix a typo right in the mail
await p.setViewportSize(DESKTOP);
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByRole('textbox', { name: 'Betreff' }).fill('Grippeimpfung im Herbst');
await p.getByRole('button', { name: 'Überschrift und Text' }).click();
const canvas = p.getByTestId('mail-canvas');
const blocks = canvas.getByTestId('mail-block');
const settings = p.getByTestId('block-settings');
await blocks.nth(0).click();
await settings.getByRole('textbox', { name: 'Überschrift' }).fill('Grippeimpfnug im Herbst');
await blocks.nth(1).click();
const MARKUP = 'Liebe Patientinnen und Patienten,\nab Montag impfen wir **ohne Termin**, *vormittags* und nachmitags.\n\n- [Alle Zeiten](https://example.test/zeiten)\n- Impfpass mitbringen';
await settings.getByRole('textbox', { name: 'Text' }).fill(MARKUP);
await (await blockPalette(p)).getByRole('button', { name: /^Knopf/ }).click();
await settings.getByLabel('Beschriftung').fill('Termin buchem');
await settings.getByLabel('Link', { exact: true }).fill('https://example.test/termin');
await canvas.getByRole('link', { name: 'Termin buchem' }).waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await blocks.nth(2).waitFor();
await mode('Text ändern');
await place('Grippeimpfnug').waitFor();
await editRegion.getByText('Fett, Kursiv, Links und Listen bleiben erhalten.').waitFor();
await image('bausteine-vorher', undefined, editRegion, 'start');

// Replaces one word of a place, the way a person does it: mark it and type.
async function fix(text, wrong, right) {
  await place(text).evaluate((e, wrong) => {
    const node = e.firstChild;
    const at = node.data.indexOf(wrong);
    e.focus();
    e.ownerDocument.getSelection().setBaseAndExtent(node, at, node, at + wrong.length);
  }, wrong);
  await p.keyboard.type(right);
}
await fix('Grippeimpfnug', 'Grippeimpfnug', 'Grippeimpfung');
await fix('nachmitags', 'nachmitags', 'nachmittags');
await fix('ohne Termin', 'Termin', 'Anmeldung');
await fix('Impfpass mitbringen', 'mitbringen', 'nicht vergessen');
await fix('Termin buchem', 'buchem', 'buchen');
await changes.getByText('Geändert: 5 Texte').waitFor();
await saved();
// The toolbar takes it back and brings it again, like any other change of the mail.
const toolbar = p.getByTestId('mail-editor').getByRole('group', { name: 'Rückgängig' });
await toolbar.getByRole('button', { name: 'Rückgängig', disabled: false }).waitFor();
await saved();
await image('bausteine-geaendert', undefined, editRegion, 'start');
if (IMAGES) await image('bausteine-liste', [['rechner', DESKTOP]], changes);

// The button's address is changed right in the mail too.
await frame.getByRole('link', { name: 'Termin buchen' }).click();
await p.getByLabel('Link-Adresse von „Termin buchen“').fill('https://example.test/termine');
await changes.getByText('Geändert: 5 Texte, 1 Link').waitFor();
await image('bausteine-link', undefined, p.getByLabel('Link-Adresse von „Termin buchen“'));
await p.getByRole('button', { name: 'Fertig' }).click();
await saved();

// A real double click on a link or the button marks the word under the mouse: nothing moves the mail after the
// first click, so the second one hits the same place.
for (const [label, at, word] of [
  ['Termin buchen', 0.7, 'holen'],
  ['Alle Zeiten', 0.8, 'Daten'],
]) {
  const link = frame.getByRole('link', { name: label });
  await link.scrollIntoViewIfNeeded();
  const before = await link.boundingBox();
  await p.mouse.dblclick(before.x + before.width * at, before.y + before.height / 2, { delay: 40 });
  await warte(900);
  await p.keyboard.type(word);
  const [first] = label.split(' ');
  await frame.getByRole('link', { name: `${first} ${word}` }).waitFor({ timeout: 3000 });
  // Typed back by hand: „Zurücknehmen“ would go back to before the typo was fixed.
  await fix(`${first} ${word}`, word, label.slice(first.length + 1));
  await frame.getByRole('link', { name: label }).waitFor({ timeout: 3000 });
  const done = p.getByRole('button', { name: 'Fertig' });
  if (await done.count()) await done.click();
  await saved();
}

// Characters that would change the formatting are refused and said so; the block stays as it was.
await fix('Liebe Patientinnen', 'Liebe', '**Liebe**');
await editRegion.getByText('würde die Formatierung verändern').waitFor();
assert.equal(await editRegion.getByRole('button', { name: 'Erneut versuchen' }).count(), 0, 'trying the same input again is not offered');
// While something is refused, nothing claims to be stored and no mail goes out with the old words.
const release = p.locator('.draft-release');
const testButton = release.getByRole('button', { name: 'Test-Mail an mich' });
await testButton.waitFor({ timeout: 3000 });
assert.ok(await testButton.isDisabled(), 'no test mail while a change is not stored');
assert.equal(await p.getByLabel('Code aus der Test-Mail').count(), 0, 'no release while a change is not stored');
await release.getByText('unter „Text ändern“').waitFor({ timeout: 3000 });
await state.filter({ hasText: 'Nicht gespeichert' }).waitFor({ timeout: 3000 });
// On a phone the state stays in the head of the page.
await p.setViewportSize(PHONE);
await state.filter({ hasText: 'Nicht gespeichert' }).waitFor({ state: 'visible' });
await p.setViewportSize(DESKTOP);
await image('bausteine-abgelehnt', undefined, editRegion, 'start');
if (IMAGES) await image('bausteine-abgelehnt-versand', [['handy', PHONE]], release);
// Another way of working would drop what is not stored: the page asks first, and "no" keeps everything.
let asked = '';
confirmAnswer = (message) => ((asked = message), false);
await mode('Gestalten');
await warte(300);
assert.match(asked, /noch nicht gespeichert/, 'asked before the typed words are dropped');
assert.ok(await editRegion.isVisible(), 'still in "Text ändern"');
await place('**Liebe**').waitFor({ timeout: 3000 });
confirmAnswer = () => true;
await changes.getByRole('listitem').filter({ hasText: 'Liebe Patientinnen' }).getByRole('button', { name: 'Zurücknehmen' }).click();
await editRegion.getByText('würde die Formatierung verändern').waitFor({ state: 'detached' });

// Typing and switching the way of working at once: what was typed is not lost.
await fix('Grippeimpfung', 'Herbst', 'Oktober');
await mode('Gestalten');
await canvas.getByRole('heading', { name: 'Grippeimpfung im Oktober' }).waitFor({ timeout: 5000 });
await mode('Text ändern');
await fix('Grippeimpfung', 'Oktober', 'Herbst');
await mode('Gestalten');
await canvas.getByRole('heading', { name: 'Grippeimpfung im Herbst' }).waitFor({ timeout: 5000 });
await saved();
await mode('Text ändern');

// The blocks are still blocks, with the formatting of before.
const FIXED = MARKUP.replace('nachmitags', 'nachmittags').replace('ohne Termin', 'ohne Anmeldung').replace('mitbringen', 'nicht vergessen');
await mode('Gestalten');
await p.reload();
await blocks.nth(2).waitFor();
assert.equal(await blocks.count(), 3, 'still three blocks');
await blocks.nth(0).click();
assert.equal(await settings.getByRole('textbox', { name: 'Überschrift' }).inputValue(), 'Grippeimpfung im Herbst');
await blocks.nth(1).click();
assert.equal(await settings.getByRole('textbox', { name: 'Text' }).inputValue(), FIXED, 'bold, italics, link and list stay');
await blocks.nth(2).click();
assert.equal(await settings.getByLabel('Beschriftung').inputValue(), 'Termin buchen');
assert.equal(await settings.getByLabel('Link', { exact: true }).inputValue(), 'https://example.test/termine');

// An open block takes the place of the send card; "Fertig" brings it back.
await p.getByTestId('block-panel').getByRole('button', { name: 'Fertig' }).click();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
let sent = null;
for (let i = 0; i < 200 && !sent; i++) {
  const sr = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${EDITOR}"`)}`)).json();
  const m = (sr.messages ?? []).find((x) => x.Subject.includes('Grippeimpfung im Herbst'));
  if (m) sent = await (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
  else await warte(100);
}
assert.ok(sent, 'test mail of the block mail in Mailpit');
for (const [part, expected] of [
  ['HTML', ['Grippeimpfung im Herbst', '<strong>ohne Anmeldung</strong>', '<em>vormittags</em> und nachmittags.', 'Impfpass nicht vergessen</li>', 'Termin buchen</a>']],
  ['Text', ['Grippeimpfung im Herbst', 'ohne Anmeldung', 'nachmittags', 'Impfpass nicht vergessen', 'Termin buchen: https://example.test/termine']],
])
  for (const words of expected) assert.ok(sent[part].includes(words), `${part} of the test mail has "${words}":\n${sent[part]}`);

// ---------------------------------------------------------------- An HTML piece: its words change in the mail, no code
// A numbered list is no block: converting keeps it as an HTML piece.
const NUMBERED = `<html><body><table role="presentation" width="100%" style="max-width:600px;margin:0 auto;background:#ffffff"><tr><td style="padding:24px;font-family:Arial,sans-serif;color:#1f2937">
<h1>Unsere Sprechzeiten</h1>
<p>Ab Januar gelten in der Beispielpraxis neue Zeiten.</p>
<ol style="padding:12px 12px 12px 32px;background:#eef4fb">
<li><strong>Vormittags:</strong> Montag bis Freitag, 8 bis 12 Uhr</li>
<li><strong>Nachmittags:</strong> Dienstag, 14 bis 17 Uhr</li>
</ol>
</td></tr></table></body></html>`;
const POINTER = 'Wörter und Links darin ändern Sie unter „Text ändern“.';
await p.setViewportSize(DESKTOP);
await p.goto(`${BASE}/admin/drafts/new`);
await p.getByRole('textbox', { name: 'Betreff' }).fill('Neue Zeiten ab Januar');
await (await plainVersion(p)).fill('Unsere Sprechzeiten');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
await mode('HTML');
await p.getByLabel('HTML der Mail').fill(NUMBERED);
await saved();
await mode('Text ändern');
await fromMenu(p, 'In Bausteine umwandeln …');
await p.getByTestId('convert-take').click();
const piece = blocks.filter({ hasText: 'Dienstag, 14 bis 17 Uhr' });
await piece.click();
// A click on the piece says where its words are changed, so nobody has to touch the code.
await settings.getByText(POINTER).waitFor({ timeout: 5000 });
const code = settings.getByLabel('HTML dieses Stücks');
const before = await code.inputValue();
await saved();

// Pictures of a state, light and dark, computer and phone; `prepare` brings it up again after the size changed.
async function shots(name, desktop, prepare) {
  if (!IMAGES) return;
  for (const [device, size] of [['rechner', desktop], ['handy', PHONE]]) {
    await p.setViewportSize(size);
    await prepare(device);
    for (const scheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: scheme });
      await warte(600);
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}
await shots('stueck-angeklickt', DESKTOP, () => settings.getByText(POINTER).evaluate((e) => e.closest('section').scrollIntoView({ block: 'center' })));

await mode('Text ändern');
await place('Dienstag, 14 bis 17 Uhr').waitFor();
await fix('Dienstag, 14 bis 17 Uhr', '14 bis 17', '15 bis 18');
await changes.getByText('Geändert: 1 Text').waitFor();
await saved();
await shots('stueck-getippt', DESKTOP, async (device) => {
  await mailWidth(p, device === 'handy' ? 'Handy' : 'Rechner');
  await place('Dienstag, 15 bis 18 Uhr').waitFor();
  await warte(400);
  await place('Dienstag, 15 bis 18 Uhr').evaluate((e) => e.scrollIntoView({ block: 'center' }));
});

// The preview shows the new words. Its tab is there below 1280 px.
const NARROWER = { width: 1200, height: 800 };
await p.setViewportSize(NARROWER);
await mode('Vorschau');
const previewFrame = p.frameLocator('iframe[title="Vorschau der Mail (HTML)"]');
await previewFrame.getByText('Dienstag, 15 bis 18 Uhr').waitFor();
await shots('stueck-vorschau', NARROWER, async () => {
  await previewFrame.getByText('Dienstag, 15 bis 18 Uhr').waitFor();
  await p.locator('iframe[title="Vorschau der Mail (HTML)"]').evaluate((e) => e.scrollIntoView({ block: 'center' }));
});

// Only the words changed in the piece, its markup stayed.
await mode('Gestalten');
await piece.first().waitFor({ state: 'detached' });
await blocks.filter({ hasText: 'Dienstag, 15 bis 18 Uhr' }).click();
assert.equal(await code.inputValue(), before.replace('14 bis 17', '15 bis 18'), 'only the typed words changed');
await saved();

// A mail to readers ("Mails an Leser") is made of blocks too: the same way of typing in it.
await p.goto(`${BASE}/admin/reader-mails`);
await p.getByRole('listitem').filter({ hasText: 'Bestätigungs-Mail' }).getByRole('link', { name: /Bearbeiten/ }).click();
await mode('Text ändern');
await frame.locator('[data-edit-text]').first().waitFor();
// Placeholders stand there by name, as in "Gestalten", and typing around them keeps them.
const mailBody = frame.locator('body');
assert.doesNotMatch(await mailBody.innerText(), /\{\{/, 'no raw placeholder codes in the mail');
const marked = frame.locator('[data-edit-text]:has(.placeholder-mark)').first();
await marked.waitFor({ timeout: 3000 });
const names = await marked.locator('.placeholder-mark').allInnerTexts();
await marked.evaluate((e) => {
  e.focus();
  const range = e.ownerDocument.createRange();
  range.selectNodeContents(e);
  range.collapse(false);
  e.ownerDocument.getSelection().removeAllRanges();
  e.ownerDocument.getSelection().addRange(range);
});
await p.keyboard.type(' Danke.');
await changes.getByText('Geändert: 1 Text').waitFor();
assert.doesNotMatch(await changes.innerText(), /\{\{/, 'no raw codes in the list of changes');
assert.deepEqual(await marked.locator('.placeholder-mark').allInnerTexts(), names);
await p.getByTestId('mail-editor').getByRole('button', { name: 'Speichern' }).click();
await p.getByTestId('mail-editor').getByRole('button', { name: 'Gespeichert' }).waitFor();
await mode('Gestalten');
await mode('Text ändern');
await frame.locator('[data-edit-text]').filter({ hasText: 'Danke.' }).locator('.placeholder-mark').first().waitFor();
// The whole mail is in view, nothing cut off on the right.
for (const size of [DESKTOP, PHONE]) {
  await p.setViewportSize(size);
  await mailWidth(p, size === PHONE ? 'Handy' : 'Rechner');
  await warte(400);
  const box = await p.locator('iframe[title="Mail zum Ändern"]').evaluate((f) => f.parentElement.scrollWidth - f.parentElement.clientWidth);
  assert.ok(box <= 1, `the mail is ${box}px wider than its box at ${size.width}px`);
}
await image('leser-mail', undefined, editRegion, 'start');

// ---------------------------------------------------------------- Typed and left at once: nothing is lost
// „Text ändern“ hands the words to the draft only a moment after the last key. Leaving within that moment (link, menu,
// back) still stores them. The requests are slowed down so that the order does not depend on luck.
await p.setViewportSize(DESKTOP);
const main = p.getByRole('navigation', { name: 'Hauptnavigation' });
async function newDraft(subject, fill) {
  await p.goto(`${BASE}/admin/drafts/new`);
  await p.getByRole('textbox', { name: 'Betreff' }).fill(subject);
  await fill();
  await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
  await p.waitForURL(/\/admin\/drafts\/\d+$/);
  await saved();
  return p.url().match(/drafts\/(\d+)$/)[1];
}
const pasted = await newDraft('Sofort gewechselt: eingefügte Mail', async () => {
  await (await plainVersion(p)).fill('Neue Zeiten: vormittags 8 bis 12 Uhr.');
  await mode('HTML');
  await p.getByLabel('HTML der Mail').fill(FOREIGN);
});
const built = await newDraft('Sofort gewechselt: Bausteine', async () => {
  await p.getByRole('button', { name: 'Überschrift und Text' }).click();
  await canvas.getByTestId('mail-block').nth(0).click();
  await settings.getByRole('textbox', { name: 'Überschrift' }).fill('Grippeimpfung');
  await canvas.getByTestId('mail-block').nth(1).click();
  await settings.getByRole('textbox', { name: 'Text' }).fill('Ab Montag impfen wir.');
});

async function typeAtEnd(text, words) {
  await place(text).evaluate((e) => {
    e.focus();
    const range = e.ownerDocument.createRange();
    range.selectNodeContents(e);
    range.collapse(false);
    e.ownerDocument.getSelection().removeAllRanges();
    e.ownerDocument.getSelection().addRange(range);
  });
  await p.keyboard.type(words);
}
async function openTextEdit(href) {
  await p.locator(`a[href$="${href}"]`).first().click();
  await mode('Text ändern');
  await frame.locator('[data-edit-text]').first().waitFor();
}
async function bothSchemes(name) {
  for (const [scheme, word] of [['dark', 'dunkel'], ['light', 'hell']]) {
    await p.emulateMedia({ colorScheme: scheme });
    await warte(200);
    await p.screenshot({ path: `${IMAGES}/${name}-${word}.png` });
  }
}
const slow = async (route) => {
  if (route.request().method() === 'POST') await warte(1500);
  await route.continue();
};
await p.route('**/admin/api/campaigns/**', slow);
const lost = [];
for (const [id, anchor, kind] of [[pasted, 'vormittags', 'eingefügte Mail'], [built, 'impfen', 'Bausteine']]) {
  for (const way of ['Link', 'Menü', 'Zurück']) {
    await p.goto(`${BASE}/admin/drafts`);
    await openTextEdit(`/admin/drafts/${id}`);
    const words = ` Neu über ${way}.`;
    await typeAtEnd(anchor, words);
    // Never "saved" while the words are still on their way.
    await state.filter({ hasText: 'Noch nicht gespeichert' }).waitFor({ timeout: 1000 }).catch(() => lost.push(`${kind}, ${way}: claims to be saved`));
    if (IMAGES && way === 'Link' && id === pasted) await bothSchemes('sofort-getippt-rechner');
    if (way === 'Link') await p.getByRole('main').getByRole('link', { name: 'Entwürfe', exact: true }).click();
    if (way === 'Menü') await main.getByRole('link', { name: 'Medien', exact: true }).click();
    if (way === 'Zurück') {
      await p.goBack();
      await p.goForward();
    } else {
      if (way === 'Menü') await main.getByRole('link', { name: 'Entwürfe' }).click();
      await p.locator(`a[href$="/admin/drafts/${id}"]`).first().click();
    }
    await mode('Text ändern');
    await frame.locator('[data-edit-text]').first().waitFor();
    await warte(2500);
    if (IMAGES && way === 'Link' && id === pasted) await bothSchemes('sofort-zurueck-rechner');
    if (!(await place(words.trim()).count())) lost.push(`${kind}, ${way}: words lost`);
  }
}
// The same for a link address typed in the field below the link.
await p.goto(`${BASE}/admin/drafts`);
await openTextEdit(`/admin/drafts/${pasted}`);
await frame.getByRole('link', { name: 'Alle Zeiten ansehen' }).click();
await p.getByLabel('Link-Adresse von „Alle Zeiten ansehen“').fill('https://example.test/sofort');
await p.getByRole('main').getByRole('link', { name: 'Entwürfe', exact: true }).click();
await openTextEdit(`/admin/drafts/${pasted}`);
await warte(2500);
if ((await frame.getByRole('link', { name: 'Alle Zeiten ansehen' }).getAttribute('href')) !== 'https://example.test/sofort') lost.push('link address lost');
await p.unrouteAll({ behavior: 'wait' });
// The newsletter switcher reloads the page: the words are stored first. A second newsletter only so that the switcher
// shows; after the switch it does not exist, so the page comes back with the first one.
await p.route('**/admin/api/session', async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.mandanten?.push({ id: 999999, name: 'Zweiter Newsletter', gruppe: null });
  await route.fulfill({ response, json: session });
});
await p.goto(`${BASE}/admin/drafts`);
await openTextEdit(`/admin/drafts/${pasted}`);
await p.reload();
await mode('Text ändern');
await typeAtEnd('vormittags', ' Vor dem Wechsel.');
const writingUrl = p.url();
let sessions = 0;
const atSwitch = [];
const answer = confirmAnswer;
confirmAnswer = (message) => (atSwitch.push(message), true);
await Promise.all([
  p.waitForResponse((r) => r.url().endsWith('/admin/api/session') && ++sessions === 2),
  p.getByRole('combobox', { name: 'Newsletter' }).selectOption('999999'),
]);
confirmAnswer = answer;
if (atSwitch.length) lost.push('newsletter switch: asked although storing works');
await p.evaluate(() => sessionStorage.clear());
await p.goto(writingUrl);
await mode('Text ändern');
await frame.locator('[data-edit-text]').first().waitFor();
await warte(2500);
if (!(await place('Vor dem Wechsel.').count())) lost.push('newsletter switch: words lost');
await p.unrouteAll({ behavior: 'wait' });

// A paused send and a mail to readers are saved by their button only: leaving at once asks instead.
const questions = [];
async function leaveAtOnce(where, anchor) {
  const url = p.url();
  confirmAnswer = (message) => (questions.push(message), false);
  await typeAtEnd(anchor, ' Noch offen.');
  await state.filter({ hasText: 'Noch nicht gespeichert' }).waitFor({ timeout: 400 }).catch(() => lost.push(`${where}: claims to be saved`));
  await main.getByRole('link', { name: 'Medien', exact: true }).click();
  await warte(500);
  confirmAnswer = () => true;
  if (p.url() !== url) lost.push(`${where}: left without asking`);
}
// One mail still to go out: the send worker closes a paused send with nothing left, and its editor is gone.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
  `INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('anna@example.test','subscribed','website',NOW(),UUID());
   INSERT INTO deliveries (campaign_id,contact_id,status,next_attempt_at) VALUES (${Number(pasted)},LAST_INSERT_ID(),'pending',NOW(3));
   UPDATE campaigns SET status = 'paused' WHERE id = ${Number(pasted)}`]);
await p.goto(`${BASE}/admin/campaigns/${pasted}/edit`);
await mode('Text ändern');
await frame.locator('[data-edit-text]').first().waitFor();
await leaveAtOnce('paused send', 'vormittags');
await p.goto(`${BASE}/admin/reader-mails`);
await p.getByRole('listitem').filter({ hasText: 'Bestätigungs-Mail' }).getByRole('link', { name: /Bearbeiten/ }).click();
await mode('Text ändern');
await frame.locator('[data-edit-text]').first().waitFor();
// A placeholder is one piece: the caret goes to the end of the place.
await leaveAtOnce('mail to readers', /\S/);
assert.deepEqual(lost, [], 'typed words survive an immediate page switch');
assert.equal(questions.length, 2, questions.join(' | '));

assert.deepEqual(errors, [], 'no errors in the browser console');
await browser.close();
console.log('Text edit browser test green.');
