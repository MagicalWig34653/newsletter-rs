// Mockups for docs/konzept/customers-users.md (concept only, no product code). Invented example values only.
// Writes one sheet per view (desktop and phone, light and dark) plus single shots for the steps in the PDF.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/customers-users-mockups.mjs
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { app, btn, buttonIcon, buttons, check, chip, css, dialog, footer, pageHead, publicPage, success } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/customers-users-concept/', import.meta.url));

const shell = (section, html, phone, customer = 'Beispielpraxis') => app(section, html, phone, customer);
const paused = chip('stillgelegt', 'style="color:var(--bad);border-color:var(--bad)"');

// Customers
const customersHead = pageHead('Kunden', 'Jeder Kunde hat eigene Empfänger, Newsletter, Mailserver, Personen und eine eigene Anmeldeseite.', btn(`${buttonIcon('Plus')}Neuer Kunde`, 'p'));
const customer = (name, state, info, actions) => `<div class="card"><div class="row" style="justify-content:space-between"><div style="min-width:0"><div class="row" style="gap:8px"><b>${name}</b>${state}</div><div class="m small">${info}</div></div>${buttons(...actions)}</div></div>`;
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
  <p>Ab sofort:</p><ul style="padding-left:20px;margin:0 0 12px"><li>keine neuen Anmeldungen</li><li>keine Versände, auch geplante nicht</li><li>Personen dieses Kunden können dort nichts mehr ansehen oder ändern</li></ul>
  <p>Abmelde-Links in alten Mails gehen weiter. Sie können den Kunden jederzeit wieder einschalten.</p>
  ${footer(btn('Abbrechen'), btn('Stilllegen', 'r'))}`);
const disabled = (label) => `<span class="btn r" style="opacity:.45">${label}</span>`;
const deleteDialog = ({ typed = 'Beispielverein Nord', hint = '', error = '' } = {}) => dialog(customers(true), `<h2>Beispielverein Nord endgültig löschen?</h2>
  ${error}<p><b>Das lässt sich nicht rückgängig machen.</b> Gelöscht werden:</p>
  <ul style="padding-left:20px;margin:0 0 12px"><li>412 Empfänger samt Einwilligungs-Nachweisen</li><li>18 Versände, Entwürfe, Berichte und Fotos</li><li>Formulare, Tags, Mailserver und Website-Schlüssel</li><li>2 Personen, die es nur hier gibt: Tom Test, Ida Idee</li></ul>
  <p>${btn('Nachweise herunterladen')}<br><span class="m small">Bitte vorher sichern und dem Kunden geben.</span></p>
  <div class="field"><label>Zur Sicherheit den Namen eintippen</label><div class="inp">${typed}</div>${hint}</div>
  ${footer(btn('Abbrechen'), hint ? disabled('Endgültig löschen') : btn('Endgültig löschen', 'r'))}`);
const deleteMismatch = deleteDialog({ typed: 'Beispielverein', hint: '<div class="small" style="color:var(--bad);margin-top:5px">Der Name stimmt noch nicht überein: Beispielverein Nord</div>' });
const deleteFailed = deleteDialog({ error: '<div class="alert" style="margin-bottom:12px"><b>Das Löschen hat nicht geklappt.</b> Es wurde nichts gelöscht. Bitte versuchen Sie es noch einmal.</div>' });
const deleteBlocked = dialog(customers(true), `<h2>Noch nicht löschbar</h2>
  <p>Beim Stilllegen wurde ein Versand bei Beispielverein Nord gestoppt. Ein paar Mails, die da schon auf dem Weg waren, werden noch verschickt.</p>
  <p class="m">Bitte in ein paar Minuten noch einmal versuchen.</p>${footer(btn('Schließen'))}`);
const deleted = customersHead + success('Beispielverein Nord wurde gelöscht: 412 Empfänger und 2 Personen wurden entfernt.') + firstCustomer + otherCustomer;
const onlyFirst = customersHead + firstCustomer + '<div class="card empty"><p><b>Noch kein weiterer Kunde.</b></p><p class="m">Ein neuer Kunde bekommt eigene Empfänger und Newsletter.</p></div>';
const goodbye = () => publicPage('<h2>Diese Adresse bekommt keine Mails mehr.</h2><p class="m">Den Newsletter, aus dem dieser Link stammt, gibt es nicht mehr. Sie müssen nichts tun.</p>', '');

const pausedMember = `<div class="center"><div class="card"><h2>Beispielverein Nord ist stillgelegt.</h2><p class="m">Sie können hier zurzeit nichts ansehen oder ändern. Fragen dazu beantwortet Ihnen Beispielpraxis.</p>${btn('Abmelden')}</div></div>`;
const loading = customersHead + [1, 2, 3].map(() => '<div class="card"><div class="skeleton" style="width:45%"></div><div class="skeleton" style="width:70%;margin-top:10px"></div></div>').join('');
const loadError = `${customersHead}<div class="alert"><p><b>Die Kunden konnten nicht geladen werden.</b></p><p class="m">Bitte prüfen Sie Ihre Verbindung.</p>${btn('Erneut versuchen')}</div>`;
const noAccess = '<div class="card empty"><p><b>Nicht freigegeben.</b></p><p class="m">Kunden sieht und ändert nur, wer alle Kunden verwaltet.</p></div>';

// People
const userCard = (name, mail, tag, info) => `<div class="card"><div class="row" style="justify-content:space-between"><div style="min-width:0"><div class="row" style="gap:8px"><b>${name}</b>${tag}</div><div class="m small">${mail}</div><div style="margin-top:6px">${chip(info)}</div></div>${btn('Öffnen')}</div></div>`;
const users = (message = '', miaTag = chip('noch nicht eingerichtet')) =>
  pageHead('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${buttonIcon('Plus')}Person anlegen`, 'p')) +
  message +
  userCard('Clara Chef', 'chef@example.test', chip('Du'), 'Verwaltung') +
  userCard('Mia Muster', 'mia.muster@example.test', miaTag, 'Adresspflege');
