// Mockups for docs/konzept/lifecycle.md (draft, no product code): one sheet per view and device, light and dark,
// written to docs/bilder/lifecycle-concept/. Invented example values only.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/lifecycle-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, buttonIcon, pageHead, publicPage, render } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/lifecycle-concept/', import.meta.url));

const shell = (section, html, phone, customer = 'Beispielpraxis') => app(section, html, phone, customer);
const chip = (text, style = '') => `<span class="chip" ${style}>${text}</span>`;
const paused = chip('stillgelegt', 'style="color:var(--bad);border-color:var(--bad)"');
const btn = (text, cls = '') => `<span class="btn ${cls}">${text}</span>`;
const buttons = (...b) => `<div class="row" style="gap:8px">${b.join('')}</div>`;
const check = (label, on = true) => `<p style="margin:0 0 6px"><span style="display:inline-block;width:16px;height:16px;border:1px solid var(--line);border-radius:4px;vertical-align:-3px;margin-right:8px;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff;font:700 12px/15px Arial;text-align:center' : ''}">${on ? '✓' : ''}</span>${label}</p>`;
const note = (html) => `<div class="card" style="background:var(--soft);border-color:transparent">${html}</div>`;
const dialog = (behind, html) => `${behind}<div class="scrim"><div class="dlg">${html}</div></div>`;
const footer = (...b) => `<div class="actions">${b.join('')}</div>`;

// Customers
const customersHead = pageHead('Kunden', 'Jeder Kunde hat eigene Empfänger, Newsletter, Mailserver, Personen und eine eigene Anmeldeseite.', btn(`${buttonIcon('Plus')}Neuer Kunde`, 'p'));
const customer = (name, state, info, actions) => `<div class="card"><div class="row" style="justify-content:space-between"><div style="min-width:0"><div class="row" style="gap:8px"><b>${name}</b>${state}</div><div class="m small">${info}</div></div>${buttons(...actions)}</div></div>`;
const success = (text) => `<div class="card" style="border-color:#15803d66">✓ ${text}</div>`;
const firstCustomer = customer('Beispielpraxis', chip('erster Kunde'), 'Lässt sich nicht löschen: Über diesen Kunden laufen die Anmelde- und Einladungsmails.', [btn('Umbenennen')]);
const openButtons = [btn('Umbenennen'), btn('Diesen Kunden öffnen'), btn('Stilllegen', 'r')];
const otherCustomer = customer('Beispielclub Süd', '', 'Anmeldeseite: …/k/beispielclub-sued', openButtons);
const customers = (archived) =>
  customersHead +
  (archived ? success('Beispielverein Nord ist stillgelegt. Anmeldungen und Versände sind aus, Abmelde-Links gehen weiter.') : '') +
  firstCustomer +
  customer('Beispielverein Nord', archived ? paused : '', archived ? 'Stillgelegt am 19.12.2026 von Clara Chef' : 'Anmeldeseite: …/k/beispielverein-nord', archived ? [btn('Wieder einschalten'), btn('Endgültig löschen', 'r')] : openButtons) +
  otherCustomer;
const archiveDialog = dialog(customers(false), `<h2>Beispielverein Nord stilllegen?</h2>
  <p>Ab sofort:</p><ul style="padding-left:20px;margin:0 0 12px"><li>keine neuen Anmeldungen</li><li>keine Versände, auch geplante nicht</li><li>Personen dieses Kunden dürfen dort nichts mehr ändern</li></ul>
  <p>Abmelde-Links in alten Mails gehen weiter. Sie können den Kunden jederzeit wieder einschalten.</p>
  ${footer(btn('Abbrechen'), btn('Stilllegen', 'r'))}`);
