import { setStatus } from './contact-filters.mjs';
// Browser E2E: page „Tags“, filter and recipient views, pre-registration through the mail links, empty/error/no right.
// Run through scripts/e2e.sh (own instance with website key; sets BASE, MAILPIT_API, VERWALTER_LINK,
// WEBSITE_KEY, TURNSTILE_PORT). With TAGS_BILDER=<dir> it also writes the pictures (390 px and computer, the mail to a tag also on a tablet, light and
// dark).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { createHmac } from 'node:crypto';
import { createServer } from 'node:http';
import { execFileSync } from 'node:child_process';
import { mkdirSync, writeFileSync } from 'node:fs';
import { mailView, plainVersion, foto, link, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, WEBSITE_KEY, TURNSTILE_PORT, TAGS_BILDER: BILDER } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && WEBSITE_KEY && TURNSTILE_PORT && DB_CONTAINER && DB_NAME, 'Umgebung unvollständig');
/** Reads from the test database (the token of an entry is not in any mail any more: a tag has no mail of its own). */
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, '-N', '-B', DB_NAME, '-e', statement]).toString().trim();
const RECHNER = { width: 1280, height: 800 };
const TABLET = { width: 820, height: 1180 };
const HANDY = { width: 390, height: 844 };
const lauf = Date.now().toString(36);
const LESER = `tags-leser-${lauf}@example.test`;
if (BILDER) mkdirSync(BILDER, { recursive: true });

// Turnstile fake: every answer „gut“ passes.
const turnstile = createServer((_, res) => {
  res.setHeader('Content-Type', 'application/json');
  res.end('{"success":true}');
});
await new Promise((r) => turnstile.listen(Number(TURNSTILE_PORT), '127.0.0.1', r));

const browser = await chromium.launch();
mailJa(browser);
const { mail, bekannte: knownMessages } = postfach(API);
const fehler = [];
async function neueSeite(expectedUnavailableUrl) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: RECHNER });
  const p = await ctx.newPage();
  // Only the dedicated test page expects a 503 from its signup request.
  p.on('console', (m) => {
    if (m.type() !== 'error' || /status of (4\d\d|500)/.test(m.text())) return;
    if (m.location().url === expectedUnavailableUrl && /status of 503/.test(m.text())) return;
    fehler.push(m.text());
  });
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = (p) => p.getByRole('dialog');
async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

// "Hier prüfen" line per image of the forms flow: what the person deciding should look at.
const FORM_HINTS = {
  'forms-recipient-second-form': 'Hier prüfen: Dieselbe Adresse trägt sich über ein zweites Formular ein; beide Wege stehen untereinander im Verlauf.',
  'forms-recipient-history': 'Hier prüfen: Im Verlauf steht, über welches Formular die Adresse kam, samt Tag.',
  'recipient-note': 'Hier prüfen: Die Notiz steht in einem eigenen Feld; darunter sagt der Hinweis, dass die Person sie nie sieht.',
  'forms-no-tag-setup': 'Hier prüfen: Ohne Tag bleibt „Kein Tag“ gewählt; der Hinweis sagt, dass die Person zum Newsletter angemeldet wird.',
  'forms-no-tag-list': 'Hier prüfen: In der Liste steht „Meldet zum Newsletter an, ohne Tag“.',
  'tag-mail': 'Hier prüfen: Unten in der Mail stehen zwei Links, „Nur ‚Sommerkurs‘ beenden“ und „Vom Newsletter abmelden“.',
  'tag-mail-page': 'Hier prüfen: Seite hinter „Nur ‚Sommerkurs‘ beenden“; der Satz sagt, was der Klick bewirkt.',
  'tag-mail-ended': 'Hier prüfen: Nach „Auch vom Newsletter abmelden“ sind „Sommerkurs“ und Newsletter beendet.',
  'link-austragen': 'Hier prüfen: Seite hinter „Nur ‚Kartenverkauf‘ beenden“ in einer Mail an einen Tag; der Satz sagt, was der Klick bewirkt.',
  'link-austragen-ungueltig': 'Hier prüfen: So sieht die Seite aus, wenn der Link zum Beenden nicht mehr gilt.',
  'send-buckets-none': 'Hier prüfen: Drei Fächer je Tag; „Darf keinen haben“ schließt Personen aus, der Satz sagt es.',
  'send-buckets-saved': 'Hier prüfen: Der gespeicherte Entwurf zeigt die Fächer nach dem Neuladen unverändert.',
  'send-draft': 'Hier prüfen: Die Vorschau nennt unten beide Links, rechts stehen Zahl und Tag der Empfänger.',
  'send-audience-changed': 'Hier prüfen: Nach dem Umstellen der Empfänger stimmen Zahl und Satz, ohne Speichern-Knopf.',
  'send-load-error-new': 'Hier prüfen: Lädt die Empfängerauswahl nicht, steht das da, und Anlegen ist gesperrt.',
  'send-load-error-draft': 'Hier prüfen: Beim Ladefehler wird niemandem ein fehlendes Recht vorgeworfen.',
  'send-release': 'Hier prüfen: Vor dem Freigeben steht, an wie viele Personen mit welchem Tag es geht.',
  'send-report': 'Hier prüfen: Der Bericht nennt den Tag als Empfänger.',
  'send-list': 'Hier prüfen: In der Liste steht, dass dieser Versand an einen Tag ging.',
  'send-several-or': 'Hier prüfen: Zwei Tags angehakt, „oder“ gewählt: darunter die Zahl der Personen mit mindestens einem Tag.',
  'send-several-and': 'Hier prüfen: Mit „und“ bekommt die Mail nur, wer beide Tags hat; die Zahl ist kleiner.',
  'send-several-count-error': 'Hier prüfen: Klappt das Zählen nicht, steht das da, mit Knopf zum erneuten Versuch.',
  'send-several-release': 'Hier prüfen: Vor dem Freigeben steht die Zahl mit beiden Tags.',
  'send-several-report': 'Hier prüfen: Der Bericht nennt beide Tags und die Verknüpfung.',
  'send-several-list': 'Hier prüfen: In der Liste stehen die Tags mit „oder“ bzw. „und“.',
  'send-several-unsubscribe': 'Hier prüfen: Diese Seite öffnet der erste Link einer Mail an zwei Tags; sie nennt beide und bietet auch das Abmelden vom Newsletter an.',
  'link-both-ended': 'Hier prüfen: Nach „Auch vom Newsletter abmelden“ sind Tag und Newsletter beendet.',
  'send-several-no-rights': 'Hier prüfen: Ohne Recht sind beide Tags genannt, es gibt keine Knöpfe zum Ändern oder Senden.',
  'send-several-tag-deleted': 'Hier prüfen: Einer von zwei Tags ist gelöscht; das steht oben, die Mail unten nennt nur den anderen.',
  'send-nobody': 'Hier prüfen: Hat sich noch niemand eingetragen, lässt sich nicht freigeben.',
  'send-no-rights': 'Hier prüfen: Ohne Recht für alle Newsletter gibt es keine Knöpfe zum Ändern oder Senden, nur die Erklärung.',
  'send-tag-deleted': 'Hier prüfen: Wurde der Tag gelöscht, muss neu gewählt werden. Es geht nie an alle.',
  'assign-selection': 'Hier prüfen: Kästchen an jeder Zeile; oben erscheint die Leiste mit „Tag setzen“.',
  'assign-without-mail': 'Hier prüfen: Bei einem Tag gibt es keine Wahl zur Bestätigung. Der Dialog sagt, dass sofort gesetzt wird, keine Mail rausgeht und was im Protokoll steht.',
  'assign-loading': 'Hier prüfen: Beim Laden der Tags steht ein Platzhalter im Dialog.',
  'assign-load-error': 'Hier prüfen: Laden die Tags nicht, steht das da, mit „Erneut versuchen“.',
  'assign-no-tags': 'Hier prüfen: Gibt es noch keinen Tag, führt ein Link zum Anlegen.',
  'assign-done': 'Hier prüfen: Meldung über der Liste nach „Tag setzen“; es ging keine Mail raus.',
  'assign-one': 'Hier prüfen: Eine Adresse aus der Liste: Der Dialog nennt sie und sagt, dass der Tag sofort gilt.',
  'assign-failed': 'Hier prüfen: Nicht angenommene Mails lassen sich erneut senden.',
  'forms-loading': 'Hier prüfen: Beim Laden steht ein Platzhalter statt einer leeren Seite.',
  'forms-error': 'Hier prüfen: Der Ladefehler sagt verständlich, was passiert ist.',
  'forms-empty': 'Hier prüfen: Ohne Formulare erklärt die Seite, wie es losgeht.',
  'forms-tag-mail-on': 'Hier prüfen: Bei einem Formular mit Tag steht, dass es nur die eine Mail zum Newsletter gibt, der Tag danach gesetzt wird und Angemeldete ihn sofort bekommen.',
  'forms-php-setup': 'Hier prüfen: Einbau (HTML-Code oder PHP-Bibliothek), Tag und Mail-Schalter im Dialog.',
  'forms-php-code': 'Hier prüfen: Der Code nennt Datei, Ordner und Umgebungsvariable zum Einbauen.',
  'forms-turnstile-error': 'Hier prüfen: Die Meldung zur Sicherheitsprüfung ist verständlich.',
  'forms-domain-code': 'Hier prüfen: Die Anleitung sagt, wo im Website-Editor der Code hinkommt.',
  'forms-code-turnstile-switched-off': 'Hier prüfen: Turnstile war mit Site Key gespeichert und ist jetzt aus. Nach „website: …“ endet die Eintragung (früher stand dort die Turnstile-Antwort), der Hinweis oben nennt keine Klasse dafür.',
  'forms-test-address': 'Hier prüfen: Der Test läuft mit einer Testadresse, bevor das Formular für alle frei ist.',
  'forms-website-confirmation': 'Hier prüfen: Diese Seite sieht ein Besucher nach dem Eintragen auf der Website (Test-Website).',
  'forms-delivered-mail': 'Hier prüfen: Die eine Bestätigungs-Mail eines Formulars mit Tag ist die zum Newsletter; der Tag hat keine eigene. Der Link führt auf die Adresse für Bestätigungen (hier der Standard: newsletter.example.test).',
  'forms-turnstile-keys': 'Hier prüfen: Site Key und Secret Key stehen untereinander, benannt wie in Cloudflare, mit Hinweis wo man sie findet.',
  'forms-publish-now-setup': 'Hier prüfen: Beim Anlegen ist „Sofort für alle freischalten“ vorgewählt und der Hinweis dazu verständlich.',
  'forms-publish-without-test': 'Hier prüfen: Der Hinweis sagt klar, dass sich nach dem Freischalten jeder eintragen kann; „Erst testen“ führt zurück.',
  'forms-published-without-test': 'Hier prüfen: Nach dem Freischalten ohne Test steht „Für alle frei“ am Formular.',
  'forms-ready-to-publish': 'Hier prüfen: Nach bestandenem Test lässt sich das Formular für alle freischalten.',
  'forms-published': 'Hier prüfen: Die Liste zeigt „Für alle frei“ am Formular.',
  'forms-recipient-tag': 'Hier prüfen: Die Eintragung zum Tag zeigt Tag, Zustand und Wortlaut, ohne interne Kennung; woher die Adresse kam, steht nur im Verlauf.',
  'forms-read-only': 'Hier prüfen: Ohne Recht zum Ändern gibt es keine Knöpfe zum Anlegen oder Ändern.',
};
async function hint(p, name) {
  if (!FORM_HINTS[name]) return;
  // Show example addresses instead of the local test addresses, also inside the mail view (frames).
  for (const frame of p.frames()) {
    await frame.evaluate(() => {
      const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
      for (let n = w.nextNode(); n; n = w.nextNode()) {
        n.textContent = n.textContent
          .replace(/https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?/g, 'https://newsletter.example.test')
          .replace('127.0.0.1', '198.51.100.7')
          .replace('localhost', 'newsletter.example.test');
      }
    }).catch(() => {});
  }
  if (name === 'forms-recipient-tag') {
    await p.evaluate(() => {
      const h = [...document.querySelectorAll('h2,h3')].find((e) => e.textContent.trim() === 'Eintragungen zu Tags');
      const card = h?.closest('section,div[class*="rounded"]');
      if (card) { card.style.outline = '3px solid #e11d48'; card.style.outlineOffset = '4px'; }
    });
  }
}
/** Current state in four versions (desktop/phone, light/dark); checks that nothing overflows on the phone. */
/** Back to the unfiltered list. */
async function zeileTag(p) {
  await p.getByRole('row', { name: /@example\.test/ }).first().waitFor();
}

