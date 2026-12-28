import { setStatus } from './contact-filters.mjs';
// Browser E2E: drafts and sends separate, preview beside the text (computer) or one tap away (phone).
// Run through scripts/e2e.sh (fresh database, own instance; sets BASE, MAILPIT_API, VERWALTER_LINK).
// Addresses only under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { foto, mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';
import { assertStatus, statusPictures } from './status-appearance.mjs';

const { BASE, MAILPIT_API: API, VERWALTER_LINK, MEMBER_LINK, DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && API && VERWALTER_LINK && DB_CONTAINER && DB_NAME, 'BASE, MAILPIT_API, VERWALTER_LINK, DB_CONTAINER oder DB_NAME fehlt');
// States the send only writes on real failures (failed, excluded), written straight into the database.
const sql = (befehl) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', befehl]);
const REDAKTION = 'redaktion@example.test';
const tag = Date.now().toString(36);
const RECHNER = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };

const browser = await chromium.launch();
mailJa(browser);
const fehler = [];

async function neueSeite() {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport: RECHNER });
  const p = await ctx.newPage();
  p.on('console', (m) => {
    if (m.type() !== 'error' || /status of 4\d\d/.test(m.text())) return;
    if (/Blocked script execution in .*\/admin\/preview\/.*sandboxed/.test(m.text())) return;
    // The preview blocks the embedded image the draft check is tried with.
    if (/Loading the image 'data:image\/png;base64,AAAA' violates/.test(m.text())) return;
    fehler.push(m.text());
  });
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 150; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject.includes(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();
const stil = (ziel, eigenschaft) => ziel.evaluate((el, e) => getComputedStyle(el)[e], eigenschaft);
const schriftgroesse = async (ziel) => parseFloat(await stil(ziel, 'fontSize'));
/** Switch at the top on the phone (content or report / preview). */
const umschalter = (p, name) => p.getByRole('group', { name: 'Ansicht' }).getByRole('button', { name, exact: true });

async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

async function geraet(p) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
}

const p = await neueSeite();
await geraet(p);
await p.goto(VERWALTER_LINK);
// Lab glass look: the sign-in pages of the administration use its orange, not the accent colour of the readers' pages.
assert.equal(await stil(p.getByRole('button', { name: 'Passkey einrichten' }), 'backgroundColor'), 'rgb(207, 68, 0)', 'main button of the sign-in pages');
await p.getByRole('button', { name: 'Passkey einrichten' }).click();
await p.getByRole('heading', { name: 'Passkey eingerichtet' }).click();
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
// ---------------------------------------------------------------- Start page without recipients and without a draft
await p.getByText('Noch kein Newsletter verschickt.', { exact: true }).waitFor();
await p.getByText('Vor dem Versand kommt eine Test-Mail an Sie.', { exact: true }).waitFor();
assert.equal(await p.locator('main').getByRole('link', { name: 'Neuer Entwurf' }).getAttribute('href'), '/admin/drafts/new');
const kachelZahl = p.getByTestId('zahl-angemeldet');
const kachelName = p.getByRole('link', { name: /^Angemeldet/ }).getByText('Angemeldet', { exact: true });
assert.equal(await stil(kachelZahl, 'color'), await stil(kachelName, 'color'), 'Null ohne Empfänger ist nicht grau');
const fusszeile = p.getByText(/^Heute versendet:/);
assert.match(await fusszeile.innerText(), /Dauerhaft ausgeschlossen: 0/);
assert.ok((await schriftgroesse(fusszeile)) >= 14, 'Fußzeile der Übersicht ist zu klein');
// The explaining line in the tiles is easy to read on every device.
const erklaerung = p.getByText('bekommen den Newsletter', { exact: true });
assert.equal(await schriftgroesse(erklaerung), 14);
await p.setViewportSize(HANDY);
assert.equal(await schriftgroesse(erklaerung), 14, 'Erklärtext der Kachel am Handy zu klein');
// On the phone the footer line breaks before „Dauerhaft ausgeschlossen“, not between word and number.
const rest = await fusszeile.evaluate((el) => {
  const r = document.createRange();
  const t = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
  let n;
  while ((n = t.nextNode()) && !n.data.includes('Dauerhaft')) {}
  r.setStart(n, n.data.indexOf('Dauerhaft'));
  r.setEnd(el, el.childNodes.length);
  return r.getBoundingClientRect().height / parseFloat(getComputedStyle(el).lineHeight);
});
assert.ok(rest < 1.5, `„Dauerhaft ausgeschlossen: N“ ist umgebrochen (${rest} Zeilen)`);
// On the phone the empty card has the fixed height of the last send; its content is centred in it.
const karte = p.getByText('Noch kein Newsletter verschickt.', { exact: true }).locator('xpath=../..');
const [oben, unten] = await karte.evaluate((el) => {
  const k = el.getBoundingClientRect();
  return [el.firstElementChild.getBoundingClientRect().top - k.top, k.bottom - el.lastElementChild.getBoundingClientRect().bottom];
});
assert.ok(Math.abs(oben - unten) <= 2, `Inhalt der leeren Karte nicht mittig: ${oben} oben, ${unten} unten`);
await p.setViewportSize(RECHNER);

