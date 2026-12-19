// Mockups for docs/konzept/rights.md (draft, no product code): one sheet per view and device, light and dark,
// written to docs/bilder/rights-concept/. Invented example values only. Builds on lifecycle-mockups.mjs.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/rights-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, bs, kopf, render } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/rights-concept/', import.meta.url));

const shell = (section, html, phone) => app(section, html, phone, 'Beispielpraxis');
const chip = (text, style = '') => `<span class="chip" ${style}>${text}</span>`;
const btn = (text, cls = '') => `<span class="btn ${cls}">${text}</span>`;
const off = (text) => `<span class="btn m" style="border-style:dashed">${text}</span>`;
const row = (...b) => `<div class="zeile" style="gap:8px">${b.join('')}</div>`;
const box = (on, round = false, locked = false) => `<span style="display:inline-block;width:16px;height:16px;border:1.5px ${locked ? 'dashed' : 'solid'} var(--mut);border-radius:${round ? '50%' : '4px'};vertical-align:-3px;margin-right:8px;flex:none;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff;font:700 12px/13px Arial;text-align:center' : ''}">${on ? (round ? '●' : '✓') : ''}</span>`;
const check = (label, on = false, sub = '', locked = false, round = false) => `<div style="margin:0 0 9px;display:flex;align-items:flex-start">${box(on, round, locked)}<div><span class="${locked ? 'm' : ''}">${label}</span>${sub ? `<div class="${locked ? '' : 'm'} klein">${sub}</div>` : ''}</div></div>`;
// Who is signed in and which menu entries that person has (the shared frame always shows Clara Chef with all).
const ALL_ITEMS = ['Übersicht', 'Empfänger', 'Tags', 'Entwürfe', 'Versände', 'Import', 'Personen & Rechte', 'Mailserver', 'Kunden', 'Server', 'Einstellungen'];
const LEAD_ITEMS = ['Übersicht', 'Empfänger', 'Tags', 'Versände', 'Personen & Rechte'];
const signedIn = (html, name, items) => {
  let out = html.replace('Clara Chef</span>', `${name}</span>`);
  for (const n of ALL_ITEMS.filter((i) => !items.includes(i))) out = out.replace(new RegExp(`<span class="l [^"]*"><svg(?:(?!</svg>).)*</svg>${n}</span>`, 's'), '');
  if (!items.length) out = out.replace('<small>Newsletter</small>', '').replace('<small>Verwaltung</small>', '');
  return out;
};
const dialog = (behind, html) => `${behind}<div class="schleier"><div class="dlg">${html}</div></div>`;
const footer = (...b) => `<div class="ende" style="flex-wrap:wrap">${b.join('')}</div>`;
const success = (text) => `<div class="karte" style="border-color:#15803d66">${text}</div>`;
const tabs = (active) => `<div class="zeile" style="gap:4px;background:var(--soft);border-radius:10px;padding:3px;display:inline-flex;margin-bottom:18px">${['Personen', 'Rollen', 'Protokoll'].map((t) => `<span style="padding:5px 12px;border-radius:8px;font-weight:600;${t === active ? 'background:var(--bg)' : 'color:var(--mut)'}">${t}</span>`).join('')}</div>`;