/** Scrolls the code box so the lines just above `marker` are in view. */
async function showCodeAt(p, marker) {
  await dialog(p).getByLabel('Code für die Website').evaluate((el, m) => {
    // Measures the text before the marker in a hidden copy of the box, then scrolls so the lines above it are in view.
    const at = el.value.indexOf(m);
    const cs = getComputedStyle(el);
    const copy = document.createElement('div');
    for (const k of ['fontFamily', 'fontSize', 'fontWeight', 'lineHeight', 'letterSpacing', 'paddingLeft', 'paddingRight',
      'paddingTop', 'tabSize', 'wordBreak', 'overflowWrap']) copy.style[k] = cs[k];
    Object.assign(copy.style, { position: 'absolute', visibility: 'hidden', whiteSpace: 'pre-wrap', boxSizing: 'border-box',
      width: `${el.clientWidth}px` });
    copy.textContent = el.value.slice(0, at);
    document.body.append(copy);
    const height = copy.scrollHeight;
    copy.remove();
    el.scrollTop = Math.max(0, height - el.clientHeight + 2 * parseFloat(cs.lineHeight));
  }, marker);
}

async function bilder(p, name) {
  // The preview arrives after the page; its local address has to be there before it gets replaced.
  if (BILDER && name.startsWith('send-')) await p.waitForTimeout(1000);
  for (const [geraet, vp] of [['rechner', RECHNER], ...(name.startsWith('tag-mail') ? [['tablet', TABLET]] : []), ['handy', HANDY]]) {
    await p.setViewportSize(vp);
    assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} läuft auf ${geraet} quer`);
    if (!BILDER) continue;
    for (const modus of ['hell', 'dunkel']) {
      const scheme = modus === 'dunkel' ? 'dark' : 'light';
      await p.emulateMedia({ colorScheme: scheme });
      if (name === 'forms-delivered-mail') {
        await p.evaluate((theme) => localStorage.setItem('theme', theme), scheme);
        await p.reload();
        await p.getByText('Bitte bestätigen Sie Ihre Newsletter-Anmeldung', { exact: true })
          .filter({ visible: true }).first().waitFor();
      }
      await hint(p, name);
      // Code pictures show the lines where the check used to be.
      if (name === 'forms-code-turnstile-switched-off') await showCodeAt(p, 'body: JSON.stringify(entry)');
      const offen = await dialog(p).isVisible();
      await p.waitForTimeout(400); // colour transitions (dialog) finished
      await foto(p, `${BILDER}/${name}-${geraet}-${modus}.png`, { voll: !offen, handy: geraet === 'handy', caption: FORM_HINTS[name] });
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(RECHNER);
  if (BILDER) await p.evaluate(() => document.getElementById('shot-hint')?.remove());
}

/** The dialog „Tag setzen“: choose the tag and the way, then send. */
async function setTag(p, name) {
  await dialog(p).getByLabel('Tag', { exact: true }).selectOption({ label: name });
  // A tag has no confirmation: there is nothing to choose and nothing is mailed.
  assert.equal(await dialog(p).getByRole('radio').count(), 0);
  await dialog(p).getByRole('button', { name: 'Tag setzen' }).click();
  await dialog(p).waitFor({ state: 'hidden' });
}

/** Signed pre-registration, as the website's PHP library sends it. */
async function vormerken(tag, email, readerIp = '198.51.100.7') {
  const body = JSON.stringify({
    email, consent: true, tag, consent_version: 'Stand Dezember 2026',
    consent_text: 'Ich möchte per E-Mail an diese Termine erinnert werden.', source: 'website', reader_ip: readerIp,
    turnstile: 'gut',
  });
  const time = Math.floor(Date.now() / 1000);
  const signature = 'v1=' + createHmac('sha256', WEBSITE_KEY).update(`v1\n${time}\n`).update(body).digest('hex');
  const r = await fetch(`${BASE}/api/website/preregister`, {
    method: 'POST',
    headers: { 'Content-Type': 'application/json', 'X-Newsletter-Time': String(time), 'X-Newsletter-Signature': signature },
    body,
  });
  assert.equal(r.status, 200, `Vormerkung: ${r.status} ${await r.text()}`);
}

/** The reader confirms the one newsletter mail (a tag has none of its own); the same click sets the tag. */
async function newsletterBestaetigen(seite, email) {
  const text = await mail(email, 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung');
  assert.doesNotMatch(text, /preregistration/, 'ein Tag hat keine eigene Bestätigung');
  await seite.goto(link(text, '/confirm'));
  await seite.locator('button[type=submit]').click();
  await h1(seite, 'Sie sind angemeldet');
}
/** Link to leave the tag of an entry (it is in every mail to the tag; read from the test database here). */
const austragenLink = (email, tag) =>
  `${BASE}/preregistration/unsubscribe?token=${sql(`SELECT token FROM tag_anmeldungen WHERE email_norm = '${email}' AND tag_name = '${tag}' AND widerrufen_at IS NULL ORDER BY id DESC LIMIT 1`)}`;

const p = await neueSeite();
await passkeyEinrichten(p, VERWALTER_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');

// ---------------------------------------------------------------- Bar, loading, error, empty
const leiste = p.getByRole('navigation', { name: 'Hauptnavigation' });
const punkte = (await leiste.getByRole('link').allInnerTexts()).map((t) => t.trim());
assert.equal(punkte.indexOf('Tags'), punkte.indexOf('Empfänger') + 1, `„Tags“ steht nicht unter „Empfänger“: ${punkte}`);

const liste = (url) => url.pathname.endsWith('/api/tags');
const targetsUrl = (url) => url.pathname.endsWith('/api/tag-assignments/targets');
let loslassen;
const gehalten = new Promise((r) => (loslassen = r));
await p.route(liste, async (route) => {
  await gehalten;
  await route.fulfill({ status: 500, json: {} });
});
await nav(p, 'Tags');
await h1(p, 'Tags');
await p.getByTestId('platzhalter').waitFor();
await bilder(p, 'tags-laden');
loslassen();
const meldung = p.getByRole('alert').filter({ hasText: 'Die Tags konnten nicht geladen werden.' });
await meldung.waitFor();
assert.doesNotMatch(await meldung.innerText(), /nicht geklappt/, 'Fehler doppelt gesagt');
await bilder(p, 'tags-fehler');
await p.unroute(liste);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch keine Tags.').waitFor();
await p.getByText('Legen Sie einen an, zum Beispiel „Kartenverkauf“.').waitFor();
assert.equal(await p.getByRole('button', { name: 'Neuer Tag' }).count(), 1, 'Knopf „Neuer Tag“ nicht genau einmal');
await bilder(p, 'tags-leer');

// ---------------------------------------------------------------- Create, duplicate name
async function anlegen(name) {
  await p.getByRole('button', { name: 'Neuer Tag' }).click();
  await dialog(p).getByLabel('Name').fill(name);
  await dialog(p).getByRole('button', { name: 'Anlegen' }).click();
}
for (const name of ['Kartenverkauf', 'Sommerfest', 'Adventsmarkt']) {
  await anlegen(name);
  await dialog(p).waitFor({ state: 'hidden' });
  await p.getByRole('row', { name: new RegExp(name) }).waitFor();
}
await anlegen('Kartenverkauf');
await dialog(p).getByText('Diesen Tag gibt es schon.').waitFor();
await bilder(p, 'tag-doppelt');
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();
const zeile = (name) => p.getByRole('row', { name: new RegExp(name) });
assert.match(await zeile('Kartenverkauf').innerText(), /Noch niemand/);

// ---------------------------------------------------------------- Edit: only the name
await p.context().grantPermissions(['clipboard-read', 'clipboard-write'], { origin: BASE });
await zeile('Kartenverkauf').getByRole('button', { name: /bearbeiten/i }).click();
// The website signs up through a form, so the tag has nothing to copy into a website.
assert.equal(await dialog(p).getByLabel('Für die Website').count(), 0);
assert.doesNotMatch(await dialog(p).innerText(), /Token|Slug|Kennung/);
await bilder(p, 'tag-bearbeiten');
// Tags have no own mail texts (Lino 20.12.): no subject or text field in the tag window.
assert.equal(await dialog(p).getByLabel(/Betreff|Text der/).count(), 0);
assert.doesNotMatch(await dialog(p).innerText(), /vormerk/i);
await dialog(p).getByRole('button', { name: 'Speichern' }).click();
await dialog(p).waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- Pre-register, mail link: confirm
await vormerken('kartenverkauf', LESER);
const leser = await neueSeite();
// One mail, the newsletter's; the tag waits for the same click and has no confirmation page of its own.
await newsletterBestaetigen(leser, LESER);
assert.equal((await knownMessages(LESER, 'Bitte bestätigen:')).size, 0, 'kein Mail zum Tag');
const neinLink = austragenLink(LESER, 'Kartenverkauf');

// ---------------------------------------------------------------- Count and filtered list
await nav(p, 'Übersicht');
await nav(p, 'Tags');
await zeile('Kartenverkauf').getByRole('link', { name: '1 Person' }).click();
await h1(p, 'Empfänger');
await p.waitForURL(/tags_all=\d+/);
const filter = p.getByRole('button', {name:'Tags entfernen'});
await p.getByRole('button', {name:'Tags: Kartenverkauf', exact:true}).waitFor();
const empfZeile = p.getByRole('row', { name: new RegExp(LESER) });
await empfZeile.waitFor();
// Whoever signs up through the form with a tag and confirms is a subscriber (no longer „kein Newsletter“).
await empfZeile.getByRole('button', { name: 'Status: angemeldet', exact: true }).waitFor();
assert.match(await empfZeile.innerText(), /Kartenverkauf/);
await bilder(p, 'empfaenger-tag');
// On the phone: tag badge on the card.
await p.setViewportSize(HANDY);
await p.getByRole('listitem').filter({ hasText: LESER }).getByText('Kartenverkauf').waitFor();
await p.setViewportSize(RECHNER);
// The export follows the filter; the status filter „Angemeldet“ finds the person, „Kein Newsletter“ does not.
const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('button', { name: 'Als Tabelle herunterladen' }).click()]);
assert.match(download.url(), /tags_all=\d+/);
await setStatus(p, 'Angemeldet');
await p.getByText('1 Empfänger').waitFor();
await p.getByRole('button', {name:'Status entfernen'}).click();
await filter.click();
await p.getByRole('button', {name:'Filter',exact:true}).click();
await p.getByRole('button', {name:'Tags',exact:true}).click();
await p.getByLabel('Muss alle haben',{exact:true}).fill('Advent');
await p.getByRole('button', {name:'Adventsmarkt hinzufügen'}).click();
await p.getByRole('button', {name:'0 Treffer anzeigen'}).click();
await p.getByText('Niemand hat diesen Tag.').waitFor();
await bilder(p, 'empfaenger-tag-leer');
// One filter, one main action: no second button that does the same.
await p.getByRole('button', { name: 'Filter „Tags“ entfernen' }).click();
await filter.waitFor({state:'hidden'});

// ---------------------------------------------------------------- Single recipient
await p.getByRole('link', { name: LESER }).first().click();
await h1(p, LESER);
const tags = p.getByRole('region', { name: 'Tags', exact: true });
const vormerkungen = p.getByRole('region', { name: 'Eintragungen zu Tags' });
await tags.getByText('Kartenverkauf', { exact: true }).waitFor();
await vormerkungen.getByText(/bestätigt am/).waitFor();
await vormerkungen.getByText(/Stand Dezember 2026/).waitFor();
await vormerkungen.getByText(/Ich möchte per E-Mail an diese Termine erinnert werden./).waitFor();
// The person is a subscriber: changing the address and unsubscribing are there, as for every subscriber.
assert.equal(await p.getByRole('button', { name: 'Adresse ändern' }).count(), 1);
assert.equal(await p.getByRole('button', { name: 'Empfänger abmelden' }).count(), 1);
await tags.getByRole('button', { name: 'Tag setzen' }).click();
await setTag(p, 'Sommerfest');
await tags.getByText('„Sommerfest“ wurde ohne Bestätigung zugeordnet.').waitFor();
await bilder(p, 'einzeln');
await tags.getByRole('button', { name: 'Tag „Sommerfest“ entfernen' }).click();
await tags.getByText('Sommerfest', { exact: true }).filter({ hasNot: p.locator('option') }).first().waitFor({ state: 'hidden' });
assert.equal(await tags.getByRole('button', { name: /Sommerfest/ }).count(), 0);

// If the selectable tags do not load, the dialog offers „Erneut versuchen“.
await p.route(targetsUrl, (route) => route.fulfill({ status: 500, json: {} }));
await tags.getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).getByRole('button', { name: 'Erneut versuchen' }).waitFor();
await bilder(p, 'einzeln-fehler');
await p.unroute(targetsUrl);
await dialog(p).getByRole('button', { name: 'Erneut versuchen' }).click();
await dialog(p).getByLabel('Tag', { exact: true }).waitFor();
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await p.route(liste, (route) => route.fulfill({ status: 500, json: {} }));
await p.goto(`${BASE}/admin/recipients`);
await meldung.waitFor();
assert.doesNotMatch(await meldung.innerText(), /nicht geklappt/, 'Fehler doppelt gesagt');
await p.unroute(liste);
// An old link to a deleted tag shows all again.
await p.goto(`${BASE}/admin/recipients?tag=999999`);
await h1(p, 'Empfänger');
await p.getByRole('row', { name: new RegExp(LESER) }).waitFor();
await filter.waitFor({state:'hidden'});
assert.equal(new URL(p.url()).search, '');
await p.getByRole('link', { name: LESER }).first().click();
await h1(p, LESER);

// Without the right to change: the same pages for viewing only (the server checks the rights itself).
const sitzung = (url) => url.pathname.endsWith('/api/session');
await p.route(sitzung, async (route) => {
  const antwort = await route.fetch();
  const s = await antwort.json();
  s.rechte = ['kontakte.lesen'];
  if (s.benutzer?.superadmin !== undefined) s.benutzer.superadmin = false;
  if (s.superadmin !== undefined) s.superadmin = false;
  await route.fulfill({ response: antwort, json: s });
});
await p.reload();
await h1(p, LESER);
await tags.getByText('Sie dürfen Tags ansehen, aber nicht ändern.').waitFor();
assert.equal(await tags.getByRole('button').count(), 0);
assert.equal(await tags.getByRole('combobox').count(), 0);
await bilder(p, 'einzeln-ohne-recht');
await nav(p, 'Tags');
await p.getByText('Sie dürfen Tags ansehen, aber nicht ändern.').waitFor();
await zeile('Kartenverkauf').waitFor();
assert.equal(await p.getByRole('button', { name: /Neuer Tag|bearbeiten/i }).count(), 0);
await bilder(p, 'tags-ohne-recht');
// Without the actions column the count still stays next to the name.
const nameLeft = (await p.getByRole('columnheader', { name: 'Name' }).boundingBox()).x;
const countLeft = (await p.getByRole('columnheader', { name: 'Personen' }).boundingBox()).x;
assert.ok(countLeft - nameLeft <= 400, `count column starts ${countLeft - nameLeft}px right of the name`);
await p.unroute(sitzung);
await p.reload();

// ---------------------------------------------------------------- Mail link: opt out, invalid links
await leser.goto(neinLink);
await h1(leser, 'Nur diese Mails beenden');
await leser.getByText('Zu „Kartenverkauf“ bekommen Sie dann keine Mails mehr.').waitFor();
await bilder(leser, 'link-austragen');
await leser.getByRole('button', { name: 'Nur diese Mails beenden' }).click();
await h1(leser, 'Diese Mails sind beendet');
await bilder(leser, 'link-ausgetragen');
await leser.goto(`${BASE}/preregistration/confirm?token=falsch`);
await h1(leser, 'Dieser Link ist nicht mehr gültig.');
await leser.getByText('Bitte tragen Sie sich auf der Website noch einmal ein.').waitFor();
await bilder(leser, 'link-ungueltig');
await leser.goto(`${BASE}/preregistration/unsubscribe?token=falsch`);
await h1(leser, 'Dieser Link ist nicht mehr gültig.');
await leser.getByText('Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.').waitFor();
assert.equal(await leser.locator('input, a[href*="/subscribe"]').count(), 0);
await bilder(leser, 'link-austragen-ungueltig');

// Failure on the link page: one sentence, no way to the newsletter signup.
await leser.route('**/api/preregistration/**', (route) => route.fulfill({ status: 500, json: {} }));
await leser.goto(`${BASE}/preregistration/confirm?token=irgendeiner`);
await h1(leser, 'Das hat leider nicht geklappt');
assert.equal(await leser.locator('a[href*="/subscribe"]').count(), 0);
await bilder(leser, 'link-stoerung');
await leser.unroute('**/api/preregistration/**');

// ---------------------------------------------------------------- List with pre-registered people: singular and plural
for (const [tag, name, email] of [
  ['kartenverkauf', 'Kartenverkauf', 'tags-anna@example.test'],
  ['kartenverkauf', 'Kartenverkauf', 'tags-ben@example.test'],
  ['kartenverkauf', 'Kartenverkauf', 'tags-cem@example.test'],
  ['sommerfest', 'Sommerfest', 'tags-dana@example.test'],
]) {
  await vormerken(tag, email);
  await newsletterBestaetigen(leser, email);
}
await nav(p, 'Übersicht');
await nav(p, 'Tags');
await zeile('Kartenverkauf').getByRole('link', { name: '3 Personen' }).waitFor();
await zeile('Sommerfest').getByRole('link', { name: '1 Person' }).waitFor();
await bilder(p, 'tags-liste');

// Tag list: people column, narrow list, an empty tag says so in grey and has no link.
assert.equal(await p.getByRole('columnheader', { name: 'Personen', exact: true }).count(), 1, 'column „Personen“ missing');
assert.equal(await p.getByRole('columnheader', { name: 'Adressen' }).count(), 0, 'old column „Adressen“ still there');
await p.setViewportSize({ width: 1920, height: 1080 });
const tableWidth = (await p.getByRole('table').boundingBox()).width;
assert.ok(tableWidth <= 880, `tag list is ${tableWidth}px wide`);
await p.setViewportSize(RECHNER);
const emptyTag = () => zeile('Adventsmarkt').getByText('Noch niemand', { exact: true });
await emptyTag().waitFor();
assert.equal(await zeile('Adventsmarkt').getByRole('link').count(), 0, 'empty tag still links to the recipients');
assert.match(await emptyTag().getAttribute('class'), /text-muted-foreground/);
await p.setViewportSize(HANDY);
const emptyItem = p.getByRole('listitem').filter({ hasText: 'Adventsmarkt' });
await emptyItem.getByText('Noch niemand', { exact: true }).waitFor();
assert.equal(await emptyItem.getByRole('link').count(), 0, 'empty tag still links to the recipients on the phone');
await p.setViewportSize(RECHNER);

// ---------------------------------------------------------------- Switch off the confirmation mail (card 07198739)

/** Only the excerpt (section or dialog), in four variants, large enough to read. */
async function ausschnitt(seite, ziel, name) {
  for (const [geraet, vp] of [['rechner', { width: 1280, height: 1100 }], ['handy', { width: 390, height: 1100 }]]) {
    await seite.setViewportSize(vp);
    assert.ok(await seite.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} läuft auf ${geraet} quer`);
    if (!BILDER) continue;
    for (const modus of ['hell', 'dunkel']) {
      await seite.emulateMedia({ colorScheme: modus === 'dunkel' ? 'dark' : 'light' });
      await seite.waitForTimeout(400);
      await ziel.screenshot({ path: `${BILDER}/${name}-${geraet}-${modus}.png` });
    }
  }
  await seite.emulateMedia({ colorScheme: 'light' });
  await seite.setViewportSize(RECHNER);
}