const deleteDialog = dialog(customers(true), `<h2>Beispielverein Nord endgültig löschen?</h2>
  <p><b>Das lässt sich nicht rückgängig machen.</b> Gelöscht werden:</p>
  <ul style="padding-left:20px;margin:0 0 12px"><li>412 Empfänger samt Einwilligungs-Nachweisen</li><li>18 Versände, Entwürfe, Berichte und Fotos</li><li>Formulare, Tags, Mailserver und Website-Schlüssel</li><li>2 Personen, die es nur hier gibt: Tom Test, Ida Idee</li></ul>
  <p><a>Einwilligungs-Nachweise herunterladen</a><br><span class="m small">Bitte vorher sichern und dem Kunden geben.</span></p>
  <div class="field"><label>Zur Sicherheit den Namen eintippen</label><div class="inp m">Beispielverein Nord</div></div>
  ${footer(btn('Abbrechen'), btn('Endgültig löschen', 'r'))}`);
const deleteBlocked = dialog(customers(true), `<h2>Noch nicht löschbar</h2>
  <p>Beim Stilllegen wurde ein Versand bei Beispielverein Nord gestoppt. Ein paar Mails, die da schon auf dem Weg waren, werden noch verschickt.</p>
  <p class="m">Bitte in ein paar Minuten noch einmal versuchen.</p>${footer(btn('Schließen'))}`);
const deleted = customersHead + success('Beispielverein Nord wurde gelöscht: 412 Empfänger und 2 Personen wurden entfernt.') + firstCustomer + otherCustomer;
const onlyFirst = customersHead + firstCustomer + '<div class="card empty"><p><b>Noch kein weiterer Kunde.</b></p><p class="m">Ein neuer Kunde bekommt eigene Empfänger und Newsletter.</p></div>';
const goodbye = () => publicPage('<h2>Diese Adresse bekommt keine Mails mehr.</h2><p class="m">Den Newsletter, aus dem dieser Link stammt, gibt es nicht mehr. Sie müssen nichts tun.</p>', '');

