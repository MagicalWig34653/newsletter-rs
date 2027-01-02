// Browser E2E: page "Mails an Leser" (cards DD603CB1, 336C5489). Each kind once: the two signup mails, the system mail
// "Neuer Abmelde-Link" and the four pages readers see. Change, test mail or preview, publish; the next reader gets exactly
// that version, in the real browser. Also loading, load error, empty list, field error, the lock of a missing required
// link, reset and earlier versions, a change by someone else meanwhile, missing imprint, confirmation mail switched off,
// welcome switch, without right.
// Called by scripts/e2e.sh (sets BASE, MAILPIT_API, ADMIN_LINK, DB_CONTAINER, DB_NAME). With SIGNUP_MAIL_IMAGES=<folder> every state is
// shot on desktop and phone, light and dark. Only addresses under example.test.
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { statusPictures } from './status-appearance.mjs';
import { mkdirSync } from 'node:fs';
import { foto, link, mailJa, passkeyEinrichten, verwaltungsApi, postfach } from '../scripts/browser-hilfen.mjs';

const { BASE, MAILPIT_API: API, ADMIN_LINK, } = process.env;
let IMAGES;
assert.ok(BASE && API && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const TABLET = { width: 820, height: 1180 };
// Tablet in the middle: shoot() resets the viewport only when more than one size was used.
const EVERY = [['handy', PHONE], ['tablet', TABLET], ['rechner', DESKTOP]];
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(DB_CONTAINER && DB_NAME, 'DB_CONTAINER or DB_NAME missing');
const run = Date.now().toString(36);
/** IMAGES_ONLY=<regular expression>: only these pictures. */
const ONLY = new RegExp(process.env.IMAGES_ONLY ?? '');
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const HINTS = {
  'fixed-list': 'Liste „Mails an Leser“, ganz unten. Hier prüfen: neu sind die Karte „Meldungen im Formular“ und die Abschnitte „Für die ganze Installation“.',
  'fixed-mail-editor': 'Editor der Mail „Passwort vergessen“. Hier prüfen: die ergänzte Zeile „Fragen? Telefon 030 000000“ unten in der Mail.',
  'fixed-mail-tested': 'Die Test-Mail dazu im Postfach. Hier prüfen: die ergänzte Zeile kommt an.',
  'fixed-mail-sent': 'Die echte Mail „Passwort vergessen“ nach „Übernehmen“. Hier prüfen: die ergänzte Zeile kommt an.',
  'fixed-messages': 'Neue Seite „Meldungen im Formular“ unter „Mails an Leser“. Hier prüfen: jede Meldung steht als Zeile zum Ändern da.',
  'fixed-messages-saved': 'Eine Meldung geändert. Hier prüfen (rosa umrandet): neuer Text, Marke „Eigener Text“ und Bestätigung.',
  'fixed-messages-error': 'Meldung mit unerlaubten Zeichen. Hier prüfen (rosa umrandet): Die Seite sagt am Feld, was nicht geht.',
  'fixed-messages-loading': '„Meldungen im Formular“ beim Laden. Hier prüfen: Platzhalter statt leerer Seite.',
  'fixed-messages-load-error': '„Meldungen im Formular“ lädt nicht. Hier prüfen: Die Meldung sagt das und bietet „Erneut versuchen“ an.',
  'fixed-reader-message': 'Anmeldeseite beim Leser, ohne Adresse abgeschickt. Hier prüfen: die geänderte Meldung „Ihre E-Mail-Adresse fehlt noch.“',
  'fixed-noscript-button': 'Bestätigungs-Link im Browser ohne JavaScript. Hier prüfen: die Seite mit dem Knopf, mit Logo und Fuß.',
  'fixed-noscript-done': 'Nach dem Knopfdruck ohne JavaScript. Hier prüfen: die geänderte Überschrift „Schön, dass Sie dabei sind“.',
  'fixed-noscript-gone': 'Formular ohne JavaScript an einen gelöschten Newsletter gesendet. Hier prüfen: die geänderte Überschrift „Dieses Formular ist umgezogen“.',
  'team-invitation-default': '„Mails an Leser“, Abschnitt „Mails ans Team“, Mail „Einladung“ unverändert. Hier prüfen: Jede Zeile der bisherigen Einladung steht als Baustein da.',
  'team-invitation-editor': 'Editor der Mail „Einladung“. Hier prüfen: Überschrift, Knopf und die kleine Zeile ganz oben sind geändert.',
  'team-invitation-mail': 'Die Einladung, wie sie im Postfach ankommt. Hier prüfen: dieselbe Überschrift, derselbe Knopf und dieselbe kleine Zeile oben wie im Editor.',
  'team-report-default': 'Mail „Versandbericht“ unverändert. Hier prüfen: Zahlen, Adressliste, Knopf und Schlusszeile stehen als Bausteine da.',
  'team-report-editor': 'Editor der Mail „Versandbericht“. Hier prüfen: Überschrift, „Zugestellt“ vor der Zahl und die Schlusszeile sind geändert.',
  'team-report-mail': 'Test-Mail des Versandberichts im Postfach. Hier prüfen: gleiche Worte wie im Editor, dazu Beispielzahlen und eine Beispieladresse.',
  'page-before': 'Seite „Link abgelaufen“ beim Leser, unverändert. Hier prüfen: Logo oben, Kontakt, Impressum und Datenschutz unten wie bisher.',
  'page-lines-editor': 'Editor der Seite „Link abgelaufen“. Hier prüfen: Logo schmaler und die Kontaktzeile selbst geschrieben; beides sind Bausteine der Seite.',
  'page-after': 'Dieselbe Seite beim Leser nach „Übernehmen“. Hier prüfen: schmaleres Logo und die eigene Kontaktzeile „Fragen? Rufen Sie an“, genau wie im Editor.',
  'other-editor-welcome': 'Editor der Mail „Willkommens-Mail“ unter „Mails an Leser“. Hier prüfen: Logo schmaler, die Zeile unten in der Mail ist selbst geschrieben; Kontakt und Impressum sind eigene Bausteine.',
  'other-several-list': 'Liste „Mails an Leser“ bei zwei Newslettern. Hier prüfen: „Neuer Abmelde-Link“ steht nur einmal da, beim ersten; beim zweiten („Kurse“) fehlt er.',
  'other-several-editor': 'Editor „Neuer Abmelde-Link“ bei zwei Newslettern. Hier prüfen: Hinweis oben; Knopf „Raus aus {{newsletter}}“ und eigene Hilfszeile stehen als Bausteine da.',
  'other-several-test-mail': 'Die Test-Mail dazu. Hier prüfen: Je Newsletter ein Knopf mit der geänderten Beschriftung und der eigenen Hilfszeile.',
  'other-no-link-welcome': 'Editor der Mail „Willkommens-Mail“. Die Zeile unten wurde ohne Abmelde-Link neu geschrieben. Hier prüfen (rosa umrandet): Die Seite sagt, was fehlt, „Übernehmen“ ist gesperrt.',
  'other-editor-unsubscribe-link': 'Editor der Mail „Neuer Abmelde-Link“ unter „Mails an Leser“. Hier prüfen: Logo schmaler, die Zeile unten in der Mail ist selbst geschrieben; Kontakt und Impressum sind eigene Bausteine.',
  'other-editor-already-subscribed': 'Editor der Mail „Schon angemeldet“ unter „Mails an Leser“. Hier prüfen: Logo schmaler, die Zeile unten in der Mail ist selbst geschrieben; Kontakt und Impressum sind eigene Bausteine.',
  'other-no-link-already-subscribed': 'Editor der Mail „Schon angemeldet“. Die Zeile unten wurde ohne Abmelde-Link neu geschrieben. Hier prüfen (rosa umrandet): Die Seite sagt, was fehlt, „Übernehmen“ ist gesperrt.',
  'editor-settings-scrolled': '„Mails an Leser“ am Rechner, ein Baustein gewählt, Seite gerollt. Hier prüfen: Die Einstellungen beginnen unter der Werkzeugleiste, nichts ist verdeckt.',
  'frame-page-signup': 'Unter „Gestalten“, Anmeldeseite. Hier prüfen: Logo oben, Kontaktdaten, Impressum und Datenschutz unten wie in der fertigen Fassung.',
  'frame-page-pending': 'Unter „Gestalten“, Seite „Bitte bestätigen“. Hier prüfen: Logo oben, Kontaktdaten, Impressum und Datenschutz unten wie in der fertigen Fassung.',
  'frame-page-confirmed': 'Unter „Gestalten“, Seite „Bestätigt“. Hier prüfen: Logo oben, Kontaktdaten, Impressum und Datenschutz unten wie in der fertigen Fassung.',
  'frame-page-unsubscribed': 'Unter „Gestalten“, Seite „Abgemeldet“. Hier prüfen: Logo oben, Kontaktdaten, Impressum und Datenschutz unten wie in der fertigen Fassung.',
  'frame-page-link-expired': 'Unter „Gestalten“, Seite „Link abgelaufen“. Hier prüfen: Logo oben, Kontaktdaten, Impressum und Datenschutz unten wie in der fertigen Fassung.',
  'settings-signup-page': 'Hier prüfen (rosa umrandet): In den Einstellungen stehen keine Textfelder mehr, nur der Verweis zur Anmeldeseite.',
  'signup-editor': 'Hier prüfen: Die Anmeldeseite im selben Editor; das Formular ist ein Baustein, verschiebbar, ohne „Löschen“.',
  'signup-published': 'Hier prüfen: Anmeldeseite übernommen; Leser sehen ab jetzt diesen Stand.',
  'signup-page': 'Hier prüfen: Die Anmeldeseite, wie Leser sie sehen, mit eigenem Text über und unter dem Formular.',
  'signup-error-consent': 'Hier prüfen: Fehlt der Einwilligungstext, ist das Feld rot markiert und die Meldung darunter sagt, was einzutragen ist.',
  'signup-error-button': 'Hier prüfen: Fehlt die Beschriftung des Knopfs, ist das Feld rot markiert und die Meldung darunter sagt, was einzutragen ist.',
  loading: 'Hier prüfen: Beim Laden stehen Platzhalter in der Form der Liste.',
  'load-error': 'Hier prüfen: Lädt die Liste nicht, steht das da, mit „Erneut versuchen“.',
  'editor-loading': 'Bestätigungs-Mail wird geladen. Hier prüfen: Überschrift „Mails an Leser“ und Platzhalter in der Form eines Formulars.',
  'editor-load-error': 'Bestätigungs-Mail lädt nicht. Hier prüfen: Die Meldung sagt das und bietet „Erneut versuchen“ an.',
  'look-whole-mail': 'Bestätigungs-Mail, „Aussehen der ganzen Mail“ geöffnet. Hier prüfen: Farben, Breite und Schrift der Mail lassen sich einstellen.',
  'logo-centre': 'Editor, Logo „Mittig“. Hier prüfen (rosa umrandet): Das Logo steht in der Mitte, wie in der Test-Mail daneben.',
  'logo-centre-mail': 'Test-Mail zu „Mittig“. Hier prüfen: Das Logo steht in der Mitte, wie im Editor.',
  'logo-right': 'Editor, Logo „Rechts“. Hier prüfen (rosa umrandet): Das Logo steht rechts, wie in der Test-Mail daneben.',
  'logo-right-mail': 'Test-Mail zu „Rechts“. Hier prüfen: Das Logo steht rechts, wie im Editor.',
  'logo-left': 'Editor, Logo „Links“. Hier prüfen (rosa umrandet): Das Logo steht links mit halber Logobreite Abstand, wie in der Test-Mail daneben.',
  'logo-left-mail': 'Test-Mail zu „Links“. Hier prüfen: Das Logo steht links mit halber Logobreite Abstand, wie im Editor.',
  'line-above': 'Editor, „Hilfe zum Knopf“ über den Knopf verschoben. Hier prüfen (rosa umrandet): Die Zeile nennt die Adresse des Knopfs.',
  'line-above-mail': 'Test-Mail dazu. Hier prüfen: Die Zeile mit der Adresse steht über dem Knopf, wie im Editor.',
  'line-without-button': 'Editor, Knopf gelöscht. Hier prüfen (rosa umrandet): Die Zeile sagt, dass sie nur mit Knopf in der Mail erscheint.',
  'parts-no-link-own-text': 'Selbst geschriebene Textfassung mit Link, Knopf gelöscht. Hier prüfen: Die Warnung bleibt, „Übernehmen“ ist gesperrt.',
  empty: 'Hier prüfen: Ohne Newsletter erklärt die Seite, warum sie leer ist.',
  list: 'Liste „Mails an Leser“. Hier prüfen: Abschnitte Anmeldung, Systemmails, Seiten, „Mails ans Team“ und „Weitere Seiten“, je Eintrag Stand und Betreff oder Titel.',
  editor: 'Hier prüfen: Der Mail-Editor mit Bausteinen; Platzhalter stehen als blaue Marken in der Mail.',
  'preview-confirm': 'Hier prüfen: Vorschau der Bestätigungs-Mail; gleich wie die Test-Mail: Logo, Ersatz-Link unter dem Knopf, Fuß in der Karte.',
  'preview-welcome': 'Hier prüfen: Vorschau der Willkommens-Mail; gleich wie die Test-Mail: Logo und Fuß in der Karte.',
  'preview-text': 'Hier prüfen: Reiter „Text“ der Vorschau mit selbst geschriebener Textfassung; gleich wie der Textteil der Test-Mail.',
  'test-mail-text': 'Hier prüfen: Textteil der Test-Mail im Postfach; gleich wie der Reiter „Text“ der Vorschau.',
  'test-mail-welcome': 'Hier prüfen: Test-Mail der Willkommens-Mail im Postfach; gleich wie die Vorschau.',
  'field-error': 'Hier prüfen: Fehlt der Bestätigungslink, sperrt die Seite Test-Mail und Übernehmen und sagt am Feld, was hinein muss.',
  draft: 'Hier prüfen: Gespeichert, aber noch nicht übernommen; „Übernehmen“ geht erst nach der Test-Mail.',
  tested: 'Hier prüfen: Nach der Test-Mail lässt sich übernehmen; die Meldung nennt die Adresse.',
  'test-mail': 'Hier prüfen: Die Test-Mail im Postfach, Betreff mit „[Test]“, Fuß mit Grund, Impressum und Datenschutz.',
  'test-page': 'Hier prüfen: Seite hinter den Links einer Test-Mail; niemand wurde angemeldet.',
  published: 'Hier prüfen: Übernommen; neue Anmeldungen bekommen diesen Text.',
  'parts-logo-phone': 'Bestätigungs-Mail am Handy. Hier prüfen: Das angetippte Logo bleibt über den Einstellungen sichtbar.',
  'parts-logo': 'Bestätigungs-Mail, Gestalten. Hier prüfen (rosa umrandet): Das Logo ist angetippt und lässt sich ändern, verschieben und löschen.',
  'parts-no-link': 'Bestätigungs-Mail ohne Knopf und Link. Hier prüfen: Die Warnung oben sagt, was fehlt; „Übernehmen“ ist gesperrt.',
  'parts-line': 'Bestätigungs-Mail, Gestalten. Hier prüfen (rosa umrandet): Die Zeile unten in der Mail ist selbst geschrieben.',
  'parts-test-mail': 'Die Test-Mail im Postfach. Hier prüfen: Logo schmaler und verschoben, eigene Zeile unten, ohne Kontaktdaten.',
  'reader-mail': 'Hier prüfen: Die echte Bestätigungs-Mail der nächsten Anmeldung, genau mit dem übernommenen Text.',
  'reset-ask': 'Hier prüfen: Vor „Zurück auf Standard“ fragt die Seite nach; der eigene Text bleibt unter „Frühere Fassungen“.',
  versions: 'Hier prüfen: Nach „Zurück auf Standard“ steht der eigene Text unter „Frühere Fassungen“, mit Datum, Name und Text.',
  'restore-ask': 'Hier prüfen: Vor dem Wiederherstellen sagt die Seite, dass Leser die Fassung erst nach Test-Mail und Übernehmen bekommen.',
  restored: 'Hier prüfen: Die frühere Fassung steht wieder im Editor, als Änderung zum Testen und Übernehmen.',
  conflict: 'Hier prüfen: Hat jemand anderes inzwischen gespeichert, fragt die Seite: neu laden oder die eigene Fassung behalten.',
  'imprint-missing': 'Hier prüfen: Ohne Impressum und Datenschutzerklärung in den Einstellungen sagt der Editor, was im Fuß fehlt.',
  'contact-phone-error': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Falsche Telefonnummer; die Meldung am Feld sagt, wie sie aussehen muss.',
  'contact-email-error': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Unvollständige E-Mail-Adresse; die Meldung steht am Feld, nichts wird gespeichert.',
  'contact-website-error': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Adresse ohne https://; die Meldung am Feld sagt, was fehlt.',
  'contact-filled': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Die Kontaktdaten sind ausgefüllt, alle Felder freiwillig.',
  'contact-saved': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Nach „Speichern“ steht über dem Knopf „Gespeichert.“.',
  'logo-chosen': 'Einstellungen des Newsletters. Hier prüfen (rosa umrandet): Das Logo aus „Medien“ ist gewählt und darunter zu sehen; die Wahl bleibt nach dem Neuladen.',
  'share-default': 'Einstellungen → Branding. Hier prüfen (rosa umrandet): Vorschau beim Teilen von Links ohne eigene Angaben, mit Name und Logo.',
  'share-own': 'Einstellungen → Branding. Hier prüfen (rosa umrandet): Eigener Titel, eigene Beschreibung und eigenes Bild für geteilte Links, mit Vorschau.',
  'settings-link': 'Hier prüfen: Beim Schalter „Bestätigungs-Mail“ in den Einstellungen führt ein Verweis zum Text der Mail.',
  'confirm-off': 'Hier prüfen: Ist die Bestätigungs-Mail in den Einstellungen aus, sagt der Editor, dass die Mail gerade nicht rausgeht.',
  'list-confirm-off': 'Hier prüfen: In der Liste steht bei beiden Mails „geht gerade nicht raus“.',
  'welcome-off': 'Hier prüfen: Willkommens-Mail ausgeschaltet; der Hinweis sagt, was das für neue Leser heißt.',
  'page-confirmed-editor': 'Hier prüfen: „Anmeldung bestätigt“ von oben: Titel der Seite auf der Fläche, eine Leiste mit einem Umschalter Handy/Rechner, darunter die Vorschau so hoch wie die Seite.',
  'system-text': 'Hier prüfen: Unter „Textfassung“ steht, dass der Abmeldelink darin stehen muss; kein „wird automatisch angehängt“.',
  'text-edit-html': 'Hier prüfen: „jeden Monat“ wurde direkt in die eingefügte Mail getippt; darunter steht die Änderung mit „Zurücknehmen“.',
  'text-edit-loading': 'Hier prüfen: Solange „Text ändern“ die Mail öffnet, steht ein Platzhalter da.',
  'text-edit-open-error': 'Hier prüfen: Lässt sich „Text ändern“ nicht öffnen, steht das da, mit „Erneut versuchen“.',
  'text-edit-link-refused': 'Hier prüfen: Eine falsche Link-Adresse wird abgelehnt; die Meldung am Feld sagt, wie sie aussehen muss.',
  'text-edit-mail': 'Hier prüfen: Die Test-Mail zeigt den getippten Text („jeden Monat“), Gestaltung und Knopf sind unverändert.',
  'page-editor': 'Hier prüfen: Eine Seite im selben Editor, ohne HTML; darunter die Seite so, wie Leser sie im Browser sehen.',
  'page-text-edit': 'Seite „Anmeldeseite“, Reiter „Text ändern“. Hier prüfen (rosa umrandet): Titel und Texte wurden direkt in der Seite getippt; darunter steht jede Änderung mit „Zurücknehmen“.',
  'page-text-edit-loading': 'Seite „Anmeldeseite“, Reiter „Text ändern“. Hier prüfen: Solange die Seite geöffnet wird, steht ein Platzhalter da.',
  'page-text-edit-open-error': 'Seite „Anmeldeseite“, Reiter „Text ändern“. Hier prüfen: Lässt sich die Seite nicht öffnen, steht das da, mit „Erneut versuchen“.',
  'page-text-edit-refused': 'Seite „Anmeldeseite“, Reiter „Text ändern“. Hier prüfen: Eine ganz gelöschte Stelle wird nicht gespeichert; die Meldung sagt, was zu tun ist.',
  'page-text-edit-link': 'Seite „Link abgelaufen“, Reiter „Text ändern“. Hier prüfen: Die Adresse des Knopfs setzt das Programm selbst ein; das steht beim Antippen da.',
  'page-text-edit-published': 'Die Anmeldeseite, wie Leser sie sehen. Hier prüfen: Die unter „Text ändern“ getippten Wörter stehen da.',
  'typing-fullscreen-confirm': 'Bestätigungs-Mail, „Text ändern“ im Vollbild. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-fullscreen-page-signup': 'Anmeldeseite, „Text ändern“ im Vollbild. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-confirm': 'Bestätigungs-Mail, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-welcome': 'Willkommens-Mail, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-unsubscribe-link': 'Mail „Abmelde-Link“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-already-subscribed': 'Mail „Bereits angemeldet“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-page-signup': 'Anmeldeseite, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-page-pending': 'Seite „Bitte bestätigen“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-page-confirmed': 'Seite „Anmeldung bestätigt“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-page-unsubscribed': 'Seite „Abgemeldet“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'typing-page-link-expired': 'Seite „Link abgelaufen“, Reiter „Text ändern“. Hier prüfen: Logo oben und Fuß unten stehen da wie beim Leser.',
  'page-published': 'Hier prüfen: Seite übernommen; Leser sehen ab jetzt diesen Stand.',
  'reader-pending': 'Hier prüfen: Die geänderte Seite „Bitte bestätigen“ direkt nach dem Eintragen.',
  'reader-confirmed': 'Hier prüfen: Die geänderte Seite „Anmeldung bestätigt“ nach dem Klick auf den Bestätigungslink.',
  'system-lock': 'Hier prüfen: Fehlt der Abmelde-Link, sind Test-Mail und Übernehmen gesperrt; die Meldung sagt warum.',
  'system-mail': 'Hier prüfen: Die echte Mail mit dem neuen Abmelde-Link, mit dem übernommenen Text.',
  'reader-unsubscribed': 'Hier prüfen: Die geänderte Seite „Abgemeldet“.',
  'reader-expired': 'Hier prüfen: Die geänderte Seite „Link abgelaufen“ mit dem Knopf zur Anmeldung.',
  'no-right': 'Hier prüfen: Ohne das Recht fehlt der Punkt in der Leiste, die Adresse erklärt das.',
};

const browser = await chromium.launch();
mailJa(browser);
const { mail, bekannte: knownMessages } = postfach(API);
const errors = [];
async function newPage(viewport = DESKTOP) {
  // The mail preview allows pictures over https only; this run serves plain http, so images are shot without that rule.
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport, bypassCSP: Boolean(IMAGES) });
  const p = await ctx.newPage();
  // 4xx/500 are produced on purpose in the error cases.
  // The logo of a mail preview is blocked on the plain http of this run (see above); installations run on https.
  // "Text ändern" frames the page without scripts on purpose; Chromium says so at each real key press in it.
  const expected = /status of (4\d\d|500)|Loading the image 'http:\/\/localhost:\d+\/media\/|Blocked script execution in 'http:\/\/localhost:\d+\/admin\/text-edit\//;
  p.on('console', (m) => m.type() === 'error' && !expected.test(m.text()) && errors.push(m.text()));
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
// `mark`: frame that element and cut the image to the window around it, so the place to check is found at once.
async function shoot(p, name, { foreign = false, show = null, mark = null, prepare = null, height = 0, full = true, sizes = [['rechner', DESKTOP], ['handy', PHONE]] } = {}) {
  // Every picture says what to check, also in runs without pictures.
  assert.ok(HINTS[name], `${name} has no caption in HINTS`);
  for (const [device, base] of sizes) {
    const vp = { width: base.width, height: height || base.height };
    await p.setViewportSize(vp);
    // The editor column scrolls by itself: bring what the image is about into view.
    if (prepare && IMAGES) await prepare();
    if (show) await show.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    // Mailpit's own page is not ours to check for overflow.
    if (!foreign && !(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth))) {
      // Name what sticks out, so the failure says where to look.
      const wide = await p.evaluate(() =>
        [...document.querySelectorAll('body *')]
          .filter((e) => e.getBoundingClientRect().right > window.innerWidth + 1)
          .slice(-5)
          .map((e) => `${e.tagName.toLowerCase()}.${[...e.classList].slice(0, 4).join('.')} ${Math.round(e.getBoundingClientRect().right)}px`),
      );
      assert.fail(`${name} overflows on ${device}: ${wide.join(' | ')}`);
    }
    if (!IMAGES || !ONLY.test(name)) continue;
    for (const mode of ['hell', 'dunkel']) {
      await p.emulateMedia({ colorScheme: mode === 'dunkel' ? 'dark' : 'light' });
      // After the wait: the preview may still be filling in.
      await p.waitForTimeout(400);
      await p.evaluate(() => {
        const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = w.nextNode(); n; n = w.nextNode()) {
          n.textContent = n.textContent.replace(/https?:\/\/(localhost|127\.0\.0\.1)(:\d+)?/g, 'https://newsletter.example.test');
          // The link preview names the host alone.
          if (n.textContent === 'localhost') n.textContent = 'newsletter.example.test';
        }
      }).catch(() => {});
      const open = await dialog(p).isVisible();
      if (mark) await mark.evaluate((el) => Object.assign(el.style, { outline: '4px solid #e6007a', outlineOffset: '4px' }));
      await foto(p, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: full && !open && !mark, handy: device === 'handy', caption: HINTS[name] });
      if (mark) await mark.evaluate((el) => Object.assign(el.style, { outline: '', outlineOffset: '' }));
    }
  }
  await p.emulateMedia({ colorScheme: 'light' });
  // A page opened at one size keeps it: what is checked next must be what a person on that device sees.
  if (sizes.length > 1) await p.setViewportSize(DESKTOP);
  // On a phone the settings of a chosen block are a sheet; typing while it moves back into the column goes nowhere.
  if (!foreign && sizes.length > 1) await p.locator('.block-sheet').waitFor({ state: 'detached' });
}