// A tag has no confirmation switch of its own (card 0192E472): the dialog only names the tag.
const schalter = (ort) => ort.getByRole('switch', { name: 'Bestätigungs-Mail' });
await zeile('Adventsmarkt').getByRole('button', { name: /bearbeiten/i }).click();
assert.equal(await schalter(dialog(p)).count(), 0, 'the tag still offers a confirmation switch');
await ausschnitt(p, dialog(p), 'tag-without-mail-switch');
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();

// Signup form: settings, default on, switched off with the keyboard.
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
await p.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: /^Anmeldung/ }).click();
const form = p.getByRole('region', { name: 'Anmeldung', exact: true });
assert.equal(await schalter(form).getAttribute('aria-checked'), 'true');
await ausschnitt(p, form, 'mail-newsletter-an');
await schalter(form).focus();
await p.keyboard.press('Space');
await form.getByText(/Wer sich anmeldet, ist sofort angemeldet/).waitFor();
await form.getByText(/Ohne Bestätigungs-Mail braucht die Anmeldeseite/).waitFor();
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText('Gespeichert.').waitFor();
await p.reload();
await h1(p, 'Einstellungen');
assert.equal(await schalter(form).getAttribute('aria-checked'), 'false');
await ausschnitt(p, form, 'mail-newsletter-aus');