// People list
const userCard = (name, mail, roles, extra = '') => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><div class="zeile" style="gap:8px"><b>${name}</b>${extra}</div><div class="m klein">${mail}</div><div style="margin-top:6px" class="zeile">${roles}</div></div>${btn('Öffnen')}</div></div>`;
const head = (button = btn(`${bs('Plus')}Person anlegen`, 'p')) => kopf('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', button);
const users = head() + tabs('Personen') +
  userCard('Clara Chef', 'chef@example.test', chip('Verwaltung'), chip('Du') + chip('verwaltet alle Kunden')) +
  userCard('Mia Muster', 'mia.muster@example.test', chip('Redaktion'), chip('auch bei Beispielverein Nord')) +
  userCard('Tom Test', 'tom.test@example.test', chip('keine Rolle', 'style="color:var(--bad)"'));

// One page per person: extends page 10 of the lifecycle concept
const may = (yes, no) => `<div class="klein" style="margin-top:8px"><div><b>Darf:</b> ${yes}</div>${no ? `<div class="m">Darf nicht: ${no}</div>` : ''}</div>`;
const customerCard = (name, role, scope, yes, no, actions) => `<div class="karte"><b style="font-size:16px">${name}</b><div style="margin-top:8px" class="zeile">${chip(role)}<span class="m klein">${scope}</span></div>${may(yes, no)}<div class="zeile" style="gap:8px;margin-top:12px">${actions.join('')}</div></div>`;
const EDITOR_YES = 'Empfänger ansehen; Newsletter schreiben und Test-Mails schicken, auch im Chat';
const EDITOR_NO = 'verschicken, Empfänger ändern oder herunterladen, Personen verwalten';
const praxis = (actions) => customerCard('Beispielpraxis', 'Redaktion', 'Diese Rolle gilt für alle Newsletter', EDITOR_YES, EDITOR_NO, actions);
const nord = customerCard('Beispielverein Nord', 'Ansehen Vereinsnachrichten', 'Diese Rolle gilt nur für „Vereinsnachrichten“', 'Empfänger, Newsletter und Berichte ansehen', 'etwas ändern', [btn('Rollen ändern'), btn('Verschieben'), btn('Entfernen', 'r')]);
const allCustomers = (text, action) => `<div class="karte"><h2>Alle Kunden verwalten</h2><p class="m klein">${text}</p>${action}</div>`;
const header = (name, mail, message = '') => `<p class="m">‹ Alle Personen</p><h1 style="font-size:26px">${name}</h1><p class="m">${mail}</p>${message}<h2>Kunden und Rollen</h2>`;
const WHAT_ALL = 'Darf alles bei jedem Kunden, auch Kunden anlegen und löschen und die Server-Einstellungen ändern.';
const person = (message = '') => header('Mia Muster', 'mia.muster@example.test', message) +
  praxis([btn('Rollen ändern'), btn('Verschieben'), btn('Entfernen', 'r')]) + nord +
  `<p>${btn(`${bs('Plus')}Zu einem weiteren Kunden hinzufügen`)}</p>` +
  allCustomers(WHAT_ALL, btn('Alle Kunden verwalten lassen'));
const personHasAll = header('Mia Muster', 'mia.muster@example.test') + praxis([btn('Rollen ändern'), btn('Verschieben'), btn('Entfernen', 'r')]) + nord +
  allCustomers(`<b>Mia Muster verwaltet alle Kunden</b> und darf damit bei jedem Kunden alles, unabhängig von den Rollen oben.`, btn('Dieses Recht wegnehmen', 'r'));
const lastOne = header('Clara Chef', 'chef@example.test') +
  customerCard('Beispielpraxis', 'Verwaltung', 'Diese Rolle gilt für alle Newsletter', 'alles bei diesem Kunden', '', [btn('Rollen ändern')]) +
  allCustomers('<b>Sie verwalten alle Kunden.</b>', `${off('Dieses Recht wegnehmen')}<p class="klein" style="margin:8px 0 0">Geht noch nicht: Sie sind die einzige Person mit diesem Recht. Geben Sie es zuerst einer anderen Person.</p>`);

// Seen by the administration of one customer (no "all customers" right)
const access = (actions, hint = '') => `<div class="karte"><h2>Zugang</h2><div class="zeile" style="gap:8px">${actions.join('')}</div>${hint}</div>`;
const ownCustomer = header('Mia Muster', 'mia.muster@example.test') +
  praxis([btn('Rollen ändern'), btn('Entfernen', 'r')]);
const removeConfirm = dialog(ownCustomer, `<h2>Mia Muster bei Beispielpraxis entfernen?</h2>
  <p>Mia Muster kann dann bei Beispielpraxis nichts mehr ansehen oder ändern. Hat die Person keinen anderen Kunden, wird der Zugang gesperrt. Entsperren geht jederzeit.</p>${footer(btn('Abbrechen'), btn('Entfernen', 'r'))}`);
const mightier = header('Vera Vorbild', 'vera.vorbild@example.test', '<div class="karte" style="background:var(--soft)">Vera Vorbild darf mehr als Sie. Ändern, entfernen oder sperren kann das nur, wer mindestens so viel darf, zum Beispiel mit der Rolle „Verwaltung“.</div>') +
  customerCard('Beispielpraxis', 'Verwaltung', 'Diese Rolle gilt für alle Newsletter', 'alles bei diesem Kunden', '', [off('Rollen ändern'), off('Entfernen')]) +
  access([off('Zugang zurücksetzen'), off('Sperren')]);

const rolePicker = dialog(person(), `<h2>Rollen von Mia Muster bei Beispielpraxis</h2>
  ${check('Verwaltung', false, 'Darf alles bei diesem Kunden · alle Newsletter')}
  ${check('Redaktion', true, 'Newsletter schreiben und testen, nicht verschicken · alle Newsletter')}
  ${check('Adresspflege', false, 'Empfänger ansehen, hinzufügen, Adresse ändern, abmelden · alle Newsletter')}
  ${check('Nur ansehen', false, 'Empfänger, Newsletter und Berichte ansehen · alle Newsletter')}
  <p class="m klein">Mindestens eine Rolle; mehrere zählen zusammen. Für welche Newsletter eine Rolle gilt, steht in der Rolle. Für eine andere Auswahl legen Sie im Reiter „Rollen“ eine eigene Rolle an.</p>
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`);

// Roles tab (today: „Gruppen und Rechte“)
const roleCard = (name, info, members, actions) => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><b>${name}</b><div class="m klein">${info}</div><div class="klein" style="margin-top:4px">${members}</div></div>${row(...actions)}</div></div>`;
const roles = head(btn(`${bs('Plus')}Rolle anlegen`, 'p')) + tabs('Rollen') +
  roleCard('Verwaltung', 'Darf alles bei diesem Kunden · alle Newsletter', 'Clara Chef', [btn('Bearbeiten')]) +
  roleCard('Redaktion', 'Newsletter schreiben und testen, nicht verschicken · alle Newsletter', 'Mia Muster', [btn('Bearbeiten'), btn('Löschen', 'r')]) +
  roleCard('Adresspflege', 'Empfänger ansehen, hinzufügen, Adresse ändern, abmelden · alle Newsletter', 'Noch niemand', [btn('Bearbeiten'), btn('Löschen', 'r')]) +
  roleCard('Nur ansehen', 'Empfänger, Newsletter und Berichte ansehen · alle Newsletter', 'Noch niemand', [btn('Bearbeiten'), btn('Löschen', 'r')]);