/** The delivered mail as Mailpit shows it (only when images are made). */
async function shootMail(to, subject, name, { textPart = false, sizes } = {}) {
  if (!IMAGES || !ONLY.test(name)) return;
  const [id] = await knownMessages(to, subject);
  const mailbox = await browser.newContext();
  const view = await mailbox.newPage();
  await view.goto(`${API}/view/${id}`);
  await view.getByText(subject, { exact: true }).filter({ visible: true }).first().waitFor();
  if (textPart) await view.getByRole('button', { name: 'Text', exact: true }).or(view.getByRole('tab', { name: 'Text', exact: true })).first().click();
  // Mailpit scrolls the mail inside its own window: tall enough, so the footer is in the image.
  await shoot(view, name, { foreign: true, height: 1500, sizes });
  await mailbox.close();
}

/** What a reader sees of a mail: its words and how many pictures. */
const seen = async (body) => ({
  text: (await body.innerText()).replace(/\s+/g, ' ').trim(),
  pictures: await body.locator('img').count(),
});

/** The preview next to the editor is the mail that was sent as test mail. */
async function previewIsTheMail(subject, image) {
  const frame = p.getByRole('region', { name: 'Vorschau' }).last().frameLocator('iframe[title="Vorschau der Mail (HTML)"]');
  const [id] = await knownMessages('chef@example.test', `[Test] ${subject}`);
  const sent = await (await fetch(`${API}/api/v1/message/${id}`)).json();
  const mailbox = await newPage();
  // Embedded pictures (cid:) only resolve in a mail program.
  await mailbox.setContent(sent.HTML.replaceAll('src="cid:', 'data-src="cid:'));
  const expected = await seen(mailbox.locator('body'));
  await mailbox.context().close();
  assert.equal(expected.pictures, 1, 'the test mail carries the logo');
  // The preview follows the fields after a short pause.
  let shown;
  for (let i = 0; i < 40; i++) {
    shown = await seen(frame.locator('body')).catch(() => null);
    if (JSON.stringify(shown) === JSON.stringify(expected)) break;
    await p.waitForTimeout(250);
  }
  assert.deepEqual(shown, expected, 'preview differs from the sent mail');
  const tab = (name) => p.getByRole('region', { name: 'Vorschau' }).last().getByRole('button', { name, exact: true });
  const words = (t) => t.replace(/\s+/g, ' ').trim();
  await tab('Text').click();
  const textShown = p.getByRole('region', { name: 'Vorschau' }).last().locator('.preview-text');
  assert.equal(words(await textShown.innerText()), words(sent.Text), 'text version in the preview differs from the sent mail');
  await tab('HTML').click();
  // On a phone the whole width of the mail is in the preview, nothing cut off at the right.
  await p.setViewportSize(PHONE);
  const own = p.getByTestId('mail-editor').getByRole('button', { name: 'Vorschau', exact: true });
  await own.click();
  await frame.getByText(/Sie erhalten diese E-Mail/).waitFor();
  const cut = await frame.locator('html').evaluate((h) => h.scrollWidth - h.clientWidth);
  assert.equal(cut, 0, `preview on a phone cuts off ${cut} px of the mail`);
  await p.getByTestId('mail-editor').getByRole('button', { name: 'Gestalten', exact: true }).click();
  await p.setViewportSize(DESKTOP);
  if (!IMAGES || !ONLY.test(image)) return;
  const toggle = (name) => p.getByTestId('mail-editor').getByRole('button', { name, exact: true });
  // Below 1280 px the preview is behind the editor's own switch; the frame is made tall so the footer is in the image.
  const prepare = async () => {
    await p.waitForTimeout(400);
    if (await toggle('Vorschau').isVisible()) await toggle('Vorschau').click();
    const iframe = p.locator('iframe[title="Vorschau der Mail (HTML)"]').filter({ visible: true }).last();
    await iframe.waitFor();
    await iframe.evaluate((f) => {
      f.style.height = '1000px';
      f.scrollIntoView({ block: 'center' });
    });
  };
  // Back to the canvas after each set: the switch of the phone run would otherwise stay on at desktop width.
  const canvasAgain = async () => {
    await p.setViewportSize(DESKTOP);
    await p.waitForTimeout(400);
    if (await toggle('Gestalten').isVisible()) await toggle('Gestalten').click();
  };
  await shoot(p, image, { prepare });
  await canvasAgain();
  if (image === 'preview-confirm') {
    await shoot(p, 'preview-text', {
      prepare: async () => {
        if (await tab('HTML').isVisible()) await tab('HTML').click();
        await prepare();
        await tab('Text').click();
        await textShown.evaluate((el) => el.scrollIntoView({ block: 'center' }));
      },
    });
    await tab('HTML').click();
    await canvasAgain();
  }
}

const p = await newPage();
await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');

// Without imprint and privacy policy the editor says what the footer lacks.
await p.goto(`${BASE}/admin/reader-mails`);
await p.getByRole('listitem').filter({ hasText: 'Bestätigungs-Mail' }).getByRole('link', { name: /Bearbeiten/ }).click();
const legalHint = p.getByRole('status').filter({ hasText: 'Im Fuß der Mail fehlt der Link zu Impressum und Datenschutzerklärung' });
await legalHint.waitFor();
await shoot(p, 'imprint-missing', { show: legalHint, sizes: EVERY });

// Imprint and privacy policy of the customer: the fixed footer of every reader mail names them.
await legalHint.getByRole('link', { name: 'Zu den Einstellungen' }).click();
await h1(p, 'Einstellungen');
await p.getByLabel('Link zur Datenschutzerklärung').fill('https://praxis.example.test/datenschutz');
await p.getByLabel('Link zum Impressum').fill('https://praxis.example.test/impressum');
await p.getByRole('button', { name: 'Speichern', exact: true }).first().click();
await p.getByText('Gespeichert.').waitFor();
// ---------------------------------------------------------------- contact details and logo: fill, errors, save
const { post: adminPost, get: adminGet } = await verwaltungsApi(p.context(), BASE);
const logoPage = await newPage();
await logoPage.setViewportSize({ width: 320, height: 128 });
await logoPage.setContent('<body style="margin:0;background:#0054a3;color:#fff;font:bold 44px Arial;display:flex;height:128px;align-items:center;justify-content:center">Beispiel</body>');
await adminPost('media', { filename: 'logo-beispiel.png', data: (await logoPage.screenshot()).toString('base64'), alt_text: 'Logo Beispielpraxis' });
await logoPage.context().close();
await p.reload();
const category = (name) => p.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: new RegExp(`^${name}`) }).click();
const contactCard = p.getByRole('heading', { name: 'Kontaktdaten', exact: true });
const saveSettings = p.getByRole('button', { name: 'Speichern', exact: true }).first();
const field = (name) => p.getByLabel(name, { exact: true });
await category('Branding');
await p.locator('#logo-image').getByRole('button', { name: 'Bild wählen' }).click();
await p.getByTestId('media-picker').getByRole('button', { name: /logo-beispiel/ }).click();
await saveSettings.click();
await p.getByText('Gespeichert.').waitFor();
await category('Kontakt und Rechtliches');
await field('Name oder Einrichtung').fill('Beispielpraxis am Markt');
await field('Straße und Hausnummer').fill('Musterstraße 12');
await field('PLZ und Ort').fill('12345 Musterstadt');
await field('Telefon').fill('+49 30 1234567');
await field('E-Mail').fill('kontakt@praxis.example.test');
await field('Website').fill('https://praxis.example.test');
const contactSection = p.locator('section[aria-labelledby="contact"]');
// The image "filled" must show accepted values: no field may still carry a refusal.
assert.equal(await p.locator('[aria-invalid="true"]').count(), 0, 'a field still shows a refusal in the filled state');
await shoot(p, 'contact-filled', { show: contactSection, mark: contactSection });
/** A value the browser accepts and the server refuses: the message stands at its field, nothing is saved. */
async function refused(name, wrong, right, message, shot) {
  await field(name).fill(wrong);
  await saveSettings.click();
  const error = p.getByText(message).first();
  await error.waitFor();
  if (shot) await shoot(p, shot, { show: field(name), mark: field(name).locator('..') });
  await field(name).fill(right);
}
await refused('Telefon', 'bitte anrufen', '+49 30 1234567', /Telefon: bitte eine Telefonnummer/, 'contact-phone-error');
await refused('E-Mail', 'kontakt@praxis', 'kontakt@praxis.example.test', /^E-Mail: bitte eine gültige/, 'contact-email-error');
await refused('Website', 'ftp://praxis.example.test', 'https://praxis.example.test', /^Website: bitte die ganze Adresse/, 'contact-website-error');
await saveSettings.click();
await p.getByText('Gespeichert.').waitFor();
await shoot(p, 'contact-saved', { show: p.getByText('Gespeichert.'), mark: p.getByText('Gespeichert.') });
await p.reload();
assert.equal(await field('Telefon').inputValue(), '+49 30 1234567');
assert.equal(await field('Website').inputValue(), 'https://praxis.example.test');
await category('Branding');
await p.locator('#logo-image').getByRole('img', { name: 'Gewählt: Logo (hell)' }).waitFor();
const logoSection = p.locator('section[aria-labelledby="branding"]');
await shoot(p, 'logo-chosen', { show: logoSection, mark: logoSection });
// ---------------------------------------------------------------- link preview: defaults, live while typing, saved
const shareSection = p.locator('section[aria-labelledby="share"]');
const sharePreview = shareSection.getByTestId('link-preview');
const previewTitle = sharePreview.getByTestId('link-preview-title');
const newsletterName = await previewTitle.innerText();
assert.equal(await sharePreview.getByTestId('link-preview-description').count(), 0, 'a description without an own one');
assert.match(await sharePreview.locator('img').getAttribute('src'), /\/logo-beispiel\.(jpg|png)$/);
await shoot(p, 'share-default', { show: shareSection, mark: shareSection });
const bannerPage = await newPage();
await bannerPage.setViewportSize({ width: 1200, height: 630 });
await bannerPage.setContent('<body style="margin:0;height:630px;display:flex;flex-direction:column;justify-content:center;padding-left:90px;background:linear-gradient(120deg,#0054a3,#3b8ad8);color:#fff;font-family:Arial"><div style="font-size:84px;font-weight:bold">Beispielpraxis</div><div style="font-size:46px;margin-top:20px">Neues aus unserer Praxis</div></body>');
await adminPost('media', { filename: 'titelbild.png', data: (await bannerPage.screenshot()).toString('base64'), alt_text: 'Titelbild Beispielpraxis' });
await bannerPage.context().close();
await p.reload();
await field('Titel').fill('Neues aus der Beispielpraxis');
await field('Beschreibung').fill('Termine, Öffnungszeiten und Tipps, etwa einmal im Monat per E-Mail.');
await p.locator('#share-image').getByRole('button', { name: 'Bild wählen' }).click();
await p.getByTestId('media-picker').getByRole('button', { name: /titelbild/ }).click();
assert.equal(await previewTitle.innerText(), 'Neues aus der Beispielpraxis');
assert.match(await sharePreview.locator('img').getAttribute('src'), /titelbild/);
await saveSettings.click();
await p.getByText('Gespeichert.').waitFor();
await p.reload();
assert.equal(await field('Titel').inputValue(), 'Neues aus der Beispielpraxis');
assert.notEqual(newsletterName, 'Neues aus der Beispielpraxis');
const signupHtml = await (await p.request.get(`${BASE}/subscribe`)).text();
assert.match(signupHtml, /property="og:title" content="Neues aus der Beispielpraxis"/);
assert.match(signupHtml, /property="og:image" content="[^"]+\/titelbild\.jpg"/);
await shoot(p, 'share-own', { show: shareSection, mark: shareSection });
// The switch „Bestätigungs-Mail“ leads to the text of the mail.
await category('Anmeldung');
const mailLink = p.getByRole('link', { name: 'Text der Bestätigungs-Mail bearbeiten' });
await shoot(p, 'settings-link', { show: mailLink });
await mailLink.click();
await h1(p, 'Bestätigungs-Mail');
assert.equal(await p.getByRole('status').filter({ hasText: 'Im Fuß der Mail fehlt' }).count(), 0, 'imprint hint after setting it');
await p.getByRole('button', { name: 'Frühere Fassungen' }).click();
await p.getByText(/Noch keine\. Sobald Sie eine Änderung übernehmen/).waitFor();
await p.keyboard.press('Escape');
// ---------------------------------------------------------------- the canvas shows the frame of the finished mail
/** Where logo and footer words stand inside the card, in pixels: the same numbers in the canvas and in the mail. */
const geometry = (card, logo, words) =>
  Promise.all([card.boundingBox(), logo.boundingBox(), words.boundingBox()]).then(([c, l, w]) => ({
    logoLeft: Math.round(l.x - c.x),
    logoTop: Math.round(l.y - c.y),
    logoWidth: Math.round(l.width),
    wordsLeft: Math.round(w.x - c.x),
  }));