// A subscribed recipient, so that the release reaches someone.
await nav(p, 'Empfänger');
const leserAdresse = `entwuerfe-leser-${tag}@example.test`;
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(leserAdresse);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${leserAdresse} ist eingetragen`).waitFor();
const bestaetigung = (await mail(leserAdresse, 'Bitte bestätigen Sie')).match(/https?:\/\/\S+\/confirm\?token=[A-Za-z0-9_%-]+/)[0];
const leser = await neueSeite();
await leser.goto(bestaetigung);
await leser.click('button[type=submit]');
await h1(leser, 'Sie sind angemeldet');
await leser.context().close();
// With a recipient the number is black (or white) again, grey is only for the empty start page.
await nav(p, 'Übersicht');
await p.getByTestId('zahl-angemeldet').getByText('1', { exact: true }).waitFor();
assert.notEqual(await stil(kachelZahl, 'color'), await stil(kachelName, 'color'), 'Zahl mit Empfängern ist grau');

// ---------------------------------------------------------------- Two items in the bar, empty lists
const leiste = p.getByRole('navigation', { name: 'Hauptnavigation' });
assert.equal(await leiste.getByRole('link', { name: 'Entwürfe', exact: true }).count(), 1, 'Punkt „Entwürfe“ fehlt in der Leiste');
assert.equal(await leiste.getByRole('link', { name: 'Versände', exact: true }).count(), 1, 'Punkt „Versände“ fehlt in der Leiste');

await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
assert.match(new URL(p.url()).pathname, /^\/admin\/drafts$/);
await p.getByText('Noch keine Entwürfe.').waitFor();
// Sentences with a space between them (no „Entwürfe.Mit“).
assert.match(await p.getByText('Noch keine Entwürfe.').innerText(), /Entwürfe\. Mit „Neuer Entwurf“ beginnt der nächste Newsletter\. Schon/);
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().waitFor();

await nav(p, 'Versände');
await h1(p, 'Versände');
assert.match(new URL(p.url()).pathname, /^\/admin\/campaigns$/);
await p.getByText('Noch nichts verschickt.').waitFor();
assert.equal(await p.getByRole('link', { name: 'Neuer Entwurf' }).count(), 0, 'Knopf „Neuer Entwurf“ steht auch unter Versände');
await statusPictures(p, 'versandliste-leer', 'Die leere Versandliste erklärt, wann hier ein Versand erscheint.');

// ---------------------------------------------------------------- New draft: computer 1280×800
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().click();
await h1(p, 'Neuer Entwurf');
const vorschau = p.getByRole('region', { name: 'Vorschau' });
// The mail is edited on the canvas; without blocks the text is written in „Textfassung“ (card 7B5355B7).
const textfeld = p.getByRole('textbox', { name: 'Textfassung', exact: true });
const leinwand = p.getByTestId('mail-canvas');
const art = (name) => p.getByRole('group', { name: 'Art' }).getByRole('button', { name, exact: true });
await leinwand.waitFor();
{
  const l = await leinwand.boundingBox();
  const s = await p.getByRole('region', { name: 'Versand', exact: true }).boundingBox();
  assert.ok(s.x >= l.x + l.width - 1, `Versand steht nicht rechts neben der Mail (Mail ${JSON.stringify(l)}, Versand ${JSON.stringify(s)})`);
  assert.ok(l.y >= 0 && l.y < RECHNER.height / 2, `Mail beginnt nicht oben (y=${l.y})`);
}
// On the computer the canvas is the mail as it looks: no second view „Vorschau“ beside it.
assert.equal(await art('Vorschau').isVisible(), false, 'Umschalter „Vorschau“ auf dem Rechner sichtbar');

const betreff = `Neuigkeiten ${tag}`;
await p.getByLabel('Betreff').fill(betreff);
await textfeld.fill('Guten Tag,\n\nhier sind die Neuigkeiten aus der Beispielpraxis.');
// An image that mail programs would not show is refused at the HTML field; the editor goes back to it.
await art('HTML').click();
const htmlField = p.getByLabel('HTML der Mail', { exact: true });
await htmlField.fill('<img src="data:image/png;base64,AAAA">');
await art('Gestalten').click();
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.getByRole('alert').filter({ hasText: 'https://' }).waitFor();
assert.ok(await htmlField.isVisible(), 'the editor does not show the faulty HTML field');
await htmlField.fill('');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, betreff);
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const entwurfNr = p.url().match(/drafts\/(\d+)$/)[1];
await p.getByRole('link', { name: 'Alle Entwürfe' }).waitFor();

// Text only: the preview beside the HTML is on „Text“; with HTML on „HTML“, without it back on „Text“.
{
  await art('HTML').click();
  const fassung = (name) => vorschau.getByRole('button', { name, exact: true }).getAttribute('aria-pressed');
  await vorschau.locator('pre').waitFor();
  assert.equal(await fassung('Text'), 'true', 'Entwurf nur mit Text: Vorschau steht nicht auf „Text“');
  await htmlField.fill('<p>Guten Tag</p>');
  await vorschau.locator('iframe').waitFor();
  assert.equal(await fassung('HTML'), 'true', 'Mit HTML steht die Vorschau nicht auf „HTML“');
  await htmlField.fill('');
  await vorschau.locator('pre').waitFor();
  assert.equal(await fassung('Text'), 'true');
  await art('Gestalten').click();
}

// The page does not scroll: mail and "Test und Freigabe" stand side by side at 1280×800.
{
  await leinwand.waitFor();
  const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
  assert.ok(hoehe <= RECHNER.height, `draft page needs scrolling (${hoehe})`);
  const l = await leinwand.boundingBox();
  assert.ok(l.y >= 60 && l.y < RECHNER.height - 200, `mail not on screen (y=${l.y})`);
  const release = await p.getByRole('region', { name: 'Test und Freigabe' }).boundingBox();
  assert.ok(release.x >= l.x + l.width, 'test and release is not right of the mail');
  await p.getByRole('button', { name: 'Test-Mail an mich' }).waitFor();
}

// ---------------------------------------------------------------- Phone 390×844: switch at the top
await p.setViewportSize(HANDY);
{
  const gestalten = art('Gestalten');
  const vorschauTab = art('Vorschau');
  await gestalten.waitFor();
  assert.equal(await gestalten.getAttribute('aria-pressed'), 'true');
  assert.equal(await vorschau.isVisible(), false, 'Vorschau steht unter „Gestalten“ schon da');
  // Below the column „Versand“, but on the first screen; the text version has moved below the mail by then.
  await p.getByRole('region', { name: 'Versand', exact: true }).getByRole('textbox', { name: 'Textfassung', exact: true }).waitFor({ state: 'detached' });
  const tabBox = await vorschauTab.boundingBox();
  assert.ok(tabBox.y + tabBox.height <= HANDY.height, `Umschalter nicht auf dem ersten Bildschirm (y=${tabBox.y})`);
  await vorschauTab.click();
  await vorschau.waitFor();
  await vorschau.scrollIntoViewIfNeeded();
  const v = await vorschau.boundingBox();
  assert.ok(v.y < HANDY.height - 100, `Vorschau nach einem Tipp nicht im Bild (y=${v.y})`);
  assert.equal(await leinwand.isVisible(), false, 'Bausteine bleiben unter „Vorschau“ stehen');
  assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= 390), 'Seite läuft auf dem Handy quer');
  await gestalten.click();
  await leinwand.waitFor();
}
// Also with „Neuer Entwurf“ on the phone.
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
// Drafts are letters that have not been posted yet: envelopes with an empty window for the stamp.
await p.locator('main li.list-row').first().getByTestId('envelope').waitFor();
await assertStatus(p, p.locator('main li.list-row').first(), 'neutral', 'Entwurf');
await statusPictures(p, 'entwurfsliste', 'Entwürfe sind in der Liste grau gekennzeichnet.');
await p.getByRole('link', { name: 'Neuer Entwurf' }).first().click();
await h1(p, 'Neuer Entwurf');
await art('Vorschau').click();
await vorschau.waitFor();
await vorschau.scrollIntoViewIfNeeded();
assert.ok((await vorschau.boundingBox()).y < HANDY.height - 100, 'Vorschau bei „Neuer Entwurf“ nicht mit einem Tipp erreichbar');
await p.setViewportSize(RECHNER);
// From 1280 px on the text version stands in „Versand“ again, below it follows the mail.
await p.getByRole('region', { name: 'Versand', exact: true }).getByRole('textbox', { name: 'Textfassung', exact: true }).waitFor();

// A second draft stays a draft (for the redirects below).
await p.getByLabel('Betreff').fill(`Zweiter Entwurf ${tag}`);
await textfeld.fill('Noch nicht fertig.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await p.waitForURL(/\/admin\/drafts\/\d+$/);
const zweiterNr = p.url().match(/drafts\/(\d+)$/)[1];

// ---------------------------------------------------------------- Draft only under drafts
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: betreff }).waitFor();
await nav(p, 'Versände');
await h1(p, 'Versände');
await p.getByText('Noch nichts verschickt.').waitFor();
assert.equal(await p.getByText(betreff).count(), 0, 'Entwurf steht unter Versände');

// An old link to a draft leads to the drafts.
await p.goto(`${BASE}/admin/campaigns/${entwurfNr}`);
await p.waitForURL(new RegExp(`/admin/drafts/${entwurfNr}$`));
await h1(p, betreff);
// Wrong list: a draft under /campaigns/<id> goes to /drafts/<id>.
await p.goto(`${BASE}/admin/campaigns/${zweiterNr}`);
await p.waitForURL(new RegExp(`/admin/drafts/${zweiterNr}$`));

// With a draft but no send.
await nav(p, 'Übersicht');
await p.getByText('Noch kein Newsletter freigegeben.', { exact: true }).waitFor();
await p.getByText(/Geschrieben und freigegeben wird unter Entwürfe\./).waitFor();

// ---------------------------------------------------------------- Test mail and release, then under sends
// Like the person: through the list into the draft, so that the history is right (list → draft).
await nav(p, 'Entwürfe');
await p.getByRole('link', { name: new RegExp(betreff) }).first().click();
await p.waitForURL(new RegExp(`/admin/drafts/${entwurfNr}$`));
await h1(p, betreff);
const freigabe = p.getByRole('region', { name: 'Test und Freigabe' });
const schritt = (n) => freigabe.getByRole('listitem').nth(n - 1);
const aktuell = async (n) => {
  await freigabe.locator(`li[aria-current="step"]:nth-child(${n})`).waitFor();
  assert.equal(await freigabe.locator('li[aria-current="step"]').count(), 1);
};
await aktuell(1);
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(`Test-Mail an ${REDAKTION} verschickt.`).waitFor();
// After the test mail: step 1 ticked off, step 2 highlighted, „Erneut senden“ only as a small link.
await aktuell(2);
assert.match(await schritt(1).innerText(), /Erledigt/i);
// Exactly one subscriber: singular.
await freigabe.getByText('Danach geht der Newsletter an 1 angemeldeten Empfänger.').waitFor({ timeout: 5000 });
const erneut = freigabe.getByRole('button', { name: 'Erneut senden' });
assert.ok((await schriftgroesse(erneut)) <= 14 && (await stil(erneut, 'textDecorationLine')) === 'underline', '„Erneut senden“ ist kein kleiner Link');
assert.equal(await stil(erneut, 'borderTopWidth'), '0px');
assert.equal(await p.getByRole('button', { name: 'Test-Mail an mich' }).count(), 0);
assert.ok((await stil(schritt(2), 'fontWeight')) > (await stil(schritt(3), 'fontWeight')), 'Schritt 2 nicht hervorgehoben');
await assertStatus(p, schritt(1), 'success', /^Erledigt: Test-Mail$/);
await statusPictures(p, 'freigabe-schritte', 'Die erledigte Test-Mail hat einen Haken. Als Nächstes kommt der Code.', freigabe.getByRole('list'));
// Changed text needs a new test mail: step 1 with its button again.
await p.getByLabel('Betreff').fill(`${betreff} geändert`);
await aktuell(1);
await p.getByRole('button', { name: 'Test-Mail an mich' }).waitFor();
assert.equal(await erneut.count(), 0);
// Saved by itself; back to the tested text the test mail counts again, also after a reload.
const gespeichert = p.getByTestId('save-state').filter({ hasText: /^(Alles|Zuletzt) gespeichert/ });
await gespeichert.waitFor();
await p.getByLabel('Betreff').fill(betreff);
await gespeichert.waitFor();
await aktuell(2);
await p.reload();
await aktuell(2);
const code = (await mail(REDAKTION, betreff)).match(/\b(\d{6})\b/)?.[1];
assert.ok(code, 'kein Code in der Test-Mail');
await p.getByLabel('Code aus der Test-Mail').fill(code);
await p.getByRole('button', { name: /Freigeben und versenden|freigeben und versenden/ }).click();
// The person lands on the sends and sees the progress.
await p.waitForURL(new RegExp(`/admin/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
await p.getByText(/Freigegeben\. 1 Mail wird nach und nach verschickt\./).waitFor();
await p.getByRole('link', { name: 'Alle Versände' }).waitFor();
// One step back leads to the list, not to the draft, which would forward to the send again at once.
await p.goBack();
await p.waitForURL(/\/admin\/drafts$/);
await h1(p, 'Entwürfe');
await p.goForward();
await p.waitForURL(new RegExp(`/admin/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
// The state stands only once under the title (not „freigegeben, … · freigegeben …“).
assert.doesNotMatch(await p.getByRole('heading', { level: 1 }).locator('xpath=following-sibling::p[1]').innerText(), /freigegeben.*freigegeben/);
assert.doesNotMatch(await p.getByRole('heading', { level: 1 }).locator('xpath=following-sibling::p[1]').innerText(), /fertig.*fertig/, '„fertig“ steht doppelt unter dem Titel');
await p.getByRole('button', { name: /Anhalten|Fortsetzen/ }).or(p.getByText('fertig verschickt')).first().waitFor();
// Computer: preview beside the report.
{
  const v = await p.getByRole('region', { name: 'Vorschau' }).boundingBox();
  const b = await p.getByRole('region', { name: 'Fortschritt' }).boundingBox();
  assert.ok(v.x >= b.x + b.width - 1, 'Vorschau steht beim Versand nicht neben dem Bericht');
}
// Phone: switch report/preview.
await p.setViewportSize(HANDY);
await umschalter(p, 'Bericht').waitFor();
await umschalter(p, 'Vorschau').click();
await p.getByRole('region', { name: 'Vorschau' }).waitFor();
assert.ok((await p.getByRole('region', { name: 'Vorschau' }).boundingBox()).y < HANDY.height - 100, 'Vorschau beim Versand nicht mit einem Tipp erreichbar');
await p.setViewportSize(RECHNER);

// ---------------------------------------------------------------- Released: only under sends now
await nav(p, 'Entwürfe');
await h1(p, 'Entwürfe');
await p.getByRole('link', { name: `Zweiter Entwurf ${tag}` }).waitFor();
assert.equal(await p.getByRole('link', { name: betreff, exact: true }).count(), 0, 'Freigegebener Entwurf steht noch unter Entwürfe');
await nav(p, 'Versände');
await h1(p, 'Versände');
const zeile = p.getByRole('link', { name: new RegExp(betreff) });
await zeile.waitFor();
const zeilenText = await zeile.innerText();
assert.match(zeilenText, /1 Empfänger/, zeilenText);
// A sent newsletter is a letter: the envelope shows the subject in its window.
assert.equal((await zeile.getByTestId('envelope').getByText(betreff, { exact: true }).count()), 1, 'subject in the envelope window');
assert.match(zeilenText, /zugestellt/, zeilenText);
assert.doesNotMatch(zeilenText, /gescheitert|offen/, zeilenText);
assert.equal(await p.getByRole('link', { name: `Zweiter Entwurf ${tag}` }).count(), 0, 'Entwurf steht unter Versände');
assert.equal(await p.getByRole('link', { name: 'Neuer Entwurf' }).count(), 0, 'Knopf „Neuer Entwurf“ steht unter Versände');
// On the phone the state stands under the envelope, inside the same card.
await p.setViewportSize(HANDY);
{
  const b = await zeile.getByTestId('envelope').boundingBox();
  const z = await zeile.getByTestId('zustand').boundingBox();
  assert.ok(z.y >= b.y + b.height && z.x >= b.x - 1 && z.x + z.width <= b.x + b.width + 1, `state not under the envelope: ${JSON.stringify({ b, z })}`);
}
await p.setViewportSize(RECHNER);
// The overview points to the new path, not the old one.
await nav(p, 'Übersicht');
assert.equal(await p.getByRole('link', { name: 'Bericht ansehen' }).getAttribute('href'), `/admin/campaigns/${entwurfNr}`);
await nav(p, 'Versände');
await zeile.click();
await p.waitForURL(new RegExp(`/admin/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
// The figure that matters in a report is orange.
assert.equal(await stil(p.getByTestId('delivered-figure'), 'color'), 'rgb(217, 95, 10)', 'delivered figure');

// Old links: /versaende/<id> goes to the report for the released send, /versaende to the list.
await p.goto(`${BASE}/admin/campaigns/${entwurfNr}`);
await p.waitForURL(new RegExp(`/admin/campaigns/${entwurfNr}$`));
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
await p.goto(`${BASE}/admin/campaigns`);
await p.waitForURL(/\/admin\/campaigns$/);
await h1(p, 'Versände');
// A released send under /drafts/<id> leads to the report.
await p.goto(`${BASE}/admin/drafts/${entwurfNr}`);
await p.waitForURL(new RegExp(`/admin/campaigns/${entwurfNr}$`));

// ---------------------------------------------------------------- From one failed send on the number is shown
await nav(p, 'Versände');
sql(`UPDATE deliveries SET status = 'failed' WHERE campaign_id = ${entwurfNr}`);
await p.reload();
await zeile.getByText('1 gescheitert').waitFor();

// ---------------------------------------------------------------- Paused: how many are still open
// Rate limit 1 per hour: the next mail stays waiting, the send can be paused calmly.
await nav(p, 'Mailserver');
await p.getByRole('button', { name: / bearbeiten$/ }).first().click();
await p.getByLabel('pro Stunde').fill('1');
await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
await p.getByRole('dialog').waitFor({ state: 'detached' });
// Counts as sent within this hour, so the limit holds the next mail back. Set here, not left to the sending
// worker: it runs every few seconds, and on a slow machine the second send would otherwise go out before „Anhalten“.
sql(`UPDATE deliveries SET status = 'sent', sent_at = UTC_TIMESTAMP(3) WHERE campaign_id = ${entwurfNr}`);
await p.goto(`${BASE}/admin/drafts/${zweiterNr}`);
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
const code2 = (await mail(REDAKTION, `Zweiter Entwurf ${tag}`)).match(/\b(\d{6})\b/)?.[1];
await p.getByLabel('Code aus der Test-Mail').fill(code2);
await p.getByRole('button', { name: /freigeben und versenden/i }).click();
await p.waitForURL(new RegExp(`/admin/campaigns/${zweiterNr}$`));
await p.getByRole('button', { name: 'Anhalten' }).click();
// If this ever times out, say what the page, the send and the database look like.
await p.getByRole('button', { name: 'Fortsetzen' }).waitFor().catch(async (e) => {
  const page = await p.locator('main').innerText().catch(() => '(no page text)');
  const send = await p.evaluate(async (id) => (await fetch(`/admin/api/campaigns/${id}`)).text(), zweiterNr).catch((x) => String(x));
  const rows = execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
    `SELECT id, campaign_id, status, sent_at FROM deliveries ORDER BY id; SELECT id, status, release_pending FROM campaigns`]).toString();
  throw new Error(`${e.message}\n--- page ---\n${page}\n--- send ---\n${send.slice(0, 3000)}\n--- database ---\n${rows}`);
});
await nav(p, 'Versände');
await p.getByRole('link', { name: new RegExp(`Zweiter Entwurf ${tag}`) }).getByText('noch 1 offen').waitFor();
await assertStatus(p, p.getByRole('link', { name: new RegExp(`Zweiter Entwurf ${tag}`) }).getByTestId('zustand'), 'warning', 'angehalten');