// The hosted page refuses immediate signups until its signup protection is enabled.
const signupUrl = `${BASE}/api/subscribe`;
const unprotected = await neueSeite(signupUrl);
await unprotected.goto(`${BASE}/subscribe`);
await unprotected.getByLabel(/E-Mail-Adresse/).fill(`tags-protection-required-${lauf}@example.test`);
await unprotected.getByRole('checkbox').click();
const refused = unprotected.waitForResponse((response) =>
  response.url() === signupUrl && response.request().method() === 'POST');
await unprotected.locator('form button[type=submit]').click();
assert.equal((await refused).status(), 503);
await h1(unprotected, 'Das hat leider nicht geklappt');
await unprotected.close();

await nav(p, 'Schutz vor Bots');
await p.getByRole('tab', { name: 'Formulare und Seiten' }).click();
await p.getByRole('switch', { name: 'Anmeldeseite unter der Systemadresse' }).click();
await p.getByRole('button', { name: 'Speichern' }).click();
await p.getByText('Gespeichert. Gilt ab sofort').waitFor();
const gast = await neueSeite();
await gast.goto(`${BASE}/subscribe`);
const direkt = `tags-direkt-${lauf}@example.test`;
await gast.getByLabel(/E-Mail-Adresse/).fill(direkt);
await gast.getByRole('checkbox').click();
await gast.getByTestId('schutz').locator('.torwache-status[data-state=done]').waitFor({ state: 'attached', timeout: 30000 });
await gast.locator('form button[type=submit]').click();
await h1(gast, 'Vielen Dank!');
await gast.getByText('Ihre Anmeldung ist eingegangen.', { exact: false }).waitFor();
await bilder(gast, 'mail-seite-sofort');
await gast.context().close();
await nav(p, 'Empfänger');
await p.getByRole('link', { name: direkt }).first().click();
await h1(p, direkt);
await p.getByText('Nein, ohne Bestätigungs-Mail angemeldet').waitFor();
await ausschnitt(p, p.locator('main'), 'mail-nachweis-newsletter');
const post = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${direkt}"`)}`)).json();
assert.equal(post.messages_count, 0, 'trotz „aus“ ging eine Mail raus');
await nav(p, 'Tags');
await h1(p, 'Tags');

// Website forms: from setup and a private test to release and the recipient tag.
const navigation = (await leiste.getByRole('link').allInnerTexts()).map((text) => text.trim());
assert.equal(navigation.indexOf('Formulare'), navigation.indexOf('Tags') + 1);
const formsUrl = (url) => url.pathname.endsWith('/api/ways');
let finishLoading;
const loading = new Promise((resolve) => (finishLoading = resolve));
await p.route(formsUrl, async (route) => {
  await loading;
  await route.fulfill({ status: 500, json: {} });
});
await nav(p, 'Formulare');
await h1(p, 'Formulare');
await p.getByTestId('platzhalter').waitFor();
await bilder(p, 'forms-loading');
finishLoading();
await p.getByRole('alert').filter({ hasText: 'Die Formulare konnten nicht geladen werden.' }).waitFor();
await bilder(p, 'forms-error');
await p.unroute(formsUrl);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch keine Formulare.').waitFor();
assert.equal(await p.getByRole('button', { name: 'Neues Formular' }).count(), 1);
await bilder(p, 'forms-empty');

const editor = dialog(p);
const domainName = 'Website Kartenverkauf';
const phpName = 'Vormerken im Shop';
const formRow = (name) => p.getByRole('listitem').filter({ hasText: name });
const openForm = (name) => formRow(name).getByRole('button', { name: /Einbau und Test/ }).click();
// New forms go live at once by default; the flows below that test first switch that off.
const fillForm = async (name, integration, { immediate = false } = {}) => {
  await p.getByRole('button', { name: 'Neues Formular' }).click();
  await editor.getByLabel('Name', { exact: true }).fill(name);
  await editor.getByLabel('Einbau auf Ihrer Website').selectOption(integration);
  // The code with all fields in it; the short one for fields from here is in form-template.mjs.
  if (integration === 'domain') await editor.getByRole('radio', { name: /^Felder auf der Website/ }).check();
  await editor.getByLabel('Tag', { exact: true }).selectOption({ label: 'Kartenverkauf' });
  const publishSwitch = editor.getByRole('switch', { name: 'Sofort für alle freischalten' });
  assert.equal(await publishSwitch.getAttribute('aria-checked'), 'true', 'new forms go live at once by default');
  if (!immediate) await publishSwitch.click();
};

await fillForm(phpName, 'php');
const mailSwitch = editor.getByRole('switch', { name: 'Bestätigungs-Mail', exact: true });
assert.equal(await mailSwitch.getAttribute('aria-checked'), 'true');
await bilder(p, 'forms-tag-mail-on');
await mailSwitch.focus();
await p.keyboard.press('Space');
assert.equal(await mailSwitch.getAttribute('aria-checked'), 'false');
// Without the mail "Kein Bot-Schutz" is not selectable, so the dialog moves to Torwache by itself.
assert.equal(await editor.getByRole('radio', { name: /^Kein Bot-Schutz/ }).isChecked(), false);
assert.equal(await editor.getByRole('radio', { name: /^Torwache/ }).isChecked(), true);
await bilder(p, 'forms-php-setup');
// Torwache needs the website address first.
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByRole('alert').filter({ hasText: /fehlt die Adresse Ihrer Website/ }).first().waitFor();
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await p.goto(`${BASE}/admin/bot-protection`);
await p.getByRole('tab', { name: 'Formulare und Seiten' }).click();
await p.getByLabel('Adressen Ihrer Website').fill('127.0.0.1');
await p.getByRole('button', { name: 'Speichern' }).click();
await p.getByText('Gespeichert. Gilt ab sofort').waitFor();
await p.goto(`${BASE}/admin/forms`);
await fillForm(phpName, 'php');
await mailSwitch.click();
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText(`Code für „${phpName}“`).waitFor();
await editor.getByText(/öffentlichen Webordner.*signup\.php/).waitFor();
const phpCode = await editor.getByLabel('Code für die Website').inputValue();
assert.match(phpCode, /^<\?php/);
assert.match(phpCode, /submitForm/);
// Card 58A2A8A5: without Turnstile the code and its instructions say nothing about it.
const noTurnstile = async (label, codeText) => {
  assert.doesNotMatch(codeText, /turnstile|cloudflare/i, `${label}: code`);
  assert.doesNotMatch(await editor.innerText(), /turnstile|cloudflare/i, `${label}: dialog`);
};
await noTurnstile('PHP form without Turnstile', phpCode);
await bilder(p, 'forms-php-code');
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await formRow(phpName).getByText(/ohne Bestätigungs-Mail/).waitFor();

await fillForm(domainName, 'domain');
const protectionChoice = (name) => editor.getByRole('group', { name: 'Schutz vor Bots' }).getByRole('radio', { name });
await protectionChoice(/^Cloudflare Turnstile/).check();
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText('Für die Sicherheitsprüfung fehlt der Site Key von Cloudflare Turnstile.').waitFor();
await bilder(p, 'forms-turnstile-error');
await protectionChoice(/^(Ohne|Kein)/).check();
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText(`Code für „${domainName}“`).waitFor();
await editor.getByText(/wo das Formular erscheinen soll.*Nach jeder Änderung bitte neu einfügen/).waitFor();
const code = await editor.getByLabel('Code für die Website').inputValue();
assert.ok(code.includes(`${BASE}/api/ways/`));
await noTurnstile('Turnstile switched off again', code);
await editor.getByRole('button', { name: 'Code kopieren' }).click();
await editor.getByRole('button', { name: 'Kopiert' }).waitFor();
assert.equal(await p.evaluate(() => navigator.clipboard.readText()), code);
assert.doesNotMatch(code, /\.sofort|\.fehler/);
await bilder(p, 'forms-domain-code');
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });

// The form's confirmation mail is the tag's fixed standard text: no editor behind the form (Lino 20.12.).
await formRow(domainName).getByRole('button', { name: /bearbeiten/i }).click();
await editor.getByLabel('Name', { exact: true }).waitFor();
assert.equal(await editor.getByRole('link', { name: /Bestätigungs-Mail bearbeiten/ }).count(), 0);
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
const subject = 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung';
const mailText = 'Ein Klick, und Sie erhalten den Newsletter';

const testEmail = 'kartenverkauf-test@example.test';
await openForm(domainName);
await editor.getByRole('button', { name: 'Test vorbereiten' }).click();
await editor.getByLabel('Testadresse').fill(testEmail);
await editor.getByRole('button', { name: 'Testadresse festlegen' }).click();
await editor.getByText(testEmail, { exact: true }).waitFor();
assert.equal(await editor.getByRole('button', { name: 'Für alle freischalten' }).count(), 0);
await bilder(p, 'forms-test-address');

const website = createServer((_, response) => {
  response.setHeader('Content-Type', 'text/html; charset=utf-8');
  response.end(`<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width">
<title>Beispielpraxis · Test-Website</title><style>:root{color-scheme:light dark}body{font-family:system-ui;max-width:36rem;margin:2rem auto;padding:0 1rem}
label{display:block;margin:.6rem 0}button{padding:.5rem 1rem}</style></head>
<body><p>Test-Website · Beispielpraxis</p><h1>Kartenverkauf</h1><p>Wir sagen Bescheid, sobald es losgeht.</p>${code}</body></html>`);
});
await new Promise((resolve) => website.listen(0, '127.0.0.1', resolve));
try {
  const guest = await neueSeite();
  const websiteUrl = `http://127.0.0.1:${website.address().port}/`;
  await guest.goto(websiteUrl);
  const enter = async (address) => {
    await guest.getByLabel('E-Mail-Adresse').fill(address);
    await guest.getByRole('checkbox').check();
    await guest.getByRole('button', { name: 'Eintragen' }).click();
  };
  await enter('blocked-before-release@example.test');
  await guest.getByRole('alert').filter({ hasText: /noch im Test/ }).waitFor();
  await enter(testEmail);
  await guest.getByRole('status').filter({ hasText: /Danke! Bitte schauen Sie in Ihr Postfach/ }).waitFor();
  await bilder(guest, 'forms-website-confirmation');

  const testMail = await mail(testEmail, subject);
  assert.ok(testMail.includes(mailText));
  if (BILDER) {
    const [messageId] = await knownMessages(testEmail, subject);
    const mailbox = await browser.newContext();
    const message = await mailbox.newPage();
    await message.goto(`${API}/view/${messageId}`);
    await message.getByText(subject, { exact: true }).filter({ visible: true }).first().waitFor();
    await bilder(message, 'forms-delivered-mail');
    await mailbox.close();
  }
  await guest.goto(link(testMail, '/confirm'));
  await guest.locator('button[type=submit]').click();
  await h1(guest, 'Sie sind angemeldet');

  await editor.getByRole('button', { name: 'Test prüfen' }).click();
  await editor.getByText(/Der Testeintrag war erfolgreich/).waitFor();
  await bilder(p, 'forms-ready-to-publish');
  await editor.getByRole('button', { name: 'Für alle freischalten' }).click();
  await formRow(domainName).getByText('Für alle frei', { exact: true }).waitFor();
  await p.getByRole('status').filter({ hasText: /ist für alle frei/ }).waitFor();
  await bilder(p, 'forms-published');

  await guest.goto(websiteUrl);
  const publicEmail = 'kartenverkauf-leser@example.test';
  await enter(publicEmail);
  await guest.getByRole('status').filter({ hasText: /Danke! Bitte schauen Sie in Ihr Postfach/ }).waitFor();
  await guest.goto(link(await mail(publicEmail, subject), '/confirm'));
  await guest.locator('button[type=submit]').click();
  await h1(guest, 'Sie sind angemeldet');
  await guest.context().close();

  await formRow(domainName).getByRole('link', { name: /Kartenverkauf/ }).click();
  await h1(p, 'Empfänger');
  await p.getByRole('link', { name: publicEmail }).first().click();
  await h1(p, publicEmail);
  await p.getByText('Kartenverkauf', { exact: true }).first().waitFor();
  assert.equal(await p.getByText(/Fassung der Einwilligung: weg-/).count(), 0);
  await bilder(p, 'forms-recipient-tag');
  // The way of every entry stays in the history (card 2C527233).
  await p.getByText(`Eingetragen über das Formular „${domainName}“ · Tag „Kartenverkauf“`).waitFor();
  await p.getByText('Verlauf', { exact: true }).first().evaluate((e) => e.scrollIntoView({ block: 'start' }));
  await bilder(p, 'forms-recipient-history');
  // A note for staff on the address, saved and still there after reloading.
  const note = p.getByLabel('Notiz zu dieser Adresse');
  await note.fill('Ruft am liebsten montags zurück.');
  await p.getByRole('button', { name: 'Notiz speichern' }).click();
  await p.getByRole('status').filter({ hasText: 'Notiz gespeichert.' }).waitFor();
  await bilder(p, 'recipient-note');
  await p.reload();
  assert.equal(await p.getByLabel('Notiz zu dieser Adresse').inputValue(), 'Ruft am liebsten montags zurück.');
} finally {
  website.closeAllConnections();
  await new Promise((resolve) => website.close(resolve));
}

