// Mockups for docs/konzept/rights.md (draft, no product code): one sheet per view and device, light and dark,
// written to docs/bilder/rights-concept/. Invented example values only. Builds on lifecycle-mockups.mjs.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/rights-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, bs, kopf, render } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/rights-concept/', import.meta.url));

const shell = (section, html, phone) => app(section, html, phone, 'Beispielpraxis');
const chip = (text, style = '') => `<span class="chip" ${style}>${text}</span>`;
const btn = (text, cls = '') => `<span class="btn ${cls}">${text}</span>`;
const off = (text) => `<span class="btn m" style="opacity:.45">${text}</span>`;
const row = (...b) => `<div class="zeile" style="gap:8px">${b.join('')}</div>`;
const box = (on) => `<span style="display:inline-block;width:16px;height:16px;border:1px solid var(--line);border-radius:4px;vertical-align:-3px;margin-right:8px;flex:none;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff;font:700 12px/15px Arial;text-align:center' : ''}">${on ? '✓' : ''}</span>`;
const check = (label, on = false, sub = '', disabled = false) => `<div style="margin:0 0 9px;display:flex;align-items:flex-start;${disabled ? 'opacity:.45' : ''}">${box(on)}<div>${label}${sub ? `<div class="m klein">${sub}</div>` : ''}</div></div>`;
const dialog = (behind, html) => `${behind}<div class="schleier"><div class="dlg">${html}</div></div>`;
const footer = (...b) => `<div class="ende" style="flex-wrap:wrap">${b.join('')}</div>`;
const success = (text) => `<div class="karte" style="border-color:#15803d66">${text}</div>`;
const tabs = (active) => `<div class="zeile" style="gap:4px;background:var(--soft);border-radius:10px;padding:3px;display:inline-flex;margin-bottom:18px">${['Benutzer', 'Rollen', 'Protokoll'].map((t) => `<span style="padding:5px 12px;border-radius:8px;font-weight:600;${t === active ? 'background:var(--bg)' : 'color:var(--mut)'}">${t}</span>`).join('')}</div>`;