// ---------------------------------------------------------------- Spam assessment in „Test und Freigabe“
// With SPAM_IMAGES=<dir> every state is also written as an image (light/dark, desktop/phone).
{
  const dir = process.env.SPAM_IMAGES;
  const box = p.getByTestId('spam-check');
  const shot = async (name, assert_) => {
    for (const [device, size] of [['rechner', { width: 1280, height: 1000 }], ['handy', HANDY]]) {
      await p.setViewportSize(size);
      for (const scheme of ['light', 'dark']) {
        await p.emulateMedia({ colorScheme: scheme });
        // On the phone the assessment is folded away in the column „Versand“.
        const fold = p.getByRole('button', { name: 'Empfänger, Absender und Spam-Einschätzung' });
        if (device === 'handy' && (await fold.getAttribute('aria-expanded')) === 'false') await fold.click();
        await assert_?.();
        assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name}: Seite läuft quer (${device})`);
        // The box starts a little below the sticky header, with the sender line above it.
        if (device === 'handy') await box.evaluate((el) => window.scrollTo(0, el.getBoundingClientRect().top + window.scrollY - 170));
        else await box.scrollIntoViewIfNeeded();
        // The mail beside the box must be there, not half loaded.
        if (device === 'rechner') {
          // A draft with pasted HTML opens on „Text ändern“ with the mail in it (card 51A9F673).
          await leinwand.or(vorschau).or(p.getByRole('region', { name: 'Text ändern' }).locator('iframe')).first().waitFor();
          await p.waitForTimeout(700);
        }
        await p.mouse.move(0, 0);
        if (dir) await p.screenshot({ path: `${dir}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png` });
      }
    }
    await p.emulateMedia({ colorScheme: 'light' });
    await p.setViewportSize(RECHNER);
  };
  await p.context().route('https://bilder.example.test/**', (r) => r.fulfill({
    contentType: 'image/svg+xml',
    body: '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="240"><rect width="600" height="240" fill="#0054a3"/><text x="300" y="135" font-family="sans-serif" font-size="40" fill="#fff" text-anchor="middle">Termine 2027</text></svg>',
  }));
  await p.goto(`${BASE}/admin/drafts/new`);
  await p.getByLabel('Betreff').fill('JETZT TERMINE SICHERN!!!');
  await p.getByRole('textbox', { name: 'Textfassung', exact: true }).fill('Die neuen Termine sind da.');
  await art('HTML').click();
  const html = '<p><a href="https://shop.example.test/termine">www.example.test</a></p><img src="https://bilder.example.test/termine.svg" alt="Termine 2027" width="600" style="max-width:100%;height:auto">';
  await p.getByLabel('HTML der Mail', { exact: true }).fill(html);
  await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
  await p.waitForURL(/\/admin\/drafts\/\d+$/);

  await box.getByText('Bitte ansehen · 4 Hinweise', { exact: true }).waitFor();
  await assertStatus(p, box.getByTestId('spam-verdict'), 'warning', 'Bitte ansehen · 4 Hinweise');
  await box.getByText('Im Text steht „www.example.test“, der Link führt zu „shop.example.test“.').waitFor();
  await box.getByText('Betreff in Großbuchstaben', { exact: true }).waitFor();
  await box.getByText('Fast nur Bilder, kaum Text', { exact: true }).waitFor();
  await box.getByText(/^Freigeben geht trotzdem\./).waitFor();
  await statusPictures(p, 'spam-einschaetzung', 'Entwurf: Die Spam-Einschätzung bittet um Prüfung und nennt die Hinweise.', async (device) => {
    if (device !== 'Rechner') {
      const settings = p.getByRole('button', { name: 'Empfänger, Absender und Spam-Einschätzung' }).filter({ visible: true });
      if (await settings.count() && (await settings.getAttribute('aria-expanded')) === 'false') await settings.click();
    }
    return box.getByTestId('spam-verdict');
  });
  await shot('1-hinweise');
  // It only warns: the test mail can be sent as usual.
  assert.ok(await p.getByRole('button', { name: 'Test-Mail an mich' }).isEnabled());

  // A change that cannot be saved: no verdict for something that is not stored.
  await p.getByLabel('Betreff').fill('');
  await box.getByText('Gilt erst wieder, wenn die letzte Änderung gespeichert ist.').waitFor();
  assert.equal(await box.getByText('Bitte ansehen').count(), 0);
  await shot('2-nicht-gespeichert');

  await p.getByRole('textbox', { name: 'Textfassung', exact: true }).fill('Guten Tag,\n\ndie neuen Termine stehen auf https://www.example.test/termine.');
  // After the reload of the saved draft the editor shows the mail again, not its HTML.
  if (!(await p.getByLabel('HTML der Mail', { exact: true }).isVisible())) await art('HTML').click();
  await p.getByLabel('HTML der Mail', { exact: true }).fill('');
  await p.getByLabel('Betreff').fill('Neue Termine im Januar');
  await box.getByText('Unauffällig', { exact: true }).waitFor();
  await assertStatus(p, box.getByTestId('spam-verdict'), 'success', 'Unauffällig');
  await box.getByText(/^Betreff, Absender, Links und Bilder geprüft\./).waitFor();
  await shot('3-unauffaellig');

  // Being checked and failed: held back and refused by the browser, not by the program.
  const url = /\/campaigns\/\d+\/spam-check$/;
  let release;
  const held = new Promise((r) => (release = r));
  await p.route(url, async (r) => { await held; await r.fulfill({ status: 500, contentType: 'application/json', body: '{}' }); });
  await p.reload();
  await box.getByTestId('platzhalter').waitFor();
  await shot('4-wird-geprueft');
  release();
  await box.getByText('Die Einschätzung hat nicht geklappt. Test-Mail und Freigabe gehen trotzdem.').waitFor();
  await shot('5-fehlgeschlagen');
  assert.ok(await p.getByRole('button', { name: 'Test-Mail an mich' }).isEnabled());
  await p.unroute(url);
  await box.getByRole('button', { name: 'Erneut versuchen' }).click();
  await box.getByText('Unauffällig', { exact: true }).waitFor();
  // The refused request above is the only expected console error here.
  const expected = fehler.findIndex((f) => f.includes('status of 500'));
  assert.ok(expected >= 0, 'refused spam check did not show up');
  fehler.splice(expected, 1);
}

// ---------------------------------------------------------------- A draft with an https image is accepted and shows it
// `srcset` stands before `src` on purpose (B2): only the real `src` counts. With DRAFT_IMAGE_SHOTS=<dir> the accepted
// draft is also written as captioned images (desktop/phone, light/dark).
{
  const dir = process.env.DRAFT_IMAGE_SHOTS;
  const source = 'https://bilder.example.test/kraeutergarten.svg';
  const leaf = (x, y, r, c) => `<ellipse cx="${x}" cy="${y}" rx="14" ry="32" fill="${c}" transform="rotate(${r} ${x} ${y})"/>`;
  const pot = (x, c) =>
    leaf(x - 28, 190, -40, c) + leaf(x + 28, 190, 40, c) + leaf(x, 165, 0, c) +
    `<path d="M${x - 45} 215h90l-14 80h-62z" fill="#b5603a"/><rect x="${x - 52}" y="205" width="104" height="18" rx="4" fill="#c9724a"/>`;
  await p.context().route(source, (r) => r.fulfill({
    contentType: 'image/svg+xml',
    body: '<svg xmlns="http://www.w3.org/2000/svg" width="600" height="340" viewBox="0 0 600 340"><rect width="600" height="340" fill="#dcecf7"/>' +
      '<circle cx="515" cy="70" r="38" fill="#f4c542"/><rect y="290" width="600" height="50" fill="#8a6a4a"/>' +
      pot(130, '#3f7d4e') + pot(300, '#5a9a58') + pot(470, '#2f6b52') + '</svg>',
  }));
  const subject = 'Frühling in der Beispielpraxis';
  await p.goto(`${BASE}/admin/drafts/new`);
  await p.getByLabel('Betreff').fill(subject);
  await p.getByRole('textbox', { name: 'Textfassung', exact: true }).fill('Guten Tag,\n\nunser Kräutergarten ist eröffnet. Schauen Sie beim nächsten Besuch gern vorbei.');
  await art('HTML').click();
  await p.getByLabel('HTML der Mail', { exact: true }).fill(
    `<h2>Unser Kräutergarten ist eröffnet</h2><img alt="Drei Töpfe mit Kräutern" srcset="${source} 2x" src="${source}" width="600" style="max-width:100%;height:auto"><p>Seit dieser Woche wachsen hinter der Praxis Salbei, Minze und Thymian. In der Sprechstunde zeigen wir Ihnen gern, wofür sich die Kräuter in der Küche eignen.</p><p>Schauen Sie beim nächsten Besuch gern vorbei. Wir freuen uns auf Sie.</p>`,
  );
  await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
  await h1(p, subject);
  await p.waitForURL(/\/admin\/drafts\/\d+$/);

  const picture = p.frameLocator('iframe[title="Vorschau der Mail (HTML)"]').getByRole('img', { name: 'Drei Töpfe mit Kräutern' });
  for (const [device, size] of [['rechner', { width: 1280, height: 900 }], ['handy', HANDY]]) {
    for (const scheme of ['light', 'dark']) {
      await p.setViewportSize(size);
      await p.emulateMedia({ colorScheme: scheme });
      await p.reload();
      await h1(p, subject);
      // The preview of pasted HTML stands beside the HTML on the computer and under „Vorschau“ on the phone.
      await art(device === 'handy' ? 'Vorschau' : 'HTML').click();
      await picture.waitFor();
      let width = 0;
      for (let i = 0; i < 100 && !width; i++) {
        width = await picture.evaluate((img) => (img.complete ? img.naturalWidth : 0));
        if (!width) await p.waitForTimeout(100);
      }
      // The same URL stands at 1x and 2x, so Chromium may report either density; 0 means not shown.
      assert.ok(width === 600 || width === 300, `${device}/${scheme}: the image of the accepted draft is not shown (${width})`);
      assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `page scrolls sideways (${device})`);
      if (!dir) continue;
      // The preview sits below the header on the phone: bring its picture into view.
      if (device === 'handy') await p.getByRole('group', { name: 'Art' }).evaluate((el) => window.scrollTo({ top: el.getBoundingClientRect().top + window.scrollY - 68, behavior: 'instant' }));
      await p.evaluate((text) => {
        const note = document.createElement('div');
        note.id = 'shot-caption';
        note.textContent = text;
        Object.assign(note.style, { position: 'fixed', left: '0', right: '0', bottom: '0', zIndex: '999', padding: '10px 14px',
          background: '#ffe27a', color: '#111', font: '600 15px/1.35 system-ui, sans-serif', borderTop: '2px solid #111' });
        document.body.append(note);
      }, `Hier prüfen: Der Entwurf wurde angenommen, die Vorschau zeigt das Bild (${device === 'handy' ? 'Handy' : 'Rechner'}, ${scheme === 'light' ? 'hell' : 'dunkel'}).`);
      await p.mouse.move(0, 0);
      await p.screenshot({ path: `${dir}/accepted-${device === 'handy' ? 'phone' : 'desktop'}-${scheme}.png`, animations: 'disabled' });
      await p.evaluate(() => document.getElementById('shot-caption').remove());
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  await p.setViewportSize(RECHNER);

  // And the mail that goes out carries the same image.
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await mail(REDAKTION, subject);
  const found = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${REDAKTION}"`)}`)).json();
  const sent = found.messages.find((m) => m.Subject.includes(subject));
  const message = await (await fetch(`${API}/api/v1/message/${sent.ID}`)).json();
  assert.ok(message.HTML.includes(`src="${source}"`), 'test mail lost the image');
}

// ---------------------------------------------------------------- One word for „cleaned“: permanently excluded
sql(`UPDATE contacts SET status = 'cleaned' WHERE email = '${leserAdresse}'`);
await nav(p, 'Empfänger');
await setStatus(p, 'Dauerhaft ausgeschlossen');
await p.getByRole('row', { name: new RegExp(leserAdresse) }).getByRole('button', { name: 'Status: dauerhaft ausgeschlossen', exact: true }).waitFor();
await nav(p, 'Übersicht');
await p.getByText('Dauerhaft ausgeschlossen: 1').waitFor();

// ---------------------------------------------------------------- Report: an undeliverable address leads to its recipient
// With REPORT_IMAGES=<dir> the report is also written as images (with and without the right).
{
  const addresses = [leserAdresse, `voll-${tag}@example.test`, `weg-${tag}@example.test`];
  const reasons = ['permanent error (550): 5.1.1 user unknown', 'transient error (452): 4.2.2 mailbox full', 'permanent error (550): 5.1.2 bad destination system'];
  for (const email of addresses.slice(1))
    sql(`INSERT INTO contacts (email, status, source, signup_at, confirmed_at, unsubscribe_token, consent_text_version)
      VALUES ('${email}', 'subscribed', 'website', NOW(), NOW(), UUID(), 'v1')`);
  sql(`INSERT IGNORE INTO abos (contact_id, newsletter_id, status, signup_at, confirmed_at, unsubscribe_token)
    SELECT c.id, k.newsletter_id, 'subscribed', c.signup_at, c.confirmed_at, UUID() FROM contacts c, campaigns k
    WHERE k.id = ${entwurfNr} AND c.email IN (${addresses.map((a) => `'${a}'`).join(', ')})`);
  sql(`DELETE FROM deliveries WHERE campaign_id = ${entwurfNr}`);
  for (const [i, email] of addresses.entries())
    sql(`INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at, last_error)
      SELECT ${entwurfNr}, id, 'failed', NOW(), '${reasons[i]}' FROM contacts WHERE email = '${email}'`);
  sql(`UPDATE campaigns SET status = 'done', finished_at = UTC_TIMESTAMP(3) WHERE id = ${entwurfNr}`);

  const report = `${BASE}/admin/campaigns/${entwurfNr}`;
  const list = (s) => s.getByRole('region', { name: 'Nicht zustellbar' });
  const images = async (s, name, caption) => {
    if (!process.env.REPORT_IMAGES) return;
    for (const [device, size] of [['desktop', RECHNER], ['phone', HANDY]]) {
      for (const colorScheme of ['light', 'dark']) {
        await s.setViewportSize(size);
        await setScreenshotColorScheme(s, colorScheme);
        // The preview beside the report has loaded (on the phone it is behind „Vorschau“).
        if (device === 'desktop') await s.getByText('Betreff', { exact: true }).first().waitFor();
        await list(s).scrollIntoViewIfNeeded();
        await foto(s, `${process.env.REPORT_IMAGES}/${name}-${device}-${colorScheme}.png`, { handy: device === 'phone', caption });
      }
    }
    await s.emulateMedia({ colorScheme: 'light' });
  };
  for (const size of [RECHNER, HANDY]) {
    await p.setViewportSize(size);
    for (const email of addresses) {
      await p.goto(report);
      const link = list(p).getByRole('link', { name: email, exact: true });
      await link.waitFor();
      assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), 'report scrolls sideways');
      await link.click();
      await p.waitForURL(/\/admin\/recipients\/\d+$/);
      await h1(p, email);
    }
  }
  await p.goto(report);
  await list(p).getByRole('link', { name: leserAdresse, exact: true }).waitFor();
  await assertStatus(p, p.getByTestId('zustand'), 'error', 'gescheitert');
  await images(p, 'with-right', 'Hier prüfen: Im Versandbericht ist jede nicht zustellbare Adresse unterstrichen und führt zum Empfänger.');
  await statusPictures(p, 'versandbericht-gescheitert', 'Versandbericht: Bei keiner erfolgreichen Zustellung lautet der Gesamtstatus „gescheitert“.');
  await p.goto(`${BASE}/admin/campaigns`);
  const failedSend = p.locator(`a[href$="/campaigns/${entwurfNr}"]`).getByTestId('zustand');
  await failedSend.waitFor();
  await assertStatus(p, failedSend, 'error', 'gescheitert');
  await p.goto(report);
  await p.setViewportSize(RECHNER);
  await list(p).getByRole('link', { name: leserAdresse, exact: true }).click();
  await h1(p, leserAdresse);
  if (process.env.REPORT_IMAGES) {
    for (const [device, size] of [['desktop', RECHNER], ['phone', HANDY]]) {
      await p.setViewportSize(size);
      await foto(p, `${process.env.REPORT_IMAGES}/recipient-${device}-light.png`, { handy: device === 'phone', caption: 'Hier prüfen: Nach dem Klick auf die Adresse steht man auf der Seite dieses Empfängers.' });
    }
  }
  await p.setViewportSize(RECHNER);

  // Without the right to see recipients the address stays plain text.
  const { post, get } = await verwaltungsApi(p.context(), BASE);
  await post('roles', { name: 'Nur Versände', rights: ['versand.lesen'] });
  const member = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
  await post(`users/${member.id}/roles`, { roles: ['Nur Versände'] });
  const q = await neueSeite();
  await passkeyEinrichten(q, MEMBER_LINK);
  await q.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  // This role has no overview; signed in is enough before the report is opened.
  await q.getByRole('button', { name: 'Weiter zur Verwaltung' }).waitFor({ state: 'detached' });
  for (const size of [RECHNER, HANDY]) {
    await q.setViewportSize(size);
    await q.goto(report);
    await list(q).getByText(leserAdresse, { exact: true }).waitFor();
    assert.equal(await list(q).getByRole('link').count(), 0, 'link without the right to see recipients');
  }
  await images(q, 'without-right', 'Hier prüfen: Ohne das Recht, Empfänger zu sehen, bleiben die Adressen normaler Text.');
  await statusPictures(q, 'versandbericht-ohne-empfaengerrecht', 'Der Versandbericht zeigt den Fehlerstatus. Ohne Empfängerrecht lassen sich die Adressen nicht öffnen.', list(q).getByText(leserAdresse, { exact: true }));
  await q.context().close();
}

assert.deepEqual(fehler, [], `Konsolenfehler: ${fehler.join(' | ')}`);
await browser.close();
console.log('Entwürfe und Versände: grün.');