// A form without tag (card 2C527233): signs up for the newsletter itself, confirmation and release work as with a tag.
{
  await nav(p, 'Formulare');
  await h1(p, 'Formulare');
  const plainName = 'Newsletter in der Fußzeile';
  await p.getByRole('button', { name: 'Neues Formular' }).click();
  await editor.getByLabel('Name', { exact: true }).fill(plainName);
  assert.equal(await editor.getByLabel('Tag', { exact: true }).inputValue(), '0', 'a new form starts without tag');
  await editor.getByText('Wer sich einträgt, wird zum Newsletter angemeldet und bekommt keinen Tag.').waitFor();
  await bilder(p, 'forms-no-tag-setup');
  await editor.getByRole('radio', { name: /^Felder auf der Website/ }).check();
  // This flow runs the test first.
  await editor.getByRole('switch', { name: 'Sofort für alle freischalten' }).click();
  await editor.getByRole('button', { name: 'Anlegen' }).click();
  await editor.getByText(`Code für „${plainName}“`).waitFor();
  const plainCode = await editor.getByLabel('Code für die Website').inputValue();
  assert.match(plainCode, /Newsletter erhalten/);
  await p.keyboard.press('Escape');
  await editor.waitFor({ state: 'hidden' });
  await formRow(plainName).getByText(/Meldet zum Newsletter an, ohne Tag/).waitFor();
  await bilder(p, 'forms-no-tag-list');

  const plainTest = 'fusszeile-test@example.test';
  await openForm(plainName);
  await editor.getByRole('button', { name: 'Test vorbereiten' }).click();
  await editor.getByLabel('Testadresse').fill(plainTest);
  await editor.getByRole('button', { name: 'Testadresse festlegen' }).click();
  await editor.getByText(plainTest, { exact: true }).waitFor();
  const plainSite = createServer((_, response) => {
    response.setHeader('Content-Type', 'text/html; charset=utf-8');
    response.end(`<!doctype html><html lang="de"><head><meta charset="utf-8"><title>Beispielpraxis</title></head><body><h1>Startseite</h1>${plainCode}</body></html>`);
  });
  await new Promise((resolve) => plainSite.listen(0, '127.0.0.1', resolve));
  try {
    const guest = await neueSeite();
    await guest.goto(`http://127.0.0.1:${plainSite.address().port}/`);
    await guest.getByLabel('E-Mail-Adresse').fill(plainTest);
    await guest.getByRole('checkbox').check();
    // The previous form and hosted signup tests used the same source address.
    // Start both entries of this form in a fresh minute window.
    await guest.waitForTimeout(61_000);
    const submitted = guest.waitForResponse((response) =>
      response.url().startsWith(`${BASE}/api/ways/`) && response.request().method() === 'POST');
    await guest.getByRole('button', { name: 'Eintragen' }).click();
    const signup = await submitted;
    assert.equal(signup.status(), 200, await signup.text());
    await guest.getByRole('status').filter({ hasText: /Bitte schauen Sie in Ihr Postfach/ }).waitFor();
    const confirmLink = link(await mail(plainTest, 'Bitte bestätigen Sie'), '/confirm');
    await guest.goto(confirmLink);
    await guest.locator('button[type=submit]').click();
    await h1(guest, 'Sie sind angemeldet');
    await guest.context().close();
    await editor.getByRole('button', { name: 'Test prüfen' }).click();
    await editor.getByText(/Der Testeintrag war erfolgreich/).waitFor();
    await editor.getByRole('button', { name: 'Für alle freischalten' }).click();
    await formRow(plainName).getByText('Für alle frei', { exact: true }).waitFor();
    // The same address comes in again through a second form: its way is a second line of the history, not a replacement.
    const knownEmail = 'kartenverkauf-leser@example.test';
    const second = await neueSeite();
    await second.goto(`http://127.0.0.1:${plainSite.address().port}/`);
    await second.getByLabel('E-Mail-Adresse').fill(knownEmail);
    await second.getByRole('checkbox').check();
    await second.getByRole('button', { name: 'Eintragen' }).click();
    await second.getByRole('status').filter({ hasText: /Bitte schauen Sie in Ihr Postfach|Danke/ }).first().waitFor();
    await second.context().close();
    await p.keyboard.press('Escape');
    await editor.waitFor({ state: 'hidden' });
    await nav(p, 'Empfänger');
    await p.getByRole('link', { name: knownEmail }).first().click();
    await h1(p, knownEmail);
    await p.getByText(`Eingetragen über das Formular „${plainName}“`).waitFor();
    await p.getByText(`Eingetragen über das Formular „${domainName}“ · Tag „Kartenverkauf“`).waitFor();
    await p.getByText('Verlauf', { exact: true }).first().evaluate((e) => e.scrollIntoView({ block: 'start' }));
    await bilder(p, 'forms-recipient-second-form');
    await nav(p, 'Formulare');
    await h1(p, 'Formulare');
  } finally {
    plainSite.closeAllConnections();
    await new Promise((resolve) => plainSite.close(resolve));
  }
}

// The test is voluntary (card 2C527233): free a form at once, or from the list without any test.
await nav(p, 'Formulare');
await h1(p, 'Formulare');
const livePlain = 'Sofort frei';
await fillForm(livePlain, 'domain', { immediate: true });
await bilder(p, 'forms-publish-now-setup');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText(`Code für „${livePlain}“`).waitFor();
assert.equal(await editor.getByRole('button', { name: 'Test vorbereiten' }).count(), 0, 'a free form needs no test');
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await formRow(livePlain).getByText('Für alle frei', { exact: true }).waitFor();
const skipTest = 'Ohne Test';
await fillForm(skipTest, 'domain');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText(`Code für „${skipTest}“`).waitFor();
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await formRow(skipTest).getByText('Test', { exact: true }).waitFor();
await formRow(skipTest).getByRole('button', { name: `„${skipTest}“ freischalten` }).click();
await editor.getByText('Sie haben dieses Formular noch nicht getestet.').waitFor();
await bilder(p, 'forms-publish-without-test');
await editor.getByRole('button', { name: 'Freischalten', exact: true }).click();
await formRow(skipTest).getByText('Für alle frei', { exact: true }).waitFor();
await p.getByRole('status').filter({ hasText: /ist für alle frei/ }).waitFor();
await bilder(p, 'forms-published-without-test');
for (const name of [livePlain, skipTest]) {
  await formRow(name).getByRole('button', { name: `„${name}“ bearbeiten` }).click();
  await editor.getByRole('button', { name: 'Löschen' }).click();
  await editor.getByRole('button', { name: 'Löschen' }).click();
  await editor.waitFor({ state: 'hidden' });
}

