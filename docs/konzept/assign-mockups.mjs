// Mockups for "assign to another customer" in docs/konzept/assign.md (draft, no product code): one sheet per view
// and device, light and dark, written to docs/bilder/assign-concept/. Invented example values only.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/assign-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, btn, buttonIcon, buttons, check, chip, dialog, footer, pageHead, render, navItem, success, table } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/assign-concept/', import.meta.url));
const shell = (section, html, phone) => app(section, html, phone, 'Beispielpraxis');

const ACTION = 'Anderem Kunden zuweisen';
const list = (items) => `<ul style="padding-left:20px;margin:0 0 12px">${items.map((i) => `<li>${i}</li>`).join('')}</ul>`;
const targetField = (value = 'Beispielclub Süd') => `<div class="field"><label>Zu welchem Kunden?</label><div class="inp sel">${value}</div></div>`;
const goes = (items) => `<p style="margin:0 0 4px"><b>Das geht mit</b></p>${list(items)}`;
const changes = (items) => `<p style="margin:0 0 4px"><b>Das ändert sich</b></p>${list(items)}`;
const present = (html) => `<div class="card" style="background:var(--soft);border-color:transparent;padding:12px 14px"><b>Bei Beispielclub Süd schon vorhanden</b><div class="small">${html}</div></div>`;
// The one dialog used for every kind of object.
const assignDialog = (behind, { title, from = 'Beispielpraxis', target: to, body, confirm = 'Zuweisen', ready = true }) =>
  dialog(behind, `<h2>${title}</h2><p class="m small">Jetzt bei ${from}</p>${targetField(to)}${body}
  ${footer(btn('Abbrechen'), btn(confirm, ready ? 'p' : 'm'))}`);
const blockedDialog = (behind, title, text, link = '') =>
  dialog(behind, `<h2>${title}</h2><div class="alert" style="margin-bottom:12px"><p><b>Geht gerade nicht.</b></p><p style="margin:0">${text}</p></div>${footer(btn('Schließen'), ...(link ? [btn(link, 'p')] : []))}`);
const row = (name, info, actions, tag = '') =>
  `<div class="card"><div class="row" style="justify-content:space-between"><div style="min-width:0"><div class="row" style="gap:8px"><b>${name}</b>${tag}</div><div class="m small">${info}</div></div>${buttons(...actions)}</div></div>`;

// Recipients: selection, one action for one or many.
const people = [['mia.muster@example.test', 'angemeldet', 'Kartenverkauf', true], ['ben@example.test', 'angemeldet', 'Sommerfest', true], ['ida@example.test', 'abgemeldet', '–', true], ['tom@example.test', 'angemeldet', '–', false]];
const recipients = (phone, { bar = true, message = '' } = {}) =>
  pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', btn(`${buttonIcon('Plus')}Empfänger hinzufügen`, 'p')) +
  message +
  (bar ? `<div class="card" style="padding:12px 16px"><div class="row" style="justify-content:space-between"><b>3 ausgewählt</b>${buttons(btn(ACTION, 'p'))}</div></div>` : '') +
  table('34px 1fr 130px 150px', [bar ? '☑' : '☐', 'Adresse', 'Status', 'Tag'], people.map(([mail, state, tag, picked]) => [bar && picked ? '☑' : '☐', `<b>${mail}</b>`, state, tag]));
const recipientsBody = `${goes(['3 Adressen mit Status, Anmeldedaten und Einwilligungs-Nachweis', 'ihre Tags (fehlende legt das System dort an)', 'Zahlen früherer Versände bleiben bei Beispielpraxis'])}
  <div class="field"><label>In welchen Newsletter?</label><div class="inp sel">Newsletter 1</div></div>
  ${present('1 Adresse (ida@example.test): wird zusammengeführt. Abgemeldet bleibt abgemeldet. <b>Zusammengeführte Einträge lassen sich nicht wieder trennen.</b>')}
  ${check('Beispielclub Süd darf diese Adressen anschreiben (Einwilligung gilt dort)', true)}`;