const fields = `<div class="field"><label>Name</label><div class="inp">Mia Muster</div></div>
  <div class="field"><label>E-Mail-Adresse</label><div class="inp">mia.muster@example.test</div></div>`;
const groups = (care = true, admin = false) => `${check('Adresspflege', care)}${check('Verwaltung', admin)}`;
const inviteDialog = (sendMail) => dialog(users(), `<h2>Person anlegen</h2>
  ${fields}
  <div class="field"><label>Gruppen</label>${groups()}</div>
  <div class="field"><label>Einladung</label>${check('Per E-Mail schicken', sendMail)}<div class="m small">${sendMail ? 'Die Person bekommt einen Link, um Passwort oder Passkey einzurichten.' : 'Sie bekommen den Link gleich angezeigt und geben ihn selbst weiter.'}</div></div>
  ${footer(btn('Abbrechen'), btn(sendMail ? 'Anlegen und einladen' : 'Anlegen ohne E-Mail', 'p'))}`);
const linkShown = dialog(users(), `<h2>Mia Muster ist angelegt</h2>
  <p>Es ging keine E-Mail raus. Geben Sie diesen Link nur Mia Muster selbst. Wer ihn öffnet, richtet den Zugang ein.</p>
  <div class="field"><div class="inp" style="word-break:break-all">https://newsletter.example.test/verwaltung/einrichten?token=beispiel-4f9c2a</div></div>
  <p class="m small">48 Stunden gültig, einmal benutzbar. Verloren? Auf der Seite der Person zeigen Sie einen neuen an.</p>
  <p class="m small">Am sichersten ohne E-Mail: einen Passkey einrichten. Mit Passwort braucht ein neues Gerät sonst einen Code per E-Mail.</p>
  ${footer(btn('Link kopieren', 'p'), btn('Fertig'))}`);

const invited = users(success('Mia Muster ist angelegt und bekommt eine E-Mail mit dem Link (48 Stunden gültig).'));
const inviteFailed = users('<div class="alert" style="margin-bottom:14px"><p><b>Mia Muster ist angelegt, aber die E-Mail ging nicht raus.</b></p><p class="m">Schicken Sie sie später noch einmal oder geben Sie den Link selbst weiter.</p><span class="btn">Mia Muster öffnen</span></div>');
const knownPerson = users(success('Mia Muster hat schon einen Zugang bei einem anderen Kunden und gehört jetzt auch zu Beispielpraxis. Es braucht keinen Link, die Anmeldung bleibt wie bisher.'), '');