const confirmKey = new URL(p.url()).pathname.split('/').pop();
// The confirmation mail has no frame around it: its logo and footer are blocks of the mail (card C8BCAEE4).
assert.equal(await p.getByTestId('mail-canvas').getByTestId('frame-logo').count(), 0, 'a fixed frame around the confirmation mail');
assert.equal(await p.getByTestId('mail-canvas').getByTestId('frame-foot').count(), 0, 'a fixed footer around the confirmation mail');
{
  // Its logo still stands where the sent mail has it: flush at the top, half its width from the left, words inset.
  const card = p.getByTestId('mail-canvas').getByRole('list', { name: 'Mail' });
  const logo = card.locator('img').first();
  await logo.waitFor();
  const shown = await geometry(card, logo, card.getByRole('heading').first());
  assert.equal(shown.logoTop, 0, 'the logo is flush at the top edge');
  assert.equal(shown.logoLeft, Math.round(shown.logoWidth / 2), 'the logo stands half its width from the left edge');
  const { width: cardWidth } = await card.boundingBox();
  assert.equal(shown.wordsLeft, cardWidth > 456 ? 48 : 24, 'the words are inset as in the finished mail');
}
// Welcome mail, new unsubscribe link and "already subscribed" are blocks as a whole too (card 7B2A7130): no fixed
// frame, the logo where the sent mail has it, every fixed line a block of its own.
const mailKinds = [['welcome', 'Willkommens-Mail'], ['unsubscribe_link', 'Neuer Abmelde-Link'], ['already_subscribed', 'Schon angemeldet']];
for (const [kind, name] of mailKinds) {
  await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, kind)}`);
  await h1(p, name);
  const canvas = p.getByTestId('mail-canvas');
  const card = canvas.getByRole('list', { name: 'Mail', exact: true });
  const logo = card.locator('img').first();
  await logo.waitFor();
  assert.equal(await canvas.getByTestId('frame-logo').count() + await canvas.getByTestId('frame-foot').count(), 0, `${kind}: a fixed frame`);
  const shown = await geometry(card, logo, card.getByRole('heading').first());
  assert.equal(shown.logoTop, 0, `${kind}: the logo is flush at the top edge`);
  assert.equal(shown.logoLeft, Math.round(shown.logoWidth / 2), `${kind}: the logo stands half its width from the left edge`);
  const part = (label) => canvas.getByRole('button', { name: new RegExp(`^${label}, Baustein`) });
  for (const label of ['Logo', 'Grund der Mail', 'Kontakt', 'Impressum und Datenschutz']) await part(label).waitFor();
  assert.equal(await p.getByText(/fehlt\. Ohne ihn/).count(), 0, `${kind}: an unchanged mail is locked`);
  await part('Grund der Mail').click();
  const line = p.locator('#block-small');
  await line.waitFor();
  const words = await line.inputValue();
  assert.match(words, /^Sie erhalten diese E-Mail/, `${kind}: the line from the settings is there to start from`);
  // Where the footer brings the unsubscribe link, one's own line has to keep it, and the editor says so at once.
  if (kind !== 'unsubscribe_link') {
    await line.fill('Diese Zeile haben wir selbst geschrieben.');
    const noLink = p.getByText(/Der Abmeldelink fehlt/);
    await noLink.waitFor();
    assert.ok(await p.getByRole('button', { name: 'Übernehmen' }).isDisabled(), `${kind}: taken over without unsubscribe link`);
    // On a phone the settings lie over the lower half of the page: closed, so the picture shows the whole message.
    const closeSheet = async () => {
      const done = p.getByRole('button', { name: 'Fertig', exact: true });
      // Widening the window closes the sheet by itself, possibly between the look and the click.
      if (await done.isVisible())
        await done.click({ timeout: 3000 }).catch(async (e) => { if (await done.isVisible()) throw e; });
    };
    await shoot(p, `other-no-link-${kind.replaceAll('_', '-')}`, { show: noLink, mark: noLink, prepare: closeSheet, sizes: EVERY });
    // Through the sheet on a phone: tap the line again after the size changed.
    await part('Grund der Mail').click();
    await line.fill('Diese Zeile haben wir selbst geschrieben. [Hier abmelden]({{unsubscribe_link}})');
    await noLink.waitFor({ state: 'detached' });
  } else await line.fill('Diese Zeile haben wir selbst geschrieben.');
  await canvas.getByText(/Diese Zeile haben wir selbst geschrieben/).waitFor();
  await part('Logo').click();
  await p.getByLabel('Breite des Logos').fill('120');
  await p.getByLabel('Breite des Logos').blur();
  await canvas.locator('img[data-width="120"]').waitFor();
  await shoot(p, `other-editor-${kind.replaceAll('_', '-')}`, { sizes: EVERY });
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
  const subject = await p.getByLabel('Betreff', { exact: true }).inputValue();
  const [id] = await knownMessages('chef@example.test', '[Test]');
  assert.ok(id, `${kind}: no test mail (${subject})`);
  const sent = await (await fetch(`${API}/api/v1/message/${id}`)).json();
  for (const body of [sent.HTML, sent.Text]) {
    assert.match(body, /Diese Zeile haben wir selbst geschrieben/, `${kind}: the test mail lacks the change`);
    assert.doesNotMatch(body, /Sie erhalten diese E-Mail|\{\{/, `${kind}: the test mail keeps the old line or a code`);
  }
  assert.match(sent.HTML, /width="120"/, `${kind}: the test mail lacks the narrower logo`);
  // Back to the default, so that what follows finds the mail as delivered.
  await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
  await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
  await dialog(p).waitFor({ state: 'hidden' });
  await p.getByText(/den Standardtext\. Ändern Sie ihn hier/).waitFor();
}
for (const [kind, image] of [['page_signup', 'frame-page-signup'], ['page_pending', 'frame-page-pending'], ['page_confirmed', 'frame-page-confirmed'], ['page_unsubscribed', 'frame-page-unsubscribed'], ['page_link_expired', 'frame-page-link-expired']]) {
  await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, kind)}`);
  const canvas = p.getByTestId('mail-canvas');
  await canvas.getByRole('img', { name: 'Logo Beispielpraxis' }).first().waitFor();
  // Every line is a block of the page (card 7B2A7130): nothing fixed stands around them.
  for (const label of ['Logo', 'Kontakt', 'Impressum und Datenschutz']) await canvas.getByRole('button', { name: new RegExp(`^${label}, Baustein`) }).waitFor();
  assert.equal(await canvas.getByTestId('frame-logo').count() + await canvas.getByTestId('frame-foot').count(), 0, `${kind}: a fixed frame`);
  const words = (await canvas.innerText()).replace(/\s+/g, ' ');
  for (const part of ['Beispielpraxis am Markt', 'Impressum', 'Datenschutz']) assert.ok(words.includes(part), `${kind}: the footer lacks „${part}“`);
  await shoot(p, image, { show: canvas });
}
// A page is changed line by line, logo included, and the next reader sees exactly that.
{
  const key = confirmKey.replace(/confirm$/, 'page_link_expired');
  const reader = await (await browser.newContext({ viewport: DESKTOP })).newPage();
  const seenPage = async (name) => {
    await reader.goto(`${BASE}/confirm?token=gibtsnicht`);
    await reader.locator('.page-button').first().waitFor();
    if (IMAGES && ONLY.test(name)) for (const [device, viewport] of EVERY) for (const scheme of ['light', 'dark']) {
      await reader.setViewportSize(viewport);
      await reader.emulateMedia({ colorScheme: scheme });
      await foto(reader, `${IMAGES}/${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, { caption: HINTS[name] });
    }
    await reader.setViewportSize(DESKTOP);
    await reader.emulateMedia({ colorScheme: 'light' });
    return (await reader.locator('body').innerText()).replace(/\s+/g, ' ');
  };
  assert.match(await seenPage('page-before'), /Beispielpraxis am Markt/);
  const small = (selector) => reader.locator(selector).first().evaluate((e) => { const c = getComputedStyle(e); return [c.color, c.fontSize, c.lineHeight]; });
  const usualSmall = await small('footer address');
  await p.goto(`${BASE}/admin/reader-mails/${key}`);
  const canvas = p.getByTestId('mail-canvas');
  const part = (label) => canvas.getByRole('button', { name: new RegExp(`^${label}, Baustein`) });
  await part('Kontakt').click();
  await p.locator('#block-small').fill('Fragen? Rufen Sie an: 030 000000');
  await canvas.getByText('Fragen? Rufen Sie an').waitFor();
  await part('Logo').click();
  await p.getByLabel('Breite des Logos').fill('120');
  await p.getByLabel('Breite des Logos').blur();
  await canvas.locator('img[data-width="120"]').waitFor();
  await shoot(p, 'page-lines-editor', { sizes: EVERY });
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText(/Leser sehen noch die bisherige Fassung/).first().waitFor();
  await p.getByRole('button', { name: 'Übernehmen' }).click();
  await p.getByText(/Leser sehen Ihren eigenen Text/).waitFor();
  const now = await seenPage('page-after');
  assert.match(now, /Fragen\? Rufen Sie an: 030 000000/);
  assert.doesNotMatch(now, /Beispielpraxis am Markt/, 'the old contact lines stay');
  assert.deepEqual(await small('.page-small'), usualSmall, 'an own small line looks different from the usual footer');
  assert.equal(Math.round((await reader.getByTestId('marke').locator('img').boundingBox()).width), 120, 'the logo keeps its old width');
  await reader.context().close();
  await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
  await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
  await dialog(p).waitFor({ state: 'hidden' });
}
// "Text ändern" shows every mail and page with the logo and footer of "Gestalten" (card F029C01E); those of
// "Gestalten" are the sent mail's (tests/e2e_teile/text_edit.rs compares "Text ändern" with the sent mail).
const words = async (node) => (await node.innerText()).replace(/\s+/g, ' ').trim();
for (const kind of ['confirm', 'welcome', 'unsubscribe_link', 'already_subscribed', 'page_signup', 'page_pending', 'page_confirmed', 'page_unsubscribed', 'page_link_expired']) {
  const isPage = kind.startsWith('page_');
  await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, kind)}`);
  const canvas = p.getByTestId('mail-canvas');
  const canvasLogo = canvas.locator('img').first();
  await canvasLogo.waitFor();
  const source = await canvasLogo.getAttribute('src');
  const footer = isPage ? await words(canvas.locator('.reader-small').last()) : null;
  await p.getByTestId('mail-editor').getByRole('button', { name: 'Text ändern', exact: true }).click();
  const typing = p.frameLocator(`iframe[title="${isPage ? 'Seite' : 'Mail'} zum Ändern"]`);
  await typing.locator('[data-edit-text]').first().waitFor();
  if (isPage) {
    const shown = p.getByTestId('text-edit-page');
    assert.equal(await shown.getByTestId('frame-logo').locator('img').getAttribute('src'), source, `${kind}: another logo`);
    assert.ok((await words(shown.getByTestId('frame-foot'))).includes(footer), `${kind}: another footer`);
  } else {
    assert.equal(await typing.locator('img').count(), 1, `${kind}: not exactly one logo`);
    assert.equal(await typing.locator('img').getAttribute('src'), source, `${kind}: another logo`);
    const foot = await words(typing.locator('td.nl-footer'));
    if (footer) assert.equal(foot, footer, `${kind}: another footer`);
    for (const part of ['Beispielpraxis am Markt', 'Impressum', 'Datenschutz']) assert.ok(foot.includes(part), `${kind}: the footer lacks „${part}“: ${foot}`);
    assert.equal(await typing.locator('td.nl-footer [data-edit-text]').count(), 0, `${kind}: the footer can be typed into`);
  }
  await shoot(p, `typing-${kind.replaceAll('_', '-')}`, { show: p.getByRole('region', { name: 'Text ändern' }) });
  if (IMAGES && (kind === 'confirm' || kind === 'page_signup')) {
    await p.getByRole('button', { name: 'Vollbild', exact: true }).click();
    await shoot(p, `typing-fullscreen-${kind.replaceAll('_', '-')}`, { full: false, sizes: [['rechner', DESKTOP]] });
    await p.getByRole('button', { name: 'Vollbild beenden' }).click();
  }
  // On a phone the editor is narrower than a phone's mail: it is laid out as wide as at the reader (390 px, a page's
  // card 356 px) and shrunk as a whole, so the logo keeps its size and the room beside it (also in fullscreen).
  await p.setViewportSize(PHONE);
  for (const full of [false, true]) {
    if (full) await p.getByRole('button', { name: 'Vollbild', exact: true }).click();
    const measure = () => (isPage
      ? p.getByTestId('text-edit-page').evaluate((card) => {
        const logo = card.querySelector('[data-testid="frame-logo"] img');
        const left = logo.getBoundingClientRect().left - card.getBoundingClientRect().left;
        const scale = card.getBoundingClientRect().width / card.offsetWidth;
        const around = card.parentElement.getBoundingClientRect();
        const box = card.getBoundingClientRect();
        return { card: card.offsetWidth, logo: logo.offsetWidth, left: Math.round(left / scale), scale, inside: box.left >= around.left - 1 && box.right <= around.right + 1, off: Math.round(box.left - around.left - (around.right - box.right)) };
      })
      : p.locator('iframe[title="Mail zum Ändern"]').evaluate((f) => {
        const card = f.contentDocument.querySelector('.nl-card') ?? f.contentDocument.querySelector('table table');
        const logo = f.contentDocument.querySelector('img');
        const box = f.getBoundingClientRect();
        const around = f.parentElement.getBoundingClientRect();
        return { view: f.clientWidth, card: card.offsetWidth, logo: logo.offsetWidth, left: Math.round(logo.getBoundingClientRect().left - card.getBoundingClientRect().left), scale: box.width / f.offsetWidth, inside: box.left >= around.left - 1 && box.right <= around.right + 1, off: Math.round(box.left - around.left - (around.right - box.right)) };
      }));
    await p.waitForTimeout(400);
    const at = await measure();
    const what = `${kind}${full ? ' fullscreen' : ''} on a phone: ${JSON.stringify(at)}`;
    if (isPage) assert.equal(at.card, 356, `${what}: not the width of the reader's card`);
    else assert.equal(at.view, 390, `${what}: not laid out as wide as at the reader`);
    assert.equal(at.left, Math.round(at.logo / 2), `${what}: logo not half its width from the left`);
    assert.ok(at.card - at.left - at.logo >= at.logo / 3, `${what}: no room right of the logo`);
    assert.ok(at.inside && at.scale >= 0.75 && at.scale <= 1, `${what}: cut off or too small`);
    assert.ok(Math.abs(at.off) <= 2, `${what}: not in the middle`);
    if (full) await p.getByRole('button', { name: 'Vollbild beenden' }).click();
  }
  assert.match(await p.getByRole('region', { name: 'Text ändern' }).innerText(), /„Gestalten“/, `${kind}: not said where logo and footer are changed`);
  await p.setViewportSize(DESKTOP);
}
// Card E52C9CD7: under "Text ändern" the footer and the button of a page look as the reader gets them.
{
  const look = (node) => node.evaluate((el) => {
    const s = getComputedStyle(el);
    const full = el.parentElement.getBoundingClientRect().width;
    return { color: s.color, background: s.backgroundColor, size: s.fontSize, weight: s.fontWeight, family: s.fontFamily, radius: s.borderRadius, height: el.offsetHeight, wide: el.getBoundingClientRect().width >= full - 1 };
  });
  const words = (node) => node.evaluate((el) => {
    const s = getComputedStyle(el);
    return { color: s.color, size: s.fontSize, family: s.fontFamily, line: s.lineHeight };
  });
  const seen = await (await browser.newContext({ viewport: DESKTOP })).newPage();
  for (const [kind, path, label, button] of [
    ['page_signup', 'subscribe', 'Anmelden', 'form button[type=submit]'],
    ['page_link_expired', 'confirm?token=gibtsnicht', 'Zur Anmeldung', '[data-testid=page-content] a.page-button'],
  ]) {
    await seen.goto(`${BASE}/${path}`);
    await seen.locator(button).waitFor();
    await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, kind)}`);
    for (const tab of ['Gestalten', 'Text ändern']) {
      if (tab === 'Text ändern') await p.getByTestId('mail-editor').getByRole('button', { name: tab, exact: true }).click();
      const root = p.getByTestId(tab === 'Gestalten' ? 'mail-canvas' : 'text-edit-page');
      const content = tab === 'Gestalten' ? root : p.frameLocator('iframe[title="Seite zum Ändern"]').locator('body');
      const shown = content.getByText(label, { exact: true }).last();
      await shown.waitFor();
      const own = content.locator('.reader-button').last();
      await own.waitFor();
      assert.deepEqual(await look(own), await look(seen.locator(button)), `${kind}, ${tab}: the button differs from the reader's`);
      const lines = root.locator('.reader-small');
      assert.deepEqual(await words(lines.first()), await words(seen.locator('footer address')), `${kind}, ${tab}: the footer differs from the reader's`);
      assert.deepEqual(await words(lines.last().locator('a').first()), await words(seen.locator('footer nav a').first()), `${kind}, ${tab}: the legal links differ from the reader's`);
    }
  }
  await seen.context().close();
  // In fullscreen on a phone nothing stands between the toolbar and the mail: the long help text would peek out
  // there in pieces once scrolled.
  await p.setViewportSize(PHONE);
  await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, 'page_signup')}`);
  await p.getByTestId('mail-editor').getByRole('button', { name: 'Text ändern', exact: true }).click();
  await p.getByTestId('text-edit-page').waitFor();
  await p.getByRole('button', { name: 'Vollbild', exact: true }).click();
  const gap = await p.locator('.editor-fullscreen').evaluate((el) =>
    el.querySelector('[data-testid="text-edit-page"]').getBoundingClientRect().top - el.querySelector('.mail-toolbar').getBoundingClientRect().bottom);
  assert.ok(gap <= 40, `phone fullscreen: ${Math.round(gap)} px between the toolbar and the mail`);
  await p.getByRole('button', { name: 'Vollbild beenden' }).click();
  await p.setViewportSize(DESKTOP);
}
await p.goto(`${BASE}/admin/`);
await h1(p, 'Übersicht');

// ---------------------------------------------------------------- navigation, loading, error, empty
const bar = p.getByRole('navigation', { name: 'Hauptnavigation' });
const items = (await bar.getByRole('link').allInnerTexts()).map((t) => t.trim());
// The last entry of the group „E-Mails“ (card 9F055689).
assert.equal(items.indexOf('Mails an Leser'), items.indexOf('Medien') + 1, `„Mails an Leser“ is not below „Medien“: ${items}`);

const listUrl = (url) => url.pathname.endsWith('/api/signup-mails');
let release;
const held = new Promise((r) => (release = r));
await p.route(listUrl, async (route) => {
  await held;
  await route.fulfill({ status: 500, json: {} });
});
await nav(p, 'Mails an Leser');
await h1(p, 'Mails an Leser');
await p.getByTestId('platzhalter').first().waitFor();
await shoot(p, 'loading');
release();
await p.getByRole('alert').filter({ hasText: 'Die Mails und Seiten konnten nicht geladen werden.' }).waitFor();
await shoot(p, 'load-error');
await p.unroute(listUrl);
await p.route(listUrl, (route) => route.fulfill({ status: 200, json: { mails: [] } }));
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await p.getByText('Noch kein Newsletter').waitFor();
await shoot(p, 'empty');
await p.unroute(listUrl);
await p.reload();

// ---------------------------------------------------------------- list: three sections, every kind once
const row = (name) => p.getByRole('listitem').filter({ has: p.getByText(name, { exact: true }) });
for (const [section, names] of [
  ['Anmeldung', ['Bestätigungs-Mail', 'Willkommens-Mail']],
  ['Systemmails', ['Neuer Abmelde-Link']],
  ['Mails ans Team', ['Einladung', 'Hinweis bei vorhandenem Konto', 'Versandbericht']],
  ['Seiten', ['Anmeldeseite', 'Bitte bestätigen', 'Anmeldung bestätigt', 'Abgemeldet', 'Link abgelaufen']],
  ['Weitere Seiten', ['Sofort angemeldet', 'Anmeldung bestätigen', 'Bereits angemeldet', 'Abmelden', 'Abmelde-Link anfordern', 'Abmelde-Link unterwegs', 'Abmelde-Link ungültig', 'Keine Anmeldung möglich', 'Zu viele Anmeldungen', 'Zu viele Abmelde-Anfragen', 'Störung', 'Seite nicht gefunden', 'Vormerkung bestätigen', 'Vormerkung bestätigt', 'Vormerkung austragen', 'Vormerkung ausgetragen', 'Vormerk-Link ungültig']],
]) {
  const region = p.getByRole('region', { name: section, exact: true });
  for (const name of names) await region.getByRole('listitem').filter({ has: p.getByText(name, { exact: true }) }).getByText('Standardtext').waitFor();
}
await row('Bestätigungs-Mail').getByText('Bitte bestätigen Sie Ihre Newsletter-Anmeldung').waitFor();
await row('Anmeldung bestätigt').getByText('Titel: Sie sind angemeldet').waitFor();
assert.doesNotMatch(await p.locator('main').innerText(), /confirm|welcome|draft|signup|unsubscribe|page_|\{\{|newsletter-\d/i);
await shoot(p, 'list');
const open = async (name) => {
  await nav(p, 'Mails an Leser');
  await row(name).getByRole('link').click();
};

// ---------------------------------------------------------------- confirmation mail: editor, lock, field error
await open('Bestätigungs-Mail');
await h1(p, 'Bestätigungs-Mail');
const subjectField = p.getByLabel('Betreff', { exact: true });
const textField = p.locator('#text');
assert.equal(await subjectField.inputValue(), 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung');
assert.match(await textField.inputValue(), /\[Bestätigungslink\]/);
assert.doesNotMatch(await textField.inputValue(), /\{\{/, 'codes in the automatic text version');
await p.getByTestId('mail-editor').waitFor();
assert.equal(await p.getByTestId('mail-editor').getByRole('button', { name: 'HTML', exact: true }).count(), 1, 'mails keep their HTML mode');
const preview = p.getByRole('region', { name: 'Vorschau' }).last();
await preview.frameLocator('iframe[title="Vorschau der Mail (HTML)"]').getByText(/Sie erhalten diese E-Mail, weil diese Adresse/).waitFor();
await p.getByRole('button', { name: /Bestätigungslink/ }).waitFor();
// The text version says what really happens to this mail: no "attached automatically" for the confirmation mail.
assert.doesNotMatch(await p.locator('#text-version-hinweis').innerText(), /automatisch angehängt/);
await p.locator('#text-version-hinweis').getByText(/Entsteht automatisch aus der Mail/).waitFor();
/** The default mail is built from blocks and its text version follows them; one's own text needs the switch. */
const writeOwnText = () => p.getByTestId('text-version').getByLabel('Selbst schreiben').check();
// Placeholders stand in the mail as named marks, not as codes.
const canvas = p.getByTestId('mail-canvas');
await canvas.locator('.placeholder-mark').filter({ hasText: 'Absender' }).first().waitFor({ timeout: 10000 });
assert.doesNotMatch(await canvas.innerText(), /\{\{/, 'codes on the canvas');
await shoot(p, 'editor', { sizes: EVERY });
{
  // On a computer the column of block settings sticks while the mail scrolls: below the toolbar, not underneath it.
  await p.getByTestId('mail-block').nth(1).click();
  const tools = p.locator('aside.mail-tools');
  await tools.evaluate((aside) => window.scrollTo(0, aside.getBoundingClientRect().top + window.scrollY - 20));
  await p.waitForTimeout(300);
  assert.ok(await tools.evaluate((aside) => {
    const settings = aside.firstElementChild.getBoundingClientRect();
    return aside.contains(document.elementFromPoint(settings.left + settings.width / 2, settings.top + 6));
  }), 'the toolbar covers the top of the block settings');
  await shoot(p, 'editor-settings-scrolled', { mark: tools, sizes: [['rechner', DESKTOP]] });
  await p.evaluate(() => window.scrollTo(0, 0));
}

const sendTest = p.getByRole('button', { name: 'Test-Mail an mich' });
const publish = p.getByRole('button', { name: 'Übernehmen' });
await writeOwnText();
await textField.fill('Hallo, bitte bestätigen.');
await p.getByText(/Der Bestätigungslink fehlt/).waitFor();
assert.equal(await sendTest.isDisabled(), true, 'test mail possible without the confirmation link');
assert.equal(await publish.isDisabled(), true, 'publish possible without the confirmation link');
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
const fieldError = p.locator('#text-fehler');
await fieldError.waitFor();
assert.match(await fieldError.innerText(), /Bestätigungslink/);
assert.doesNotMatch(await fieldError.innerText(), /\{\{/, 'codes in the message');
assert.doesNotMatch(await p.locator('#placeholders-hint').innerText(), /\{\{/, 'codes in the hint');
assert.equal(await textField.getAttribute('aria-invalid'), 'true');
await shoot(p, 'field-error', { show: fieldError });

// Leaving with unsaved input asks first; declining stays on the page with the input.
let question = '';
p.once('dialog', (d) => { question = d.message(); void d.dismiss(); });
await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Übersicht', exact: true }).click();
assert.match(question, /noch nicht gespeichert/);
assert.equal(await textField.inputValue(), 'Hallo, bitte bestätigen.');
// The newsletter switcher reloads the page: one question, the browser does not ask a second time. A second newsletter
// only so that the switcher shows; after the switch it does not exist, so the page comes back with the first one.
await p.route('**/admin/api/session', async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.mandanten?.push({ id: 999999, name: 'Zweiter Newsletter', gruppe: null });
  await route.fulfill({ response, json: session });
});
const mailPage = p.url();
await p.reload({ waitUntil: 'networkidle' });
await writeOwnText();
await textField.fill('Hallo, noch nicht gespeichert.');
const switcher = p.getByRole('combobox', { name: 'Newsletter' });
const questions = [];
const stay = (d) => { questions.push(d.type()); void d.dismiss(); };
p.on('dialog', stay);
await switcher.selectOption('999999');
await p.waitForTimeout(500);
assert.deepEqual(questions, ['confirm'], 'switching the newsletter does not ask exactly once');
assert.equal(await textField.inputValue(), 'Hallo, noch nicht gespeichert.', 'who stays keeps the input');
assert.notEqual(await switcher.inputValue(), '999999', 'who stays keeps the newsletter');
p.off('dialog', stay);
questions.length = 0;
const go = (d) => { questions.push(d.type()); void d.accept(); };
p.on('dialog', go);
// The switch loads the page, the unknown newsletter makes it load once more: wait for the session of that second load.
await Promise.all([
  p.waitForResponse((r) => r.url().endsWith('/admin/api/session') && r.status() === 200),
  switcher.selectOption('999999'),
]);
await p.waitForLoadState('networkidle');
assert.deepEqual(questions, ['confirm'], 'agreeing to the switch once is not enough');
p.off('dialog', go);
await p.unrouteAll({ behavior: 'wait' });
await p.evaluate(() => sessionStorage.clear());
await p.goto(mailPage);
await h1(p, 'Bestätigungs-Mail');
await writeOwnText();
await textField.fill('Hallo, bitte bestätigen.');

// ---------------------------------------------------------------- draft, test mail, publish
// Images show a plain subject; other runs keep it unique.
const subject = IMAGES ? 'Fast geschafft' : `Fast geschafft ${run}`;
const text = 'Guten Tag,\n\nein Klick fehlt noch für den Newsletter von {{customer}}:\n{{confirm_link}}\n\nDer Link gilt {{valid_days}}.';
await subjectField.fill(subject);
await textField.fill(text);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
assert.equal(await publish.isDisabled(), true, 'publish possible before the test mail');
await shoot(p, 'draft');

await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
assert.equal(await publish.isDisabled(), false);
await shoot(p, 'tested', { show: subjectField });
const testMail = await mail('chef@example.test', `[Test] ${subject}`);
assert.match(testMail, /Der Link gilt 7 Tage\./);
assert.match(testMail, /Impressum: https:\/\/praxis\.example\.test\/impressum/);
await shootMail('chef@example.test', `[Test] ${subject}`, 'test-mail');
await shootMail('chef@example.test', `[Test] ${subject}`, 'test-mail-text', { textPart: true });
await previewIsTheMail(subject, 'preview-confirm');
const testLink = link(testMail, '/test-mail');
const reader = await newPage();
await reader.goto(testLink);
await h1(reader, 'Das war eine Test-Mail');
await shoot(reader, 'test-page');

// Typing again after the test makes a new test necessary.
await textField.fill(`${text}\n`);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
assert.equal(await publish.isDisabled(), true, 'an untested change can be published');
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
await publish.click();
await p.getByText(/Neue Anmeldungen bekommen Ihren eigenen Text/).waitFor();
await shoot(p, 'published', { show: subjectField });

// -------------------------------------------- every part of the confirmation mail: tap it in the mail and change it
const part = (name) => canvas.getByRole('button', { name: new RegExp(`^${name}, Baustein`) });
const newLogo = (await (async () => {
  const q = await newPage({ width: 200, height: 80 });
  await q.setContent('<body style="margin:0;background:#0054a3;color:#fff;font:700 24px Arial;display:grid;place-items:center;height:80px">Neu</body>');
  const png = (await q.screenshot()).toString('base64');
  await q.context().close();
  return png;
})());
// The canvas is as wide as the finished mail on a computer; no codes and no loose words around the editor.
const card = canvas.getByRole('list', { name: 'Mail', exact: true });
assert.ok((await card.boundingBox()).width >= 560, `the mail on the canvas is only ${(await card.boundingBox()).width} px wide`);
assert.doesNotMatch(await p.getByRole('list', { name: 'Platzhalter' }).innerText(), /\{\{/, 'codes in the placeholder list');
const lockedHint = p.getByTestId('ai-locked-hint');
if (await lockedHint.count()) assert.ok((await lockedHint.boundingBox()).width <= 1, 'the locked AI help has loose words in the toolbar');
// On a phone the locked AI help still says what it is, and the toolbar stays within two rows.
await p.setViewportSize(PHONE);
const aiWord = p.getByTestId('ai-open').getByText('KI-Hilfe');
await aiWord.waitFor();
assert.ok((await aiWord.boundingBox()).width > 30, 'the locked AI help on a phone is a lock without a word');
const phoneToolbar = await p.getByRole('toolbar', { name: 'Mail bearbeiten' }).boundingBox();
assert.ok(phoneToolbar.height <= 100, `the toolbar takes ${phoneToolbar.height} px on a phone`);
await p.setViewportSize(DESKTOP);
// A logo at the top is in the bleed, "Links" from the start; each choice moves it sideways only (card EC0B2887).
await part('Logo').click();
const alignment = p.getByRole('group', { name: 'Ausrichtung' }).first();
assert.equal(await alignment.getByRole('button', { name: 'Links' }).getAttribute('aria-pressed'), 'true');
const offCentre = async () => {
  const [c, i] = [await card.boundingBox(), await canvas.locator('[data-testid="mail-block"] img').first().boundingBox()];
  return { left: i.x - c.x, right: c.x + c.width - (i.x + i.width) };
};
await alignment.getByRole('button', { name: 'Mittig' }).click();
await p.waitForFunction(() => document.querySelector('[data-testid="mail-canvas"] .nl-logo')?.style.textAlign === 'center');
let at = await offCentre();
assert.ok(Math.abs(at.left - at.right) <= 2, `centred logo stands ${at.left} left, ${at.right} right`);
await alignment.getByRole('button', { name: 'Rechts' }).click();
await p.waitForFunction(() => document.querySelector('[data-testid="mail-canvas"] .nl-logo')?.style.textAlign === 'right');
at = await offCentre();
assert.ok(at.right < at.left, `right-aligned logo stands ${at.left} left, ${at.right} right`);
const undoAlign = p.getByRole('button', { name: 'Rückgängig', exact: true });
while ((await alignment.getByRole('button', { name: 'Links' }).getAttribute('aria-pressed')) !== 'true') await undoAlign.click();
// On a phone the tapped part stays in view while it is changed.
await p.setViewportSize(PHONE);
await p.reload();
await part('Logo').click();
const sheet = p.getByTestId('block-panel');
await sheet.getByLabel('Breite des Logos').waitFor();
await p.waitForTimeout(600);
const [sheetBox, logoBox] = [await sheet.boundingBox(), await canvas.locator('[data-testid="mail-block"] img').first().boundingBox()];
assert.ok(logoBox.y >= 0 && logoBox.y + logoBox.height <= sheetBox.y, `the logo (${logoBox.y}) is not visible above the settings (${sheetBox.y})`);
await shoot(p, 'parts-logo-phone', { full: false, sizes: [['handy', PHONE]] });
await p.setViewportSize(PHONE);
const back = p.getByRole('link', { name: 'Alle Mails und Seiten' });
assert.ok((await back.boundingBox()).height >= 44, 'the way back is too small to tap');
await p.setViewportSize(DESKTOP);
await p.reload();
await part('Logo').click();
await p.getByLabel('Breite des Logos').fill('120');
await p.getByLabel('Breite des Logos').blur();
await canvas.locator('img[data-width="120"]').waitFor();
// After a change of size the settings move (column or sheet): scroll only once that is done.
const atTop = (locator) => async () => {
  await p.waitForTimeout(600);
  // On a phone, tap the part again: the picture shows where the page itself puts it above the settings.
  if (p.viewportSize().width < 640) {
    await p.getByRole('button', { name: 'Fertig', exact: true }).click();
    await locator.click();
    await p.waitForTimeout(800);
  } else await locator.evaluate((el) => el.scrollIntoView({ block: 'center' }));
};
await shoot(p, 'parts-logo', { show: part('Logo'), mark: part('Logo'), sizes: EVERY.slice(1) });
await part('Grund der Mail').click();
const line = p.locator('#block-small');
assert.match(await line.inputValue(), /^Sie erhalten diese E-Mail/, 'the line from the settings is there to start from');
await line.fill('Diese Zeile haben wir selbst geschrieben.');
await canvas.getByText('Diese Zeile haben wir selbst geschrieben.').waitFor();
await shoot(p, 'parts-line', { prepare: atTop(part('Grund der Mail')), mark: part('Grund der Mail'), sizes: EVERY });
// Without any confirmation link the editor says so before anything can be taken over.
for (const [name, toolbar] of [['Knopf', 'Knopf bearbeiten'], ['Hilfe zum Knopf', 'Hilfe zum Knopf bearbeiten']]) {
  await part(name).click();
  await canvas.getByRole('toolbar', { name: toolbar }).getByRole('button', { name: 'Löschen' }).click();
}
const noLink = p.getByText(/Der Bestätigungslink fehlt/);
await noLink.waitFor();
assert.ok(await publish.isDisabled(), 'a mail without a confirmation link can be taken over');
await shoot(p, 'parts-no-link', { show: noLink, mark: noLink, sizes: EVERY });
// The same with a text version of one's own that still carries the link.
const ownText = await textField.inputValue();
await textField.fill('Selbst geschrieben: {{confirm_link}}');
await noLink.waitFor();
assert.ok(await publish.isDisabled(), 'own text excuses a mail whose HTML lost the link');
assert.ok(await sendTest.isDisabled());
// Tall window: the warning, the own text and the locked „Übernehmen“ in one picture.
const done = p.getByRole('button', { name: 'Fertig', exact: true });
await shoot(p, 'parts-no-link-own-text', { height: 2200, full: false, sizes: EVERY, prepare: async () => {
  await p.waitForTimeout(600);
  if (await done.isVisible()) await done.click();
  await noLink.evaluate((el) => el.scrollIntoView({ block: 'start' }));
} });
await textField.fill(ownText);
const undo = p.getByRole('button', { name: 'Rückgängig', exact: true });
await undo.click();
await undo.click();
await noLink.waitFor({ state: 'detached' });
const palette = p.getByTestId('block-palette');
assert.equal(await palette.getByRole('button', { name: /^Kontakt/ }).count(), 0, 'a line that is there is offered again');
await part('Kontakt').click();
await canvas.getByRole('toolbar', { name: 'Kontakt bearbeiten' }).getByRole('button', { name: 'Löschen' }).click();
await part('Kontakt').waitFor({ state: 'detached' });
await palette.getByRole('button', { name: /^Kontakt/ }).waitFor();
// A new picture: one window at a time, and what was just uploaded is chosen.
await part('Logo').click();
await p.getByRole('button', { name: 'Anderes Bild wählen' }).click();
await p.getByTestId('media-picker').getByRole('button', { name: 'Hochladen' }).click();
await p.getByLabel('Bilder auswählen').setInputFiles({ name: 'logo-neu.png', mimeType: 'image/png', buffer: Buffer.from(newLogo, 'base64') });
// The list closes (with its short fade) and only the upload stays.
await p.getByTestId('media-picker').waitFor({ state: 'detached' });
assert.equal(await p.getByRole('dialog').count(), 1, 'two windows on top of each other');
await p.getByText(/Hochgeladen:/).waitFor();
await p.getByRole('button', { name: 'Fertig' }).click();
await p.getByRole('dialog').waitFor({ state: 'detached' });
await p.getByText('Hier steht ein eigenes Bild aus „Medien“.').waitFor();
await p.getByRole('button', { name: 'Rückgängig', exact: true }).click();
await part('Logo').click();
const movedFrom = await part('Logo').getAttribute('aria-label');
await canvas.getByRole('toolbar', { name: 'Logo bearbeiten' }).getByRole('button', { name: 'Nach unten' }).click();
assert.notEqual(await part('Logo').getAttribute('aria-label'), movedFrom, 'the logo did not move');
// "Text ändern" still types into the mail; logo and lines stay.
await p.getByTestId('mail-editor').getByRole('button', { name: 'Text ändern', exact: true }).click();
await p.frameLocator('iframe[title="Mail zum Ändern"]').locator('[data-edit-text]').first().waitFor();
await p.getByTestId('mail-editor').getByRole('button', { name: 'Gestalten', exact: true }).click();
await part('Logo').waitFor();
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
const partsText = await mail('chef@example.test', `[Test] ${subject}`);
assert.match(partsText, /Diese Zeile haben wir selbst geschrieben\./);
assert.doesNotMatch(partsText, /Sie erhalten diese E-Mail/);
await shootMail('chef@example.test', `[Test] ${subject}`, 'parts-test-mail', { sizes: EVERY });
await publish.click();
await p.getByText(/Neue Anmeldungen bekommen Ihren eigenen Text/).waitFor();

// ---------------------------------------------------------------- pages: same editor, no HTML, preview, publish
const pageFrame = () => p.frameLocator('iframe[title="Vorschau der Seite"]').last();
/** Changes title and first text block of a page, checks the preview, publishes. */
async function changePage(name, title, firstText, image) {
  await open(name);
  await h1(p, `Seite „${name}“`);
  assert.equal(await p.getByTestId('mail-editor').getByRole('button', { name: 'HTML', exact: true }).count(), 0, 'a page offers HTML');
  assert.equal(await p.getByRole('button', { name: 'Test-Mail an mich' }).count(), 0, 'a page offers a test mail');
  // A page is a page in every word of the editor, not a mail.
  await p.getByTestId('mail-editor').getByText('In die Seite ziehen oder antippen.').waitFor({ timeout: 5000 });
  // The title stands on the page itself, where readers see it, and is called "Titel" (the block is the "Überschrift").
  const titleField = p.getByTestId('mail-canvas').getByLabel('Titel der Seite', { exact: true });
  assert.equal(await p.getByLabel('Titel der Seite', { exact: true }).count(), 1, 'one title field');
  await titleField.fill(title);
  // One width switch for editor and preview.
  assert.equal(await p.getByRole('button', { name: 'Handy', exact: true }).count(), 1, 'one width switch');
  // The first block is the logo: every line of a page is a block.
  await p.getByTestId('mail-canvas').getByRole('button', { name: /^Text, Baustein/ }).first().click();
  await p.locator('#block-text').fill(firstText);
  await pageFrame().getByText(firstText).waitFor();
  await pageFrame().getByRole('heading', { name: title }).waitFor();
  // The preview frame is as tall as the page, not a fixed window with empty space below.
  const frameHeight = await p.locator('iframe[title="Vorschau der Seite"]').last().evaluate((f) => f.offsetHeight);
  assert.ok(frameHeight >= 300 && frameHeight < 1000, `preview frame ${frameHeight} px high`);
  if (image) await shoot(p, image, { show: p.locator('h1') });
  await publish.click();
  await p.getByText(/Leser sehen Ihren eigenen Text/).waitFor();
  assert.equal(await p.getByLabel('Titel der Seite', { exact: true }).inputValue(), title);
  // Right after the first publish there is no earlier version yet, and the box says why without "Noch keine".
  await p.getByRole('button', { name: 'Frühere Fassungen' }).click();
  const history = p.getByTestId('version-history');
  if (!(await history.getByRole('listitem').count())) assert.doesNotMatch(await history.innerText(), /Noch keine/);
  await p.keyboard.press('Escape');
  await history.waitFor({ state: 'detached' });
}

await changePage('Bitte bestätigen', `Fast da ${run}`, 'Schauen Sie bitte in Ihr Postfach, ein Klick fehlt noch.', 'page-editor');
await shoot(p, 'page-published');
// DoD 1: "Anmeldung bestätigt" changed in the editor, preview, publish; the next signup shows the new page.
await changePage('Anmeldung bestätigt', `Willkommen an Bord ${run}`, 'Schön, dass Sie dabei sind. Die nächste Ausgabe kommt bald.', 'page-confirmed-editor');

const email = `signup-reader-${run}@example.test`;
await reader.goto(`${BASE}/subscribe`);
await reader.fill('#email', email);
await reader.click('#einwilligung');
await reader.click('button[type=submit]');
await h1(reader, `Fast da ${run}`);
await reader.getByTestId('page-content').getByText('Schauen Sie bitte in Ihr Postfach, ein Klick fehlt noch.').waitFor();
await shoot(reader, 'reader-pending');
const readerMail = await mail(email, subject);
assert.match(readerMail, /ein Klick fehlt noch für den Newsletter von/);
await shootMail(email, subject, 'reader-mail');
await reader.goto(link(readerMail, '/confirm'));
await h1(reader, 'Anmeldung bestätigen');
await reader.click('button[type=submit]');
await h1(reader, `Willkommen an Bord ${run}`);
await reader.getByTestId('page-content').getByText('Schön, dass Sie dabei sind. Die nächste Ausgabe kommt bald.').waitFor();
await shoot(reader, 'reader-confirmed');

// ---------------------------------------------------------------- system mail "Neuer Abmelde-Link": lock, test, publish
await open('Neuer Abmelde-Link');
await h1(p, 'Neuer Abmelde-Link');
assert.match(await textField.inputValue(), /\[Abmeldelink\]/);
await writeOwnText();
// One's own text is typed with the codes.
const systemText = await textField.inputValue();
assert.match(systemText, /\{\{unsubscribe_link\}\}/);
await textField.fill(systemText.replaceAll('{{unsubscribe_link}}', ''));
await p.getByText(/Der Abmeldelink fehlt/).waitFor();
await p.getByText(/kann sich niemand abmelden/).waitFor();
assert.doesNotMatch(await p.getByText(/kann sich niemand abmelden/).innerText(), /\{\{/, 'lock notice shows a code');
await p.locator('#text-version-hinweis').getByText(/Ihr eigener Text/).waitFor();
assert.equal(await sendTest.isDisabled(), true, 'test mail possible without the unsubscribe link');
assert.equal(await publish.isDisabled(), true, 'publish possible without the unsubscribe link');
await shoot(p, 'system-lock');
const systemSubject = `Ihr Abmelde-Link ${run}`;
await textField.fill(systemText);
await shoot(p, 'system-text', { show: p.locator('#text-version-hinweis') });
await subjectField.fill(systemSubject);
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
assert.match(await mail('chef@example.test', `[Test] ${systemSubject}`), /test-mail/);
await publish.click();
await p.getByText(/Neue Anfragen bekommen Ihren eigenen Text/).waitFor();

// ---------------------------------------------------------------- system mail "Schon angemeldet": for a known address entering a form
await open('Schon angemeldet');
await h1(p, 'Schon angemeldet');
assert.match(await textField.inputValue(), /Sie sind bereits angemeldet/);
await p.getByText(/Geht raus, wenn sich jemand erneut einträgt.*je Adresse in 24 Stunden/).waitFor();
const knownSubject = `Schon dabei ${run}`;
await subjectField.fill(knownSubject);
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
assert.match(await mail('chef@example.test', `[Test] ${knownSubject}`), /Sie sind bereits angemeldet/);
await nav(p, 'Mails an Leser');

await changePage('Abgemeldet', `Schade ${run}`, 'Sie bekommen keine Mails mehr von uns.');
await reader.goto(`${BASE}/unsubscribe`);
await reader.fill('#email', email);
await reader.getByRole('button', { name: 'Abmelde-Link senden' }).click();
await reader.getByText(/Abmelde-Link geschickt/).waitFor();
const systemMail = await mail(email, systemSubject);
await shootMail(email, systemSubject, 'system-mail');
await reader.goto(link(systemMail, '/unsubscribe'));
await h1(reader, 'Vom Newsletter abmelden');
await reader.click('button[type=submit]');
await h1(reader, `Schade ${run}`);
await reader.getByTestId('page-content').getByText('Sie bekommen keine Mails mehr von uns.').waitFor();
await shoot(reader, 'reader-unsubscribed');

// ---------------------------------------------------------------- page "Link abgelaufen"
await changePage('Link abgelaufen', `Link verbraucht ${run}`, 'Dieser Link gilt nicht mehr. Melden Sie sich einfach neu an.');
await reader.goto(`${BASE}/confirm?token=gibtsnicht`);
await h1(reader, `Link verbraucht ${run}`);
await reader.getByTestId('page-content').getByRole('link', { name: 'Zur Anmeldung' }).waitFor();
assert.equal(new URL(await reader.getByTestId('page-content').getByRole('link', { name: 'Zur Anmeldung' }).getAttribute('href'), BASE).pathname.endsWith('/subscribe'), true);
await shoot(reader, 'reader-expired');
// Reader pages list the legal links in the same order as the mails.
assert.deepEqual(await reader.getByRole('link', { name: /^(Impressum|Datenschutz)$/ }).allInnerTexts(), ['Impressum', 'Datenschutz']);

await nav(p, 'Mails an Leser');
await row('Bestätigungs-Mail').getByText('Eigener Text').waitFor();
await row('Bestätigungs-Mail').getByText(subject).waitFor();
await row('Anmeldung bestätigt').getByText('Eigener Text').waitFor();

// ---------------------------------------------------------------- mails to the team (card 7B2A7130)
/** Opens such a mail, changes its heading and one more block, sends the test mail and publishes. */
async function changeTeamMail(name, { heading, blockName, change, closing, subject: own, image }) {
  await open(name);
  await h1(p, name);
  const canvas = p.getByTestId('mail-canvas');
  const part = (label) => canvas.getByRole('button', { name: new RegExp(`^${label}, Baustein`) });
  await shoot(p, `${image}-default`, { show: p.locator('h1').first() });
  await subjectField.fill(own);
  await part('Überschrift').click();
  await p.locator('#block-heading').fill(heading);
  await part(blockName).first().click();
  await change();
  await part('Kleine Zeile').last().click();
  await p.locator('#block-small').fill(closing);
  await canvas.getByText(closing).waitFor();
  // A logo at the top, as in the mails to readers.
  await part('Kleine Zeile').first().click();
  await shoot(p, `${image}-editor`, { sizes: EVERY });
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
  assert.doesNotMatch(await p.locator('main').innerText(), /(^|[^-])\bLeser (bekommen|sehen)\b/, `${name}: speaks of readers`);
  await publish.click();
  await p.getByText(/bekommen Ihren eigenen Text/).waitFor();
}
{
  const invitation = `Willkommen im Team ${run}`;
  await changeTeamMail('Einladung', {
    heading: 'Schön, dass Sie dabei sind', blockName: 'Knopf', closing: 'Praxis am Markt, Telefon 030 000000', subject: invitation, image: 'team-invitation',
    change: () => p.getByLabel('Beschriftung', { exact: true }).fill('Jetzt Zugang einrichten'),
  });
  const { post } = await verwaltungsApi(p.context(), BASE);
  const invited = `team-${run}@example.test`;
  await post('users', { email: invited, name: 'Mia Muster', roles: ['Adresspflege'] });
  const words = await mail(invited, invitation);
  for (const part of ['Schön, dass Sie dabei sind', 'Jetzt Zugang einrichten', 'Telefon 030 000000']) assert.ok(words.includes(part), `the invitation lacks „${part}“: ${words}`);
  assert.doesNotMatch(words, /Ihr Zugang ist angelegt|\{\{/);
  await shootMail(invited, invitation, 'team-invitation-mail', { sizes: EVERY });

  await changeTeamMail('Versandbericht', {
    heading: 'Alles verschickt', blockName: 'Zahlen des Versands', closing: 'Automatisch verschickt, bitte nicht antworten.', subject: `Raus ist: {{campaign}} ${run}`, image: 'team-report',
    change: () => p.getByLabel('Text vor der Zahl der gesendeten Mails').fill('Zugestellt'),
  });
  const report = await mail('chef@example.test', `[Test] Raus ist: Neues im Januar ${run}`);
  for (const part of ['Alles verschickt', 'Zugestellt: 118 von 120', 'Nicht erreichbare Adressen', 'bitte nicht antworten']) assert.ok(report.includes(part), `the report lacks „${part}“: ${report}`);
  await shootMail('chef@example.test', `[Test] Raus ist: Neues im Januar ${run}`, 'team-report-mail', { sizes: EVERY });
  await nav(p, 'Mails an Leser');
}

// ---------------------------------------------------------------- back to default (a mail and a page)
await open('Bestätigungs-Mail');
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByText(/bleiben unter „Frühere Fassungen“/).waitFor();
await shoot(p, 'reset-ask');
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/Neue Anmeldungen bekommen den Standardtext/).waitFor();
assert.equal(await subjectField.inputValue(), 'Bitte bestätigen Sie Ihre Newsletter-Anmeldung');
await open('Link abgelaufen');
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await p.getByText(/Leser sehen den Standardtext/).waitFor();
await reader.goto(`${BASE}/confirm?token=gibtsnicht`);
await h1(reader, 'Dieser Link ist nicht mehr gültig');

// ---------------------------------------------------------------- earlier versions
await open('Bestätigungs-Mail');
await p.getByRole('button', { name: 'Frühere Fassungen' }).click();
const versions = p.getByTestId('version-history');
// Two entries carry this subject since the parts were published; the older one is meant.
const version = versions.getByRole('button', { name: /^Fassung / }).filter({ hasText: subject }).last();
await version.getByText(/ein Klick fehlt noch für den Newsletter von/).waitFor();
assert.match(await version.innerText(), /Übernommen .* von .*, ersetzt /);
await version.click();
const thisVersion = versions.getByRole('region', { name: 'Diese Fassung' });
await thisVersion.getByText('Betreff', { exact: true }).waitFor();
// The text version of an earlier version is its own text, not one rebuilt from the blocks.
await thisVersion.getByRole('button', { name: 'Text', exact: true }).click();
await thisVersion.locator('.preview-text').filter({ hasText: 'ein Klick fehlt noch für den Newsletter von' }).waitFor({ timeout: 10000 });
await thisVersion.getByRole('button', { name: 'HTML', exact: true }).click();
await shoot(p, 'versions');
await versions.getByRole('button', { name: 'Vergleich', exact: true }).click();
await versions.getByTestId('version-diff').locator('ins').first().waitFor();
await versions.getByRole('button', { name: 'Wiederherstellen …' }).click();
await versions.getByText(/kommt als Änderung in den Editor/).waitFor();
await shoot(p, 'restore-ask');
await versions.getByRole('button', { name: 'Wiederherstellen', exact: true }).click();
await versions.waitFor({ state: 'detached' });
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
await p.getByTestId('save-state').filter({ hasText: /^Nicht gespeichert/ }).waitFor({ state: 'attached' });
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
// Converting blocks to HTML names both ways a pasted mail can be changed afterwards.
const editor = p.getByTestId('mail-editor');
await editor.getByRole('button', { name: 'HTML', exact: true }).click();
await editor.getByRole('button', { name: 'HTML bearbeiten …' }).click();
assert.match(await dialog(p).innerText(), /Text ändern.*oder im HTML/);
await dialog(p).getByRole('button', { name: 'Abbrechen' }).click();
await dialog(p).waitFor({ state: 'hidden' });

// -------------------------------------------------------- pasted HTML: "Text ändern" right in the mail (card 106CCA0B)
const readerKey = new URL(p.url()).pathname.split('/').pop();
const PASTED = '<!DOCTYPE html><html><body style="margin:0;background:#f4f1ea"><table role="presentation" width="600" style="margin:0 auto;background:#ffffff"><tr><td colspan="2" style="padding:32px;font-family:Georgia,serif;color:#1f2937"><h1 style="margin:0 0 16px;color:#0054a3">Nur noch ein Klick</h1><p style="line-height:1.6">Schön, dass Sie Neues aus der Beispielpraxis lesen möchten.</p><p><a href="{{confirm_link}}" style="display:inline-block;padding:10px 18px;background:#0054a3;color:#ffffff;text-decoration:none;border-radius:4px">Anmeldung bestätigen</a></p></td></tr><tr><td width="300" style="padding:0 16px 32px 32px;vertical-align:top"><strong>Sprechzeiten</strong><br><a href="https://praxis.example.test/sprechzeiten">Alle Zeiten ansehen</a></td><td width="300" style="padding:0 32px 32px 16px;vertical-align:top"><strong>Kontakt</strong><br>empfang@example.test</td></tr></table></body></html>';
const pastedSubject = IMAGES ? 'Bitte bestätigen' : `Bitte bestätigen ${run}`;
const before = 'Schön, dass Sie Neues aus der Beispielpraxis lesen möchten.';
const after = 'Schön, dass Sie jeden Monat Neues aus der Beispielpraxis lesen möchten.';
await adminPost(`signup-mails/${readerKey}`, { subject: pastedSubject, text: `${before}\n\n{{confirm_link}}`, html: PASTED, blocks: null, text_manual: true, revision: null });
// Every size opens the page fresh, as a person on that device does (card 106CCA0B).
const textEditUrl = (url) => url.pathname.endsWith('/api/campaigns/text-edit');
for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE], ['tablet', TABLET]]) {
  const page = await newPage(size);
  await page.context().addCookies(await p.context().cookies());
  const sizes = [[device, size]];
  const box = page.getByRole('region', { name: 'Text ändern' });
  let release;
  const held = new Promise((r) => (release = r));
  await page.route(textEditUrl, async (route) => {
    await held;
    await route.fulfill({ status: 500, json: {} });
  });
  await page.goto(p.url());
  await box.getByText('Mail wird geöffnet …').first().waitFor({ state: 'attached' });
  await shoot(page, 'text-edit-loading', { sizes, show: box, mark: box });
  release();
  const retry = box.getByRole('button', { name: 'Erneut versuchen' });
  await retry.waitFor();
  await shoot(page, 'text-edit-open-error', { sizes, show: retry, mark: box });
  await page.unroute(textEditUrl);
  await retry.click();
  const frame = page.locator('iframe[title="Mail zum Ändern"]');
  const typing = page.frameLocator('iframe[title="Mail zum Ändern"]');
  await typing.getByText('Alle Zeiten ansehen').waitFor();
  await page.waitForTimeout(500);
  if (device === 'handy') {
    const pressed = await page.getByTestId('mail-editor').getByRole('button', { name: 'Handy' }).getAttribute('aria-pressed');
    assert.equal(pressed, 'true', 'a phone does not start at phone width');
  }
  const cut = await frame.evaluate((f) => ({
    box: f.parentElement.scrollWidth - f.parentElement.clientWidth,
    mail: f.contentDocument.documentElement.scrollWidth - f.clientWidth,
  }));
  assert.ok(cut.box <= 0 && cut.mail <= 0, `${device}: the mail is cut off on the right: ${JSON.stringify(cut)}`);
  // Typing is applied after a short pause; the page settles once that answer is in.
  const applied = page.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/api/campaigns/text-edit/apply'));
  await typing.locator('[data-edit-text]').filter({ hasText: 'lesen möchten' }).fill(after);
  const changes = page.getByTestId('text-edit-changes');
  await changes.filter({ hasText: 'jeden Monat' }).waitFor();
  assert.equal((await applied).status(), 200);
  await page.waitForTimeout(500);
  await shoot(page, 'text-edit-html', { sizes, show: changes, mark: box });
  // A real tap where the link stands on screen: on a phone the mail is scaled down, which `locator.click` cannot aim at.
  await frame.evaluate((f) => f.scrollIntoView({ block: 'center' }));
  const at = await frame.evaluate((f) => {
    const link = [...f.contentDocument.querySelectorAll('a[data-edit-link]')].find((a) => a.textContent.includes('Alle Zeiten'));
    const [box, spot] = [f.getBoundingClientRect(), link.getBoundingClientRect()];
    const zoom = box.width / f.offsetWidth; // scaled down when the mail is wider than its column
    return { x: box.left + (spot.left + spot.width / 2) * zoom, y: box.top + (spot.top + spot.height / 2) * zoom };
  });
  await page.mouse.click(at.x, at.y);
  const address = box.getByLabel(/^Link-Adresse von/);
  await address.fill('sprechzeiten');
  const refusal = box.getByRole('alert').filter({ hasText: 'keine Link-Adresse' });
  await refusal.waitFor();
  await shoot(page, 'text-edit-link-refused', { sizes, show: refusal, mark: box });
  await page.context().close();
}

await p.reload();
const editTab = editor.getByRole('button', { name: 'Text ändern', exact: true });
await editTab.waitFor({ timeout: 10000 });
assert.equal(await editTab.getAttribute('aria-pressed'), 'true', 'a pasted reader mail does not open in "Text ändern"');
const typing = p.frameLocator('iframe[title="Mail zum Ändern"]');
await typing.locator('[data-edit-text]').filter({ hasText: 'lesen möchten' }).fill(after);
const changes = p.getByTestId('text-edit-changes');
await changes.filter({ hasText: 'jeden Monat' }).waitFor();
// The preview beside the editor follows what is typed, before anything is saved.
await preview.frameLocator('iframe[title="Vorschau der Mail (HTML)"]').getByText(after).waitFor({ timeout: 10000 });
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
await typing.locator('[data-edit-text]').filter({ hasText: 'jeden Monat' }).waitFor();
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
const [pastedId] = await knownMessages('chef@example.test', `[Test] ${pastedSubject}`);
const pastedMail = await (await fetch(`${API}/api/v1/message/${pastedId}`)).json();
assert.ok(pastedMail.HTML.includes(`<p style="line-height:1.6">${after}</p>`), `typed text missing in the test mail: ${pastedMail.HTML}`);
assert.ok(pastedMail.HTML.includes('<h1 style="margin:0 0 16px;color:#0054a3">Nur noch ein Klick</h1>'), 'the rest of the HTML changed');
assert.ok(pastedMail.Text.includes('jeden Monat'), `text version did not follow: ${pastedMail.Text}`);
await shootMail('chef@example.test', `[Test] ${pastedSubject}`, 'text-edit-mail');
await publish.click();
await p.getByText(/Neue Anmeldungen bekommen Ihren eigenen Text/).waitFor();
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await p.getByText(/Neue Anmeldungen bekommen den Standardtext/).waitFor();

// ---------------------------------------------------------------- welcome switch
await open('Willkommens-Mail');
await h1(p, 'Willkommens-Mail');
const welcomeSubject = IMAGES ? 'Schön, dass Sie dabei sind' : `Schön, dass Sie dabei sind ${run}`;
await subjectField.fill(welcomeSubject);
await sendTest.click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
await shootMail('chef@example.test', `[Test] ${welcomeSubject}`, 'test-mail-welcome');
await previewIsTheMail(welcomeSubject, 'preview-welcome');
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
await category('Anmeldung');
const confirmSwitch = p.getByRole('switch', { name: 'Bestätigungs-Mail' });
await confirmSwitch.click();
await p.getByRole('button', { name: 'Speichern', exact: true }).first().click();
await p.getByText('Gespeichert.').waitFor();
await nav(p, 'Mails an Leser');
await row('Willkommens-Mail').getByText('geht gerade nicht raus').waitFor();
assert.equal(await p.getByText('geht gerade nicht raus').count(), 2, 'both mails marked in the list');
await statusPictures(p, 'mails-an-leser', 'Die Liste markiert rot, welche Mails gerade nicht rausgehen.', row('Willkommens-Mail'));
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

// ---------------------------------------------------------------- signup page: same editor, the form as a fixed block
const INTRO = 'Einmal im Monat schreiben wir Ihnen, was in der Beispielpraxis neu ist: Sprechzeiten, neue Angebote und Hinweise zur Vorsorge.\n\n'
  + 'Ihre E-Mail-Adresse nutzen wir nur für diesen Newsletter.';
const BELOW = 'Fragen dazu beantwortet Ihnen gern unser Empfang.';
const TITLE = IMAGES ? 'Neues aus der Praxis' : `Neues aus der Praxis ${run}`;
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
await category('Anmeldung');
assert.equal(await p.getByLabel('Einleitung').count(), 0, 'the old text fields are still in the settings');
const editLink = p.getByRole('link', { name: 'Anmeldeseite bearbeiten' });
await editLink.waitFor();
await shoot(p, 'settings-signup-page', { show: editLink, mark: editLink });
await editLink.click();
await h1(p, 'Seite „Anmeldeseite“');
await p.getByText('Hier tragen sich Leser für den Newsletter ein.').waitFor();
const blocks = p.getByTestId('mail-block');
const formBlock = blocks.filter({ hasText: 'E-Mail-Adresse' }).filter({ hasText: 'Die Abmeldung ist jederzeit' });
await p.getByTestId('mail-canvas').getByLabel('Titel der Seite', { exact: true }).fill(TITLE);
await p.getByTestId('mail-canvas').getByRole('button', { name: /^Text, Baustein/ }).first().click();
await p.locator('#block-text').fill(INTRO);
await formBlock.click();
// The form can be moved, but not copied or deleted.
assert.equal(await formBlock.getByRole('button', { name: 'Löschen' }).count(), 0, 'the form block can be deleted');
assert.equal(await formBlock.getByRole('button', { name: 'Kopieren' }).count(), 0, 'the form block can be copied');
assert.equal(await formBlock.getByRole('button', { name: 'Nach oben' }).isEnabled(), true, 'the form block cannot be moved');
await p.locator('#block-form-button').fill('Jetzt anmelden');
// A block below the form.
await p.getByTestId('block-palette').getByRole('button', { name: /^Text/ }).click();
await p.locator('#block-text').fill(BELOW);
await pageFrame().getByText(BELOW).waitFor();
await pageFrame().getByRole('button', { name: 'Jetzt anmelden' }).waitFor();
assert.equal(await editor.getByRole('button', { name: 'HTML', exact: true }).count(), 0, 'a page offers HTML');
// A highlighted box: what the editor shows is what readers get.
const NOTE = 'Bitte sehen Sie nach der Anmeldung auch in Ihren Spam-Ordner.';
await p.getByTestId('block-palette').getByRole('button', { name: /^Hinweis-Kasten/ }).click();
await p.locator('#block-text').fill(NOTE);
await pageFrame().getByText(NOTE).waitFor();
// An empty required field of the form: a correct sentence, at the field that is missing.
await formBlock.click();
for (const [id, message, shot] of [
  ['#block-form-consent', 'Bitte den Einwilligungstext eintragen.', 'signup-error-consent'],
  ['#block-form-button', 'Bitte die Knopfbeschriftung eintragen.', 'signup-error-button'],
]) {
  const field = p.locator(id);
  const before = await field.inputValue();
  await field.fill('');
  await p.locator(`${id}-fehler`).filter({ hasText: message }).waitFor();
  assert.equal(await field.getAttribute('aria-invalid'), 'true', `${id} is not marked`);
  assert.equal(await p.locator('[id^="block-form-"][aria-invalid="true"]').count(), 1, 'more than the missing field is marked');
  await shoot(p, shot, { show: p.locator(`${id}-fehler`) });
  await field.fill(before);
  await p.locator(`${id}-fehler`).waitFor({ state: 'detached' });
}
await shoot(p, 'signup-editor', { show: formBlock });
await publish.click();
await p.getByText(/Leser sehen Ihren eigenen Text/).waitFor();
await shoot(p, 'signup-published');

const signup = await newPage();
await signup.goto(`${BASE}/subscribe`);
await h1(signup, TITLE);
assert.equal(await signup.getByTestId('signup-above').innerText(), INTRO, 'text above the form');
assert.ok((await signup.getByTestId('signup-below').innerText()).startsWith(BELOW), 'text below the form');
const box = await signup.locator('.page-note').filter({ hasText: NOTE }).evaluate((e) => {
  const s = getComputedStyle(e);
  return { border: s.borderLeftWidth, background: s.backgroundColor };
});
assert.equal(box.border, '4px', 'the highlighted box has no coloured edge for readers');
assert.notEqual(box.background, 'rgba(0, 0, 0, 0)', 'the highlighted box has no surface for readers');
assert.match(await signup.getByTestId('consent').innerText(), /Die Abmeldung ist jederzeit/);
await shoot(signup, 'signup-page');
const later = `signup-page-${run}@example.test`;
await signup.fill('#email', later);
await signup.click('#einwilligung');
await signup.getByRole('button', { name: 'Jetzt anmelden' }).click();
await h1(signup, `Fast da ${run}`);
// Whatever the confirmation mail is called by now: it carries the link.
link(await mail(later, ''), '/confirm');

// ------------------------------------------- pages: "Text ändern" right in the page, the same tab as for mails (card 106CCA0B)
const NEW_TITLE = IMAGES ? 'Neues aus der Beispielpraxis' : `Neues aus der Beispielpraxis ${run}`;
const NEW_BELOW = 'Fragen dazu beantwortet Ihnen gern unser Team am Empfang.';
const NEW_BUTTON = 'Kostenlos anmelden';
await h1(p, 'Seite „Anmeldeseite“');
const signupEditorUrl = p.url();
const openedUrl = (url) => url.pathname.endsWith('/api/campaigns/text-edit');
for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE], ['tablet', TABLET]]) {
  const page = await newPage(size);
  await page.context().addCookies(await p.context().cookies());
  const sizes = [[device, size]];
  const box = page.getByRole('region', { name: 'Text ändern' });
  const tab = page.getByTestId('mail-editor').getByRole('button', { name: 'Text ändern', exact: true });
  let release;
  const held = new Promise((r) => (release = r));
  await page.route(openedUrl, async (route) => {
    await held;
    await route.fulfill({ status: 500, json: {} });
  });
  await page.goto(signupEditorUrl);
  await tab.waitFor({ timeout: 10000 });
  await tab.click();
  await box.getByText('Seite wird geöffnet …').first().waitFor({ state: 'attached' });
  await shoot(page, 'page-text-edit-loading', { sizes, show: box, mark: box });
  release();
  const retry = box.getByRole('button', { name: 'Erneut versuchen' });
  await retry.waitFor();
  await shoot(page, 'page-text-edit-open-error', { sizes, show: retry, mark: box });
  await page.unroute(openedUrl);
  await retry.click();
  const frame = page.locator('iframe[title="Seite zum Ändern"]');
  const typing = page.frameLocator('iframe[title="Seite zum Ändern"]');
  await typing.getByText(BELOW).waitFor();
  await page.waitForTimeout(500);
  const cut = await frame.evaluate((f) => ({
    box: f.parentElement.scrollWidth - f.parentElement.clientWidth,
    page: f.contentDocument.documentElement.scrollWidth - f.clientWidth,
  }));
  assert.ok(cut.box <= 0 && cut.page <= 0, `${device}: the page is cut off on the right: ${JSON.stringify(cut)}`);
  // Title and content are one white card: no grey band between them.
  const gap = await frame.evaluate((f) => {
    const head = f.closest('section').querySelector('[data-testid="text-edit-head"]');
    return f.getBoundingClientRect().top - head.getBoundingClientRect().bottom;
  });
  assert.ok(Math.abs(gap) <= 1, `${device}: ${gap} px between the title and the content`);
  // The fixed parts of the form (box to tick, sentence about unsubscribing) cannot be typed into.
  assert.equal(await typing.locator('[data-edit-text]').filter({ hasText: /Abmeldung ist jederzeit|☐/ }).count(), 0, 'a fixed part of the form is editable');
  // The frame's footer names an e-mail address; the page itself is never called a mail.
  assert.doesNotMatch(await box.innerText(), /(?<!E-)\bMail\b|HTML/, 'a page is called a mail');
  // The title stands on the page here too.
  const title = box.getByLabel('Titel der Seite', { exact: true });
  assert.equal(await title.inputValue(), TITLE);
  await title.fill(NEW_TITLE);
  const type = async (from, to) => {
    const applied = page.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/api/campaigns/text-edit/apply'));
    await typing.locator('[data-edit-text]').filter({ hasText: from }).fill(to);
    return applied;
  };
  const changes = page.getByTestId('text-edit-changes');
  // The title is a change like the others: listed, and it can be taken back.
  await changes.filter({ hasText: 'Geändert: Titel' }).waitFor();
  await changes.getByRole('button', { name: 'Zurücknehmen' }).click();
  await changes.waitFor({ state: 'detached' });
  assert.equal(await title.inputValue(), TITLE);
  await title.fill(NEW_TITLE);
  // A required place of the form emptied is refused, without sending the person to a way that does not exist.
  const button = typing.locator('[data-edit-text]').filter({ hasText: 'Jetzt anmelden' });
  const index = await button.getAttribute('data-edit-text');
  assert.equal((await type('Jetzt anmelden', '')).status(), 422);
  const refusal = box.getByRole('alert').filter({ hasText: 'darf nicht leer bleiben' });
  await refusal.waitFor();
  assert.doesNotMatch(await refusal.innerText(), /Gestalten/, 'the message names a way that does not exist');
  await shoot(page, 'page-text-edit-refused', { sizes, show: refusal, mark: box });
  // The emptied place stays there to tap, and can be filled again.
  const empty = typing.locator(`[data-edit-text="${index}"]`);
  const spot = await empty.boundingBox();
  assert.ok(spot && spot.width >= 20 && spot.height >= 10, `${device}: nothing left to tap: ${JSON.stringify(spot)}`);
  // A white field of its own: the dashed line must not depend on the colour behind it (the blue button).
  assert.equal(await empty.evaluate((el) => getComputedStyle(el).backgroundColor), 'rgb(255, 255, 255)', `${device}: the empty spot is hard to see`);
  await title.focus();
  // With the mouse, not `locator.click`: Playwright's click checks run script in the frame, which forbids it.
  // To the middle of the window, then click only once the typed page is what lies under the pointer: in CI the spot
  // near the lower edge belonged to the section below the editor.
  let at;
  let under;
  for (let n = 0; n < 30 && under !== 'IFRAME'; n++) {
    await empty.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    // Every other try the frame's edge instead: the sticky message above "Übernehmen" lies over the lower part.
    if (n % 2) await frame.evaluate((f) => f.scrollIntoView({ block: 'nearest' }));
    await page.waitForTimeout(150);
    at = await empty.boundingBox();
    under = await page.evaluate(({ x, y }) => document.elementFromPoint(x, y)?.tagName, { x: at.x + at.width / 2, y: at.y + at.height / 2 });
  }
  assert.equal(under, 'IFRAME', `${device}: the emptied place is covered: ${JSON.stringify({ at, frame: await frame.boundingBox() })}`);
  await page.mouse.click(at.x + at.width / 2, at.y + at.height / 2);
  const applied = page.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/api/campaigns/text-edit/apply') && r.status() === 200);
  await page.keyboard.type(NEW_BUTTON);
  await applied;
  await refusal.waitFor({ state: 'detached' });
  // The text below the form: the right place changes.
  assert.equal((await type('unser Empfang', NEW_BELOW)).status(), 200);
  await changes.filter({ hasText: 'Geändert: Titel, 2 Texte' }).waitFor();
  assert.equal(await box.getByText(/Textfassung/).count(), 0, 'a page has no text version');
  await page.waitForTimeout(500);
  // Tall enough that the typed page and the list of changes are in one image.
  const height = await box.evaluate((el) => Math.ceil(el.getBoundingClientRect().height) + 260);
  await shoot(page, 'page-text-edit', { sizes, show: box, mark: box, height: Math.max(size.height, height) });
  if (IMAGES) {
    const [top, bottom] = [await title.boundingBox(), await changes.boundingBox()];
    await page.setViewportSize({ width: size.width, height: Math.max(size.height, height) });
    await box.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    for (const part of [title, changes]) await assert.doesNotReject(part.evaluate((el) => {
      const r = el.getBoundingClientRect();
      if (r.top < 0 || r.bottom > window.innerHeight) throw new Error(`outside the image: ${r.top} to ${r.bottom} of ${window.innerHeight}`);
    }), `${device}: ${JSON.stringify([top, bottom])}`);
  }
  await page.context().close();
}
await p.reload();
const pageTab = editor.getByRole('button', { name: 'Text ändern', exact: true });
await pageTab.click();
const pageTyping = p.frameLocator('iframe[title="Seite zum Ändern"]');
await p.getByRole('region', { name: 'Text ändern' }).getByLabel('Titel der Seite', { exact: true }).fill(NEW_TITLE);
await pageTyping.locator('[data-edit-text]').filter({ hasText: 'Jetzt anmelden' }).fill(NEW_BUTTON);
await pageTyping.locator('[data-edit-text]').filter({ hasText: 'unser Empfang' }).fill(NEW_BELOW);
// The preview beside the editor follows what is typed.
await pageFrame().getByText(NEW_BELOW).waitFor({ timeout: 10000 });
await pageFrame().getByRole('button', { name: NEW_BUTTON }).waitFor();
// The notice "Leser sehen Ihren eigenen Text" already stands from the publish before: wait for this answer.
const published = p.waitForResponse((r) => new URL(r.url()).pathname.endsWith('/publish') && r.status() === 200);
await publish.click();
await published;
const changedSignup = await newPage();
await changedSignup.goto(`${BASE}/subscribe`);
await h1(changedSignup, NEW_TITLE);
assert.ok((await changedSignup.getByTestId('signup-below').innerText()).startsWith(NEW_BELOW), 'the typed text below the form');
assert.equal(await changedSignup.getByTestId('signup-above').innerText(), INTRO, 'the text above the form changed');
await changedSignup.getByRole('button', { name: NEW_BUTTON }).waitFor();
assert.match(await changedSignup.getByTestId('consent').innerText(), /Die Abmeldung ist jederzeit/);
await shoot(changedSignup, 'page-text-edit-published');
await changedSignup.context().close();
// The address of the button on "Link abgelaufen" is filled in by the program.
await open('Link abgelaufen');
await h1(p, 'Seite „Link abgelaufen“');
for (const [device, size] of [['rechner', DESKTOP], ['handy', PHONE], ['tablet', TABLET]]) {
  const page = await newPage(size);
  await page.context().addCookies(await p.context().cookies());
  await page.goto(p.url());
  await page.getByTestId('mail-editor').getByRole('button', { name: 'Text ändern', exact: true }).click();
  const frame = page.locator('iframe[title="Seite zum Ändern"]');
  await page.frameLocator('iframe[title="Seite zum Ändern"]').getByText('Zur Anmeldung').waitFor();
  await page.waitForTimeout(500);
  await frame.evaluate((f) => f.scrollIntoView({ block: 'center' }));
  const at = await frame.evaluate((f) => {
    const link = f.contentDocument.querySelector('a[data-edit-link]');
    const [box, spot] = [f.getBoundingClientRect(), link.getBoundingClientRect()];
    const zoom = box.width / f.offsetWidth; // scaled down when the mail is wider than its column
    return { x: box.left + (spot.left + spot.width / 2) * zoom, y: box.top + (spot.top + spot.height / 2) * zoom };
  });
  await page.mouse.click(at.x, at.y);
  const box = page.getByRole('region', { name: 'Text ändern' });
  const filled = box.getByText(/setzt das Programm selbst ein/);
  await filled.waitFor();
  await shoot(page, 'page-text-edit-link', { sizes: [[device, size]], show: filled, mark: box });
  await page.context().close();
}

// Without an own sender name the page says its title once, never „Newsletter von Newsletter“.
const bare = await newPage();
await bare.route((url) => url.pathname.endsWith('/api/settings'), async (route) => {
  const response = await route.fetch();
  const json = await response.json();
  await route.fulfill({ response, json: { ...json, absender: 'Newsletter', logo: null, signup: { ...json.signup, title: 'Newsletter', whole: json.signup.whole && { ...json.signup.whole, top: { ...json.signup.whole.top, logo: null } } } } });
});
await bare.goto(`${BASE}/subscribe`);
await h1(bare, 'Newsletter');
assert.equal(await bare.getByTestId('marke').count(), 0, 'the preset sender doubles the heading');
assert.equal(await bare.title(), 'Newsletter');
assert.doesNotMatch(await bare.locator('body').innerText(), /Newsletter von Newsletter/);

// ---------------------------------------------------------------- without the right
const limited = await newPage();
await limited.context().addCookies(await p.context().cookies());
await limited.route((url) => url.pathname.endsWith('/api/session'), async (route) => {
  const response = await route.fetch();
  const session = await response.json();
  session.rechte = (session.rechte ?? []).filter((right) => right !== 'newsletter.verwalten');
  await route.fulfill({ response, json: session });
});
await limited.goto(`${BASE}/admin/`);
await h1(limited, 'Übersicht');
const limitedItems = await limited.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link').allInnerTexts();
assert.ok(!limitedItems.map((t) => t.trim()).includes('Mails an Leser'), `entry visible without right: ${limitedItems}`);
await limited.goto(`${BASE}/admin/reader-mails`);
await h1(limited, 'Nicht freigegeben');
await limited.getByText(/Für diese Seite fehlt Ihnen die Berechtigung/).waitFor();
await shoot(limited, 'no-right');

// ---------------------------------------------------------------- editor and test mail side by side
await p.setViewportSize(DESKTOP);
const editorUrl = (url) => /\/api\/signup-mails\/[^/]+$/.test(url.pathname);
let answer;
const waiting = new Promise((r) => (answer = r));
await p.route(editorUrl, async (route) => {
  if (route.request().method() !== 'GET') return route.continue();
  await waiting;
  await route.fulfill({ status: 500, json: {} });
});
await open('Bestätigungs-Mail');
await p.getByTestId('platzhalter').first().waitFor();
await shoot(p, 'editor-loading', { sizes: EVERY });
answer();
await p.getByRole('button', { name: 'Erneut versuchen' }).waitFor();
await shoot(p, 'editor-load-error', { sizes: EVERY });
await p.unroute(editorUrl);
await p.getByRole('button', { name: 'Erneut versuchen' }).click();
await part('Logo').waitFor();
await p.getByTestId('page-look').first().click();
const usual = p.getByRole('button', { name: 'Zurück zum üblichen Aussehen' }).filter({ visible: true }).first();
await shoot(p, 'look-whole-mail', { full: false, show: usual, sizes: EVERY });
await p.reload();

const sideSubject = await subjectField.inputValue();
const testTo = 'chef@example.test';
const sendSaved = async () => {
  await p.getByRole('button', { name: 'Speichern', exact: true }).click();
  await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
  const before = await knownMessages(testTo, `[Test] ${sideSubject}`);
  await sendTest.click();
  let id;
  for (let i = 0; !id; i++) {
    assert.ok(i < 100, 'no new test mail');
    await p.waitForTimeout(200);
    id = [...(await knownMessages(testTo, `[Test] ${sideSubject}`))].find((x) => !before.has(x));
  }
  return (await (await fetch(`${API}/api/v1/message/${id}`)).json()).HTML;
};
for (const [label, value, name] of [['Mittig', 'center', 'logo-centre'], ['Rechts', 'right', 'logo-right'], ['Links', 'left', 'logo-left']]) {
  await part('Logo').click();
  await p.getByRole('group', { name: 'Ausrichtung' }).first().getByRole('button', { name: label }).click();
  await p.waitForFunction((v) => document.querySelector('[data-testid="mail-canvas"] .nl-logo')?.style.textAlign === v, value);
  await shoot(p, name, { prepare: atTop(part('Logo')), mark: part('Logo'), sizes: EVERY });
  const html = await sendSaved();
  const cell = { center: /<td align="center" style="padding:0;/, right: /<td (class="nl-logo-right" )?align="right" style="padding:0 \d+px 0 0;/, left: /<td style="padding:0 0 0 \d+px;/ }[value];
  assert.match(html.slice(0, html.indexOf('class="nl-text"')), cell, `${label} is not what the test mail shows`);
  await shootMail(testTo, `[Test] ${sideSubject}`, `${name}-mail`);
}
await part('Hilfe zum Knopf').click();
await canvas.getByRole('toolbar', { name: 'Hilfe zum Knopf bearbeiten' }).getByRole('button', { name: 'Nach oben' }).click();
const place = async (name) => Number((await part(name).getAttribute('aria-label')).match(/Baustein (\d+) von/)[1]);
for (let i = 0; (await place('Hilfe zum Knopf')) > (await place('Knopf')); i++) {
  assert.ok(i < 50, `the help line did not move above the button: ${await canvas.locator('[data-testid="mail-block"]').evaluateAll((all) => all.map((e) => e.getAttribute('aria-label')))}`);
  await p.waitForTimeout(100);
}
await shoot(p, 'line-above', { prepare: atTop(part('Hilfe zum Knopf')), mark: part('Hilfe zum Knopf'), sizes: EVERY });
assert.match(await sendSaved(), /Falls der Knopf/, 'the help line above the button is missing in the test mail');
await shootMail(testTo, `[Test] ${sideSubject}`, 'line-above-mail');
await part('Knopf').click();
await canvas.getByRole('toolbar', { name: 'Knopf bearbeiten' }).getByRole('button', { name: 'Löschen' }).click();
await canvas.getByText(/erscheint nur, wenn die Mail einen Knopf hat/).waitFor();
await part('Hilfe zum Knopf').click();
await shoot(p, 'line-without-button', { prepare: atTop(part('Hilfe zum Knopf')), mark: part('Hilfe zum Knopf'), sizes: EVERY });
await p.getByRole('button', { name: 'Rückgängig', exact: true }).click();
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();

// Where the logo stands on "Gestalten" is where it stands in the mail that goes out, for a square and a wide one,
// whatever is set, also after saving and loading again (card EC0B2887).
{
  // A change of settings asks for a sign-in that is only minutes old; a run with pictures takes longer than that.
  await p.context().clearCookies();
  await p.goto(`${BASE}/admin`);
  await p.getByRole('button', { name: 'Mit Passkey anmelden' }).click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor({ state: 'attached' });
  const { post: adminPost, get: adminGet } = await verwaltungsApi(p.context(), BASE);
  const picture = async (width, height, name) => {
    const page = await newPage();
    await page.setViewportSize({ width, height });
    const colour = name.endsWith('dark') ? '#7fb2e5' : '#0054a3';
    await page.setContent(`<body style="margin:0;background:${colour};height:${height}px;display:flex;align-items:center;justify-content:center;font:bold 18px system-ui;color:#fff">Logo</body>`);
    const data = (await page.screenshot()).toString('base64');
    await page.context().close();
    const saved = await adminPost('media', { filename: `${name}.png`, data, alt_text: `Logo ${name}` });
    return saved.medium?.id ?? saved.id;
  };
  const square = await picture(72, 72, 'logo-square');
  const squareDark = await picture(72, 72, 'logo-square-dark');
  const wide = await picture(320, 128, 'logo-wide');
  const key = confirmKey;
  const measure = (card, image) =>
    Promise.all([card.boundingBox(), image.boundingBox()]).then(([c, i]) => ({
      left: Math.round(i.x - c.x), top: Math.round(i.y - c.y), width: Math.round(i.width), height: Math.round(i.height),
    }));
  // The preview allows pictures over https only; this run serves plain http.
  const mailPage = await (await browser.newContext({ bypassCSP: true })).newPage();
  await mailPage.context().addCookies(await p.context().cookies());
  const own = { [square]: wide, [wide]: square };
  for (const [logo, dark] of [[square, squareDark], [wide, null]]) {
    await adminPost('settings', { logo_media_id: String(logo), logo_dark_media_id: dark ? String(dark) : '' });
    const detail = await adminGet(`signup-mails/${key}`);
    const index = detail.current.blocks.findIndex((b) => b.type === 'logo');
    let revision = detail.revision;
    for (const align of [undefined, 'left', 'center', 'right']) {
      for (const settings of [{}, { width: 48 }, { media: own[logo] }, { link: 'https://praxis.example.test/' }, { media: own[logo], width: 120, link: 'https://praxis.example.test/' }]) {
        const blocks = structuredClone(detail.current.blocks);
        Object.assign(blocks[index], settings, align ? { align } : {});
        const what = `${logo === square ? 'square' : 'wide'} ${align ?? 'untouched'} ${JSON.stringify(settings)}`;
        const saved = await adminPost(`signup-mails/${key}`, { ...detail.current, blocks, html: null, text_manual: false, revision });
        revision = saved.revision;
        const preview = await adminPost(`signup-mails/${key}/preview`, { ...detail.current, blocks, html: null });
        await p.goto(`${BASE}/admin/reader-mails/${key}`);
        const card = p.getByTestId('mail-canvas').getByRole('list', { name: 'Mail', exact: true });
        const image = card.locator('.nl-logo img:visible').first();
        await image.waitFor();
        await image.evaluate((img) => img.decode());
        const cardWidth = Math.round((await card.boundingBox()).width);
        const canvasAt = await measure(card, image);
        // The finished mail in a window as wide as the canvas card plus the space a mail leaves around it.
        await mailPage.setViewportSize({ width: cardWidth + 24, height: 800 });
        await mailPage.goto(`${BASE}${preview.url}`);
        const sent = mailPage.locator('table.nl-card');
        const sentImage = sent.locator('img:visible').first();
        await sentImage.evaluate((img) => img.decode());
        const mailAt = await measure(sent, sentImage);
        for (const k of ['left', 'top', 'width', 'height']) {
          assert.ok(Math.abs(canvasAt[k] - mailAt[k]) <= 1, `${what}: ${k} on the canvas ${JSON.stringify(canvasAt)}, in the mail ${JSON.stringify(mailAt)}`);
        }
        assert.equal(mailAt.top, 0, `${what}: not flush at the top`);
        if (!align || align === 'left') assert.equal(mailAt.left, Math.round(mailAt.width / 2), `${what}: not half its width from the left`);
      }
    }
  }
  // Reader phones (card EC0B2887, second round): whatever width is set, the mail never grows wider than the screen,
  // "Rechts" is never left of "Links", and "Gestalten" agrees with the mail at large widths too.
  {
    await adminPost('settings', { logo_media_id: String(wide), logo_dark_media_id: '' });
    const rows = {};
    for (const width of [undefined, 72, 180, 300, 600]) {
      const at = {};
      for (const align of ['left', 'center', 'right']) {
        const detail = await adminGet(`signup-mails/${key}`);
        const blocks = structuredClone(detail.current.blocks);
        const index = blocks.findIndex((b) => b.type === 'logo');
        Object.assign(blocks[index], { align, media: 0 }, width ? { width } : {});
        if (!width) delete blocks[index].width;
        await adminPost(`signup-mails/${key}`, { ...detail.current, blocks, html: null, text_manual: false, revision: detail.revision });
        const preview = await adminPost(`signup-mails/${key}/preview`, { ...detail.current, blocks, html: null });
        for (const size of [DESKTOP, PHONE]) {
          const what = `width ${width ?? 'usual'} ${align} window ${size.width}`;
          await p.setViewportSize(size);
          await p.goto(`${BASE}/admin/reader-mails/${key}`);
          const card = p.getByTestId('mail-canvas').getByRole('list', { name: 'Mail', exact: true });
          const image = card.locator('.nl-logo img:visible').first();
          await image.evaluate((img) => img.decode());
          const cardWidth = Math.round((await card.boundingBox()).width);
          const canvasAt = await measure(card, image);
          await mailPage.setViewportSize({ width: cardWidth + 24, height: 800 });
          await mailPage.goto(`${BASE}${preview.url}`);
          const sent = mailPage.locator('table.nl-card');
          const sentImage = sent.locator('img:visible').first();
          await sentImage.evaluate((img) => img.decode());
          const mailAt = await measure(sent, sentImage);
          for (const k of ['left', 'top', 'width', 'height']) {
            assert.ok(Math.abs(canvasAt[k] - mailAt[k]) <= 1, `${what}: ${k} on the canvas ${JSON.stringify(canvasAt)}, in the mail ${JSON.stringify(mailAt)}`);
          }
          (at[`canvas ${size.width}`] ??= {})[align] = canvasAt.left;
          if (IMAGES && (width === undefined || width >= 300)) {
            const top = async (page, el) => {
              await el.evaluate((e) => e.scrollIntoView({ block: 'start' }));
              const b = await el.boundingBox();
              const logo = await el.locator('img:visible').first().boundingBox();
              return { width: Math.round(b.width), data: (await page.screenshot({ clip: { x: b.x, y: b.y, width: b.width, height: Math.round(logo.height) + 100 } })).toString('base64') };
            };
            const shot = { label: `${width ? `Breite ${width}` : 'Übliche Breite (180)'}, ${{ left: 'Links', center: 'Mittig', right: 'Rechts' }[align]}`, canvas: await top(p, card), sent: await top(mailPage, sent) };
            if (size === PHONE) {
              await mailPage.setViewportSize({ width: 390, height: 800 });
              await mailPage.goto(`${BASE}${preview.url}`);
              await sentImage.evaluate((img) => img.decode());
              shot.reader = await top(mailPage, sent);
            }
            (rows[size === PHONE ? 'handy' : 'rechner'] ??= []).push(shot);
          }
        }
        // The reader's own screen: a computer, a usual phone and a small one.
        for (const screen of [800, 390, 320]) {
          await mailPage.setViewportSize({ width: screen, height: 800 });
          await mailPage.goto(`${BASE}${preview.url}`);
          const sent = mailPage.locator('table.nl-card');
          const sentImage = sent.locator('img:visible').first();
          await sentImage.evaluate((img) => img.decode());
          const over = await mailPage.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
          assert.ok(over <= 0, `width ${width ?? 'usual'} ${align}: the mail is ${over} px wider than a screen of ${screen} px`);
          (at[screen] ??= {})[align] = (await measure(sent, sentImage)).left;
        }
      }
      // On a computer "Rechts" is visibly right of "Mittig" as long as there is room to move at all.
      if (width < 600) {
        for (const where of [`canvas ${DESKTOP.width}`, 800]) {
          assert.ok(at[where].right >= at[where].center + 20, `width ${width}, ${where}: ${JSON.stringify(at[where])} - "Rechts" looks like "Mittig"`);
        }
      }
      for (const [where, x] of Object.entries(at)) {
        assert.ok(x.right >= x.left && x.right >= x.center, `width ${width ?? 'usual'}, ${where}: ${JSON.stringify(x)} - "Rechts" is not on the right`);
      }
    }
    for (const [device, list] of Object.entries(rows)) {
      const sheet = await (await browser.newContext()).newPage();
      const columns = [['canvas', '„Gestalten“'], ['sent', 'Fertige Mail, gleiche Breite'], ...(device === 'handy' ? [['reader', 'Beim Leser, Handy 390 px']] : [])];
      const widths = columns.map(([k]) => list[0][k].width);
      const img = (c) => `<img src="data:image/png;base64,${c.data}" style="display:block;width:${c.width}px;border:1px solid #9ca3af;align-self:start">`;
      await sheet.setViewportSize({ width: widths.reduce((a, b) => a + b + 22, 40), height: 600 });
      await sheet.setContent(`<body style="margin:0;padding:20px;font:15px/1.4 system-ui;background:#e5e7eb;color:#111827">
        <p style="margin:0 0 12px"><b>Breites Logo, ${device === 'handy' ? 'Handy' : 'Rechner'}.</b> Hier prüfen: „Rechts“ steht nie links von „Links“, nichts ragt über die Mail hinaus, alle Spalten zeigen dasselbe. Füllt das Logo die Mail, sehen die Ausrichtungen gleich aus.</p>
        <div style="display:grid;grid-template-columns:${widths.map((w) => `${w + 2}px`).join(' ')};column-gap:20px;row-gap:6px">
        ${columns.map(([, t]) => `<b>${t}</b>`).join('')}
        ${list.map((r) => `<span style="grid-column:1/-1;margin-top:8px">${r.label}</span>${columns.map(([k]) => img(r[k])).join('')}`).join('')}</div></body>`);
      await sheet.screenshot({ path: `${IMAGES}/logo-breit-${device}.png`, fullPage: true });
      await sheet.context().close();
    }
  }

  // Pictures: the top of "Gestalten" beside the top of the finished mail, one row per logo and setting.
  if (IMAGES) {
    const index = (await adminGet(`signup-mails/${key}`)).current.blocks.findIndex((b) => b.type === 'logo');
    const shots = {};
    for (const [logo, dark, shape] of [[square, squareDark, 'quadratisch'], [wide, null, 'breit']]) {
      await adminPost('settings', { logo_media_id: String(logo), logo_dark_media_id: dark ? String(dark) : '' });
      for (const [align, label] of [[undefined, 'Links'], ['center', 'Mittig'], ['right', 'Rechts']]) {
        const detail = await adminGet(`signup-mails/${key}`);
        const blocks = structuredClone(detail.current.blocks);
        delete blocks[index].align;
        Object.assign(blocks[index], align ? { align } : {});
        await adminPost(`signup-mails/${key}`, { ...detail.current, blocks, html: null, text_manual: false, revision: detail.revision });
        const preview = await adminPost(`signup-mails/${key}/preview`, { ...detail.current, blocks, html: null });
        for (const [view, size] of [['rechner', DESKTOP], ['handy', PHONE], ['vollbild', DESKTOP]]) {
          await p.setViewportSize(size);
          for (const scheme of ['light', 'dark']) {
            await p.emulateMedia({ colorScheme: scheme });
            await mailPage.emulateMedia({ colorScheme: scheme });
            await p.goto(`${BASE}/admin/reader-mails/${key}`);
            const card = p.getByTestId('mail-canvas').getByRole('list', { name: 'Mail', exact: true });
            await card.locator('.nl-logo img:visible').first().evaluate((img) => img.decode());
            if (view === 'vollbild') await p.getByRole('button', { name: 'Vollbild', exact: true }).click();
            await card.evaluate((el) => el.scrollIntoView({ block: 'start' }));
            await p.waitForTimeout(300);
            const width = Math.round((await card.boundingBox()).width);
            await mailPage.setViewportSize({ width: width + 24, height: 800 });
            await mailPage.goto(`${BASE}${preview.url}`);
            const sent = mailPage.locator('table.nl-card');
            await sent.locator('img:visible').first().evaluate((img) => img.decode());
            const top = async (page, el) => {
              const b = await el.boundingBox();
              return (await page.screenshot({ clip: { x: b.x, y: b.y, width: b.width, height: 170 } })).toString('base64');
            };
            (shots[`${view}-${scheme}`] ??= { width, rows: [] }).rows.push({ label: `Logo ${shape}, ${label}`, canvas: await top(p, card), sent: await top(mailPage, sent) });
          }
        }
      }
    }
    const sheet = await (await browser.newContext()).newPage();
    for (const [name, { width, rows }] of Object.entries(shots)) {
      const [view, scheme] = name.split('-');
      const where = { rechner: 'Rechner', handy: 'Handybreite', vollbild: 'Vollbild' }[view];
      const img = (data) => `<img src="data:image/png;base64,${data}" style="display:block;width:${width}px;border:1px solid #9ca3af">`;
      await sheet.setViewportSize({ width: width * 2 + 64, height: 600 });
      await sheet.setContent(`<body style="margin:0;padding:20px;font:15px/1.4 system-ui;background:#e5e7eb;color:#111827">
        <p style="margin:0 0 12px"><b>Bestätigungs-Mail, ${where}, ${scheme === 'dark' ? 'dunkel' : 'hell'}.</b> Hier prüfen: Beide Spalten zeigen das Logo an derselben Stelle, oben ohne Abstand.</p>
        <div style="display:grid;grid-template-columns:${width + 2}px ${width + 2}px;column-gap:20px;row-gap:6px">
        <b>„Gestalten“</b><b>Fertige Mail</b>
        ${rows.map((r) => `<span style="grid-column:1/-1;margin-top:8px">${r.label}</span>${img(r.canvas)}${img(r.sent)}`).join('')}</div></body>`);
      await sheet.screenshot({ path: `${IMAGES}/logo-position-${view}-${scheme === 'dark' ? 'dunkel' : 'hell'}.png`, fullPage: true });
    }
    await sheet.context().close();
    await p.emulateMedia({ colorScheme: 'light' });
  }
  await mailPage.context().close();
}

// ---------------------------------------------------------------- several newsletters: button and help line once per newsletter
// Last, because a second newsletter changes what every page before it offers.
await p.emulateMedia({ colorScheme: 'light' });
await p.setViewportSize(DESKTOP);
// A second newsletter of the same customer has no screen: directly into the database, as in the other suites.
execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e',
  "INSERT INTO newsletters (mandant_id, kennung, name) VALUES (1, 'kurse', 'Kurse')"]);
// One mail for all of them: the second newsletter has its other mails, but no second unsubscribe link.
await p.goto(`${BASE}/admin/reader-mails`);
await p.getByText('Kurse').first().waitFor();
const inList = (label) => p.locator('main').getByText(label, { exact: true });
assert.equal(await inList('Willkommens-Mail').count(), 2, 'welcome mail per newsletter');
assert.equal(await inList('Neuer Abmelde-Link').count(), 1, 'one unsubscribe link for all newsletters');
await shoot(p, 'other-several-list');
await p.goto(`${BASE}/admin/reader-mails/${confirmKey.replace(/confirm$/, 'unsubscribe_link')}`);
await h1(p, 'Neuer Abmelde-Link');
await p.getByText(/Diese Mail gilt für alle Newsletter/).waitFor();
// The text published further up goes back to the default, which is a button for each newsletter.
await p.getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).getByRole('button', { name: 'Zurück auf Standard' }).click();
await dialog(p).waitFor({ state: 'hidden' });
await p.getByText(/den Standardtext\. Ändern Sie ihn hier/).waitFor();
const severalCanvas = p.getByTestId('mail-canvas');
const severalPart = (label) => severalCanvas.getByRole('button', { name: new RegExp(`^${label}, Baustein`) });
await severalPart('Knopf').click();
await p.locator('#block-label').fill('Raus aus {{newsletter}}');
await severalPart('Hilfe zum Knopf').click();
await p.locator('#block-small').fill('Oder diese Adresse öffnen: {{unsubscribe_link}}');
await shoot(p, 'other-several-editor', { sizes: EVERY });
const severalSubject = `Abmelden je Newsletter ${run}`;
await p.getByLabel('Betreff', { exact: true }).fill(severalSubject);
await p.getByRole('button', { name: 'Speichern', exact: true }).click();
await p.getByText(/Leser bekommen noch die bisherige Fassung/).first().waitFor();
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
const severalTest = await mail('chef@example.test', `[Test] ${severalSubject}`);
assert.equal(severalTest.match(/Raus aus /g).length, 2, `one button per newsletter:\n${severalTest}`);
assert.match(severalTest, /Raus aus Kurse/);
assert.doesNotMatch(severalTest, /Falls der Knopf nicht geht|\{\{/);
await shootMail('chef@example.test', `[Test] ${severalSubject}`, 'other-several-test-mail');

// ---------------------------------------------------------------- every state of a reader page (card 7B2A7130)
const STATES = ['page_pending_all', 'page_signed_up', 'page_confirm', 'page_already', 'page_unsub', 'page_unsub_request', 'page_unsub_sent', 'page_unsub_invalid', 'page_closed', 'page_busy', 'page_busy_unsub', 'page_error', 'page_not_found', 'page_tag_confirm', 'page_tag_confirmed', 'page_tag_leave', 'page_tag_left', 'page_tag_invalid'];
const OWN_LINE = 'Fragen? Rufen Sie uns unter 030 123456 an.';
// A new sign-in above ended the session the first calls used.
const { post: statePost, get: stateGet } = await verwaltungsApi(p.context(), BASE);
const keyOf = (kind) => confirmKey.replace(/confirm$/, kind);
const phoneReader = await (await browser.newContext({ viewport: PHONE })).newPage();
await phoneReader.context().addCookies(await p.context().cookies());
const readerShot = async (name) => {
  if (!IMAGES || !ONLY.test(name)) return;
  for (const scheme of ['light', 'dark']) {
    await phoneReader.emulateMedia({ colorScheme: scheme });
    await phoneReader.waitForTimeout(300);
    await foto(phoneReader, `${IMAGES}/${name}-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, { voll: true, handy: true, caption: HINTS[name] });
  }
};
const stateEditor = [['rechner', DESKTOP]];
await p.setViewportSize(DESKTOP);
for (const kind of STATES) {
  const key = keyOf(kind);
  const detail = await stateGet(`signup-mails/${key}`);
  const blocks = structuredClone(detail.current.blocks);
  blocks.push({ type: 'text', text: OWN_LINE });
  await statePost(`signup-mails/${key}`, { subject: detail.current.subject, blocks, revision: detail.revision });
  await statePost(`signup-mails/${key}/test`, {});
  await statePost(`signup-mails/${key}/publish`, {});
  await p.goto(`${BASE}/admin/reader-mails/${key}`);
  const shown = p.getByTestId('mail-canvas');
  await shown.getByText(OWN_LINE).first().waitFor();
  const frame = p.locator('iframe[title="Vorschau der Seite"]').last();
  await frame.waitFor();
  await pageFrame().getByText(OWN_LINE).waitFor();
  const label = (await p.locator('h1').first().innerText()).trim();
  HINTS[`state-${kind}-editor`] = `Editor unter „Mails an Leser“, ${label}. Hier prüfen: die neu ergänzte Zeile „${OWN_LINE}“ auf der Fläche.`;
  HINTS[`state-${kind}-reader`] = `Handy, Ansicht der Leser: ${label}. Hier prüfen: die Zeile „${OWN_LINE}“ steht auf der Seite.`;
  const line = shown.getByText(OWN_LINE).first();
  await shoot(p, `state-${kind}-editor`, { sizes: stateEditor, full: false, height: 900, show: line });
  // The picture shows what its caption asks to check: the line is on screen and nothing lies over it.
  assert.ok(await line.evaluate((el) => {
    const r = el.getBoundingClientRect();
    return el.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
  }), `state-${kind}-editor: the own line is not in the picture`);
  await phoneReader.goto(new URL(await frame.getAttribute('src'), BASE).href);
  await phoneReader.getByText(OWN_LINE).waitFor();
  // A subscriber of the newsletter finds the second button to leave it, too.
  if (kind === 'page_tag_leave') await phoneReader.getByRole('button', { name: 'Auch vom Newsletter abmelden' }).waitFor();
  await readerShot(`state-${kind}-reader`);
}
// Without a preview in between: the real addresses readers open show the own words.
const visitor = await (await browser.newContext({ viewport: PHONE })).newPage();
for (const path of ['/unsubscribe', '/gibt-es-nicht']) {
  await visitor.goto(`${BASE}${path}`);
  await visitor.getByText(OWN_LINE).waitFor();
}
// A switched-off signup page is the page „Seite nicht gefunden“ like every other unknown address: own words, no way in.
await statePost('settings', { signup_page: false });
const off = await visitor.goto(`${BASE}/subscribe`);
assert.equal(off.status(), 404);
await visitor.getByText(OWN_LINE).waitFor();
assert.equal(await visitor.locator('form').count(), 0, 'a switched-off signup page offers a form');
assert.equal(await visitor.locator('a[href$="/subscribe"]').count(), 0, 'a switched-off signup page leads to the signup');
HINTS['signup-off-reader'] = `Handy, /subscribe bei abgeschalteter Anmeldeseite: die Seite „Seite nicht gefunden“. Hier prüfen: Logo, eigene Zeile „${OWN_LINE}“ und Fußzeilen stehen da, kein Formular und kein Knopf zur Anmeldung.`;
if (IMAGES && ONLY.test('signup-off-reader')) {
  for (const scheme of ['light', 'dark']) {
    await visitor.emulateMedia({ colorScheme: scheme });
    await visitor.waitForTimeout(300);
    await foto(visitor, `${IMAGES}/signup-off-reader-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, { voll: true, handy: true, caption: HINTS['signup-off-reader'] });
  }
}
await statePost('settings', { signup_page: true });

// The button of a page is a line like any other: renamed in the editor, readers see the new word.
await p.goto(`${BASE}/admin/reader-mails/${keyOf('page_unsub_request')}`);
await p.getByTestId('mail-canvas').getByRole('button', { name: /^Knöpfe und Felder, Baustein/ }).click();
await p.locator('#block-controls-button').fill('Link an mich schicken');
await pageFrame().getByRole('button', { name: 'Link an mich schicken' }).waitFor();
HINTS['state-button-editor'] = 'Editor der Seite „Abmelde-Link anfordern“, Baustein „Knöpfe und Felder“ gewählt. Hier prüfen: Beschriftung des Knopfs geändert in „Link an mich schicken“.';
await shoot(p, 'state-button-editor', { sizes: EVERY, full: false });
// The sentence about the own text stands there since the first publish: wait for this publish itself.
const buttonPublished = p.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/publish'));
await p.getByRole('button', { name: 'Übernehmen' }).click();
assert.ok((await buttonPublished).ok(), 'the renamed button was not published');
await visitor.goto(`${BASE}/unsubscribe`);
await visitor.getByRole('button', { name: 'Link an mich schicken' }).waitFor();

// ---------------------------------------------------------------- the notice to a person who has an account already
{
  const key = keyOf('access_notice');
  await p.goto(`${BASE}/admin/reader-mails/${key}`);
  await h1(p, 'Hinweis bei vorhandenem Konto');
  const detail = await stateGet(`signup-mails/${key}`);
  const blocks = structuredClone(detail.current.blocks);
  blocks.push({ type: 'text', text: OWN_LINE });
  HINTS['access-notice-unchanged'] = 'Editor der Mail „Hinweis bei vorhandenem Konto“, unverändert. Hier prüfen: dieselben Worte wie in der Mail, die rausgeht: reiner Text mit dem Link, ohne Überschrift und Knopf.';
  await shoot(p, 'access-notice-unchanged');
  await statePost(`signup-mails/${key}`, { ...detail.current, blocks, html: null, text_manual: false, revision: detail.revision });
  await p.reload();
  await p.getByTestId('mail-canvas').getByText(OWN_LINE).first().waitFor();
  HINTS['access-notice-editor'] = 'Editor der Mail „Hinweis bei vorhandenem Konto“. Hier prüfen: Jede Zeile ist ein Baustein; unten die ergänzte Zeile, links „Logo“ zum Einfügen.';
  HINTS['access-notice-test-mail'] = 'Test-Mail „Hinweis bei vorhandenem Konto“ im Postfach. Hier prüfen: die ergänzte Zeile kommt so an.';
  await shoot(p, 'access-notice-editor', { sizes: EVERY });
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
  const subject = `[Test] ${detail.current.subject.replaceAll('{{customer}}', '').trim()}`;
  const id = (await (await fetch(`${API}/api/v1/messages?limit=1`)).json()).messages[0].ID;
  const sent = await (await fetch(`${API}/api/v1/message/${id}`)).json();
  assert.match(sent.HTML, /030 123456/, `${subject}: ${sent.Subject}`);
  await shootMail('chef@example.test', sent.Subject, 'access-notice-test-mail');
}

// ---------------------------------------------------------------- the texts that used to be fixed (card 7B2A7130)
{
  IMAGES = process.env.FIXED_IMAGES;
  mkdirSync(IMAGES, { recursive: true });
  const own = async (key, title, line) => {
    const detail = await stateGet(`signup-mails/${key}`);
    const blocks = structuredClone(detail.current.blocks);
    blocks.push({ type: 'text', text: line });
    await statePost(`signup-mails/${key}`, { ...detail.current, subject: title, blocks, html: null, text_manual: false, revision: detail.revision });
  };
  const publish = async (key) => {
    await statePost(`signup-mails/${key}/test`, {});
    await statePost(`signup-mails/${key}/publish`, {});
  };
  /** A page as a reader without or with JavaScript sees it, on a phone. */
  const readerShot = async (page, name) => {
    assert.ok(HINTS[name], `${name} has no caption in HINTS`);
    if (!IMAGES || !ONLY.test(name)) return;
    for (const scheme of ['light', 'dark']) {
      await page.emulateMedia({ colorScheme: scheme });
      await page.waitForTimeout(300);
      await foto(page, `${IMAGES}/${name}-handy-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, { voll: true, handy: true, caption: HINTS[name] });
    }
  };

  await p.goto(`${BASE}/admin/reader-mails`);
  const card = p.getByRole('region', { name: 'Meldungen im Formular' }).getByRole('link');
  await card.waitFor();
  await p.getByText('Für die ganze Installation').first().waitFor();
  await shoot(p, 'fixed-list', { sizes: EVERY });

  // A mail about the sign-in: changed in the editor, the test mail and the mail that goes out carry the change.
  const key = 'installation-signin_recovery';
  const line = 'Fragen? Telefon 030 000000';
  const subject = `Ihr neuer Zugang ${run}`;
  await own(key, subject, line);
  await p.goto(`${BASE}/admin/reader-mails/${key}`);
  await p.getByTestId('mail-canvas').getByText(line).first().waitFor();
  await shoot(p, 'fixed-mail-editor', { sizes: EVERY });
  await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
  await p.getByText(/Test-Mail an chef@example\.test geschickt/).waitFor();
  assert.match(await mail('chef@example.test', `[Test] ${subject}`), /030 000000/);
  await shootMail('chef@example.test', `[Test] ${subject}`, 'fixed-mail-tested');
  const published = p.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/publish'));
  await p.getByRole('button', { name: 'Übernehmen' }).click();
  assert.ok((await published).ok(), 'the account mail was not published');
  const before = await knownMessages('chef@example.test', subject);
  await statePost('request-link', { email: 'chef@example.test' });
  assert.match(await mail('chef@example.test', subject, before), /030 000000/);
  await shootMail('chef@example.test', subject, 'fixed-mail-sent');
  // The delivered mail fits a phone: its long link wraps.
  const [sentId] = await knownMessages('chef@example.test', subject).then((ids) => [...ids].filter((id) => !before.has(id)));
  const onPhone = await newPage(PHONE);
  await onPhone.setContent((await (await fetch(`${API}/api/v1/message/${sentId}`)).json()).HTML);
  assert.equal(await onPhone.evaluate(() => document.documentElement.scrollWidth - window.innerWidth), 0, 'the account mail is wider than a phone');
  await onPhone.context().close();

  // The messages of the forms: one line each.
  let release;
  const held = new Promise((r) => { release = r; });
  await p.route('**/admin/api/reader-messages', async (route) => { await held; await route.fulfill({ status: 422, json: { error: 'x' } }); });
  await p.goto(`${BASE}/admin/reader-mails/messages`);
  await p.getByText('Meldungen werden geladen …').first().waitFor({ state: 'attached' });
  await shoot(p, 'fixed-messages-loading');
  release();
  await p.getByText('Die Meldungen konnten nicht geladen werden.').waitFor();
  await shoot(p, 'fixed-messages-load-error');
  await p.unroute('**/admin/api/reader-messages');
  await p.getByRole('button', { name: 'Erneut versuchen' }).click();
  const form = (id) => p.locator('form').filter({ has: p.locator(`#message-${id}`) });
  await form('email_missing').waitFor();
  await shoot(p, 'fixed-messages', { sizes: EVERY });
  await p.locator('#message-email_missing').fill('Ihre E-Mail-Adresse fehlt noch.');
  await form('email_missing').getByRole('button', { name: 'Speichern' }).click();
  await form('email_missing').getByText('Gespeichert.', { exact: false }).waitFor();
  await shoot(p, 'fixed-messages-saved', { mark: form('email_missing'), show: form('email_missing') });
  await p.locator('#message-invalid_email').fill('<b>fett</b>');
  await form('invalid_email').getByRole('button', { name: 'Speichern' }).click();
  await form('invalid_email').getByText('ohne < und >', { exact: false }).waitFor();
  await shoot(p, 'fixed-messages-error', { mark: form('invalid_email'), show: form('invalid_email') });

  // With several newsletters and none ticked the server answers, not the form: back to one newsletter.
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', "DELETE FROM newsletters WHERE kennung='kurse'"]);
  await visitor.goto(`${BASE}/subscribe`);
  await visitor.locator('form button').last().click();
  await visitor.getByText('Ihre E-Mail-Adresse fehlt noch.').waitFor();
  await readerShot(visitor, 'fixed-reader-message');

  // Without JavaScript.
  await own(keyOf('page_confirmed'), 'Schön, dass Sie dabei sind', 'Ihre Beispielpraxis');
  await publish(keyOf('page_confirmed'));
  const plain = await (await browser.newContext({ viewport: PHONE, javaScriptEnabled: false })).newPage();
  const address = `ohne-skript-${run}@example.test`;
  const subscribed = await fetch(`${BASE}/api/subscribe`, { method: 'POST', headers: { 'content-type': 'application/json', origin: BASE }, body: JSON.stringify({ email: address, einwilligung: true }) });
  assert.ok(subscribed.ok, `subscribe: ${subscribed.status}`);
  await plain.goto(link(await mail(address, ''), '/confirm'));
  await plain.locator('form button').first().waitFor();
  const heading = await plain.locator('h1').first().evaluate((h) => parseFloat(getComputedStyle(h).fontSize));
  assert.ok(heading >= 22, `the heading without JavaScript is ${heading} px`);
  await readerShot(plain, 'fixed-noscript-button');
  await plain.locator('form button').first().click();
  await plain.getByRole('heading', { name: 'Schön, dass Sie dabei sind' }).waitFor();
  await readerShot(plain, 'fixed-noscript-done');
  await own('installation-page_form_gone', 'Dieses Formular ist umgezogen', 'Ihre Beispielpraxis');
  await publish('installation-page_form_gone');
  // A website's own page: a new tab, so the rules of the reader page above do not hold for its form.
  const website = await plain.context().newPage();
  await website.setContent(`<form method="post" action="${BASE}/api/ways/abcdefghijklmnopqrstuv"><button>Senden</button></form>`);
  await website.getByRole('button', { name: 'Senden' }).click();
  await website.getByRole('heading', { name: 'Dieses Formular ist umgezogen' }).waitFor();
  await readerShot(website, 'fixed-noscript-gone');
  await plain.context().close();
}
assert.deepEqual(errors, [], `browser errors: ${errors.join('\n')}`);
await browser.close();
console.log('Browser E2E signup mails green.');