const recipientsDialog = (p) => assignDialog(recipients(p), { title: '3 Empfänger zuweisen', body: recipientsBody });
const recipientsDone = (p) => recipients(p, { bar: false, message: success('3 Empfänger sind jetzt bei Beispielclub Süd (1 davon mit dem vorhandenen Eintrag zusammengeführt). <a>Dort ansehen</a>') });
const recipientsBlocked = (p) => blockedDialog(recipients(p), '3 Empfänger zuweisen', '„Herbstbrief“ wird gerade an diese Adressen verschickt. Warten Sie, bis der Versand fertig ist, oder halten Sie ihn an und brechen Sie ihn ab.', 'Zum Versand');
// Without the right: a different person, and no „Kunden“/„Server“ in the sidebar.
const recipientsNoRight = (p) => recipients(p, { bar: false });
const withoutRight = (html) => html.replace(navItem('Kunden', 'Empfänger'), '').replace(navItem('Server', 'Empfänger'), '').replace('Clara Chef', 'Tom Test');
const recipientsLoading = (p) => dialog(recipients(p), `<h2>3 Empfänger zuweisen</h2>${targetField()}<div class="skeleton" style="width:55%"></div><div class="skeleton" style="width:80%;margin-top:10px"></div><div class="skeleton" style="width:70%;margin-top:10px"></div>${footer(btn('Abbrechen'), btn('Zuweisen', 'm'))}`);
const recipientsChanged = (p) => assignDialog(recipients(p), { title: '3 Empfänger zuweisen', body: `<div class="alert" style="margin-bottom:12px"><p style="margin:0"><b>Inzwischen hat sich etwas geändert.</b> Nichts wurde zugewiesen. Bitte prüfen Sie die neue Vorschau.</p></div>${present('2 Adressen werden zusammengeführt (vorher 1). Abgemeldet bleibt abgemeldet. <b>Zusammengeführte Einträge lassen sich nicht wieder trennen.</b>')}${check('Beispielclub Süd darf diese Adressen anschreiben (Einwilligung gilt dort)', false)}`, ready: false });

const chooseTarget = (p) => dialog(recipients(p), `<h2>3 Empfänger zuweisen</h2><p class="m small">Jetzt bei Beispielpraxis</p>${targetField('Bitte wählen')}<p class="m">Danach sehen Sie, was mitgeht und was sich ändert. Stillgelegte Kunden stehen nicht zur Wahl.</p>${footer(btn('Abbrechen'), btn('Zuweisen', 'm'))}`);

const recipientsLoadError = (p) => dialog(recipients(p), `<h2>3 Empfänger zuweisen</h2>${targetField()}<div class="alert" style="margin-bottom:12px"><p style="margin:0"><b>Die Vorschau konnte nicht geladen werden.</b> Nichts wurde zugewiesen.</p></div>${footer(btn('Abbrechen'), btn('Erneut versuchen', 'p'))}`);
const recipientsNoTarget = (p) => dialog(recipients(p), `<h2>3 Empfänger zuweisen</h2><p>Es gibt noch keinen anderen Kunden. Legen Sie ihn zuerst unter <a>Kunden</a> an.</p>${footer(btn('Schließen'))}`);

// Forms
const forms = pageHead('Formulare', 'Anmeldeformulare für die Website, je mit eigenem Tag.', btn(`${buttonIcon('Plus')}Neues Formular`, 'p')) +
  row('Kartenverkauf', 'Tag „Kartenverkauf“ · 214 Einträge', [btn('Bearbeiten'), btn(ACTION)], chip('freigeschaltet')) +
  row('Adventsmarkt', 'Tag „Adventsmarkt“ · 0 Einträge', [btn('Bearbeiten'), btn(ACTION)], chip('im Test'));
const formDialog = assignDialog(forms, { title: 'Formular „Kartenverkauf“ zuweisen', body: `${goes(['Formular samt Einstellungen und Tag „Kartenverkauf“', '214 Einträge mit Einwilligungs-Nachweis'])}
  ${changes(['Die Website-Einbindung braucht den Schlüssel von Beispielclub Süd. Bis dahin nimmt sie 30 Tage lang weiter an.', 'Die Adresse in Mails wird die von Beispielclub Süd.'])}
  ${present('Tag „Kartenverkauf“: die Einträge kommen dort dazu. <b>Zusammengeführte Einträge lassen sich nicht wieder trennen.</b>')}` });

// Tags
const tags = pageHead('Tags', 'Merkmale an Adressen, zum Beispiel wer sich für den Kartenverkauf vorgemerkt hat.', btn(`${buttonIcon('Plus')}Neuer Tag`, 'p')) +
  row('Kartenverkauf', '214 Personen · 1 Formular', [btn('Bearbeiten'), btn(ACTION)]) +
  row('Sommerfest', '12 Personen', [btn('Bearbeiten'), btn(ACTION)]);
const tagDialog = assignDialog(tags, { title: 'Tag „Sommerfest“ zuweisen', body: `${goes(['Tag mit seiner Bestätigungs-Mail', '12 Einträge mit Einwilligungs-Nachweis für diesen Tag', 'Adressen, die es nur wegen dieses Tags gibt (9)'])}
  ${changes(['3 Personen stehen auch in Ihrer Empfängerliste und bleiben dort; bei Beispielclub Süd entsteht ein Eintrag nur mit diesem Tag.'])}` });