// Several forms with Turnstile on one page (card 2C527233): api.js comes once, and nothing runs before someone uses a form.
const secured = 'Mit Sicherheitsprüfung';
await fillForm(secured, 'domain', { immediate: true });
await protectionChoice(/^Cloudflare Turnstile/).check();
await editor.getByLabel('Site Key', { exact: true }).fill('0x4AAAA-e2e');
await editor.getByLabel('Secret Key', { exact: true }).fill('e2e-secret-key');
await bilder(p, 'forms-turnstile-keys');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await editor.getByText(`Code für „${secured}“`).waitFor();
const securedCode = await editor.getByLabel('Code für die Website').inputValue();
if (process.env.SNIPPET_OUT) writeFileSync(process.env.SNIPPET_OUT, securedCode);
assert.deepEqual([...securedCode.matchAll(/<script[^>]*\ssrc="([^"]+)"/g)].map((m) => m[1]), [`${BASE}/embed/v1.js`], 'one script line, none that loads api.js on its own');
assert.doesNotMatch(securedCode, /class="cf-turnstile"/, 'no implicit widget');
assert.match(securedCode, /<div class="nl-turnstile" data-sitekey="0x4AAAA-e2e"><\/div>/, 'Turnstile on: its widget');
assert.match(await editor.innerText(), /nl-turnstile \(Sicherheitsprüfung\)/, 'Turnstile on: the instructions name its class');
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
{
  const stub = (counts) => `window.__ts = ${counts}; window.turnstile = { render(el, o) { window.__ts.renders++; setTimeout(() => o.callback('gut'), 5); return 'w' + window.__ts.renders; }, reset() { window.__ts.resets++; } };`;
  const run = async (name, html, implicitStub) => {
    const guest = await neueSeite();
    let apiRequests = 0;
    await guest.route(/challenges\.cloudflare\.com\/turnstile\/v0\/api\.js/, (route) => {
      apiRequests++;
      route.fulfill({
        contentType: 'text/javascript',
        // The real script renders every `.cf-turnstile` it finds as soon as it is there; the stub does the same.
        body: `if (!window.turnstile) { ${stub('{ renders: 0, resets: 0 }')} document.querySelectorAll('.cf-turnstile').forEach((el) => window.turnstile.render(el, { callback() {} })); }`,
      });
    });
    const posted = [];
    await guest.route(/\/api\/ways\//, (route) => {
      posted.push(route.request().postDataJSON());
      route.fulfill({ contentType: 'application/json', headers: { 'access-control-allow-origin': '*' }, body: '{"ok":true,"immediate":false}' });
    });
    await guest.setContent(`<!doctype html><title>${name}</title><body>${html}</body>`);
    await guest.waitForTimeout(800);
    const atLoad = { apiRequests, renders: await guest.evaluate(() => window.__ts?.renders ?? 0) };
    return { guest, atLoad, count: () => apiRequests, posted };
  };
  // Before: the old snippet, one script tag and one implicit widget per form.
  const oldForm = (n) => `<form id="old-${n}"><input type="email" name="email"><div class="cf-turnstile" data-sitekey="0x4AAAA-e2e"></div></form><script src="https://challenges.cloudflare.com/turnstile/v0/api.js" async defer></script>`;
  const before = await run('before', [1, 2, 3].map(oldForm).join('\n'));
  await before.guest.context().close();
  // After: the new snippet three times.
  const after = await run('after', Array(3).fill(securedCode).join('\n'));
  assert.deepEqual(after.atLoad, { apiRequests: 0, renders: 0 }, 'nothing is loaded or started while the page loads');
  const forms = [0, 1, 2].map((n) => after.guest.locator('form.nl-form').nth(n));
  await forms[0].getByLabel('E-Mail-Adresse').focus();
  await after.guest.waitForFunction(() => window.__ts?.renders === 1);
  assert.equal(after.count(), 1, 'api.js comes once');
  await forms[1].getByLabel('E-Mail-Adresse').focus();
  await forms[2].getByLabel('E-Mail-Adresse').focus();
  await after.guest.waitForFunction(() => window.__ts?.renders === 3);
  assert.equal(after.count(), 1, 'api.js still comes once with three forms');
  assert.equal(await after.guest.evaluate(() => window.__ts.renders), 3, 'one widget per form');
  // Used without waiting for focus events: the answer is awaited, then sent.
  await forms[1].getByLabel('E-Mail-Adresse').fill('mehrere-formulare@example.test');
  await forms[1].getByRole('checkbox').check();
  await forms[1].getByRole('button', { name: 'Eintragen' }).click();
  await forms[1].getByRole('status').filter({ hasText: /Bitte schauen Sie in Ihr Postfach/ }).waitFor();
  assert.equal(after.posted.length, 1);
  assert.equal(after.posted[0].turnstile, 'gut', 'the answer of the form travels with the entry');
  await after.guest.waitForFunction(() => window.__ts.resets === 1);
  console.log(`MEASUREMENT before: api.js requests ${before.atLoad.apiRequests}, widgets started at load ${before.atLoad.renders}; after: api.js requests ${after.atLoad.apiRequests}, widgets started at load ${after.atLoad.renders} (3 forms)`);
  await after.guest.context().close();
}
// Card 58A2A8A5: saved with Site Key and Secret Key, later switched off: the code says nothing about Turnstile any more.
await formRow(secured).getByRole('button', { name: `„${secured}“ bearbeiten` }).click();
await protectionChoice(/^(Ohne|Kein)/).check();
await editor.getByRole('button', { name: 'Speichern' }).click();
await editor.waitFor({ state: 'hidden' });
await formRow(secured).getByRole('button', { name: `Code für „${secured}“ anzeigen` }).click();
await editor.getByText(`Code für „${secured}“`).waitFor();
const switchedOffCode = await editor.getByLabel('Code für die Website').inputValue();
await noTurnstile('saved with keys, then switched off', switchedOffCode);
assert.ok(!switchedOffCode.includes('0x4AAAA-e2e'), 'the saved Site Key is not in the code');
await bilder(p, 'forms-code-turnstile-switched-off');
await p.keyboard.press('Escape');
await editor.waitFor({ state: 'hidden' });
await formRow(secured).getByRole('button', { name: `„${secured}“ bearbeiten` }).click();
await editor.getByRole('button', { name: 'Löschen' }).click();
await editor.getByRole('button', { name: 'Löschen' }).click();
await editor.waitFor({ state: 'hidden' });

// Address per form (card 77339CAF): right after the name, both ways named the same everywhere, problems at their input.
await nav(p, 'Formulare');
await h1(p, 'Formulare');
/** Waits for `target`; a passkey confirmation asked for on the way is given. */
const afterConfirmation = async (target) => {
  const confirm = p.getByRole('button', { name: 'Mit Passkey bestätigen' });
  await confirm.or(target).first().waitFor();
  if (await confirm.isVisible()) await confirm.click();
  await target.waitFor();
};
const probe = 'Fehlerprobe Adresse';
await fillForm(probe, 'domain');
assert.deepEqual(
  await editor.locator('#form-name, #form-address, #form-integration').evaluateAll((l) => l.map((e) => e.id)),
  ['form-name', 'form-address', 'form-integration'],
);
const address = editor.getByLabel('Adresse für Bestätigungen');
assert.deepEqual((await address.locator('option').allInnerTexts()).slice(1), ['Eigene Domain (DNS)', 'Über Ihre Website']);
await address.selectOption('website');
const page = editor.getByLabel('Seite auf Ihrer Website', { exact: true });
await page.fill('https://www.example.test/seite');
await editor.getByRole('button', { name: 'Anlegen' }).click();
await afterConfirmation(editor.locator('#form-link-page-fehler'));
assert.match(await editor.locator('#form-link-page-fehler').innerText(), /\.php/);
assert.equal(await page.getAttribute('aria-invalid'), 'true');
assert.match(await page.getAttribute('aria-describedby'), /form-link-page-fehler/);
// The form exists, the dialog keeps what was entered.
assert.equal(await page.inputValue(), 'https://www.example.test/seite');
assert.equal(await address.inputValue(), 'website');
await address.selectOption('subdomain');
const host = editor.getByLabel('Eigene Domain', { exact: true });
await host.fill('192.0.2.1');
await editor.getByRole('button', { name: 'Speichern' }).click();
await afterConfirmation(editor.locator('#form-link-host-fehler'));
assert.equal(await host.getAttribute('aria-invalid'), 'true');
assert.match(await host.getAttribute('aria-describedby'), /form-link-host-fehler/);
await editor.getByRole('button', { name: 'Löschen' }).click();
await editor.getByRole('button', { name: 'Löschen' }).click();
await editor.waitFor({ state: 'hidden' });
await nav(p, 'Domains & Website');
await h1(p, 'Domains & Website');
const addressCard = p.getByRole('region', { name: 'Adresse in E-Mails' });
await addressCard.getByRole('radio', { name: /^Eigene Domain \(DNS\)/ }).check();
await addressCard.getByLabel('Eigene Domain', { exact: true }).fill('192.0.2.1');
await addressCard.getByRole('button', { name: 'Prüfen und speichern' }).click();
await afterConfirmation(addressCard.locator('#link-host-fehler'));
assert.equal(await addressCard.locator('#link-host').getAttribute('aria-invalid'), 'true');
await addressCard.getByRole('radio', { name: /^Über Ihre Website/ }).check();
await addressCard.getByLabel('Seite auf Ihrer Website', { exact: true }).fill('https://www.example.test/seite');
await addressCard.getByRole('button', { name: 'Prüfen und speichern' }).click();
await afterConfirmation(addressCard.locator('#link-page-fehler'));
assert.equal(await addressCard.locator('#link-page').getAttribute('aria-invalid'), 'true');

await p.route(sitzung, async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.rechte = ['kontakte.lesen'];
  if (session.benutzer?.superadmin !== undefined) session.benutzer.superadmin = false;
  if (session.superadmin !== undefined) session.superadmin = false;
  await route.fulfill({ response, json: session });
});
await p.goto(`${BASE}/admin/forms`);
await p.getByText('Sie dürfen Formulare ansehen, aber nicht ändern.').waitFor();
await formRow(domainName).getByRole('button', { name: /Code für.*anzeigen/ }).waitFor();
assert.equal(await p.getByRole('button', { name: /Neues Formular|bearbeiten|Einbau und Test/i }).count(), 0);
await bilder(p, 'forms-read-only');
await p.unroute(sitzung);
await p.reload();
await nav(p, 'Tags');
await h1(p, 'Tags');

// ---------------------------------------------------------------- Sending to a tag (card 03B32A13)
await anlegen('Shop-Eröffnung');
await dialog(p).waitFor({ state: 'hidden' });
await anlegen('Herbstfest');
await dialog(p).waitFor({ state: 'hidden' });
// Both confirmed the tag „Kartenverkauf“ before: one confirmation per address, so the second tag comes without a mail.
for (const email of ['tags-anna@example.test', 'tags-ben@example.test']) {
  // Both subscribed above: no confirmation, a short info mail instead, and the tag counts at once.
  await vormerken('shop-eroeffnung', email, '198.51.100.20');
  assert.match(await mail(email, 'Sie sind bereits angemeldet'), /zusätzlich Informationen zu Shop-Eröffnung/);
}
// A third address gets the tag from the list, without confirmation: the next send reaches it too.
await nav(p, 'Empfänger');
await p.getByRole('row', { name: /tags-cem@example\.test/ }).getByRole('checkbox').click();
await p.getByRole('button', { name: 'Tag setzen' }).click();
await setTag(p, 'Shop-Eröffnung');
await p.getByText('„Shop-Eröffnung“ gilt jetzt für 1 Adresse. Es ging keine Mail raus.').waitFor();

