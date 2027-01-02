// Browser E2E: the draft view (card 75584588). Content, preview and the column "Versand" fit the window, the draft
// saves by itself and says who saved, an unsaved change is impossible to miss, fullscreen, phone, view only.
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK, DB_*).
// With DRAFT_EDITOR_IMAGES=<dir> it also writes the pictures of every state, light and dark, computer and phone.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { fromMenu, menuEntries, plainVersion, mailJa, postfach, useWideFont } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw', DRAFT_EDITOR_IMAGES: IMAGES } =
  process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER or DB_NAME missing');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const { mail } = postfach(API);
const EDITOR = 'redaktion@example.test';
const DESKTOP = [{ width: 1440, height: 900 }, { width: 1280, height: 800 }];
const PHONE = { width: 390, height: 844 };

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
const context = await browser.newContext({ locale: 'de-DE', viewport: DESKTOP[1] });

async function newPage() {
  const p = await context.newPage();
  p.on('console', (m) => {
    // 4xx answers and the offline and conflict steps below are expected.
    if (m.type() !== 'error' || /status of 4\d\d|ERR_INTERNET_DISCONNECTED|ERR_FAILED|ERR_ABORTED/.test(m.text())) return;
    if (/Blocked script execution in .*\/admin\/preview\/.*sandboxed/.test(m.text())) return;
    errors.push(m.text());
  });
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}

const p = await newPage();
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
for (const name of ['anna', 'ben', 'clara'])
  sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('${name}@example.test','subscribed','website',NOW(),UUID())`);
// Three more who get nothing, each for another reason.
for (const [name, status] of [['dora', 'unsubscribed'], ['emil', 'pending'], ['finn', 'cleaned']])
  sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES ('${name}@example.test','${status}','website',NOW(),UUID())`);

const subject = p.getByRole('textbox', { name: 'Betreff' });
// Without blocks the text is written in „Fassung ohne Gestaltung“ (under „Erweitert“, open for a mail that is text
// only); the mail itself is edited on the canvas (card 7B5355B7).
const body = p.getByRole('textbox', { name: 'Fassung ohne Gestaltung', exact: true });
const people = (n) => send.getByRole('heading', { name: `An ${n} Personen`, exact: true });
const preview = p.getByRole('region', { name: 'Vorschau' });
const canvas = p.getByTestId('mail-canvas');
const send = p.getByRole('region', { name: 'Versand', exact: true });
const release = p.getByRole('region', { name: 'Test und Senden' });
const state = p.getByTestId('save-state');
const testButton = p.getByRole('button', { name: 'Test-Mail an mich' });
const codeField = p.getByLabel('Code aus der Test-Mail');
const releaseButton = release.getByRole('button', { name: /^An .* senden$/ });
const leaveFullscreen = p.getByRole('button', { name: 'Vollbild beenden' });
const saved = () => state.filter({ hasText: /^Gespeichert/ }).waitFor();
const currentStep = async (n) => {
  await release.locator(`li[aria-current="step"]:nth-child(${n})`).waitFor();
  assert.equal(await release.locator('li[aria-current="step"]').count(), 1);
};

/** Whole element inside the window and not covered by anything else: no scrolling needed to use it. */
async function onScreen(target, name) {
  await target.waitFor();
  const size = p.viewportSize();
  const box = await target.boundingBox();
  assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= size.width + 1 && box.y + box.height <= size.height + 1,
    `${name} is not on screen at ${size.width}×${size.height}: ${JSON.stringify(box)}`);
  await uncovered(target, name);
}

/** The mail canvas grows with the mail and scrolls inside the page: its full width and its top must be in the window. */
async function startsOnScreen(target, name) {
  await target.waitFor();
  const size = p.viewportSize();
  const box = await target.boundingBox();
  assert.ok(box.x >= 0 && box.y >= 0 && box.x + box.width <= size.width + 1 && box.y + Math.min(box.height, 200) <= size.height + 1,
    `${name} does not start on screen at ${size.width}×${size.height}: ${JSON.stringify(box)}`);
}

/** Readable as a whole without scrolling: no edge is cut off by a scrolling column or covered by the release block. */
async function wholly(target, name) {
  await target.waitFor();
  const cut = await target.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const points = [[r.x + 2, r.y + 2], [r.right - 2, r.y + 2], [r.x + 2, r.bottom - 2], [r.right - 2, r.bottom - 2]];
    const hidden = points.filter(([x, y]) => !el.contains(document.elementFromPoint(x, y)));
    const column = el.closest('.draft-send-settings')?.getBoundingClientRect();
    return hidden.length ? { box: [r.y, r.bottom], column: column && [column.y, column.bottom] } : null;
  });
  assert.equal(cut, null, `${name} is cut off at ${JSON.stringify(p.viewportSize())}: ${JSON.stringify(cut)}`);
}

async function uncovered(target, name) {
  const free = await target.evaluate((el) => {
    // Disabled fields let clicks through; they still must not be hidden behind something.
    const pointer = el.style.pointerEvents;
    el.style.pointerEvents = 'auto';
    const r = el.getBoundingClientRect();
    const hit = document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2);
    el.style.pointerEvents = pointer;
    return !!hit && (el === hit || el.contains(hit));
  });
  assert.ok(free, `${name} is covered at ${JSON.stringify(p.viewportSize())}`);
}