// Drafts and sent campaigns
const campaigns = pageHead('Versände', 'Was verschickt wurde: Stand und Berichte.') +
  row('Herbstbrief', '12.10.2026 · 412 zugestellt', [btn('Bericht'), btn(ACTION)], chip('fertig')) +
  row('Einladung Sommerfest', 'läuft seit 10:02', [btn('Anhalten'), btn(ACTION)], chip('wird verschickt'));
const campaignDialog = assignDialog(campaigns, { title: '„Herbstbrief“ zuweisen', body: `${goes(['Betreff, Text und die 2 Fotos darin', 'Bericht mit den Zahlen (412 zugestellt, 3 Rückläufer)'])}
  ${changes(['Die einzelnen Adressen im Bericht bleiben bei Beispielpraxis: Beispielclub Süd sieht nur Zahlen.', 'Fotos in schon verschickten Mails bleiben sichtbar.'])}` });
const campaignBlocked = blockedDialog(campaigns, '„Einladung Sommerfest“ zuweisen', 'Der Versand läuft. Warten Sie, bis er fertig ist, oder halten Sie ihn an und brechen Sie ihn ab.', 'Zum Versand');

// Mail server
const mailservers = pageHead('Mailserver', 'Postausgang und Absender.', btn(`${buttonIcon('Plus')}Mailserver hinzufügen`, 'p')) +
  row('Vereinspost', 'mail.example.test · verein@example.test', [btn('Bearbeiten'), btn(ACTION)], chip('Standard')) +
  row('Zweitversand', 'smtp.example.test · info@example.test', [btn('Bearbeiten'), btn(ACTION)]);
const mailserverDialog = assignDialog(mailservers, { title: 'Mailserver „Zweitversand“ zuweisen', body: `${goes(['Server, Zugangsdaten, Absender und Versandgrenzen'])}
  ${changes(['1 Entwurf, der ihn nutzt, nimmt danach den Standard von Beispielpraxis.', 'Beispielclub Süd behält seinen Standard; „Zweitversand“ kommt dazu.', '<b>Zurückweisen stellt die Wahl im Entwurf nicht wieder her.</b>'])}` });
const mailserverBlocked = blockedDialog(mailservers, 'Mailserver „Vereinspost“ zuweisen', 'Er ist der einzige Standard des ersten Kunden. Über ihn laufen die Anmelde- und Einladungsmails. Legen Sie dort zuerst einen anderen als Standard fest.');

// Settings: domain, website connection, newsletter
const settings = pageHead('Einstellungen', 'Anmeldeseite und Versand.') +
  `<div class="card"><h2>Newsletter</h2><p class="m small">Newsletter 1 · 412 Empfänger · 18 Versände</p>${btn(ACTION)}</div>` +
  `<div class="card"><h2>Adressen</h2><p class="m small">news.beispielpraxis.example.test</p>${btn(ACTION)}</div>` +
  `<div class="card"><h2>Anmeldung über die eigene Website</h2><p class="m small">Website-Schlüssel und Bot-Schutz eingerichtet</p>${btn(ACTION)}</div>`;
const domainDialog = assignDialog(settings, { title: 'Adresse news.beispielpraxis.example.test zuweisen', body: `${changes(['Neue Mails von Beispielclub Süd nutzen diese Adresse.', 'Beispielpraxis nutzt wieder die Adresse des Newsletter-Systems.', 'Abmelde-Links in alten Mails von Beispielpraxis funktionieren weiter.'])}
  ${present('Beispielclub Süd hat schon die Adresse post.club-sued.example.test. Neue Mails nutzen die zugewiesene; die bisherige bleibt eingetragen und ihre Links funktionieren weiter.')}` });
const websiteDialog = assignDialog(settings, { title: 'Website-Anbindung zuweisen', body: `${goes(['Website-Schlüssel und Bot-Schutz-Schlüssel (die Website muss nichts ändern)'])}
  ${changes(['Neue Anmeldungen von dieser Website landen bei Beispielclub Süd.', 'Beispielpraxis hat danach keine Website-Anbindung.', '<b>Die bisherige Anbindung von Beispielclub Süd wird gelöscht. Das lässt sich nicht rückgängig machen.</b>'])}` });