const SUBJECT = 'Unser Shop ist eröffnet';
await nav(p, 'Entwürfe');
// The list of tag choices; a saved draft names itself, the count of a selection (`?ids=`) stays untouched.
const audienceTags = /\/admin\/api\/campaigns\/tags(\?versand=\d+)?$/;
const rightsSentence = /Rechten für alle Newsletter/;
const loadError = /Die Empfängerauswahl konnte nicht geladen werden/;
// A new draft never goes to everybody just because the tag list failed: say so, offer a retry, block creating.
await p.route(audienceTags, (route) => route.fulfill({ status: 500, json: {} }));
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await p.getByText(loadError).waitFor({ timeout: 10000 });
assert.ok(await p.getByRole('button', { name: 'Entwurf anlegen' }).isDisabled());
await bilder(p, 'send-load-error-new');
await p.unroute(audienceTags);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByRole('button', { name: 'Ändern', exact: true }).waitFor();
assert.ok(await p.getByRole('button', { name: 'Entwurf anlegen' }).isEnabled());
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await h1(p, 'Neuer Newsletter');
await p.getByLabel('Betreff').fill(SUBJECT);
await (await plainVersion(p)).fill('Guten Tag,\n\nab heute ist unser Shop geöffnet.\n\nViele Grüße\nBeispielpraxis');
const audience = p.getByRole('group', { name: 'Empfänger' });
const box = (tag) => audience.getByRole('checkbox', { name: new RegExp(`Tag „${tag}“`) });
/** The mail's text version, in the preview of a saved draft. */
async function showText() {
  const text = p.getByRole('button', { name: 'Text', exact: true });
  if (!(await text.isVisible())) await mailView(p, 'Vorschau');
  await text.click();
}
/** Who the saved draft goes to: the number as the title, in one line who that is (card BB05585F). */
async function audienceIs(count, phrase, timeout) {
  await p.getByRole('heading', { name: `An ${count}`, exact: true }).waitFor({ timeout });
  await p.getByText(phrase ? `Personen ${phrase}` : 'Alle Angemeldeten', { exact: true }).waitFor({ timeout });
}
/** The tag choice stays closed until "Ändern". */
async function openChoice() {
  const change = p.getByRole('button', { name: 'Ändern', exact: true });
  const close = p.getByRole('button', { name: 'Fertig', exact: true });
  await change.or(close).or(audience.getByRole('checkbox').first()).first().waitFor();
  if (await change.isVisible()) await change.click();
}
await openChoice();
await audience.getByRole('checkbox', { name: 'Tag „Shop-Eröffnung“ (3 Personen)' }).check();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, SUBJECT);
await audienceIs('3 Personen', 'mit dem Tag „Shop-Eröffnung“');
await showText();
await p.getByText(/Sie sich bei .* für „Shop-Eröffnung“ eingetragen haben/).waitFor();
await bilder(p, 'send-draft');
// Changing the audience saves by itself; the number of the old choice does not stay.
await openChoice();
await box('Shop-Eröffnung').uncheck();
await p.getByText('Alle Angemeldeten', { exact: true }).waitFor({ timeout: 10000 });
assert.equal(await p.getByText('Personen mit dem Tag „Shop-Eröffnung“', { exact: true }).count(), 0);
await bilder(p, 'send-audience-changed');
await box('Shop-Eröffnung').check();
await audienceIs('3 Personen', 'mit dem Tag „Shop-Eröffnung“', 10000);
// The new choice is stored a moment later; a reload before that would bring the old one back.
await p.getByText('Gespeichert', { exact: true }).first().waitFor();
await p.reload();
await h1(p, SUBJECT);
await audienceIs('3 Personen', 'mit dem Tag „Shop-Eröffnung“');
await showText();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText('Geschickt an chef@example.test.').waitFor();
const testMail = await mail('chef@example.test', `[Test] ${SUBJECT}`);
assert.match(testMail, /an 3 Personen mit dem Tag „Shop-Eröffnung“/);
await p.getByLabel('Code aus der Test-Mail').fill(testMail.match(/Code: (\d{6})/)[1]);
await bilder(p, 'send-release');
await p.getByRole('button', { name: 'An 3 Personen senden' }).click();
await h1(p, SUBJECT);
await p.getByText('Empfänger: Tag „Shop-Eröffnung“').waitFor();
const shopMail = await mail('tags-anna@example.test', SUBJECT);
await mail('tags-ben@example.test', SUBJECT);
await p.getByText(/fertig gesendet/).first().waitFor({ timeout: 20000 });
await mail('tags-cem@example.test', SUBJECT); // assigned without confirmation
assert.match(shopMail, /für „Shop-Eröffnung“ eingetragen haben/);
await bilder(p, 'send-report');
await nav(p, 'Versände');
await p.getByRole('link', { name: new RegExp(SUBJECT) }).filter({ hasText: '3 von 3 zugestellt' }).getByText('Tag „Shop-Eröffnung“').waitFor();
await bilder(p, 'send-list');
await leser.goto(link(shopMail, '/preregistration/unsubscribe'));
// The mail offers both ways out; the page behind the first one also ends the newsletter on request.
assert.match(shopMail, /Nur „Shop-Eröffnung“ beenden: /);
assert.match(shopMail, /Vom Newsletter abmelden: /);
await leser.getByRole('button', { name: 'Auch vom Newsletter abmelden' }).click();
await h1(leser, 'Sie sind abgemeldet');
await bilder(leser, 'link-both-ended');
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await openChoice();
await audience.getByRole('checkbox', { name: 'Tag „Shop-Eröffnung“ (2 Personen)' }).waitFor();
// Nobody has entered this tag yet; later the tag is deleted while the draft still names it.
await h1(p, 'Neuer Newsletter');
await p.getByLabel('Betreff').fill('Herbstfest');
await (await plainVersion(p)).fill('Guten Tag,\n\nbis Samstag.');
await audience.getByRole('checkbox', { name: 'Tag „Herbstfest“ (0 Personen)' }).check();
await p.getByText('Senden geht erst, wenn jemand dazu passt.').waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, 'Herbstfest');
await audienceIs('0 Personen', 'mit dem Tag „Herbstfest“');
await bilder(p, 'send-nobody');
const draftUrl = p.url();
// While the tag list loads or after it failed, nobody is told they lack rights.
let answer;
const held = new Promise((resolve) => (answer = resolve));
await p.route(audienceTags, async (route) => {
  await held;
  await route.fulfill({ status: 500, json: {} });
});
await p.reload();
await p.getByTestId('platzhalter').first().waitFor({ timeout: 10000 });
assert.equal(await p.getByText(rightsSentence).count(), 0);
answer();
await p.getByText(loadError).waitFor({ timeout: 10000 });
assert.equal(await p.getByText(rightsSentence).count(), 0);
await bilder(p, 'send-load-error-draft');
await p.unroute(audienceTags);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await openChoice();
await audience.waitFor();
// Without rights for all newsletters the server refuses every change to a tag draft, so no button offers one.
await p.route(audienceTags, (route) => route.fulfill({ json: { allowed: false, tags: [] } }));
await p.reload();
await p.getByText(/Dieser Entwurf geht nur an Personen mit dem Tag „Herbstfest“/).waitFor({ timeout: 10000 });
assert.equal(await p.getByRole('button', { name: /Speichern|Test-Mail|senden$/ }).count(), 0);
await bilder(p, 'send-no-rights');
await p.unroute(audienceTags);
await p.goto(draftUrl);
await nav(p, 'Tags');
await zeile('Herbstfest').getByRole('button', { name: /bearbeiten/i }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.goto(draftUrl);
await p.getByText('Ein gewählter Tag wurde gelöscht. Bitte den Haken entfernen und neu wählen.').waitFor();
await audience.getByRole('checkbox', { name: 'Gelöschter Tag' }).waitFor();
await p.getByText('Senden geht erst, wenn neue Empfänger gewählt sind.').waitFor();
await bilder(p, 'send-tag-deleted');
await nav(p, 'Tags');
await h1(p, 'Tags');

// ---------------------------------------------------------------- Several tags, "or" and "and" (card 03B32A13)
await nav(p, 'Tags');
await h1(p, 'Tags');
for (const name of ['Stammkunden', 'Workshops']) {
  await anlegen(name);
  await dialog(p).waitFor({ state: 'hidden' });
}
const DORA = 'tags-dora@example.test';
const EMIL = 'tags-emil@example.test';
const FRIDA = 'tags-frida@example.test';
for (const [email, tag, name] of [
  [DORA, 'stammkunden', 'Stammkunden'], [DORA, 'workshops', 'Workshops'],
  [EMIL, 'stammkunden', 'Stammkunden'], [FRIDA, 'workshops', 'Workshops'],
]) {
  await vormerken(tag, email, '198.51.100.30');
  if (email === DORA && tag === 'workshops') {
    // Dora is a subscriber since her first entry: no confirmation, the info mail names the new tag.
    assert.match(await mail(email, 'Sie sind bereits angemeldet'), /zusätzlich Informationen zu Workshops/);
    continue;
  }
  await newsletterBestaetigen(leser, email);
}

/** New draft to both tags, test mail, release; returns the subject. */
async function sendToBoth(word, subject, people, phrase) {
  await nav(p, 'Entwürfe');
  await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
  await h1(p, 'Neuer Newsletter');
  await p.getByLabel('Betreff').fill(subject);
  await (await plainVersion(p)).fill('Guten Tag,\n\nam Samstag gibt es einen neuen Kurs.\n\nViele Grüße\nBeispielpraxis');
  await openChoice();
  await box('Stammkunden').check();
  await box('Workshops').check();
  // "at least one" is the start bucket; the other bucket changes the number at once, without saving.
  const bucketOf = (tag) => audience.getByRole('combobox', { name: `Fach für Tag „${tag}“` });
  assert.equal(await bucketOf('Stammkunden').inputValue(), 'any');
  await p.getByText('Geht an 3 Personen mit dem Tag „Stammkunden“ oder „Workshops“.', { exact: false }).waitFor();
  if (word === 'and') for (const tag of ['Stammkunden', 'Workshops']) await bucketOf(tag).selectOption('all');
  await p.getByText(`Geht an ${people} ${phrase}.`, { exact: false }).waitFor();
  await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
  await h1(p, subject);
  await audienceIs(people, phrase);
  await showText();
  await p.getByText(/Sie sich bei .* für „Stammkunden“ (und|oder) „Workshops“ eingetragen haben/).waitFor();
  await bilder(p, `send-several-${word}`);
  // The saved choice comes back after a reload.
  await p.reload();
  await h1(p, subject);
  await openChoice();
  assert.ok(await box('Stammkunden').isChecked() && await box('Workshops').isChecked());
  assert.equal(await audience.getByRole('combobox', { name: 'Fach für Tag „Workshops“' }).inputValue(), word === 'and' ? 'all' : 'any');
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText('Geschickt an chef@example.test.').waitFor();
  const test = await mail('chef@example.test', `[Test] ${subject}`);
  assert.ok(test.includes(`an ${people} ${phrase}.`), test);
  await p.getByLabel('Code aus der Test-Mail').fill(test.match(/Code: (\d{6})/)[1]);
  if (word === 'or') await bilder(p, 'send-several-release');
  await p.getByRole('button', { name: /^An .* senden$/ }).click();
  await h1(p, subject);
  await p.getByText(/fertig gesendet/).first().waitFor({ timeout: 20000 });
  // Once everything is out, no notice still says the mails are being sent.
  await p.getByText('nach und nach gesendet', { exact: false }).waitFor({ state: 'detached', timeout: 5000 });
}

await sendToBoth('or', 'Neuer Kurs am Samstag', '3 Personen', 'mit dem Tag „Stammkunden“ oder „Workshops“');
for (const email of [DORA, EMIL, FRIDA]) await mail(email, 'Neuer Kurs am Samstag');
await p.getByText('Empfänger: Tag „Stammkunden“ oder „Workshops“').waitFor();
await bilder(p, 'send-several-report');

await sendToBoth('and', 'Vorab für Stammkunden', '1 Person', 'mit den Tags „Stammkunden“ und „Workshops“');
const bothMail = await mail(DORA, 'Vorab für Stammkunden');
for (const email of [EMIL, FRIDA]) {
  assert.equal((await knownMessages(email, 'Vorab für Stammkunden')).size, 0, `"and" reached ${email}`);
}
await nav(p, 'Versände');
await p.getByRole('link', { name: /Vorab für Stammkunden/ }).filter({ hasText: '1 von 1 zugestellt' }).getByText('Tags „Stammkunden“ und „Workshops“').waitFor();
await p.getByRole('link', { name: /Neuer Kurs am Samstag/ }).filter({ hasText: '3 von 3 zugestellt' }).getByText('Tag „Stammkunden“ oder „Workshops“').waitFor();
await bilder(p, 'send-several-list');

// Three buckets per tag (card 120147AB): must have all, must have at least one, must have none.
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await h1(p, 'Neuer Newsletter');
await p.getByLabel('Betreff').fill('Nur Stammkunden ohne Workshop');
await (await plainVersion(p)).fill('Guten Tag,\n\nein Hinweis nur für Stammkunden.\n\nViele Grüße\nBeispielpraxis');
await openChoice();
await box('Stammkunden').check();
await box('Workshops').check();
const bucketSelect = (tag) => audience.getByRole('combobox', { name: `Fach für Tag „${tag}“` });
assert.deepEqual(
  await bucketSelect('Workshops').locator('option').allInnerTexts(),
  ['Muss alle haben', 'Muss mindestens einen haben', 'Darf keinen haben'],
);
await bucketSelect('Stammkunden').selectOption('all');
await bucketSelect('Workshops').selectOption('none');
await p.getByText('Geht an 1 Person mit dem Tag „Stammkunden“, ohne den Tag „Workshops“.', { exact: false }).waitFor();
await bilder(p, 'send-buckets-none');
await bucketSelect('Workshops').selectOption('any');
await p.getByText('Geht an 1 Person mit dem Tag „Stammkunden“ sowie dem Tag „Workshops“.', { exact: false }).waitFor();
await bucketSelect('Workshops').selectOption('none');
await p.getByText('Geht an 1 Person mit dem Tag „Stammkunden“, ohne den Tag „Workshops“.', { exact: false }).waitFor();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, 'Nur Stammkunden ohne Workshop');
await audienceIs('1 Person', 'mit dem Tag „Stammkunden“, ohne den Tag „Workshops“');
// The saved buckets come back after a reload.
await p.reload();
await h1(p, 'Nur Stammkunden ohne Workshop');
await openChoice();
assert.equal(await bucketSelect('Stammkunden').inputValue(), 'all');
assert.equal(await bucketSelect('Workshops').inputValue(), 'none');
await bilder(p, 'send-buckets-saved');

