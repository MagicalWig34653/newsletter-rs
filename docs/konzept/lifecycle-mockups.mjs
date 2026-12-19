// Mockups for docs/konzept/lifecycle.md (draft, no product code): one sheet per view and device, light and dark,
// written to docs/bilder/lifecycle-concept/. Invented example values only.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/lifecycle-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, bs, kopf, render, seite } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/lifecycle-concept/', import.meta.url));

const shell = (section, html, phone) => app(section, html, phone, 'Beispielpraxis');
const chip = (text, style = '') => `<span class="chip" ${style}>${text}</span>`;
const paused = chip('stillgelegt', 'style="color:var(--bad);border-color:var(--bad)"');
const btn = (text, cls = '') => `<span class="btn ${cls}">${text}</span>`;
const buttons = (...b) => `<div class="zeile" style="gap:8px">${b.join('')}</div>`;
const check = (label, on = true) => `<p style="margin:0 0 6px"><span style="display:inline-block;width:16px;height:16px;border:1px solid var(--line);border-radius:4px;vertical-align:-3px;margin-right:8px;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff;font:700 12px/15px Arial;text-align:center' : ''}">${on ? '✓' : ''}</span>${label}</p>`;
const note = (html) => `<div class="karte" style="background:var(--soft);border-color:transparent">${html}</div>`;
const dialog = (behind, html) => `${behind}<div class="schleier"><div class="dlg">${html}</div></div>`;
const footer = (...b) => `<div class="ende">${b.join('')}</div>`;