// People list
const userCard = (name, mail, roles, extra = '') => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><div class="zeile" style="gap:8px"><b>${name}</b>${extra}</div><div class="m klein">${mail}</div><div style="margin-top:6px" class="zeile">${roles}</div></div>${btn('Öffnen')}</div></div>`;
const head = (button = btn(`${bs('Plus')}Benutzer anlegen`, 'p')) => kopf('Personen &amp; Rechte', 'Wer die Verwaltung nutzen darf und was.', button);
const users = head() + tabs('Benutzer') +
  userCard('Clara Chef', 'chef@example.test', chip('Verwaltung'), chip('Du') + chip('verwaltet alle Kunden')) +
  userCard('Mia Muster', 'mia.muster@example.test', chip('Redaktion'), chip('auch bei Beispielverein Nord')) +
  userCard('Tom Test', 'tom.test@example.test', chip('keine Rolle', 'style="color:var(--bad)"'));

// One page per person: extends page 10 of the lifecycle concept
const may = (yes, no) => `<div class="klein" style="margin-top:8px"><div><b>Darf:</b> ${yes}</div>${no ? `<div class="m">Darf nicht: ${no}</div>` : ''}</div>`;
const customerCard = (name, roles, yes, no, newsletters) => `<div class="karte"><div class="zeile" style="justify-content:space-between"><b style="font-size:16px">${name}</b></div><div style="margin-top:8px" class="zeile">${roles}<span class="m klein">${newsletters}</span></div>${may(yes, no)}<div class="zeile" style="gap:8px;margin-top:12px">${btn('Rollen ändern')}${btn('Verschieben')}${btn('Entfernen', 'r')}</div></div>`;
const person = (message = '') => `<p class="m">‹ Alle Benutzer</p><h1 style="font-size:26px">Mia Muster</h1><p class="m">mia.muster@example.test</p>${message}
  <h2>Kunden und Rollen</h2>
  ${customerCard('Beispielpraxis', chip('Redaktion'), 'Empfänger ansehen, Newsletter schreiben, Test-Mails an sich schicken', 'freigeben, Personen verwalten', 'Alle Newsletter')}
  ${customerCard('Beispielverein Nord', chip('Nur ansehen'), 'Empfänger, Newsletter und Berichte ansehen', 'etwas ändern', 'Nur „Vereinsnachrichten“')}
  <p>${btn(`${bs('Plus')}Zu einem weiteren Kunden hinzufügen`)}</p>
  <div class="karte"><h2>Alle Kunden verwalten</h2><p class="m klein">Darf alles bei jedem Kunden, auch Kunden anlegen und löschen und die Server-Einstellungen ändern.</p>${btn('Diese Person dazu machen')}</div>
  <p class="m klein">Darunter wie im Lebenszyklus-Konzept: Anmeldung (Zugang zurücksetzen) und Sperren.</p>`;

const rolePicker = dialog(person(), `<h2>Rollen bei Beispielpraxis</h2>
  ${check('Verwaltung', false, 'Darf alles bei diesem Kunden')}
  ${check('Redaktion', true, 'Schreibt Newsletter und testet, gibt nicht frei')}
  ${check('Adresspflege', false, 'Empfänger ansehen, hinzufügen, ändern und abmelden')}
  ${check('Nur ansehen', false, 'Empfänger, Newsletter und Berichte ansehen')}
  <p class="m klein">Mehrere Rollen zählen zusammen. Die Rollen gelten nur bei Beispielpraxis.</p>
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`);

// Roles tab (today: „Gruppen und Rechte“)
const roleCard = (name, info, members, actions) => `<div class="karte"><div class="zeile" style="justify-content:space-between"><div style="min-width:0"><b>${name}</b><div class="m klein">${info}</div><div class="klein" style="margin-top:4px">${members}</div></div>${row(...actions)}</div></div>`;
const roles = head(btn(`${bs('Plus')}Rolle anlegen`, 'p')) + tabs('Rollen') +
  roleCard('Verwaltung', 'Darf alles bei diesem Kunden', 'Clara Chef', [btn('Bearbeiten')]) +
  roleCard('Redaktion', 'Schreibt Newsletter und testet, gibt nicht frei', 'Mia Muster', [btn('Bearbeiten'), btn('Löschen', 'r')]) +
  roleCard('Adresspflege', 'Empfänger ansehen, hinzufügen, ändern und abmelden', 'Noch niemand', [btn('Bearbeiten'), btn('Löschen', 'r')]) +
  roleCard('Nur ansehen', 'Empfänger, Newsletter und Berichte ansehen', 'Noch niemand', [btn('Bearbeiten'), btn('Löschen', 'r')]);
const area = (title, items) => `<p style="margin:12px 0 6px" class="klein m"><b>${title}</b></p>${items.map(([l, on, dis]) => check(l, on, '', dis)).join('')}`;
const roleEditor = `<p class="m">‹ Alle Rollen</p><h1 style="font-size:26px">Redaktion</h1>
  <div class="feld"><label>Name</label><div class="inp">Redaktion</div></div>
  <div class="feld"><label>Kurze Beschreibung</label><div class="inp">Schreibt Newsletter und testet, gibt nicht frei</div></div>
  <div class="karte">${area('Empfänger', [['Empfänger und Übersicht ansehen', true], ['Empfänger hinzufügen', false], ['Empfänger abmelden', false]])}
  ${area('Newsletter', [['Newsletter und Berichte ansehen', true], ['Newsletter schreiben und Test-Mails an sich schicken', true], ['Newsletter freigeben, anhalten und fortsetzen', false]])}
  <p class="m klein">Weitere Bereiche: Einrichtung, Personen, Chat.</p></div>
  <div class="karte"><h2>Für welche Newsletter</h2>${check('Alle Newsletter', true, 'auch später angelegte')}${check('Nur diese', false)}</div>
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`;
const roleDeleteBlocked = dialog(roles, `<h2>„Redaktion“ lässt sich noch nicht löschen</h2>
  <p>Mia Muster hat diese Rolle. Geben Sie der Person zuerst eine andere Rolle.</p>${footer(btn('Zur Person'), btn('Schließen'))}`);

// Limited administrator: may only hand out what they have
const limited = dialog(users, `<h2>Rollen bei Beispielpraxis</h2>
  ${check('Verwaltung', false, 'Darf mehr als Sie selbst. Das kann nur jemand mit dieser Rolle vergeben.', true)}
  ${check('Redaktion', false, 'Darf mehr als Sie selbst (Newsletter schreiben).', true)}
  ${check('Adresspflege', true, 'Empfänger ansehen, hinzufügen, ändern und abmelden')}
  ${check('Nur ansehen', false, 'Empfänger, Newsletter und Berichte ansehen')}
  ${footer(btn('Abbrechen'), btn('Speichern', 'p'))}`);

// All-customers role
const confirmAll = (title, text, action) => dialog(person(), `<h2>${title}</h2><p>${text}</p>
  <p class="m klein">Danach bitten wir Sie, mit Passkey oder Passwort zu bestätigen.</p>${footer(btn('Abbrechen'), btn(action, 'p'))}`);
const identity = (behind, text) => dialog(behind, `<h2>Bitte bestätigen Sie, dass Sie es sind</h2><p class="m">${text}</p>
  <p>${btn('Mit Passkey bestätigen', 'p')}</p><div class="feld"><label>oder mit Passwort</label><div class="inp m">Passwort</div></div>
  <p class="m klein">Die Bestätigung gilt 5 Minuten.</p>${footer(btn('Abbrechen'), btn('Mit Passwort bestätigen'))}`);

// Server page (card 043A3814)
const server = `<h1>Server</h1><p class="m">Einstellungen der ganzen Installation.</p>
  <div class="karte">${check('Assistenten-Zugang einschalten', true)}${check('Mailserver im eigenen Netz erlauben', false)}</div><p>${btn('Speichern', 'p')}</p>`;

// Loading, error, nothing assigned
const skeleton = head() + tabs('Benutzer') + [70, 55].map((w) => `<div class="karte"><div class="sk" style="width:${w}%;margin-bottom:10px"></div><div class="sk" style="width:${w - 20}%"></div></div>`).join('');
const loadError = head() + tabs('Benutzer') + `<div class="hinweis"><p>Die Personen konnten nicht geladen werden.</p>${btn('Erneut versuchen')}</div>`;
const empty = `<h1>Noch nichts freigegeben</h1><div class="karte"><p>Ihr Zugang hat bei Beispielpraxis keine Rolle.</p><p class="m" style="margin:0">Bitten Sie eine Person mit der Rolle „Verwaltung“, Ihnen eine zu geben: Clara Chef.</p></div>`;

// Variant that is not recommended
const variantMatrix = head() + `<div class="karte" style="overflow:auto"><table style="border-collapse:collapse;font-size:12px"><tr>${['Person', 'ansehen', 'anlegen', 'ändern', 'abmelden', 'export', 'schreiben', 'freigeben', 'Server', 'Personen'].map((h) => `<th style="padding:6px;text-align:left">${h}</th>`).join('')}</tr>${['Clara Chef', 'Mia Muster', 'Tom Test'].map((n, i) => `<tr><td style="padding:6px;white-space:nowrap">${n}</td>${Array.from({ length: 9 }, (_, j) => `<td style="padding:6px">${box(i === 0 || (i === 1 && j < 2))}</td>`).join('')}</tr>`).join('')}</table></div>`;

const views = [
  ['01-users', 'Liste: Rolle je Person, „alle Kunden“ sichtbar', (p) => shell('Personen & Rechte', users, p)],
  ['02-person', 'Seite je Person: je Kunde die Rolle und was sie darf', (p) => shell('Personen & Rechte', person(), p)],
  ['03-role-picker', 'Rollen bei einem Kunden ändern', (p) => shell('Personen & Rechte', rolePicker, p)],
  ['04-saved', 'Gespeichert', (p) => shell('Personen & Rechte', person(success('Mia Muster hat bei Beispielpraxis jetzt die Rolle „Redaktion“.')), p)],
  ['04b-save-failed', 'Speichern fehlgeschlagen', (p) => shell('Personen & Rechte', person('<div class="hinweis" style="margin-bottom:14px">Die Rolle wurde nicht gespeichert. Es wurde nichts geändert. Bitte versuchen Sie es noch einmal.</div>'), p)],
  ['05-roles', 'Reiter „Rollen“: fertige Vorlagen, umbenennen und löschen', (p) => shell('Personen & Rechte', roles, p)],
  ['06-role-editor', 'Eine Rolle bearbeiten', (p) => shell('Personen & Rechte', roleEditor, p)],
  ['07-role-delete-blocked', 'Löschen, solange jemand die Rolle hat', (p) => shell('Personen & Rechte', roleDeleteBlocked, p)],
  ['08-limited', 'Niemand vergibt mehr, als man selbst darf', (p) => shell('Personen & Rechte', limited, p)],
  ['09-all-customers', '„Alle Kunden verwalten“ geben, mit Rückfrage', (p) => shell('Personen & Rechte', confirmAll('Mia Muster alle Kunden verwalten lassen?', 'Mia Muster darf dann alles bei jedem Kunden, auch Kunden löschen und Server-Einstellungen ändern.', 'Ja, dazu machen'), p)],
  ['10-last-one', 'Die letzte solche Person bleibt', (p) => shell('Personen & Rechte', dialog(person(), `<h2>Das geht nicht</h2><p>Clara Chef ist die einzige Person, die alle Kunden verwaltet. Machen Sie zuerst eine andere Person dazu.</p>${footer(btn('Schließen'))}`), p)],
  ['11-confirm-server', 'Server: Bestätigen mit Passkey oder Passwort wie überall', (p) => shell('Server', identity(server, 'Sie ändern Einstellungen der ganzen Installation.'), p)],
  ['12-loading', 'Beim Laden', (p) => shell('Personen & Rechte', skeleton, p)],
  ['13-load-error', 'Laden fehlgeschlagen', (p) => shell('Personen & Rechte', loadError, p)],
  ['14-no-role', 'Ohne Rolle', (p) => shell('Übersicht', empty, p)],
  ['v1-matrix', 'Variante B (nicht empfohlen): eine große Ankreuz-Tabelle', (p) => shell('Personen & Rechte', variantMatrix, p)],
];

await render(target, views);