const personHead = (name = 'Mia Muster', mail = 'mia.muster@example.test', tag = '') => `<p class="m">‹ Alle Personen</p><div class="row" style="gap:10px"><h1 style="font-size:26px">${name}</h1>${tag}</div><p class="m">${mail}</p>`;
const linkHint = 'Die Person bekommt einen Link per E-Mail und richtet damit ein neues Passwort oder einen neuen Passkey ein. Bis dahin gilt der alte Zugang, danach nicht mehr.';
const loginCard = (hint = linkHint) => `<div class="card"><h2>Anmeldung</h2><p>Eingerichtet, zuletzt angemeldet am 17.12.2026.</p>${btn('Zugang zurücksetzen')}<p class="m small" style="margin:8px 0 0">${hint}</p></div>`;
// Customers and groups come with the person page of card 8466046A; shown here only as context.
const customerCard = `<div class="card"><h2>Kunden und Gruppen</h2><b>Beispielpraxis</b><div style="margin-top:8px">${groups()}</div></div>`;
const blockCard = `<div class="card"><h2>Sperren</h2><p class="m small">Meldet sofort ab. Entsperren geht jederzeit.</p>${btn('Zugang sperren', 'r')}</div>`;
const person = (message = '') => `${personHead()}${message}${loginCard()}${customerCard}${blockCard}`;
const personPending = `${personHead()}
  <div class="card"><h2>Anmeldung</h2><p>Noch nicht eingerichtet.</p>${buttons(btn('Einladung per E-Mail schicken', 'p'), btn('Link zum Weitergeben anzeigen'))}</div>
  ${customerCard}${blockCard}`;
const resetSent = person(success('Mia Muster bekommt eine E-Mail mit einem neuen Link (48 Stunden gültig).'));
const resetPasskeyOnly = `${personHead('Ben Beispiel', 'ben@example.test', chip('verwaltet alle Kunden'))}
  ${loginCard('Die Person bekommt einen Link per E-Mail und richtet damit einen neuen Passkey ein. Ein Passwort geht bei Personen, die alle Kunden verwalten, nur mit zweiter Stufe. Bis dahin gilt der alte Zugang, danach nicht mehr.')}`;
const resetFailed = person('<div class="alert" style="margin-bottom:14px"><p><b>Die E-Mail konnte nicht verschickt werden.</b></p><p class="m">Der alte Zugang gilt weiter. Bitte prüfen Sie den Mailserver.</p><span class="btn">Erneut versuchen</span></div>');

// Variants that are not recommended, shown so they can be compared.
const variantDelete = dialog(customersHead + customer('Beispielverein Nord', '', 'Anmeldeseite: …/k/beispielverein-nord', [btn('Umbenennen'), btn('Löschen', 'r')]), `<h2>Beispielverein Nord löschen?</h2>
  <p>Alles von diesem Kunden wird sofort und endgültig gelöscht.</p>${footer(btn('Abbrechen'), btn('Löschen', 'r'))}`);
const variantPassword = dialog(users(), `<h2>Person anlegen</h2>
  ${fields}
  <div class="field"><label>Startpasswort</label><div class="inp">Sommer-Wiese-Leiter-42</div><div class="m small">Geben Sie es selbst weiter. Muss bei der ersten Anmeldung geändert werden.</div></div>
  ${footer(btn('Abbrechen'), btn('Anlegen', 'p'))}`);