// The count of an unsaved choice fails: say so and offer a retry instead of counting for ever.
const counting = '**/admin/api/campaigns/tags?*';
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await p.route(counting, (route) => route.fulfill({ status: 500, json: {} }));
await openChoice();
await box('Stammkunden').check();
await p.getByText('Die Empfänger konnten nicht gezählt werden.').waitFor();
await bilder(p, 'send-several-count-error');
await p.unroute(counting);
await p.getByRole('button', { name: 'Erneut zählen' }).click();
await p.getByText(/Geht an 2 Personen mit dem Tag „Stammkunden“\./).waitFor();

// One click on the link of a mail to two tags leaves both.
await leser.goto(link(bothMail, '/preregistration/unsubscribe'));
await leser.getByText(/Stammkunden und Workshops/).first().waitFor();
await leser.getByText('Ihr Newsletter-Abo bleibt bestehen.', { exact: false }).waitFor();
await bilder(leser, 'send-several-unsubscribe');
await leser.getByRole('button', { name: 'Nur diese Mails beenden' }).click();
await h1(leser, 'Diese Mails sind beendet');
// The new draft above has a ticked tag: leaving it asks first (card 3200D68D).
let question = '';
p.once('dialog', (d) => {
  question = d.message();
  void d.accept();
});
await nav(p, 'Entwürfe');
assert.match(question, /noch nicht angelegt/);
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await openChoice();
await audience.getByRole('checkbox', { name: 'Tag „Stammkunden“ (1 Person)' }).waitFor();
await audience.getByRole('checkbox', { name: 'Tag „Workshops“ (1 Person)' }).waitFor();
// Two tags in a saved draft: without rights, and after one of them was deleted.
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).click();
await h1(p, 'Neuer Newsletter');
await p.getByLabel('Betreff').fill('Kurse im Frühjahr');
await (await plainVersion(p)).fill('Guten Tag,\n\nbis bald.');
await openChoice();
await box('Stammkunden').check();
await box('Workshops').check();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, 'Kurse im Frühjahr');
const twoTagDraft = p.url();
await p.route(audienceTags, (route) => route.fulfill({ json: { allowed: false, tags: [] } }));
await p.reload();
await p.getByText(rightsSentence).waitFor();
await p.getByText(/„Stammkunden“ oder „Workshops“/).first().waitFor();
await bilder(p, 'send-several-no-rights');
await p.unroute(audienceTags);
await nav(p, 'Tags');
await zeile('Workshops').getByRole('button', { name: /bearbeiten/i }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.goto(twoTagDraft);
await p.getByText('Ein gewählter Tag wurde gelöscht. Bitte den Haken entfernen und neu wählen.').waitFor();
await audience.getByRole('checkbox', { name: 'Gelöschter Tag' }).waitFor();
await showText();
await p.getByText('für „Stammkunden“ eingetragen haben', { exact: false }).waitFor();
await bilder(p, 'send-several-tag-deleted');
await nav(p, 'Tags');
await h1(p, 'Tags');

// ---------------------------------------------------------------- Delete with a confirmation question
await zeile('Sommerfest').getByRole('button', { name: /bearbeiten/i }).click();
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).getByText('Tag „Sommerfest“ löschen?').waitFor();
await dialog(p).getByText(/Die Adressen selbst bleiben\. Die Website kann danach niemanden mehr dafür eintragen\./).waitFor();
await bilder(p, 'tag-loeschen');
await dialog(p).getByRole('button', { name: 'Löschen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await zeile('Sommerfest').waitFor({ state: 'hidden' });

// ---------------------------------------------------------------- Tag setzen for several addresses
await nav(p, 'Empfänger');
await h1(p, 'Empfänger');
await zeileTag(p);
await p.getByRole('checkbox', { name: 'Alle auf dieser Seite auswählen' }).filter({ visible: true }).click();
await p.getByRole('button', { name: 'Tag setzen' }).waitFor();
await bilder(p, 'assign-selection');
// While the tags load the dialog shows placeholders in the shape of its content, and a load error offers a retry.
const dialogTagsUrl = (url) => url.pathname.endsWith('/api/tag-assignments/targets');
let answerDialogTags;
const dialogHeld = new Promise((r) => (answerDialogTags = r));
await p.route(dialogTagsUrl, async (route) => {
  await dialogHeld;
  await route.fulfill({ status: 500, json: { fehler: 'Die Tags konnten nicht geladen werden.' } });
});
await p.getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).getByTestId('platzhalter').waitFor();
await bilder(p, 'assign-loading');
answerDialogTags();
await dialog(p).getByRole('button', { name: 'Erneut versuchen' }).waitFor();
await bilder(p, 'assign-load-error');
await p.unroute(dialogTagsUrl);
await p.route(dialogTagsUrl, (route) => route.fulfill({ json: [] }));
await dialog(p).getByRole('button', { name: 'Erneut versuchen' }).click();
await dialog(p).getByRole('link', { name: 'Legen Sie zuerst einen an.' }).waitFor();
await bilder(p, 'assign-no-tags');
await p.unroute(dialogTagsUrl);
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).getByLabel('Tag', { exact: true }).selectOption({ label: 'Stammkunden' });
// A tag has no confirmation of its own: nothing to choose, and the dialog says that no mail goes out.
await dialog(p).getByText(/Es geht keine Mail raus, ein Tag braucht keine Bestätigung\./).waitFor();
await dialog(p).getByText(/Die Zuordnung steht im Protokoll/).waitFor();
assert.equal(await dialog(p).getByRole('radio').count(), 0);
await bilder(p, 'assign-without-mail');
// Only the newsletter as target is asked about a confirmation mail.
await dialog(p).getByLabel('Tag', { exact: true }).selectOption('newsletter');
await dialog(p).getByRole('radio', { name: /Mit Bestätigungs-Mail/ }).waitFor();
await dialog(p).getByRole('radio', { name: /Ohne Bestätigung/ }).waitFor();
await dialog(p).getByLabel('Tag', { exact: true }).selectOption({ label: 'Stammkunden' });
await dialog(p).getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/„Stammkunden“ gilt jetzt für \d+ Adress(en|e)\. Es ging keine Mail raus\./).waitFor();
await p.getByText('Stammkunden').filter({ visible: true }).first().waitFor();
await bilder(p, 'assign-done');

// One address from the list: the dialog names it and says that the tag applies at once.
await p.getByRole('checkbox', { name: 'tags-dora@example.test auswählen' }).filter({ visible: true }).click();
await p.getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).getByText('Tag setzen für tags-dora@example.test').waitFor();
await dialog(p).getByLabel('Tag', { exact: true }).selectOption({ label: 'Shop-Eröffnung' });
await dialog(p).getByText(/1 Adresse erhält „Shop-Eröffnung“ sofort\./).waitFor();
await bilder(p, 'assign-one');
await dialog(p).getByRole('button', { name: 'Tag setzen' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/„Shop-Eröffnung“ gilt jetzt für 1 Adresse\. Es ging keine Mail raus\./).waitFor();
await p.getByRole('button', { name: 'Auswahl aufheben' }).waitFor({ state: 'hidden' });

// A mail the server did not accept stays listed with a button to send it again.
const failedUrl = (url) => url.pathname.endsWith('/api/tag-assignments/failed');
await p.route(failedUrl, (route) => route.fulfill({ json: [{ contact_id: 1, email: 'tags-cem@example.test', name: 'Stammkunden' }] }));
await p.reload();
await p.getByRole('button', { name: 'Mail erneut senden' }).waitFor();
await bilder(p, 'assign-failed');
await p.unroute(failedUrl);

// ---------------------------------------------------------------- The designed mail to a tag as its reader gets it
const api = await verwaltungsApi(p.context(), BASE);
const reader = 'tags-sommer@example.test';
await nav(p, 'Tags');
await anlegen('Sommerkurs');
await dialog(p).waitFor({ state: 'hidden' });
await zeile('Sommerkurs').waitFor();
await vormerken('sommerkurs', reader);
await newsletterBestaetigen(leser, reader);
const course = (await api.get('tags')).find((t) => t.name === 'Sommerkurs');
const SUMMER = 'Der Sommerkurs beginnt';
const draft = await api.post('campaigns', {
  betreff: SUMMER,
  text: '',
  tags: [course.id],
  blocks: [
    { type: 'heading', text: SUMMER },
    { type: 'text', text: 'Guten Tag,\n\nab Montag geht es los. Bitte bringen Sie bequeme Kleidung mit.' },
  ],
});
await api.post(`campaigns/${draft.id}/test`);
await api.post(`campaigns/${draft.id}/release`, { code: (await mail('chef@example.test', `[Test] ${SUMMER}`)).match(/Code: (\d{6})/)[1] });
await mail(reader, SUMMER);
const [delivered] = await knownMessages(reader, SUMMER);
await leser.goto(`${API}/view/${delivered}.html`);
const onlyTag = leser.getByRole('link', { name: 'Nur „Sommerkurs“ beenden', exact: true });
await onlyTag.waitFor();
await leser.getByRole('link', { name: 'Vom Newsletter abmelden', exact: true }).waitFor();
const wayOut = new URL(await onlyTag.getAttribute('href'));
await bilder(leser, 'tag-mail');
await leser.goto(`${BASE}${wayOut.pathname}${wayOut.search}`);
await h1(leser, 'Nur diese Mails beenden');
await leser.getByText('Zu „Sommerkurs“ bekommen Sie dann keine Mails mehr.').waitFor();
await bilder(leser, 'tag-mail-page');
await leser.getByRole('button', { name: 'Auch vom Newsletter abmelden' }).click();
await h1(leser, 'Sie sind abgemeldet');
await bilder(leser, 'tag-mail-ended');

assert.deepEqual(fehler, [], `Konsolenfehler: ${fehler.join(' | ')}`);
await browser.close();
turnstile.close();
console.log('Tags: grün.');