// People: add without mail, one page per person
const userCard = (name, mail, tag, info) => `<div class="card"><div class="row" style="justify-content:space-between"><div style="min-width:0"><div class="row" style="gap:8px"><b>${name}</b>${tag}</div><div class="m small">${mail}</div><div style="margin-top:6px">${chip(info)}</div></div>${btn('Öffnen')}</div></div>`;
const users =
  pageHead('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${buttonIcon('Plus')}Person anlegen`, 'p')) +
  userCard('Clara Chef', 'chef@example.test', chip('Du'), 'Verwaltung') +
  userCard('Mia Muster', 'mia.muster@example.test', chip('noch nicht eingerichtet'), 'Adresspflege');
const fields = `<div class="field"><label>Name</label><div class="inp">Mia Muster</div></div>
  <div class="field"><label>E-Mail-Adresse</label><div class="inp">mia.muster@example.test</div></div>`;
const groups = (care = true, admin = false) => `${check('Adresspflege', care)}${check('Verwaltung', admin)}`;
const inviteDialog = (sendMail) => dialog(users, `<h2>Person anlegen</h2>
  ${fields}
  <div class="field"><label>Gruppen</label>${groups()}</div>
  <div class="field"><label>Einladung</label>${check('Per E-Mail schicken', sendMail)}<div class="m small">${sendMail ? 'Die Person bekommt einen Link, um Passwort oder Passkey einzurichten.' : 'Sie bekommen den Link gleich angezeigt und geben ihn selbst weiter.'}</div></div>
  ${footer(btn('Abbrechen'), btn(sendMail ? 'Anlegen und einladen' : 'Anlegen ohne E-Mail', 'p'))}`);
const linkShown = dialog(users, `<h2>Mia Muster ist angelegt</h2>
  <p>Es ging keine E-Mail raus. Geben Sie diesen Link nur Mia Muster selbst. Wer ihn öffnet, richtet den Zugang ein.</p>
  <div class="field"><div class="inp" style="word-break:break-all">https://newsletter.example.test/verwaltung/einrichten?token=beispiel-4f9c2a</div></div>
  <p class="m small">48 Stunden gültig, einmal benutzbar. Verloren? Auf der Seite der Person zeigen Sie einen neuen an.</p>
  <p class="m small">Am sichersten ohne E-Mail: einen Passkey einrichten. Mit Passwort braucht ein neues Gerät sonst einen Code per E-Mail.</p>
  ${footer(btn('Link kopieren', 'p'), btn('Fertig'))}`);

const personHead = (name = 'Mia Muster', mail = 'mia.muster@example.test', tag = '') => `<p class="m">‹ Alle Personen</p><div class="row" style="gap:10px"><h1 style="font-size:26px">${name}</h1>${tag}</div><p class="m">${mail}</p>`;
const linkHint = 'Mit dem Link richtet die Person ein neues Passwort oder einen neuen Passkey ein. Bis dahin gilt der alte Zugang, danach nicht mehr.';
const loginCard = (hint = linkHint) => `<div class="card"><h2>Anmeldung</h2><p>Eingerichtet, zuletzt angemeldet am 17.12.2026.</p>${btn('Zugang zurücksetzen')}<p class="m small" style="margin:8px 0 0">${hint}</p></div>`;
const block = (name, care, admin, actions = true) => `<div style="border-top:1px solid var(--line);padding:12px 0"><div class="row" style="justify-content:space-between;margin-bottom:8px"><b>${name}</b>${actions ? buttons(btn('Verschieben'), btn('Entfernen', 'r')) : ''}</div>${groups(care, admin)}</div>`;
const nord = block('Beispielverein Nord', true, false);
const customerCard = (...blocks) => `<div class="card"><h2>Kunden und Gruppen</h2><p class="m small">Änderungen an den Gruppen gelten sofort.</p>${blocks.join('')}<div style="border-top:1px solid var(--line);padding-top:12px">${btn(`${buttonIcon('Plus')}Kunde hinzufügen`)}</div></div>`;
const blockCard = `<div class="card"><h2>Sperren</h2><p class="m small">Meldet sofort ab. Entsperren geht jederzeit.</p>${btn('Zugang sperren', 'r')}</div>`;
const person = (message = '', blocks = [block('Beispielpraxis', true, false), nord]) => `${personHead()}${message}${loginCard()}${customerCard(...blocks)}${blockCard}`;
const addDialog = dialog(person(), `<h2>Kunde hinzufügen</h2>
  <div class="field"><label>Kunde</label><div class="inp sel">Beispielclub Süd</div></div>
  <div class="field"><label>Gruppen bei Beispielclub Süd</label>${groups()}</div>
  <p class="m small">Mia Muster bekommt eine Hinweis-Mail.</p>${footer(btn('Abbrechen'), btn('Hinzufügen', 'p'))}`);
const added = person(success('Mia Muster hat jetzt auch bei Beispielclub Süd Zugang und bekommt eine Hinweis-Mail.'), [block('Beispielpraxis', true, false), nord, block('Beispielclub Süd', true, false)]);
const moveDialog = dialog(person(), `<h2>Von Beispielverein Nord verschieben</h2>
  <div class="field"><label>Zu welchem Kunden?</label><div class="inp sel">Beispielclub Süd</div></div>
  <div class="field"><label>Gruppen dort</label>${groups()}</div>
  <p>Der Zugang bei Beispielverein Nord endet, die Gruppen dort entfallen. Mia Muster bekommt eine Hinweis-Mail.</p>
  ${footer(btn('Abbrechen'), btn('Verschieben', 'p'))}`);
const oneBlock = [block('Beispielpraxis', true, false)];
const lastDialog = dialog(person('', oneBlock), `<h2>Mia Muster sperren?</h2>
  <p>Beispielpraxis ist der letzte Kunde. Ohne Kunde kann sich niemand anmelden, deshalb wird der Zugang gesperrt. Mia Muster wird sofort abgemeldet.</p>
  <p class="m">Die Gruppen bleiben gespeichert. „Entsperren“ stellt alles wieder her.</p>
  ${footer(btn('Abbrechen'), btn('Sperren', 'r'))}`);
const blocked = `${personHead(undefined, undefined, chip('gesperrt', 'style="color:var(--bad);border-color:var(--bad)"'))}
  <div class="alert" style="margin-bottom:14px"><p><b>Mia Muster kann sich nicht anmelden.</b></p><p>Der letzte Kunde wurde entfernt.</p>${btn('Entsperren', 'p')}</div>
  <div class="card"><h2>Kunden und Gruppen</h2><p><b>Beispielpraxis</b> <span class="m">· gesperrt</span></p><p class="m small" style="margin:0">Gruppen bleiben gespeichert: Adresspflege.</p></div>`;
const otherAdmin = `${personHead()}<div class="card"><h2>Gruppen bei Beispielpraxis</h2>${groups()}</div>
  <div class="card"><p style="margin:0">Mia Muster hat auch woanders Zugang. Zurücksetzen und Sperren kann nur, wer alle Kunden verwaltet.</p></div>`;
const personPending = `${personHead()}
  <div class="card"><h2>Anmeldung</h2><p>Noch nicht eingerichtet.</p>${buttons(btn('Einladung per E-Mail schicken', 'p'), btn('Link zum Weitergeben anzeigen'))}</div>
  ${customerCard(block('Beispielpraxis', true, false))}${blockCard}`;
const resetSent = person(success('Mia Muster bekommt eine E-Mail mit einem neuen Link (48 Stunden gültig).'));
const resetPasskeyOnly = `${personHead('Ben Beispiel', 'ben@example.test', chip('verwaltet alle Kunden'))}
  ${loginCard('Mit dem Link richtet die Person einen neuen Passkey ein. Ein Passwort geht bei Personen, die alle Kunden verwalten, nur mit zweiter Stufe. Bis dahin gilt der alte Zugang, danach nicht mehr.')}`;
const resetFailed = person('<div class="alert" style="margin-bottom:14px"><p><b>Die E-Mail konnte nicht verschickt werden.</b></p><p class="m">Der alte Zugang gilt weiter. Bitte den Mailserver prüfen.</p><span class="btn">Erneut versuchen</span></div>');
const loading = `<p class="m">‹ Alle Personen</p>${[1, 2, 3].map(() => '<div class="card"><div class="skeleton" style="width:45%"></div><div class="skeleton" style="width:70%;margin-top:10px"></div></div>').join('')}`;
const loadError = '<p class="m">‹ Alle Personen</p><div class="alert"><p><b>Die Person konnte nicht geladen werden.</b></p><p class="m">Bitte prüfen Sie Ihre Verbindung.</p><span class="btn">Erneut versuchen</span></div>';
const noAccess = '<div class="card empty"><p><b>Nicht freigegeben.</b></p><p class="m">Kunden sieht und ändert nur, wer alle Kunden verwaltet.</p></div>';

// Variants that are not recommended, shown so they can be compared.
const variantList =
  pageHead('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${buttonIcon('Plus')}Person anlegen`, 'p')) +
  `<div class="card"><b>Mia Muster</b><div class="m small">mia.muster@example.test</div><p style="margin:6px 0 10px">${chip('Adresspflege')}</p><div class="row" style="gap:8px">${btn('Gruppen ändern')}${btn('Kunden')}${btn('Zugang zurücksetzen')}${btn('Zugang sperren', 'r')}</div></div>`;
const variantDelete = dialog(customersHead + customer('Beispielverein Nord', '', 'Anmeldeseite: …/k/beispielverein-nord', [btn('Umbenennen'), btn('Löschen', 'r')]), `<h2>Beispielverein Nord löschen?</h2>
  <p>Alles von diesem Kunden wird sofort und endgültig gelöscht.</p>${footer(btn('Abbrechen'), btn('Löschen', 'r'))}`);
const variantPassword = dialog(users, `<h2>Person anlegen</h2>
  ${fields}
  <div class="field"><label>Startpasswort</label><div class="inp">Sommer-Wiese-Leiter-42</div><div class="m small">Geben Sie es selbst weiter. Muss bei der ersten Anmeldung geändert werden.</div></div>
  ${footer(btn('Abbrechen'), btn('Anlegen', 'p'))}`);

const views = [
  ['01-customers', 'Kunden: neu ist „Stilllegen“', (p) => shell('Kunden', customers(false), p)],
  ['02-archive-confirm', 'Schritt 1: Stilllegen, mit Rückfrage', (p) => shell('Kunden', archiveDialog, p)],
  ['03-archived', 'Stillgelegt: zurückholen oder endgültig löschen', (p) => shell('Kunden', customers(true), p)],
  ['04-delete-confirm', 'Schritt 2: Endgültig löschen', (p) => shell('Kunden', deleteDialog, p)],
  ['05-delete-blocked', 'Löschen, während noch Mails auf dem Weg sind', (p) => shell('Kunden', deleteBlocked, p)],
  ['05b-deleted', 'Gelöscht', (p) => shell('Kunden', deleted, p)],
  ['05c-only-first', 'Kunden: nur der erste Kunde (leer)', (p) => shell('Kunden', onlyFirst, p)],
  ['06-old-link', 'Alter Abmelde-Link nach dem Löschen', goodbye],
  ['06b-signup-paused', 'Anmeldeseite des stillgelegten Beispielvereins Nord', () => publicPage('<h2>Eine Anmeldung ist zurzeit nicht möglich.</h2><p class="m">Bitte versuchen Sie es später noch einmal.</p>', 'Beispielverein Nord')],
  ['07-invite', 'Person anlegen, wie heute mit E-Mail', (p) => shell('Personen & Rechte', inviteDialog(true), p)],
  ['08-invite-without-mail', 'Neu: Haken weg = ohne E-Mail', (p) => shell('Personen & Rechte', inviteDialog(false), p)],
  ['09-link-once', 'Ohne E-Mail: Link einmal zum Weitergeben', (p) => shell('Personen & Rechte', linkShown, p)],
  ['10-person', 'Eine Seite je Person: alle Kunden mit Gruppen', (p) => shell('Personen & Rechte', person(), p)],
  ['10b-person-pending', 'Person noch nicht eingerichtet: E-Mail oder Link', (p) => shell('Personen & Rechte', personPending, p)],
  ['10c-add-customer', 'Kunde hinzufügen, mit Gruppen', (p) => shell('Personen & Rechte', addDialog, p)],
  ['10d-customer-added', 'Kunde hinzugefügt', (p) => shell('Personen & Rechte', added, p)],
  ['10e-move', 'Zu einem anderen Kunden verschieben', (p) => shell('Personen & Rechte', moveDialog, p)],
  ['10f-last-customer', 'Letzten Kunden entfernen: Rückfrage', (p) => shell('Personen & Rechte', lastDialog, p)],
  ['10g-blocked', 'Nach dem Entfernen des letzten Kunden: gesperrt', (p) => shell('Personen & Rechte', blocked, p)],
  ['10h-other-customers', 'Wer nur Beispielpraxis verwaltet (ohne Recht)', (p) => shell('Personen & Rechte', otherAdmin, p)],
  ['11-reset-sent', 'Zugang zurückgesetzt', (p) => shell('Personen & Rechte', resetSent, p)],
  ['11b-reset-passkey-only', 'Zurücksetzen, wenn kein Passwort erlaubt ist', (p) => shell('Personen & Rechte', resetPasskeyOnly, p)],
  ['11c-reset-failed', 'Zurücksetzen: E-Mail ging nicht raus', (p) => shell('Personen & Rechte', resetFailed, p)],
  ['16-loading', 'Seite der Person: lädt', (p) => shell('Personen & Rechte', loading, p)],
  ['17-load-error', 'Seite der Person: Laden fehlgeschlagen', (p) => shell('Personen & Rechte', loadError, p)],
  ['18-no-access', 'Kunden ohne das Recht', (p) => shell('Kunden', noAccess, p)],
  ['v1-buttons-on-card', 'Variante B zu Frage 1 (nicht empfohlen): alle Knöpfe auf der Karte', (p) => shell('Personen & Rechte', variantList, p)],
  ['v2-delete-at-once', 'Variante B zu Frage 2 (nicht empfohlen): sofort löschen', (p) => shell('Kunden', variantDelete, p)],
  ['v3-start-password', 'Variante B zu Frage 8 (nicht empfohlen): Startpasswort', (p) => shell('Personen & Rechte', variantPassword, p)],
];

await render(target, views);