async function image(name, { details = false, phone = true, show } = {}) {
  if (!IMAGES) return;
  const before = p.viewportSize();
  const toggle = p.getByRole('button', { name: 'Empfänger, Absender und Spam-Einschätzung' });
  let opened = false;
  for (const [device, size] of [['rechner', DESKTOP[1]], ['handy', PHONE]]) {
    if (device === 'handy' && !phone) continue;
    await p.setViewportSize(size);
    // On the phone the details of "Versand" are folded away; the picture of them shows them open.
    if (details && device === 'handy' && (await toggle.isVisible()) && (await toggle.getAttribute('aria-expanded')) === 'false') {
      await toggle.click();
      opened = true;
    }
    for (const scheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme: scheme });
      await p.waitForTimeout(700); // the preview is rebuilt after a short pause
      if (show) await show.evaluate((el) => el.scrollIntoView({ block: 'center' }));
      await p.screenshot({ path: `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
    }
    if (opened) await toggle.click();
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(before);
}

// ---------------------------------------------------------------- New draft: nothing is created before the person says so
await p.goto(`${BASE}/admin/drafts/new`);
await subject.waitFor();
await canvas.waitFor();
await onScreen(p.getByRole('button', { name: 'Entwurf anlegen' }), 'create button');
await image('entwurf-leer');

// Leaving a new draft asks only once something was typed (card 3200D68D).
const asked = [];
const stay = async (d) => {
  asked.push(d.message());
  await d.dismiss();
};
p.on('dialog', stay);
const menuLink = p.getByRole('link', { name: 'Übersicht', exact: true });
const closingAsks = () =>
  p.evaluate(() => {
    const e = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(e);
    return e.defaultPrevented;
  });
assert.equal(await closingAsks(), false, 'closing an untouched new draft asks');
await menuLink.click();
await p.waitForURL(/\/admin\/?$/);
assert.deepEqual(asked, [], 'leaving an untouched new draft asks');
await p.goto(`${BASE}/admin/drafts/new`);
await subject.fill('Halb geschrieben');
assert.equal(await closingAsks(), true, 'closing a typed new draft does not ask');
await menuLink.click();
assert.equal(asked.length, 1, 'leaving a typed new draft does not ask');
assert.match(asked[0], /noch nicht angelegt/);
assert.match(p.url(), /\/drafts\/new$/);
assert.equal(await subject.inputValue(), 'Halb geschrieben');
await subject.fill('');
assert.equal(await closingAsks(), false, 'closing an emptied new draft asks');

// The other ways out: the browser's back button, signing out, the newsletter switcher.
const openNewDraft = async () => {
  await p.getByRole('link', { name: 'Entwürfe', exact: true }).first().click();
  await p.getByRole('link', { name: 'Neuen Newsletter schreiben', exact: true }).click();
  await subject.waitFor();
};
// One way out: it has to ask once. The question blocks the page, so what follows it has run once the page answers.
const askedBy = async (act, way) => {
  asked.length = 0;
  const question = p.waitForEvent('dialog', { timeout: 5000 }).catch(() => null);
  await act();
  assert.ok(await question, `${way} does not ask`);
  await p.waitForFunction(() => location.pathname.endsWith('/drafts/new'));
  assert.equal(asked.length, 1, `${way} does not ask exactly once`);
  assert.match(asked[0], /noch nicht angelegt/, `${way} does not ask with the question of the page`);
  assert.equal(await subject.inputValue(), 'Halb geschrieben', `staying after ${way} loses the text`);
};
await openNewDraft();
await subject.fill('Halb geschrieben');
await askedBy(() => p.goBack(), 'the back button');
await askedBy(() => p.getByRole('button', { name: 'Abmelden', exact: true }).click(), 'signing out');
assert.equal((await p.request.get(`${BASE}/admin/api/session`)).status(), 200, 'signed out although the person stayed');
await subject.fill(''); // nothing to lose: the reload below must not ask

// A second newsletter, only so that the switcher shows.
const sessionUrl = '**/admin/api/session';
await p.route(sessionUrl, async (route) => {
  const response = await route.fetch();
  const s = await response.json();
  s.mandanten.push({ id: 999999, name: 'Zweiter Newsletter', gruppe: null });
  await route.fulfill({ response, json: s });
});
await p.reload();
await subject.fill('Halb geschrieben');
const switcher = p.getByRole('combobox', { name: 'Newsletter' });
const chosen = () => p.evaluate(() => Object.entries(sessionStorage).join());
const [shown, stored] = [await switcher.inputValue(), await chosen()];
await askedBy(() => switcher.selectOption('999999'), 'switching the newsletter');
assert.equal(await chosen(), stored, 'the other newsletter is remembered although the person stayed');
assert.equal(await switcher.inputValue(), shown, 'the switcher shows the other newsletter after staying');
await subject.fill('');
await p.unroute(sessionUrl);

// Accepted: back leaves, asked once.
await p.goto(`${BASE}/admin/drafts`);
await openNewDraft();
await subject.fill('Halb geschrieben');
p.off('dialog', stay);
let accepted = 0;
const go = async (d) => {
  accepted++;
  await d.accept();
};
p.on('dialog', go);
await p.goBack();
await p.getByRole('link', { name: 'Neuen Newsletter schreiben', exact: true }).waitFor();
assert.equal(accepted, 1, 'leaving with the back button does not ask exactly once');
p.off('dialog', go);
await openNewDraft();
await subject.fill('Unsere Sprechzeiten zwischen den Jahren');
await (await plainVersion(p)).fill('Guten Tag,\n\nvom 27. bis 30. Dezember sind wir vormittags für Sie da.\n\nIhr Praxisteam');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const id = p.url().match(/drafts\/(\d+)$/)[1];

// ---------------------------------------------------------------- Computer: everything in the window, release without scrolling
for (const size of DESKTOP) {
  await p.setViewportSize(size);
  await saved();
  assert.match(await p.getByTestId('saved-by').textContent(), /von Redaktion/, 'the menu does not say who saved');
  assert.equal(await p.getByRole('button', { name: 'Speichern', exact: true }).count(), 0, 'a draft saves by itself');
  await onScreen(subject, 'subject');
  await startsOnScreen(canvas, 'mail canvas');
  await onScreen(send, 'column "Versand"');
  await onScreen(testButton, 'test mail button');
  // Only the next step: no code and no send button before the test mail.
  assert.equal(await codeField.count(), 0, 'a code is asked for before the test mail');
  assert.equal(await releaseButton.count(), 0, 'sending is offered before the test mail');
  await people(3).waitFor();
  await currentStep(1);
  const s = await send.boundingBox();
  const c = await canvas.boundingBox();
  assert.ok(c.x + c.width <= s.x, 'mail and "Versand" are not side by side');
  const height = await p.evaluate(() => document.documentElement.scrollHeight);
  assert.ok(height <= size.height, `draft page needs scrolling (${height})`);
}
await image('entwurf');

// ---------------------------------------------------------------- Spam assessment: two warnings readable as a whole (card 6EB41730)
{
  await p.setViewportSize(DESKTOP[1]);
  const before = { subject: await subject.inputValue(), body: await body.inputValue() };
  await subject.fill('Unsere Sprechzeiten zwischen den Jahren!!');
  await body.fill('Guten Tag,\n\nalle Zeiten stehen unter https://bit.ly/sprechzeiten\n\nIhr Praxisteam');
  await saved();
  // Writing the text version further down has scrolled the assessment out of the column: without a reload the column
  // says that it stands above, with its verdict, and one click brings it back.
  const above = send.getByRole('button', { name: /^Spam-Einschätzung/ });
  // In a low window the column does not hold everything; at its end the assessment is above.
  await p.setViewportSize({ width: 1280, height: 660 });
  await send.locator('.draft-send-settings').evaluate((el) => el.scrollTo({ top: el.scrollHeight, behavior: 'instant' }));
  await above.filter({ hasText: '2 Hinweise' }).waitFor();
  await onScreen(above, 'note that the assessment stands above');
  await image('entwurf-spam-nach-textaenderung', { phone: false });
  await above.click();
  await above.waitFor({ state: 'hidden' });
  await p.setViewportSize(DESKTOP[1]);
  for (const warning of await p.getByTestId('spam-check').getByRole('listitem').all()) await wholly(warning, 'warning after going up');
  // As somebody sees it who opens the draft to check it.
  await p.reload();
  await saved();
  const check = p.getByTestId('spam-check');
  const warnings = check.getByRole('listitem');
  await warnings.nth(1).waitFor();
  assert.equal(await warnings.count(), 2);
  const readable = async () => {
    for (const [target, name] of [[check.getByRole('heading', { name: 'Spam-Einschätzung' }), 'heading'], [warnings.nth(0), 'first warning'], [warnings.nth(1), 'second warning']])
      await wholly(target, name);
  };
  await readable();
  await image('entwurf-spam-zwei-warnungen', { phone: false });
  await image('entwurf-spam-zwei-warnungen', { details: true });
  // The column goes on below (recipients, sender, text version): it says so, and one click takes the person there.
  const more = send.getByRole('button', { name: 'Mehr darunter' });
  await onScreen(more, 'note that the column goes on below');
  const column = send.locator('.draft-send-settings');
  await more.click();
  await p.waitForFunction((el) => el.scrollTop > 0, await column.elementHandle());
  // At the end the row that leads back up takes its height from the column, so the end moves once: scroll on.
  const toEnd = () => column.evaluate((el) => el.scrollTo({ top: el.scrollHeight, behavior: 'instant' }));
  await toEnd();
  await above.waitFor();
  await toEnd();
  await more.waitFor({ state: 'hidden' });
  await column.evaluate((el) => el.scrollTo({ top: 0, behavior: 'instant' }));
  await p.waitForFunction((el) => el.scrollTop === 0, await column.elementHandle());
  // The wider font of Linux (CI) must not push a warning out of sight.
  // There a second warning may reach below the edge, but then the column says so (card: whole or "more below").
  await useWideFont(p);
  await wholly(check.getByRole('heading', { name: 'Spam-Einschätzung' }), 'heading');
  await wholly(warnings.nth(0), 'first warning');
  if (!(await more.isVisible())) await wholly(warnings.nth(1), 'second warning');
  await p.reload();
  await saved();
  // More warnings than fit: the column says that it goes on below.
  await subject.fill('JETZT KOSTENLOS ZUGREIFEN!!');
  await saved();
  await p.reload();
  await saved();
  await warnings.nth(2).waitFor();
  await wholly(warnings.nth(0), 'first of several warnings');
  await onScreen(more, 'note that more warnings are below');
  await image('entwurf-spam-viele-warnungen', { phone: false });
  await subject.fill(before.subject);
  await body.fill(before.body);
  await saved();
}

// ---------------------------------------------------------------- "Versand": who is left out and why, the list, the way back
const reasonList = send.getByRole('list', { name: 'Nicht dabei' });
assert.equal(await reasonList.count(), 0, 'the reasons are open before anybody asked');
await send.getByRole('button', { name: '3 nicht dabei' }).click();
await reasonList.waitFor();
for (const reason of ['Abgemeldet', 'Unbestätigt', 'Dauerhaft ausgeschlossen']) await reasonList.getByText(reason).waitFor();
// The settings part of the column scrolls on its own (the release stays in view); with the reasons open the link may
// sit further down, and the wider font of the CI makes it so.
const leftOutLink = send.getByRole('button', { name: 'Wer nicht dabei ist, ansehen' });
await leftOutLink.scrollIntoViewIfNeeded();
await onScreen(leftOutLink, 'link to the people left out');
await image('entwurf-nicht-dabei', { details: true });
await send.getByRole('button', { name: 'Ändern', exact: true }).click();
await send.getByRole('button', { name: 'Liste ansehen' }).click();
await p.waitForURL(new RegExp(`/admin/recipients\\?.*campaign=${id}`));
await p.getByText(`Bekommt Entwurf ${id}`).waitFor();
await p.getByText('3 Empfänger', { exact: true }).waitFor();
for (const name of ['anna', 'ben', 'clara']) await p.getByText(`${name}@example.test`).first().waitFor();
assert.equal(await p.getByText('dora@example.test').count(), 0, 'somebody left out is listed as a recipient');
await p.getByRole('button', { name: `Entwurf ${id}: bekommt ihn` }).waitFor().catch(() => {});
await image('empfaenger-bekommt-entwurf');
await p.getByRole('button', { name: 'Nicht dabei', exact: true }).click();
await p.getByText(`Nicht dabei bei Entwurf ${id}`).waitFor();
for (const name of ['dora', 'emil', 'finn']) await p.getByText(`${name}@example.test`).first().waitFor();
assert.equal(await p.getByText('anna@example.test').count(), 0, 'a recipient is listed as left out');
await image('empfaenger-nicht-dabei');
await p.getByRole('link', { name: 'Zurück zum Entwurf' }).click();
await p.waitForURL(new RegExp(`/admin/drafts/${id}$`));
await saved();

// Nobody reached: the number is 0 and the reasons are open, with the way to the people.
sql("UPDATE contacts SET status = 'pending' WHERE email IN ('anna@example.test','ben@example.test','clara@example.test')");
await p.reload();
await saved();
await people(0).waitFor();
await reasonList.getByText('Unbestätigt').waitFor();
await image('entwurf-niemand-dabei', { details: true });
sql("UPDATE contacts SET status = 'subscribed' WHERE email IN ('anna@example.test','ben@example.test','clara@example.test')");
await p.reload();
await saved();
await people(3).waitFor();

// A test mail that does not go out leaves step 1, also after a reload.
const port = sql('SELECT port FROM mailserver ORDER BY id LIMIT 1').toString().trim().split('\n').pop();
sql('UPDATE mailserver SET port = 1');
await testButton.click();
await release.getByText('Die Test-Mail ist nicht rausgegangen.').waitFor();
sql(`UPDATE mailserver SET port = ${port}`);
await image('entwurf-testmail-gescheitert');
await p.reload();
await saved();
await testButton.waitFor();
await currentStep(1);
assert.equal(await p.getByText('Geschickt an').count(), 0, 'a failed test mail shows as sent');

await testButton.click();
await p.getByText(`Geschickt an ${EDITOR}.`).waitFor();
await currentStep(2);
const code = (await mail(EDITOR, 'Unsere Sprechzeiten')).match(/\b(\d{6})\b/)[1];
// A wrong code is reported at the field itself.
await codeField.fill(code === '000000' ? '000001' : '000000');
await releaseButton.click();
const refused = release.locator('#code-fehler').filter({ hasText: 'Der Code passt nicht.' });
await refused.waitFor();
assert.equal(await codeField.getAttribute('aria-invalid'), 'true');
assert.equal(await codeField.getAttribute('aria-describedby'), 'code-fehler');
await onScreen(refused, 'refused code at its field');
await image('entwurf-code-falsch');
await codeField.fill(code);
assert.equal(await refused.count(), 0, 'the message outlives the new input');
await onScreen(codeField, 'code field with the message above it');
await onScreen(releaseButton, 'release button with the message above it');
await image('entwurf-code');

// ---------------------------------------------------------------- Autosave: a change is kept and the test mail is void
await body.fill('Guten Tag,\n\nwir sind auch am 2. Januar für Sie da.\n\nIhr Praxisteam');
await currentStep(1);
await saved();
await testButton.waitFor();
assert.equal(await releaseButton.count(), 0, 'release stays possible after a change');
// The person is told why the bar went back: the test mail showed the old text, its code is void.
const voided = release.getByText('Sie haben den Entwurf nach der Test-Mail geändert. Der bisherige Code gilt nicht mehr: Schicken Sie sich eine neue Test-Mail.');
await voided.waitFor();
await onScreen(voided, 'note that the test mail is void');
await onScreen(testButton, 'test mail button next to the note');
await image('entwurf-nach-aenderung');
// The head names the state of saving once: who saved last stands in "Gespeichert …", the log is one link.
assert.equal(await p.getByText('Zuletzt geändert').count(), 0, 'the head says twice who saved last');
await p.reload();
await saved();
assert.match(await body.inputValue(), /2\. Januar/, 'the change was not saved');
await currentStep(1);
assert.equal(await voided.count(), 0, 'the note outlives the reload');

// ---------------------------------------------------------------- Offline: "not saved" is impossible to miss, nothing is lost
await context.setOffline(true);
await body.fill('Guten Tag,\n\ndiese Zeile wurde ohne Verbindung geschrieben.');
const alert = p.getByRole('alert').filter({ hasText: 'noch nicht gespeichert' });
await alert.waitFor();
await state.filter({ hasText: 'Nicht gespeichert' }).waitFor();
assert.match(await alert.innerText(), /Verbindung/);
assert.doesNotMatch(await alert.innerText(), /später noch einmal/, 'the draft contradicts its own retry');
assert.ok(await testButton.isDisabled(), 'test mail of an unsaved draft is offered');
await image('entwurf-nicht-gespeichert');
await context.setOffline(false);
await alert.getByRole('button', { name: 'Jetzt erneut speichern' }).click();
await saved();
await alert.waitFor({ state: 'hidden' });
await p.reload();
await saved();
assert.match(await body.inputValue(), /ohne Verbindung/);

// ---------------------------------------------------------------- A refused field: the person is told where, nothing is lost
{
  const title = await subject.inputValue();
  await subject.fill('');
  await p.getByRole('alert').filter({ hasText: 'Bitte einen Betreff eingeben.' }).waitFor();
  await p.getByText('Noch nicht gespeichert. Bitte das markierte Feld berichtigen.').waitFor();
  await state.filter({ hasText: 'Nicht gespeichert' }).waitFor();
  assert.ok(await testButton.isDisabled(), 'test mail of a draft that cannot be saved is offered');
  await p.getByTestId('spam-check').getByText('Gilt erst wieder, wenn die letzte Änderung gespeichert ist.').waitFor();
  await subject.fill(title);
  await saved();
}

// ---------------------------------------------------------------- Somebody else changed it: nothing is overwritten
const q = await newPage();
await q.goto(`${BASE}/admin/drafts/${id}`);
const otherBody = q.getByRole('textbox', { name: 'Fassung ohne Gestaltung', exact: true });
const otherState = q.getByTestId('save-state');
await otherState.filter({ hasText: /^Gespeichert/ }).waitFor();
const changedElsewhere = async (text) => {
  await q.reload();
  await otherState.filter({ hasText: /^Gespeichert/ }).waitFor();
  const answered = q.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith(`/api/campaigns/${id}`));
  await otherBody.fill(text);
  assert.equal((await answered).status(), 200);
};
const conflict = p.getByRole('alert').filter({ hasText: 'inzwischen geändert' });
await changedElsewhere('Aus dem zweiten Fenster.');
await body.fill('Aus dem ersten Fenster.');
await conflict.waitFor();
await conflict.getByRole('button', { name: 'Neu laden' }).click();
await saved();
assert.equal(await body.inputValue(), 'Aus dem zweiten Fenster.');
await changedElsewhere('Noch einmal aus dem zweiten Fenster.');
await body.fill('Meine Fassung gilt.');
await conflict.waitFor();
await conflict.getByRole('button', { name: 'Meine Fassung behalten' }).click();
await saved();
await p.reload();
await saved();
assert.equal(await body.inputValue(), 'Meine Fassung gilt.');
await q.close();

// ---------------------------------------------------------------- Left while saving fails or hangs: told, one click back
{
  await p.setViewportSize(DESKTOP[1]);
  const before = { subject: await subject.inputValue(), body: await body.inputValue() };
  const note = p.getByTestId('left-draft');
  const back = note.getByRole('link', { name: 'Zurück zum Entwurf' });
  const toList = async () => {
    await p.getByRole('link', { name: 'Entwürfe', exact: true }).first().click();
    await p.waitForURL(/\/admin\/drafts$/);
  };
  const saveUrl = (url) => url.pathname === `/admin/api/campaigns/${id}`;
  const typed = async (what) => {
    assert.equal(await subject.inputValue(), what.subject, 'the typed subject is gone');
    assert.equal(await body.inputValue(), what.body, 'the typed text is gone');
  };
  const storedAfterReload = async (what) => {
    await saved();
    await p.reload();
    await saved();
    await typed(what);
  };
  const type = async (what) => {
    await subject.fill(what.subject);
    await body.fill(what.body);
  };
  const warnsOnClose = () => p.evaluate(() => {
    const e = new Event('beforeunload', { cancelable: true });
    window.dispatchEvent(e);
    return e.defaultPrevented;
  });

  // Saving that works says nothing on the next page.
  await type({ subject: 'Sprechzeiten: ohne Störung', body: 'Alles in Ordnung.' });
  await toList();
  await p.getByText('Sprechzeiten: ohne Störung').first().waitFor();
  await p.waitForTimeout(4000);
  assert.equal(await note.count(), 0, 'a save that worked is reported');
  await p.getByText('Sprechzeiten: ohne Störung').first().click();
  await saved();

  // Failed: the save is refused by the connection, the person leaves anyway.
  const failed = { subject: 'Sprechzeiten: Speichern gescheitert', body: 'Diese Zeile kam nicht beim Server an.' };
  await p.route(saveUrl, (route) => (route.request().method() === 'POST' ? route.abort() : route.continue()));
  await type(failed);
  await alert.waitFor();
  p.once('dialog', (d) => d.accept());
  await toList();
  await note.filter({ hasText: failed.subject }).filter({ hasText: 'nicht gespeichert' }).waitFor();
  assert.match(await note.innerText(), /Keine Verbindung/);
  assert.doesNotMatch(await note.innerText(), /später noch einmal/, 'the note contradicts its own retry');
  await onScreen(back, 'way back to the draft');
  assert.ok(await warnsOnClose(), 'closing the tab drops the kept text without a question');
  // Signing out would drop the text: it asks, and who stays keeps it.
  let asked = '';
  p.once('dialog', (d) => ((asked = d.message()), d.dismiss()));
  await p.getByRole('button', { name: 'Abmelden' }).click();
  assert.match(asked, /nicht gespeichert/, 'sign-out drops the kept text without a question');
  await image('entwurf-verlassen-gescheitert');
  // The same from a page that has a question of its own for leaving.
  await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).first().click();
  await subject.waitFor();
  asked = '';
  p.once('dialog', (d) => ((asked = d.message()), d.dismiss()));
  await p.getByRole('button', { name: 'Abmelden' }).click();
  assert.match(asked, /nicht gespeichert/, 'sign-out from another editor drops the kept text without a question');
  await toList();
  await back.click();
  await p.waitForURL(new RegExp(`/admin/drafts/${id}$`));
  await typed(failed);
  assert.equal(await note.count(), 0, 'the draft itself repeats the note of the other pages');
  await alert.waitFor();
  await image('entwurf-verlassen-zurueck', { show: body });
  await p.unroute(saveUrl);
  await storedAfterReload(failed);

  // Offline: not even the next page loads, the text is still there on the way back.
  const offline = { subject: 'Sprechzeiten: ohne Verbindung verlassen', body: 'Getippt ohne Netz.' };
  await context.setOffline(true);
  await type(offline);
  await alert.waitFor();
  p.once('dialog', (d) => d.accept());
  await toList();
  await note.filter({ hasText: offline.subject }).waitFor();
  await back.click();
  await subject.waitFor();
  await typed(offline);
  await context.setOffline(false);
  await storedAfterReload(offline);

  // The session ran out: after signing in again the typed text is still there.
  const expired = { subject: 'Sprechzeiten: Sitzung abgelaufen', body: 'Getippt kurz vor dem Ablauf.' };
  // Once: the sign-in page may offer the passkey by itself and be through at once.
  let ran = false;
  await p.route(saveUrl, (route) => {
    if (route.request().method() !== 'POST' || ran) return route.continue();
    ran = true;
    return route.fulfill({ status: 401, json: { fehler: 'sitzung' } });
  });
  const signedInAgain = p.waitForResponse((r) => /\/api\/(sign-in|passkey)/.test(r.url()) && r.request().method() === 'POST' && r.status() === 200, { timeout: 5000 }).catch(() => null);
  await type(expired);
  await p.waitForResponse((r) => saveUrl(new URL(r.url())) && r.status() === 401);
  const signIn = p.getByRole('button', { name: 'Mit Passkey anmelden' });
  if (!(await signedInAgain) && (await signIn.isVisible())) await signIn.click().catch(() => {});
  await subject.waitFor();
  await p.unroute(saveUrl);
  await typed(expired);
  await storedAfterReload(expired);

  // Hangs: left right after typing, the request gets no answer. No question is asked, the next page says it.
  const hanging = { subject: 'Sprechzeiten: Server antwortet nicht', body: 'Diese Zeile wartet auf den Server.' };
  let held = [];
  const holdFirst = (route) => {
    if (route.request().method() !== 'POST' || held.length) return route.continue();
    held.push(route);
  };
  await p.route(saveUrl, holdFirst);
  await type(hanging);
  await toList();
  await note.filter({ hasText: hanging.subject }).filter({ hasText: 'antwortet gerade nicht' }).waitFor();
  await onScreen(back, 'way back while the save hangs');
  // The list waits for the hanging save as long as for any answer, then it shows what the server has.
  await p.locator('#inhalt').getByText(expired.subject, { exact: true }).first().waitFor();
  await image('entwurf-verlassen-haengt');
  await back.click();
  await subject.waitFor();
  await typed(hanging);
  await storedAfterReload(hanging);
  await held[0].abort().catch(() => {});
  await p.unroute(saveUrl);

  // The server stored it, only the answer is missing: back in the draft nobody else is blamed for the change.
  const unanswered = { subject: 'Sprechzeiten: Antwort verloren', body: 'Gespeichert, aber ohne Antwort.' };
  held = [];
  await p.route(saveUrl, async (route) => {
    if (route.request().method() !== 'POST' || held.length) return route.continue();
    held.push(route);
    await route.fetch();
  });
  await type(unanswered);
  await toList();
  await note.filter({ hasText: unanswered.subject }).waitFor();
  await back.click();
  await subject.waitFor();
  await typed(unanswered);
  await saved();
  assert.equal(await conflict.count(), 0, 'the own save is reported as somebody else’s change');
  await held[0].abort().catch(() => {});
  await p.unroute(saveUrl);
  await storedAfterReload(unanswered);

  // The answer comes late: the note turns into "saved", and the list shows the new subject.
  const late = { subject: 'Sprechzeiten: doch noch gespeichert', body: 'Kam spät an.' };
  held = [];
  await p.route(saveUrl, holdFirst);
  await type(late);
  await toList();
  await note.filter({ hasText: 'antwortet gerade nicht' }).waitFor();
  await held[0].continue();
  await p.getByTestId('left-draft-saved').filter({ hasText: late.subject }).waitFor();
  assert.equal(await note.count(), 0);
  await p.locator('#inhalt').getByText(late.subject, { exact: true }).first().waitFor();
  assert.equal(await warnsOnClose(), false);
  await image('entwurf-verlassen-gespeichert');
  await p.unroute(saveUrl);
  await p.goto(`${BASE}/admin/drafts/${id}`);
  await saved();
  // Signing out from the draft itself. A save that works is finished first: nothing is lost, nothing is asked.
  const signOut = p.getByRole('button', { name: 'Abmelden' });
  const signOutUrl = (url) => url.pathname === '/admin/api/sign-out';
  const order = [];
  const record = (r) => {
    if (r.method() === 'POST' && (saveUrl(new URL(r.url())) || signOutUrl(new URL(r.url())))) order.push(new URL(r.url()).pathname);
  };
  // Answered here, so the session on the server stays for the rest of the test.
  await p.route(signOutUrl, (route) => route.fulfill({ status: 200, json: {} }));
  // The sign-in page offers the passkey at once, and the virtual device here takes it without being asked: signed in
  // again within a moment, so the message is gone before it is seen. An answer without an offer, and no error in the console.
  const offerUrl = (url) => url.pathname === '/admin/api/passkey/options';
  await p.route(offerUrl, (route) => route.fulfill({ status: 202, json: {} }));
  p.on('request', record);
  const atOnce = { subject: 'Sprechzeiten: gleich abgemeldet', body: 'Direkt nach dem Tippen abgemeldet.' };
  await type(atOnce);
  await signOut.click();
  await p.getByText('Sie sind abgemeldet.').waitFor();
  p.off('request', record);
  await p.unroute(offerUrl);
  assert.deepEqual(order, [`/admin/api/campaigns/${id}`, '/admin/api/sign-out'], 'signed out before the text was saved');
  await p.goto(`${BASE}/admin/drafts/${id}`);
  await saved();
  await typed(atOnce);

  // A save that hangs: asked before the text goes, and who stays keeps it.
  held = [];
  await p.route(saveUrl, holdFirst);
  const kept = { subject: 'Sprechzeiten: beim Abmelden gefragt', body: 'Noch unterwegs zum Server.' };
  await type(kept);
  const question = p.waitForEvent('dialog', { timeout: 10000 }).catch(() => null);
  await signOut.click();
  const dialog = await question;
  assert.ok(dialog, 'signing out while the save hangs drops the text without a question');
  assert.match(dialog.message(), /nicht gespeichert/);
  await dialog.dismiss();
  await typed(kept);
  await held[0].continue();
  await storedAfterReload(kept);
  await p.unroute(saveUrl);
  await p.unroute(signOutUrl);

  // The newsletter switcher right after typing: saved first like any way out, asked only if that does not work, and
  // who stays keeps draft, text and newsletter. A second newsletter only so that the switcher shows; after the switch it
  // does not exist, so the page comes back with the first one.
  const sessionUrl = '**/admin/api/session';
  await p.route(sessionUrl, async (route) => {
    const response = await route.fetch();
    const s = await response.json();
    s.mandanten?.push({ id: 999999, name: 'Zweiter Newsletter', gruppe: null });
    await route.fulfill({ response, json: s });
  });
  await p.reload();
  await saved();
  const switcher = p.getByRole('combobox', { name: 'Newsletter' });
  const chosen = () => p.evaluate(() => Object.entries(sessionStorage).join());
  const questions = [];
  let agree = true;
  const answer = (d) => {
    questions.push(d.type());
    void (agree ? d.accept() : d.dismiss());
  };
  p.on('dialog', answer);
  // The switch loads the page, the unknown newsletter makes it load once more: wait for the session of that second load.
  const switchAway = async () => {
    let sessions = 0;
    await Promise.all([
      p.waitForResponse((r) => r.url().endsWith('/admin/api/session') && ++sessions === 2),
      switcher.selectOption('999999'),
    ]);
  };
  const openAgain = async () => {
    await p.evaluate(() => sessionStorage.clear());
    await p.goto(`${BASE}/admin/drafts/${id}`);
    await saved();
    return { subject: await subject.inputValue(), body: await body.inputValue() };
  };

  // A save that works: finished before the page reloads.
  const switched = { subject: 'Sprechzeiten: gleich gewechselt', body: 'Direkt nach dem Tippen gewechselt.' };
  await type(switched);
  await switchAway();
  assert.deepEqual({ questions, stored: await openAgain() }, { questions: [], stored: switched }, 'switching right after typing');

  // A save that hangs: one question, and who stays keeps everything.
  held = [];
  await p.route(saveUrl, holdFirst);
  const stayed = { subject: 'Sprechzeiten: beim Wechsel geblieben', body: 'Bleibt stehen.' };
  const [shown, stored] = [await switcher.inputValue(), await chosen()];
  questions.length = 0;
  agree = false;
  await type(stayed);
  const asks = p.waitForEvent('dialog', { timeout: 10000 });
  await switcher.selectOption('999999');
  await asks;
  await p.waitForTimeout(500);
  assert.deepEqual(
    { questions, subject: await subject.inputValue(), shown: await switcher.inputValue(), stored: await chosen() },
    { questions: ['confirm'], subject: stayed.subject, shown, stored },
    'staying after switching while the save hangs',
  );
  await typed(stayed);
  await held[0].continue();
  await storedAfterReload(stayed);
  await p.unroute(saveUrl);

  // And who agrees to lose it is not asked a second time by the browser.
  held = [];
  await p.route(saveUrl, holdFirst);
  questions.length = 0;
  agree = true;
  await type({ subject: 'Sprechzeiten: trotzdem gewechselt', body: 'Geht verloren.' });
  await switchAway();
  assert.deepEqual(questions, ['confirm'], 'agreeing to the switch once is not enough');
  await held[0].abort().catch(() => {});
  await p.unroute(saveUrl);
  p.off('dialog', answer);
  await p.unroute(sessionUrl);
  await openAgain();

  await type(before);
  await saved();
}

// ---------------------------------------------------------------- Fullscreen: only the editor fills the window
const narrow = (await canvas.boundingBox()).width;
await fromMenu(p, 'Vollbild');
await leaveFullscreen.waitFor();
assert.ok(await send.evaluate((el) => el.closest('[inert]') !== null), '"Versand" can be used behind the fullscreen editor');
await startsOnScreen(canvas, 'mail in fullscreen');
assert.ok((await canvas.boundingBox()).width > narrow, 'mail is not wider in fullscreen');
await uncovered(leaveFullscreen, 'leave fullscreen');
await image('entwurf-vollbild', { phone: false });
await p.keyboard.press('Escape');
await leaveFullscreen.waitFor({ state: 'detached' });
assert.equal(await send.evaluate((el) => el.closest('[inert]')), null);

// ---------------------------------------------------------------- Phone: the mail first, the next step at the lower edge
await p.setViewportSize(PHONE);
await p.reload();
await saved();
await uncovered(subject, 'subject');
await onScreen(testButton, 'test mail button on the phone');
await currentStep(1);
await people(3).waitFor();
assert.ok((await send.boundingBox()).y > (await canvas.boundingBox()).y, '"Versand" is not below the mail');
assert.equal(await preview.isVisible(), false);
await body.scrollIntoViewIfNeeded();
await uncovered(body, 'text field on the phone');
await fromMenu(p, 'Vorschau');
await preview.waitFor();
await preview.scrollIntoViewIfNeeded();
assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= 390), 'the page scrolls sideways on the phone');
await p.setViewportSize(DESKTOP[1]);

// ---------------------------------------------------------------- Without the right to edit: view only
const session = (url) => url.pathname.endsWith('/api/session');
await p.route(session, async (route) => {
  const response = await route.fetch();
  const s = await response.json();
  s.rechte = ['versand.lesen'];
  if (s.benutzer) s.benutzer.superadmin = false;
  await route.fulfill({ response, json: s });
});
await p.reload();
await p.getByText('Sie können diesen Entwurf ansehen. Ändern, testen und senden darf eine Person mit dem Recht „Versand bearbeiten“.').waitFor();
await preview.waitFor();
assert.equal(await subject.count(), 0);
assert.equal(await body.count(), 0);
assert.equal(await testButton.count(), 0);
await onScreen(preview, 'preview without the right');
assert.equal(await p.getByText('bleibt Pflicht').count(), 0, 'the duty to test is told to somebody who may not test');
assert.ok(!(await menuEntries(p)).includes('Vollbild'), 'without the right there is no editor to enlarge');
await image('entwurf-ohne-recht');
await p.unroute(session);

// Can edit drafts but not read people: the numbers and reasons stay, the list is not offered and the page says why.
await p.route(session, async (route) => {
  const response = await route.fetch();
  const s = await response.json();
  s.rechte = s.rechte.filter((r) => r !== 'kontakte.lesen');
  await route.fulfill({ response, json: s });
});
await p.reload();
await saved();
await send.getByRole('button', { name: '3 nicht dabei' }).click();
await send.getByText('Die Liste der Personen sehen nur, wem die Verwaltung das Lesen der Empfänger erlaubt hat.').waitFor();
assert.equal(await send.getByRole('button', { name: 'Liste ansehen' }).count(), 0, 'the list is offered without the right');
await image('entwurf-ohne-empfaengerrecht', { details: true });
await p.unroute(session);

// ---------------------------------------------------------------- Release with the code of the last test mail
await p.reload();
await saved();
const before = new Set([code]);
await testButton.click();
await currentStep(2);
let fresh;
for (let i = 0; i < 100 && !fresh; i++) {
  const found = (await mail(EDITOR, 'Unsere Sprechzeiten')).match(/\b(\d{6})\b/)[1];
  if (!before.has(found)) fresh = found;
  else await p.waitForTimeout(100);
}
assert.ok(fresh, 'no new test mail');
await codeField.fill(fresh);
await releaseButton.click();
await p.waitForURL(new RegExp(`/admin/campaigns/${id}$`));

assert.deepEqual(errors, []);
await browser.close();
console.log('Draft editor E2E green.');