// Customers
const customersHead = kopf('Kunden', 'Jeder Kunde hat eigene Empfänger, Newsletter, Mailserver, Personen und eine eigene Anmeldeseite.', btn(`${bs('Plus')}Neuer Kunde`, 'p'));
const customer = (name, state, info, actions) => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><div class="zeile" style="gap:8px"><b>${name}</b>${state}</div><div class="m klein">${info}</div></div>${buttons(...actions)}</div></div>`;
const customers = (archived) =>
  customersHead +
  (archived ? '<div class="karte" style="border-color:#15803d66">Beispielverein Nord ist stillgelegt. Anmeldungen und Versände sind aus, Abmelde-Links gehen weiter.</div>' : '') +
  customer('Beispielpraxis', chip('erster Kunde'), 'Lässt sich nicht löschen: Über ihn gehen die Mails zu den Zugängen.', [btn('Umbenennen')]) +
  customer('Beispielverein Nord', archived ? paused : '', archived ? 'Stillgelegt am 19.12.2026 von Clara Chef' : 'Anmeldeseite: …/k/beispielverein-nord', archived
    ? [btn('Wieder einschalten'), btn('Endgültig löschen', 'r')]
    : [btn('Umbenennen'), btn('Wechseln'), btn('Stilllegen', 'r')]);
const archiveDialog = dialog(customers(false), `<h2>Beispielverein Nord stilllegen?</h2>
  <p>Ab sofort:</p><ul style="padding-left:20px;margin:0 0 12px"><li>keine neuen Anmeldungen</li><li>keine Versände, auch geplante nicht</li><li>Personen dieses Kunden dürfen dort nichts mehr ändern</li></ul>
  <p>Abmelde-Links in alten Mails gehen weiter. Sie können den Kunden jederzeit wieder einschalten.</p>
  ${footer(btn('Abbrechen'), btn('Stilllegen', 'r'))}`);
const deleteDialog = dialog(customers(true), `<h2>Beispielverein Nord endgültig löschen?</h2>
  <p><b>Das lässt sich nicht rückgängig machen.</b> Gelöscht werden:</p>
  <ul style="padding-left:20px;margin:0 0 12px"><li>412 Empfänger samt Einwilligungen</li><li>18 Versände, Entwürfe, Berichte und Fotos</li><li>Formulare, Tags und Mailserver</li><li>2 Zugänge, die es nur hier gibt: Mia Muster, Tom Test</li></ul>
  <p><a>Empfängerliste vorher herunterladen</a></p>
  <div class="feld"><label>Zur Sicherheit den Namen eintippen</label><div class="inp m">Beispielverein Nord</div></div>
  ${footer(btn('Abbrechen'), btn('Endgültig löschen', 'r'))}`);
const deleteBlocked = dialog(customers(true), `<h2>Löschen geht noch nicht</h2>
  <p>Bei Beispielverein Nord läuft noch ein Versand. Er wurde beim Stilllegen angehalten; die letzten Mails sind gerade unterwegs.</p>
  <p class="m">Bitte in ein paar Minuten noch einmal versuchen.</p>${footer(btn('Schließen'))}`);
const goodbye = () => seite('<h2>Diese Adresse bekommt keine Mails mehr.</h2><p class="m">Den Newsletter, aus dem dieser Link stammt, gibt es nicht mehr. Sie müssen nichts tun.</p>');

// People: invite without mail, one page per person
const userCard = (name, mail, tag, groups) => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><div class="zeile" style="gap:8px"><b>${name}</b>${tag}</div><div class="m klein">${mail}</div><div style="margin-top:6px">${chip(groups)}</div></div>${btn('Öffnen')}</div></div>`;
const users =
  kopf('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${bs('Plus')}Benutzer anlegen`, 'p')) +
  userCard('Clara Chef', 'chef@example.test', chip('Du'), 'Verwaltung') +
  userCard('Mia Muster', 'mia.muster@example.test', chip('noch nicht eingerichtet'), 'Adresspflege');
const inviteDialog = (sendMail) => dialog(users, `<h2>Benutzer anlegen</h2>
  <div class="feld"><label>Name</label><div class="inp">Mia Muster</div></div>
  <div class="feld"><label>E-Mail-Adresse</label><div class="inp">mia.muster@example.test</div></div>
  <div class="feld"><label>Gruppen</label>${check('Adresspflege')}${check('Verwaltung', false)}</div>
  <div class="feld"><label>Einladung</label>${check('Per E-Mail schicken', sendMail)}<div class="m klein">${sendMail ? 'Die Person bekommt einen Link, um Passwort oder Passkey einzurichten.' : 'Sie bekommen den Link gleich angezeigt und geben ihn selbst weiter.'}</div></div>
  ${footer(btn('Abbrechen'), btn(sendMail ? 'Anlegen und einladen' : 'Anlegen ohne E-Mail', 'p'))}`);
const linkShown = dialog(users, `<h2>Mia Muster ist angelegt</h2>
  <p>Es ging keine E-Mail raus. Geben Sie diesen Link nur Mia Muster selbst. Wer ihn öffnet, richtet den Zugang ein.</p>
  <div class="feld"><div class="inp" style="word-break:break-all">https://newsletter.example.test/verwaltung/einrichten?token=beispiel-4f9c2a</div></div>
  <p class="m klein">48 Stunden gültig, einmal benutzbar. Verloren? Auf der Seite der Person zeigen Sie einen neuen an.</p>
  <p class="m klein">Am sichersten ohne E-Mail: einen Passkey einrichten. Mit Passwort braucht ein neues Gerät sonst einen Code per E-Mail.</p>
  ${footer(btn('Link kopieren', 'p'), btn('Fertig'))}`);
const person = (phone, message = '') => `<p class="m">‹ Alle Benutzer</p><h1 style="font-size:26px">Mia Muster</h1><p class="m">mia.muster@example.test</p>${message}
  <div class="karte"><h2>Anmeldung</h2><p>Eingerichtet, zuletzt angemeldet am 17.12.2026.</p>${btn('Zugang zurücksetzen')}<p class="m klein" style="margin:8px 0 0">Schickt Mia Muster per E-Mail einen Link für ein neues Passwort oder einen neuen Passkey. Der alte Zugang gilt, bis der Link benutzt wird.</p></div>
  <div class="karte"><h2>Gruppen bei Beispielpraxis</h2>${check('Adresspflege')}${check('Verwaltung', false)}</div>
  <div class="karte"><h2>Kunden</h2><p class="m klein">Nur sichtbar, wer alle Kunden verwaltet.</p><div class="zeile" style="justify-content:space-between;margin-bottom:10px"><b>Beispielpraxis</b>${buttons(btn('Verschieben'), btn('Entfernen', 'r'))}</div><div class="zeile" style="justify-content:space-between"><span class="m">Beispielverein Nord · kein Zugang</span>${btn('Zugang geben')}</div></div>
  <div class="karte"><h2>Sperren</h2><p class="m klein">Meldet sofort ab. Entsperren geht jederzeit.</p>${btn('Zugang sperren', 'r')}</div>`;

const personPending = (phone) => `<p class="m">‹ Alle Benutzer</p><h1 style="font-size:26px">Mia Muster</h1><p class="m">mia.muster@example.test</p>
  <div class="karte"><h2>Anmeldung</h2><p>Noch nicht eingerichtet.</p>${buttons(btn('Einladung per E-Mail schicken', 'p'), btn('Link zum Weitergeben anzeigen'))}</div>
  <div class="karte"><h2>Gruppen bei Beispielpraxis</h2>${check('Adresspflege')}${check('Verwaltung', false)}</div>`;

// Variants that are not recommended, shown so they can be compared.
const variantList =
  kopf('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${bs('Plus')}Benutzer anlegen`, 'p')) +
  `<div class="karte"><b>Mia Muster</b><div class="m klein">mia.muster@example.test</div><p style="margin:6px 0 10px">${chip('Adresspflege')}</p><div class="zeile" style="gap:8px">${btn('Gruppen ändern')}${btn('Kunden')}${btn('Zugang zurücksetzen')}${btn('Sperren', 'r')}</div></div>`;
const variantDelete = dialog(customersHead + customer('Beispielverein Nord', '', 'Anmeldeseite: …/k/beispielverein-nord', [btn('Umbenennen'), btn('Löschen', 'r')]), `<h2>Beispielverein Nord löschen?</h2>
  <p>Alles von diesem Kunden wird sofort und endgültig gelöscht.</p>${footer(btn('Abbrechen'), btn('Löschen', 'r'))}`);
const variantPassword = dialog(users, `<h2>Benutzer anlegen</h2>
  <div class="feld"><label>Name</label><div class="inp">Mia Muster</div></div>
  <div class="feld"><label>E-Mail-Adresse</label><div class="inp">mia.muster@example.test</div></div>
  <div class="feld"><label>Startpasswort</label><div class="inp">Sommer-Wiese-Leiter-42</div><div class="m klein">Geben Sie es selbst weiter. Muss bei der ersten Anmeldung geändert werden.</div></div>
  ${footer(btn('Abbrechen'), btn('Anlegen', 'p'))}`);

const views = [
  ['01-customers', 'Kunden: neu ist „Stilllegen“', (p) => shell('Kunden', customers(false), p)],
  ['02-archive-confirm', 'Schritt 1: Stilllegen, mit Rückfrage', (p) => shell('Kunden', archiveDialog, p)],
  ['03-archived', 'Stillgelegt: zurückholen oder endgültig löschen', (p) => shell('Kunden', customers(true), p)],
  ['04-delete-confirm', 'Schritt 2: Endgültig löschen', (p) => shell('Kunden', deleteDialog, p)],
  ['05-delete-blocked', 'Löschen, während noch Mails unterwegs sind', (p) => shell('Kunden', deleteBlocked, p)],
  ['06-old-link', 'Alter Abmelde-Link nach dem Löschen', goodbye],
  ['06b-signup-paused', 'Anmeldeseite eines stillgelegten Kunden', () => seite('<h2>Eine Anmeldung ist zurzeit nicht möglich.</h2><p class="m">Bitte versuchen Sie es später noch einmal.</p>')],
  ['07-invite', 'Benutzer anlegen, wie heute mit E-Mail', (p) => shell('Personen & Rechte', inviteDialog(true), p)],
  ['08-invite-without-mail', 'Neu: Haken weg = ohne E-Mail', (p) => shell('Personen & Rechte', inviteDialog(false), p)],
  ['09-link-once', 'Ohne E-Mail: Link einmal zum Weitergeben', (p) => shell('Personen & Rechte', linkShown, p)],
  ['10-person', 'Eine Seite je Person: alles an einem Ort', (p) => shell('Personen & Rechte', person(p), p)],
  ['10b-person-pending', 'Person noch nicht eingerichtet: E-Mail oder Link', (p) => shell('Personen & Rechte', personPending(p), p)],
  ['11-reset-sent', 'Zugang zurückgesetzt', (p) => shell('Personen & Rechte', person(p, '<div class="karte" style="border-color:#15803d66">Mia Muster bekommt eine E-Mail mit einem neuen Link (48 Stunden gültig).</div>'), p)],
  ['v1-buttons-on-card', 'Variante B zu Frage 1 (nicht empfohlen): alle Knöpfe auf der Karte', (p) => shell('Personen & Rechte', variantList, p)],
  ['v2-delete-at-once', 'Variante B zu Frage 2 (nicht empfohlen): sofort löschen', (p) => shell('Kunden', variantDelete, p)],
  ['v3-start-password', 'Variante B zu Frage 6 (nicht empfohlen): Startpasswort', (p) => shell('Personen & Rechte', variantPassword, p)],
];

await render(target, views);