const newsletterDialog = assignDialog(settings, { title: 'Newsletter von Beispielpraxis zuweisen', body: `${goes(['412 Empfänger mit Nachweisen, Tags und Formularen', '18 Versände mit Berichten und Fotos'])}
  ${present('Newsletter 1: Alles kommt dort dazu (Zusammenführen). Doppelte Adressen: 14, abgemeldet bleibt abgemeldet.')}
  ${changes(['Beispielpraxis behält einen leeren Newsletter.', '<b>Zusammenführen lässt sich nicht wieder trennen.</b>'])}
  <div class="field"><label>Zur Sicherheit „Beispielpraxis“ eintippen</label><div class="inp m">Beispielpraxis</div></div>` });

// Groups
const groups = pageHead('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', btn(`${buttonIcon('Plus')}Neue Gruppe`, 'p')) +
  row('Verwaltung', '2 Personen · alle Rechte', [btn('Bearbeiten'), btn(ACTION)]) +
  row('Kartenteam', '3 Personen · Empfänger ansehen und anlegen', [btn('Bearbeiten'), btn(ACTION)]);
const groupDialog = assignDialog(groups, { title: 'Gruppe „Kartenteam“ zuweisen', body: `${goes(['Name und Rechte der Gruppe', 'auf Wunsch die 3 Personen (sie gehören dann auch zu Beispielclub Süd)'])}
  ${check('Personen mitnehmen', true)}
  ${changes(['Bei Beispielpraxis entfällt die Gruppe; wer sonst keine Gruppe hat, kann dort nichts mehr tun.', '<b>Zurückweisen stellt die Newsletter-Auswahl der Gruppe nicht wieder her.</b>'])}` });

// Person page: groups per customer, the same dialog, and the state after the last customer was removed.
const groupChecks = (care, admin) => `${check('Kartenteam', care)}${check('Verwaltung', admin)}`;
const personHead = (tag = '') => `<p class="m">‹ Alle Personen</p><div class="row" style="gap:10px"><h1 style="font-size:26px">Mia Muster</h1>${tag}</div><p class="m">mia.muster@example.test</p>`;
const customerBlock = (name, care) => `<div style="border-top:1px solid var(--line);padding:12px 0"><div class="row" style="justify-content:space-between;margin-bottom:8px"><b>${name}</b>${buttons(btn(ACTION), btn('Entfernen', 'r'))}</div>${groupChecks(care, false)}</div>`;
const personPage = (...names) => `${personHead()}<div class="card"><h2>Kunden und Gruppen</h2>${names.map((n) => customerBlock(n, true)).join('')}<div style="border-top:1px solid var(--line);padding-top:12px">${btn(`${buttonIcon('Plus')}Kunde hinzufügen`)}</div></div>`;
const twoCustomers = personPage('Beispielpraxis', 'Beispielverein Nord');
const personDialog = assignDialog(twoCustomers, { title: 'Mia Muster zuweisen', body: `<p style="margin:0 0 4px"><b>Gruppen bei Beispielclub Süd</b></p>${groupChecks(true, false)}
  ${goes(['Anmeldung: Passwort und Passkeys bleiben, keine neue Einladung'])}
  ${changes(['Mia Muster gehört dann nicht mehr zu Beispielpraxis. Beispielverein Nord bleibt.', '<b>Zurückweisen stellt die Gruppen bei Beispielpraxis nicht wieder her.</b>'])}` });
const addCustomer = dialog(twoCustomers, `<h2>Kunde hinzufügen</h2>
  <div class="field"><label>Kunde</label><div class="inp sel">Beispielclub Süd</div></div>
  <div class="field"><label>Gruppen bei Beispielclub Süd</label>${groupChecks(true, false)}</div>
  <p class="m">Mia Muster gehört dann auch zu Beispielclub Süd. Die anderen Kunden bleiben.</p>
  ${footer(btn('Abbrechen'), btn('Hinzufügen', 'p'))}`);
const lastCustomer = dialog(personPage('Beispielpraxis'), `<h2>Mia Muster sperren?</h2>
  <p>Beispielpraxis ist der letzte Kunde. Ohne Kunde kann sich Mia Muster nicht anmelden und wird sofort abgemeldet.</p>
  <p class="m">Die Gruppen bleiben gespeichert. „Entsperren“ stellt alles wieder her.</p>
  ${footer(btn('Abbrechen'), btn('Sperren', 'r'))}`);
const personBlocked = `${personHead(chip('gesperrt', 'style="color:var(--bad);border-color:var(--bad)"'))}
  <div class="alert" style="margin-bottom:14px"><p><b>Mia Muster kann sich nicht anmelden.</b></p><p>Der letzte Kunde wurde entfernt.</p>${btn('Entsperren', 'p')}</div>
  <div class="card"><h2>Kunden und Gruppen</h2><p><b>Beispielpraxis</b> <span class="m">· gespeichert für das Entsperren</span></p><p class="m small" style="margin:0">Gruppe: Kartenteam</p></div>`;

