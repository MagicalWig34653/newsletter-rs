// Browser E2E: page "Anmelde-Mails" (card DD603CB1). Change the confirmation mail, test mail, publish; the next signup
// gets exactly that version. Also loading, load error, empty list, field error, reset and earlier versions, a change by
// someone else meanwhile, missing imprint, confirmation mail switched off, welcome switch, without right.
// Called by scripts/e2e.sh (sets BASE, MAILPIT_API, ADMIN_LINK). With SIGNUP_MAIL_IMAGES=<folder> every state is
// shot on desktop and phone, light and dark. Only addresses under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, link, mailJa, passkeyEinrichten, postfach } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, ADMIN_LINK, SIGNUP_MAIL_IMAGES: IMAGES } = process.env;
assert.ok(BASE && API && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const run = Date.now().toString(36);
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const HINTS = {
  loading: 'Hier prüfen: Beim Laden stehen Platzhalter in der Form der Liste.',
  'load-error': 'Hier prüfen: Lädt die Liste nicht, steht das da, mit „Erneut versuchen“.',
  empty: 'Hier prüfen: Ohne Newsletter erklärt die Seite, warum sie leer ist.',
  list: 'Hier prüfen: Je Newsletter Bestätigungs- und Willkommens-Mail mit Stand und Betreff.',
  editor: 'Hier prüfen: Betreff, Text, HTML und Platzhalter links, rechts die Vorschau mit festem Fuß.',
  'field-error': 'Hier prüfen: Fehlt der Bestätigungslink, sagt die Meldung am Feld, was hinein muss.',
  draft: 'Hier prüfen: Gespeichert, aber noch nicht übernommen; „Übernehmen“ geht erst nach der Test-Mail.',
  tested: 'Hier prüfen: Nach der Test-Mail lässt sich übernehmen; die Meldung nennt die Adresse.',
  'test-mail': 'Hier prüfen: Die Test-Mail im Postfach, Betreff mit „[Test]“, Fuß mit Grund, Impressum und Datenschutz.',
  'test-page': 'Hier prüfen: Seite hinter den Links einer Test-Mail; niemand wurde angemeldet.',
  published: 'Hier prüfen: Übernommen; neue Anmeldungen bekommen diesen Text.',
  'reader-mail': 'Hier prüfen: Die echte Bestätigungs-Mail der nächsten Anmeldung, genau mit dem übernommenen Text.',
  'reset-ask': 'Hier prüfen: Vor „Zurück auf Standard“ fragt die Seite nach; der eigene Text bleibt unter „Frühere Fassungen“.',
  versions: 'Hier prüfen: Nach „Zurück auf Standard“ steht der eigene Text unter „Frühere Fassungen“, mit Datum, Name und Text.',
  'restore-ask': 'Hier prüfen: Vor dem Zurückholen sagt die Seite, dass Leser die Fassung erst nach Test-Mail und Übernehmen bekommen.',
  restored: 'Hier prüfen: Die frühere Fassung steht wieder im Editor, als Änderung zum Testen und Übernehmen.',
  conflict: 'Hier prüfen: Hat jemand anderes inzwischen gespeichert, fragt die Seite: neu laden oder die eigene Fassung behalten.',
  'imprint-missing': 'Hier prüfen: Ohne Impressum und Datenschutzerklärung in den Einstellungen sagt der Editor, was im Fuß fehlt.',
  'settings-link': 'Hier prüfen: Beim Schalter „Bestätigungs-Mail“ in den Einstellungen führt ein Verweis zum Text der Mail.',
  'confirm-off': 'Hier prüfen: Ist die Bestätigungs-Mail in den Einstellungen aus, sagt der Editor, dass die Mail gerade nicht rausgeht.',
  'list-confirm-off': 'Hier prüfen: In der Liste steht bei beiden Mails „geht gerade nicht raus“.',
  'welcome-off': 'Hier prüfen: Willkommens-Mail ausgeschaltet; der Hinweis sagt, was das für neue Leser heißt.',
  'no-right': 'Hier prüfen: Ohne das Recht fehlt der Punkt in der Leiste, die Adresse erklärt das.',
};

const browser = await chromium.launch();
mailJa(browser);
const { mail, bekannte: knownMessages } = postfach(API);
const errors = [];
async function newPage() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const p = await ctx.newPage();
  // 4xx/500 are produced on purpose in the error cases.
  p.on('console', (m) => m.type() === 'error' && !/status of (4\d\d|500)/.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}
const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = (p) => p.getByRole('dialog');
async function nav(p, name) {
  const button = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await button.isVisible()) await button.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

/** Current state in four versions (desktop/phone, light/dark); checks that nothing overflows on the phone. */
async function shoot(p, name, { foreign = false, show = null } = {}) {
  for (const [device, vp] of [['rechner', DESKTOP], ['handy', PHONE]]) {
    await p.setViewportSize(vp);
    // The editor column scrolls by itself: bring what the image is about into view.
    if (show) await show.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    // Mailpit's own page is not ours to check for overflow.
    if (!foreign) assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} overflows on ${device}`);
    if (!IMAGES) continue;
    for (const mode of ['hell', 'dunkel']) {
      await p.emulateMedia({ colorScheme: mode === 'dunkel' ? 'dark' : 'light' });
      // After the wait: the preview may still be filling in.
      await p.waitForTimeout(400);
      await p.evaluate(() => {
        const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = w.nextNode(); n; n = w.nextNode()) {
          n.textContent = n.textContent.replace(/https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?/g, 'https://newsletter.example.test');
        }
      }).catch(() => {});
      const open = await dialog(p).isVisible();
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open, handy: device === 'handy', caption: HINTS[name] });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(DESKTOP);
}

/** The delivered mail as Mailpit shows it (only when images are made). */
async function shootMail(to, subject, name) {
  if (!IMAGES) return;
  const [id] = await knownMessages(to, subject);
  const mailbox = await browser.newContext();
  const view = await mailbox.newPage();
  await view.goto(`${API}/view/${id}`);
  await view.getByText(subject, { exact: true }).filter({ visible: true }).first().waitFor();
  await shoot(view, name, { foreign: true });
  await mailbox.close();
}

const p = await newPage();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');

// Without imprint and privacy policy the editor says what the footer lacks.
await p.goto(`${BASE}/verwaltung/anmelde-mails`);
await p.getByRole('listitem').filter({ hasText: 'Bestätigungs-Mail' }).getByRole('link', { name: /Bearbeiten/ }).click();
const legalHint = p.getByRole('status').filter({ hasText: 'Im Fuß der Mail fehlt der Link zu Impressum und Datenschutzerklärung' });
await legalHint.waitFor();
await shoot(p, 'imprint-missing', { show: legalHint });

// Imprint and privacy policy of the customer: the fixed footer of every reader mail names them.
await legalHint.getByRole('link', { name: 'Zu den Einstellungen' }).click();
await h1(p, 'Einstellungen');
await p.getByLabel('Link zur Datenschutzerklärung').fill('https://praxis.example.test/datenschutz');
await p.getByLabel('Link zum Impressum').fill('https://praxis.example.test/impressum');
await p.getByRole('button', { name: 'Speichern', exact: true }).first().click();
await p.getByText('Gespeichert.').waitFor();
// The switch „Bestätigungs-Mail“ leads to the text of the mail.
const mailLink = p.getByRole('link', { name: 'Text der Bestätigungs-Mail bearbeiten' });
await shoot(p, 'settings-link', { show: mailLink });
await mailLink.click();
await h1(p, 'Bestätigungs-Mail');
assert.equal(await p.getByRole('status').filter({ hasText: 'Im Fuß der Mail fehlt' }).count(), 0, 'imprint hint after setting it');
await p.getByText(/Noch keine\. Sobald Sie eine Änderung übernehmen/).waitFor();
await p.goto(`${BASE}/verwaltung/`);
await h1(p, 'Übersicht');

// ---------------------------------------------------------------- navigation, loading, error, empty
const bar = p.getByRole('navigation', { name: 'Hauptnavigation' });
const items = (await bar.getByRole('link').allInnerTexts()).map((t) => t.trim());
assert.equal(items.indexOf('Anmelde-Mails'), items.indexOf('Formulare') + 1, `„Anmelde-Mails“ is not below „Formulare“: ${items}`);

const listUrl = (url) => url.pathname.endsWith('/api/signup-mails');
let release;
const held = new Promise((r) => (release = r));
await p.route(listUrl, async (route) => {
  await held;
  await route.fulfill({ status: 500, json: {} });
});
await nav(p, 'Anmelde-Mails');
await h1(p, 'Anmelde-Mails');
await p.getByTestId('platzhalter').first().waitFor();
await shoot(p, 'loading');
release();
await p.getByRole('alert').filter({ hasText: 'Die Anmelde-Mails konnten nicht geladen werden.' }).waitFor();
await shoot(p, 'load-error');
await p.unroute(listUrl);
await p.route(listUrl, (route) => route.fulfill({ status: 200, json: { mails: [] } }));
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch kein Newsletter').waitFor();
await shoot(p, 'empty');
await p.unroute(listUrl);
await p.reload();

// ---------------------------------------------------------------- list
const row = (name) => p.getByRole('listitem').filter({ hasText: name });
await row('Bestätigungs-Mail').getByText('Standardtext').waitFor();
await row('Willkommens-Mail').getByText('Standardtext').waitFor();
await row('Bestätigungs-Mail').getByText('Bitte bestätigen Sie Ihre Newsletter-Anmeldung').waitFor();
assert.doesNotMatch(await p.locator('main').innerText(), /confirm|welcome|draft|signup|\{\{|newsletter-\d/i);
await shoot(p, 'list');

// ---------------------------------------------------------------- editor, field error
await row('Bestätigungs-Mail').getByRole('link', { name: /Bearbeiten/ }).click();
await h1(p, 'Bestätigungs-Mail');
const subjectField = p.getByLabel('Betreff', { exact: true });
const textField = p.getByLabel('Text', { exact: true });
assert.equal(await subjectField.inputValue(), 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung');
assert.match(await textField.inputValue(), /\{\{confirm_link\}\}/);
const preview = p.getByRole('region', { name: 'Vorschau' });
await preview.getByText(/Sie erhalten diese E-Mail, weil diese Adresse/).waitFor();
await p.getByText('Bestätigungslink', { exact: true }).waitFor();
await shoot(p, 'editor');

await textField.fill('Hallo, bitte bestätigen.');
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
const fieldError = p.locator('#signup-text-fehler');
await fieldError.waitFor();
assert.match(await fieldError.innerText(), /Bestätigungslink/);
assert.doesNotMatch(await fieldError.innerText(), /\{\{/, 'codes in the message');
assert.doesNotMatch(await p.locator('#signup-text-hinweis').innerText(), /\{\{/, 'codes in the hint');
assert.equal(await textField.getAttribute('aria-invalid'), 'true');
await shoot(p, 'field-error', { show: fieldError });

// ---------------------------------------------------------------- draft, test mail, publish
const subject = `Fast geschafft ${run}`;
const text = 'Guten Tag,\n\nein Klick fehlt noch für den Newsletter von {{customer}}:\n{{confirm_link}}\n\nDer Link gilt {{valid_days}}.';
await subjectField.fill(subject);
await textField.fill(text);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).waitFor();
const publish = p.getByRole('button', { name: 'Übernehmen' });
assert.equal(await publish.isDisabled(), true, 'publish possible before the test mail');
await shoot(p, 'draft');

await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
assert.equal(await publish.isDisabled(), false);
await shoot(p, 'tested', { show: subjectField });
const testMail = await mail('chef@example.test', `[Test] ${subject}`);
assert.match(testMail, /Der Link gilt 7 Tage\./);
assert.match(testMail, /Impressum: https:\/\/praxis\.example\.test\/impressum/);
await shootMail('chef@example.test', `[Test] ${subject}`, 'test-mail');
const testLink = link(testMail, '/test-mail');
const reader = await newPage();
await reader.goto(testLink);
await h1(reader, 'Das war eine Test-Mail');
await shoot(reader, 'test-page');

// Typing again after the test makes a new test necessary.
await textField.fill(`${text}\n`);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).waitFor();
assert.equal(await publish.isDisabled(), true, 'an untested change can be published');
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
await publish.click();
await p.getByText(/Neue Anmeldungen bekommen Ihren eigenen Text/).waitFor();
await shoot(p, 'published', { show: subjectField });

// The next signup gets exactly this version (DoD 1).
const email = `signup-reader-${run}@example.test`;
const r = await fetch(`${BASE}/api/anmelden`, {
  method: 'POST',
  headers: { 'Content-Type': 'application/json' },
  body: JSON.stringify({ email, einwilligung: true }),
});
assert.equal(r.status, 200);
const readerMail = await mail(email, subject);
assert.match(readerMail, /ein Klick fehlt noch für den Newsletter von/);
assert.ok(link(readerMail, '/bestaetigen'));
await shootMail(email, subject, 'reader-mail');

await nav(p, 'Anmelde-Mails');
await row('Bestätigungs-Mail').getByText('Eigener Text').waitFor();
await row('Bestätigungs-Mail').getByText(subject).waitFor();

// ---------------------------------------------------------------- back to default
await row('Bestätigungs-Mail').getByRole('link', { name: /Bearbeiten/ }).click();
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByText(/bleiben unter „Frühere Fassungen“/).waitFor();
await shoot(p, 'reset-ask');
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/Neue Anmeldungen bekommen den Standardtext/).waitFor();
assert.equal(await subjectField.inputValue(), 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung');

// ---------------------------------------------------------------- earlier versions
const versions = p.getByRole('region', { name: 'Frühere Fassungen' });
const version = versions.getByRole('listitem').filter({ hasText: subject });
await version.getByText(/^Übernommen .* von .*, ersetzt /).waitFor();
await version.getByRole('button', { name: 'Text ansehen' }).click();
await version.getByText(/ein Klick fehlt noch für den Newsletter von/).waitFor();
await shoot(p, 'versions', { show: version });
await version.getByRole('button', { name: 'Zurückholen' }).click();
await dialog(p).getByText(/erst nach Test-Mail und Übernehmen/).waitFor();
await shoot(p, 'restore-ask');
await dialog(p).getByRole('button', { name: 'Zurückholen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/steht jetzt im Editor/).waitFor();
assert.equal(await subjectField.inputValue(), subject);
assert.equal(await publish.isDisabled(), true, 'a restored version can be published without a test mail');
await shoot(p, 'restored', { show: subjectField });

// ---------------------------------------------------------------- someone else saved meanwhile
const colleague = await newPage();
/** Clicks „Speichern“ in the colleague's tab and waits until the server has stored it. */
async function colleagueSaves() {
  const saved = colleague.waitForResponse((r) => r.request().method() === 'POST' && /\/api\/signup-mails\/[^/]+$/.test(new URL(r.url()).pathname));
  await colleague.getByRole('button', { name: 'Speichern', exact: true }).click();
  assert.equal((await saved).status(), 200, 'colleague could not save');
}
await colleague.context().addCookies(await p.context().cookies());
await colleague.goto(p.url());
await h1(colleague, 'Bestätigungs-Mail');
await colleague.getByLabel('Betreff', { exact: true }).fill(`Von nebenan ${run}`);
await colleagueSaves();
await subjectField.fill(`Meine Fassung ${run}`);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await dialog(p).getByText(/inzwischen geändert/).waitFor();
await shoot(p, 'conflict');
await dialog(p).getByRole('button', { name: 'Neu laden' }).click();
await dialog(p).waitFor({ state: 'hidden' });
assert.equal(await subjectField.inputValue(), `Von nebenan ${run}`, 'reload shows the other change');
await colleague.getByLabel('Betreff', { exact: true }).fill(`Wieder nebenan ${run}`);
await colleagueSaves();
await subjectField.fill(`Meine Fassung ${run}`);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await dialog(p).getByRole('button', { name: 'Meine Fassung behalten' }).click();
await p.getByText('Ihre Fassung ist gespeichert und ersetzt die andere Änderung.').waitFor();
assert.equal(await subjectField.inputValue(), `Meine Fassung ${run}`);
await colleague.context().close();
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await p.getByText(/Neue Anmeldungen bekommen den Standardtext/).waitFor();

// ---------------------------------------------------------------- welcome switch
await nav(p, 'Anmelde-Mails');
await row('Willkommens-Mail').getByRole('link', { name: /Bearbeiten/ }).click();
await h1(p, 'Willkommens-Mail');
const welcomeSwitch = p.getByRole('switch', { name: 'Willkommens-Mail senden' });
assert.equal(await welcomeSwitch.getAttribute('aria-checked'), 'true');
await welcomeSwitch.focus();
await p.keyboard.press('Space');
await p.getByText(/Nach der Bestätigung geht keine Willkommens-Mail raus/).waitFor();
assert.equal(await welcomeSwitch.getAttribute('aria-checked'), 'false');
await shoot(p, 'welcome-off');
await p.reload();
assert.equal(await p.getByRole('switch', { name: 'Willkommens-Mail senden' }).getAttribute('aria-checked'), 'false');
await p.getByRole('switch', { name: 'Willkommens-Mail senden' }).click();
await p.getByText(/Nach der Bestätigung geht keine Willkommens-Mail raus/).waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- confirmation mail switched off in the settings
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
const confirmSwitch = p.getByRole('switch', { name: 'Bestätigungs-Mail' });
await confirmSwitch.click();
await p.getByRole('button', { name: 'Speichern', exact: true }).first().click();
await p.getByText('Gespeichert.').waitFor();
await nav(p, 'Anmelde-Mails');
await row('Willkommens-Mail').getByText('geht gerade nicht raus').waitFor();
assert.equal(await p.getByText('geht gerade nicht raus').count(), 2, 'both mails marked in the list');
await shoot(p, 'list-confirm-off');
await row('Bestätigungs-Mail').getByRole('link', { name: /Bearbeiten/ }).click();
const offHint = p.getByRole('status').filter({ hasText: 'Die Bestätigungs-Mail ist in den Einstellungen ausgeschaltet' });
await offHint.waitFor();
await shoot(p, 'confirm-off', { show: offHint });
await offHint.getByRole('link', { name: 'Zu den Einstellungen' }).click();
await h1(p, 'Einstellungen');
await p.getByRole('switch', { name: 'Bestätigungs-Mail' }).click();
await p.getByRole('button', { name: 'Speichern', exact: true }).first().click();
await p.getByText('Gespeichert.').waitFor();

// ---------------------------------------------------------------- without the right
const limited = await newPage();
await limited.context().addCookies(await p.context().cookies());
await limited.route((url) => url.pathname.endsWith('/api/sitzung'), async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.rechte = (session.rechte ?? []).filter((right) => right !== 'newsletter.verwalten');
  await route.fulfill({ response, json: session });
});
await limited.goto(`${BASE}/verwaltung/`);
await h1(limited, 'Übersicht');
const limitedItems = await limited.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link').allInnerTexts();
assert.ok(!limitedItems.map((t) => t.trim()).includes('Anmelde-Mails'), `entry visible without right: ${limitedItems}`);
await limited.goto(`${BASE}/verwaltung/anmelde-mails`);
await h1(limited, 'Nicht freigegeben');
await limited.getByText(/Für diese Seite fehlt Ihnen die Berechtigung/).waitFor();
await shoot(limited, 'no-right');

assert.deepEqual(errors, [], `browser errors: ${errors.join('\n')}`);
await browser.close();
console.log('Browser E2E signup mails green.');