const area = (title, items) => `<p style="margin:12px 0 6px" class="klein m"><b>${title}</b></p>${items.map(([l, on]) => check(l, on)).join('')}`;
const roleEditor = `<p class="m">‹ Alle Rollen</p><h1 style="font-size:26px">Redaktion</h1>
  <div class="feld"><label>Name</label><div class="inp">Redaktion</div></div>
  <div class="feld"><label>Kurze Beschreibung</label><div class="inp">Newsletter schreiben und testen, nicht verschicken</div></div>
  <div class="karte">${area('Empfänger', [['Empfänger und Übersicht ansehen', true], ['Empfänger hinzufügen (sie bekommen eine Bestätigungs-Mail)', false], ['Adresse eines Empfängers ändern (mit Bestätigungs-Mail)', false], ['Empfänger abmelden', false], ['Empfängerliste als Tabelle herunterladen', false], ['Adressen aus Mailchimp übernehmen', false]])}
  ${area('Newsletter', [['Newsletter und Berichte ansehen', true], ['Newsletter schreiben und Test-Mails an sich schicken', true], ['Newsletter freigeben (verschicken), anhalten und fortsetzen', false], ['Name eines Newsletters ändern', true], ['Kennung (Kurzname) eines Newsletters ändern', false]])}
  ${area('Assistent im Chat', [['Im Chat nachfragen', true], ['Im Chat arbeiten, soweit die Häkchen oben es erlauben', true]])}
  ${area('Verwaltung', [['Personen anlegen, sperren und Rollen geben', false], ['Rollen anlegen und ihre Rechte festlegen', false], ['Mailserver und Absender einrichten', false], ['Einstellungen ansehen', false], ['Farbe, Texte der Anmeldeseite und Website-Anbindung ändern', false]])}</div>
  <div class="karte"><h2>Für welche Newsletter</h2>${check('Alle Newsletter', true, 'auch später angelegte', false, true)}${check('Nur diese', false, '', false, true)}</div>
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`;
const roleDeleteBlocked = dialog(roles, `<h2>„Redaktion“ lässt sich noch nicht löschen</h2>
  <p>Mia Muster hat diese Rolle. Geben Sie der Person zuerst eine andere Rolle.</p>${footer(btn('Zur Person'), btn('Schließen'))}`);