// Not recommended: one central page for moving things.
const variantCentral = pageHead('Zuweisen', 'Objekte von einem Kunden zum anderen.') +
  `<div class="card"><div class="field"><label>Was?</label><div class="inp sel">Empfänger</div></div><div class="field"><label>Welche?</label><div class="inp m">Adresse suchen</div></div><div class="field"><label>Von</label><div class="inp sel">Beispielpraxis</div></div><div class="field"><label>Nach</label><div class="inp sel">Beispielclub Süd</div></div>${btn('Weiter', 'p')}</div>`;

const views = [
  ['z01-recipients', 'Empfänger: auswählen, dann „Anderem Kunden zuweisen“', (p) => shell('Empfänger', recipients(p), p)],
  ['z02-choose-customer', 'Schritt 1: Zielkunde wählen', (p) => shell('Empfänger', chooseTarget(p), p)],
  ['z03-preview', 'Schritt 2: Vorschau lesen, Haken setzen, „Zuweisen“', (p) => shell('Empfänger', recipientsDialog(p), p)],
  ['z04-done', 'Fertig: Rückmeldung', (p) => shell('Empfänger', recipientsDone(p), p)],
  ['z05-blocked', 'Gesperrt, solange versendet wird', (p) => shell('Empfänger', recipientsBlocked(p), p)],
  ['z06-loading', 'Vorschau lädt', (p) => shell('Empfänger', recipientsLoading(p), p)],
  ['z07-changed', 'Seit der Vorschau hat sich etwas geändert', (p) => shell('Empfänger', recipientsChanged(p), p)],
  ['z08-no-right', 'Ohne das Recht: keine Auswahl-Aktion', (p) => withoutRight(shell('Empfänger', recipientsNoRight(p), p))],
  ['z23-load-error', 'Vorschau lässt sich nicht laden', (p) => shell('Empfänger', recipientsLoadError(p), p)],
  ['z24-no-target', 'Noch kein zweiter Kunde', (p) => shell('Empfänger', recipientsNoTarget(p), p)],
  ['z10-forms', 'Formulare: Knopf je Formular', (p) => shell('Formulare', forms, p)],
  ['z11-form-dialog', 'Formular zuweisen', (p) => shell('Formulare', formDialog, p)],
  ['z12-tag-dialog', 'Tag zuweisen', (p) => shell('Tags', tagDialog, p)],
  ['z13-campaign-dialog', 'Versand (auch Entwurf) zuweisen', (p) => shell('Versände', campaignDialog, p)],
  ['z14-campaign-blocked', 'Laufender Versand: gesperrt', (p) => shell('Versände', campaignBlocked, p)],
  ['z15-mailserver-dialog', 'Mailserver zuweisen', (p) => shell('Mailserver', mailserverDialog, p)],
  ['z16-mailserver-blocked', 'Mailserver: gesperrt, weil ihn die Anmelde-Mails brauchen', (p) => shell('Mailserver', mailserverBlocked, p)],
  ['z17-settings', 'Einstellungen: Newsletter, Adresse, Website-Anbindung', (p) => shell('Einstellungen', settings, p)],
  ['z18-newsletter-dialog', 'Ganzen Newsletter zuweisen', (p) => shell('Einstellungen', newsletterDialog, p)],
  ['z19-domain-dialog', 'Adresse (Domain) zuweisen', (p) => shell('Einstellungen', domainDialog, p)],
  ['z20-website-dialog', 'Website-Anbindung zuweisen', (p) => shell('Einstellungen', websiteDialog, p)],
  ['z21-group-dialog', 'Gruppe zuweisen', (p) => shell('Personen & Rechte', groupDialog, p)],
  ['z25-person-page', 'Seite der Person: jeder Kunde mit seinen Gruppen', (p) => shell('Personen & Rechte', twoCustomers, p)],
  ['z28-person-add', 'Kunde hinzufügen', (p) => shell('Personen & Rechte', addCustomer, p)],
  ['z22-person-dialog', 'Person zuweisen (von Beispielpraxis)', (p) => shell('Personen & Rechte', personDialog, p)],
  ['z26-person-last', 'Letzten Kunden entfernen: Rückfrage', (p) => shell('Personen & Rechte', lastCustomer, p)],
  ['z27-person-blocked', 'Danach: gesperrt', (p) => shell('Personen & Rechte', personBlocked, p)],
  ['zv-central-page', 'Variante B (nicht empfohlen): eine zentrale Seite „Zuweisen“', (p) => shell('Kunden', variantCentral, p)],
];

await render(target, views);