const customersView = (html) => (p) => shell('Kunden', html, p);
const peopleView = (html) => (p) => shell('Personen & Rechte', html, p);
const signupPaused = () => publicPage('<h2>Eine Anmeldung ist zurzeit nicht möglich.</h2><p class="m">Bitte versuchen Sie es später noch einmal.</p>', 'Beispielverein Nord');
// [file, title, html(isPhone), shown as a step in the main part of the PDF]
const views = [
  ['a1-archive', 'Kunde stilllegen: Rückfrage', customersView(archiveDialog), true],
  ['a2-archived', 'Stillgelegt: wieder einschalten oder endgültig löschen', customersView(customers(true)), true],
  ['a3-delete', 'Endgültig löschen: Rückfrage mit Namen', customersView(deleteDialog()), true],
  ['a4-deleted', 'Kunde gelöscht', customersView(deleted), true],
  ['a5-delete-mismatch', 'Löschen: Name stimmt noch nicht', customersView(deleteMismatch)],
  ['a6-delete-waiting', 'Löschen, während noch Mails auf dem Weg sind', customersView(deleteBlocked)],
  ['a7-delete-failed', 'Löschen hat nicht geklappt', customersView(deleteFailed)],
  ['a8-only-first', 'Nur der erste Kunde (leer)', customersView(onlyFirst)],
  ['a9-signup-paused', 'Anmeldeseite des stillgelegten Kunden', signupPaused],
  ['a10-member-paused', 'Person des stillgelegten Kunden meldet sich an', () => pausedMember],
  ['a11-old-link', 'Alter Abmelde-Link nach dem Löschen', goodbye],
  ['a12-loading', 'Kunden: lädt', customersView(loading)],
  ['a13-load-error', 'Kunden: Laden fehlgeschlagen', customersView(loadError)],
  ['a14-no-access', 'Kunden ohne das Recht', customersView(noAccess)],
  ['b1-add', 'Person anlegen, Haken weg: ohne E-Mail', peopleView(inviteDialog(false)), true],
  ['b2-link', 'Person angelegt: Link zum Weitergeben', peopleView(linkShown), true],
  ['b3-pending', 'Noch nicht eingerichtet: E-Mail oder Link', peopleView(personPending), true],
  ['b4-add-with-mail', 'Person anlegen mit E-Mail (Standard, wie heute)', peopleView(inviteDialog(true))],
  ['b5-invited', 'Person angelegt, E-Mail ist unterwegs', peopleView(invited)],
  ['b6-mail-failed', 'Person angelegt, E-Mail ging nicht raus', peopleView(inviteFailed)],
  ['b7-known-person', 'Person hat schon einen Zugang', peopleView(knownPerson)],
  ['c1-person', 'Seite der Person: Zugang zurücksetzen', peopleView(person()), true],
  ['c2-reset-sent', 'Zugang zurückgesetzt', peopleView(resetSent), true],
  ['c3-reset-passkey-only', 'Zurücksetzen, wenn kein Passwort erlaubt ist', peopleView(resetPasskeyOnly)],
  ['c4-reset-failed', 'Zurücksetzen: E-Mail ging nicht raus', peopleView(resetFailed)],
  ['v1-delete-at-once', 'Variante B zu Frage 1 (nicht empfohlen): sofort löschen', customersView(variantDelete)],
  ['v2-start-password', 'Variante B zu Frage 5 (nicht empfohlen): Startpasswort', peopleView(variantPassword)],
];

mkdirSync(`${target}steps`, { recursive: true });
const browser = await chromium.launch();
const tooWide = [];
for (const [file, title, html, isStep] of views) {
  const shots = {};
  for (const [device, width, height] of [['desktop', 900, 640], ['phone', 390, 780]]) {
    const phone = device === 'phone';
    for (const scheme of ['light', 'dark']) {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2 });
      await page.setContent(`<meta charset="utf-8"><style>${css}</style><body class="${device} ${scheme}">${html(phone)}</body>`);
      const dialogCut = await page.evaluate(() => { const d = document.querySelector('.dlg'); return d && d.getBoundingClientRect().bottom > innerHeight; });
      if (dialogCut) await page.setViewportSize({ width, height: Math.ceil(await page.evaluate(() => document.querySelector('.dlg').getBoundingClientRect().bottom)) + 28 });
      if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) tooWide.push(`${file} ${device} ${scheme}`);
      const image = await page.screenshot({ fullPage: !(await page.$('.scrim')) });
      shots[`${device}-${scheme}`] = image.toString('base64');
      if (isStep && ((phone && scheme === 'dark') || (!phone && scheme === 'light'))) await page.screenshot({ path: `${target}steps/${file}-${device}.png`, fullPage: !(await page.$('.scrim')) });
      await page.close();
    }
  }
  const figure = (key, label, width) => `<figure style="margin:0"><figcaption style="font-size:15px;margin-bottom:4px">${label}</figcaption><img style="display:block;width:${width}px" src="data:image/png;base64,${shots[key]}"></figure>`;
  const sheet = await browser.newPage({ viewport: { width: 1770, height: 100 }, deviceScaleFactor: 1.25 });
  await sheet.setContent(`<meta charset="utf-8"><body style="margin:0;padding:20px;background:#d9d9de;color:#111;font:bold 24px -apple-system,Arial">
    <div style="margin-bottom:12px">${title}</div><div style="display:flex;gap:20px;align-items:flex-start">
    <div style="display:grid;gap:14px">${figure('desktop-light', 'Rechner, hell', 900)}${figure('desktop-dark', 'Rechner, dunkel', 900)}</div>
    ${figure('phone-light', 'Handy, hell', 390)}${figure('phone-dark', 'Handy, dunkel', 390)}</div>`);
  await sheet.screenshot({ path: `${target}${file}.png`, fullPage: true });
  await sheet.close();
}
await browser.close();
console.log(`${views.length} sheets, too wide: ${tooWide.join(', ') || 'none'}`);