// Limited administrator: may only hand out what they have. Signed in: Paula Probe, role "Teamleitung".
const tomPage = header('Nina Neu', 'nina.neu@example.test') +
  customerCard('Beispielpraxis', 'Adresspflege', 'Diese Rolle gilt für alle Newsletter', 'Empfänger ansehen, hinzufügen, Adresse ändern, abmelden', 'Newsletter schreiben', [btn('Rollen ändern'), btn('Entfernen', 'r')]);
const limited = dialog(tomPage, `<h2>Rollen von Nina Neu bei Beispielpraxis</h2>
  <p class="klein">Sie haben die Rolle „Teamleitung“ und können nur geben, was Sie selbst dürfen.</p>
  ${check('Verwaltung', false, 'Gesperrt: darf mehr als Sie.', true)}
  ${check('Redaktion', false, 'Gesperrt: Newsletter schreiben dürfen Sie selbst nicht.', true)}
  ${check('Adresspflege', true, 'Empfänger ansehen, hinzufügen, Adresse ändern, abmelden')}
  ${check('Nur ansehen', false, 'Empfänger, Newsletter und Berichte ansehen')}
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`);

// All-customers role
const afterwards = '<p class="m klein">Danach bitten wir Sie, mit Passkey oder Passwort zu bestätigen.</p>';
const give = dialog(person(), `<h2>Mia Muster alle Kunden verwalten lassen?</h2><p>Mia Muster darf dann alles bei jedem Kunden, auch Kunden löschen und Server-Einstellungen ändern.</p>${afterwards}${footer(btn('Abbrechen'), btn('Alle Kunden verwalten lassen', 'p'))}`);
const take = dialog(personHasAll, `<h2>Mia Muster das Recht für alle Kunden wegnehmen?</h2><p>Mia Muster behält die Rollen bei Beispielpraxis und Beispielverein Nord. Andere Kunden, Kunden anlegen und Server-Einstellungen sind dann gesperrt.</p>${afterwards}${footer(btn('Abbrechen'), btn('Recht wegnehmen', 'r'))}`);
const identity = (behind, text) => dialog(behind, `<h2>Bitte bestätigen Sie, dass Sie es sind</h2><p class="m">${text}</p>
  <p>${btn('Mit Passkey bestätigen', 'p')}</p><div class="feld"><label>oder mit Passwort</label><div class="inp m">Passwort</div></div>
  <p class="m klein">Die Bestätigung gilt 5 Minuten.</p>${footer(btn('Abbrechen'), btn('Mit Passwort bestätigen'))}`);

// Server page (card 043A3814)
const server = `<h1>Server</h1><p class="m">Einstellungen der ganzen Installation.</p>
  <div class="karte">${check('Assistenten-Zugang einschalten', true)}${check('Mailserver im eigenen Netz erlauben', false)}</div><p>${btn('Speichern', 'p')}</p>`;

// Loading, error, nothing assigned
const skeleton = head() + tabs('Personen') + [70, 55].map((w) => `<div class="karte"><div class="sk" style="width:${w}%;margin-bottom:10px"></div><div class="sk" style="width:${w - 20}%"></div></div>`).join('');
const loadError = head() + tabs('Personen') + `<div class="hinweis"><p>Die Personen konnten nicht geladen werden.</p>${btn('Erneut versuchen')}</div>`;
const empty = `<h1>Noch nichts freigegeben</h1><div class="karte"><p>Ihr Zugang hat bei Beispielpraxis keine Rolle.</p><p class="m" style="margin:0">Bitten Sie Clara Chef (Rolle „Verwaltung“), Ihnen eine zu geben.</p></div>`;

// Variant that is not recommended
const variantMatrix = head() + `<div class="karte" style="overflow:auto"><table style="border-collapse:collapse;font-size:12px"><tr>${['Person', 'ansehen', 'anlegen', 'ändern', 'abmelden', 'export', 'schreiben', 'freigeben', 'Server', 'Personen'].map((h) => `<th style="padding:6px;text-align:left">${h}</th>`).join('')}</tr>${['Clara Chef', 'Mia Muster', 'Tom Test'].map((n, i) => `<tr><td style="padding:6px;white-space:nowrap">${n}</td>${Array.from({ length: 9 }, (_, j) => `<td style="padding:6px">${box(i === 0 || (i === 1 && (j === 0 || j === 5)))}</td>`).join('')}</tr>`).join('')}</table></div>`;

const views = [
  ['01-users', 'Liste: Rolle je Person, „alle Kunden“ sichtbar', (p) => shell('Personen & Rechte', users, p)],
  ['02-person', 'Seite je Person: je Kunde die Rolle und was sie darf', (p) => shell('Personen & Rechte', person(), p)],
  ['03-role-picker', 'Rollen bei einem Kunden ändern', (p) => shell('Personen & Rechte', rolePicker, p)],
  ['04-saved', 'Gespeichert', (p) => shell('Personen & Rechte', person(success('Mia Muster hat bei Beispielpraxis jetzt die Rolle „Redaktion“.')), p)],
  ['04b-save-failed', 'Speichern fehlgeschlagen', (p) => shell('Personen & Rechte', person('<div class="hinweis" style="margin-bottom:14px">Die Rolle wurde nicht gespeichert. Es wurde nichts geändert. Bitte versuchen Sie es noch einmal.</div>'), p)],
  ['05-roles', 'Reiter „Rollen“: fertige Vorlagen, umbenennen und löschen', (p) => shell('Personen & Rechte', roles, p)],
  ['06-role-editor', 'Eine Rolle bearbeiten', (p) => shell('Personen & Rechte', roleEditor, p)],
  ['07-role-delete-blocked', 'Löschen, solange jemand die Rolle hat', (p) => shell('Personen & Rechte', roleDeleteBlocked, p)],
  ['08-limited', 'Paula Probe (Teamleitung) gibt Nina Neu eine Rolle: nur, was sie selbst darf', (p) => signedIn(shell('Personen & Rechte', limited, p), 'Paula Probe', LEAD_ITEMS)],
  ['09-all-customers', '„Alle Kunden verwalten“ geben, mit Rückfrage', (p) => shell('Personen & Rechte', give, p)],
  ['09b-has-all', 'Person, die alle Kunden verwaltet: Recht wieder wegnehmen', (p) => shell('Personen & Rechte', personHasAll, p)],
  ['09c-take-confirm', 'Wegnehmen, mit Rückfrage', (p) => shell('Personen & Rechte', take, p)],
  ['10-last-one', 'Die letzte solche Person: Knopf gesperrt, mit Grund', (p) => shell('Personen & Rechte', lastOne, p)],
  ['11-confirm-server', 'Server: Bestätigen mit Passkey oder Passwort wie überall', (p) => shell('Server', identity(server, 'Sie ändern Einstellungen der ganzen Installation.'), p)],
  ['12-loading', 'Beim Laden', (p) => shell('Personen & Rechte', skeleton, p)],
  ['13-load-error', 'Laden fehlgeschlagen', (p) => shell('Personen & Rechte', loadError, p)],
  ['14-no-role', 'Ohne Rolle', (p) => signedIn(shell('Übersicht', empty, p), 'Tom Test', [])],
  ['15-own-customer', 'So sieht die Verwaltung eines Kunden die Person (Anna Admin, nur Beispielpraxis)', (p) => signedIn(shell('Personen & Rechte', ownCustomer, p), 'Anna Admin', ALL_ITEMS.filter((i) => !['Kunden', 'Server'].includes(i)))],
  ['16-remove-confirm', 'Bei diesem Kunden entfernen, mit Rückfrage', (p) => signedIn(shell('Personen & Rechte', removeConfirm, p), 'Anna Admin', ALL_ITEMS.filter((i) => !['Kunden', 'Server'].includes(i)))],
  ['17-more-rights', 'Person darf mehr als man selbst: Knöpfe gesperrt, mit Grund', (p) => signedIn(shell('Personen & Rechte', mightier, p), 'Paula Probe', LEAD_ITEMS)],
  ['v1-matrix', 'Variante B (nicht empfohlen): eine große Ankreuz-Tabelle', (p) => shell('Personen & Rechte', variantMatrix, p)],
];

await render(target, views);
