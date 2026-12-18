// Mockups zu docs/konzept-interessentenliste.md (Entwurf, kein Produktcode): je Ansicht ein Bild Rechner und eines
// Handy, jeweils hell und dunkel, nach docs/bilder/tags-konzept/. Nur erfundene Beispielwerte.
// Aufruf (nach einmal `scripts/konzept-pdf.sh …`, das Playwright installiert): node docs/konzept/interessentenliste-skizzen.mjs
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { fileURLToPath } from 'node:url';
import { app, bs, eintrag, kopf, sym, zeichne } from './skizzen-rahmen.mjs';

const ziel = fileURLToPath(new URL('../bilder/tags-konzept/', import.meta.url));

const tagsKopf = (k = `<span class="btn p">${bs('Plus')}Neuer Tag</span>`) => kopf('Tags', 'Merkmale an Adressen, zum Beispiel wer sich für den Kartenverkauf vorgemerkt hat.', k);
const tab = (sp, th, zeilen) => `<div class="tab" style="--sp:${sp}"><div class="tr th">${th.map((x) => `<div>${x}</div>`).join('')}</div>${zeilen.map((z) => `<div class="tr">${z.map((x) => `<div>${x}</div>`).join('')}</div>`).join('')}</div>`;
const tagTab = (knopf = true) => tab('1fr 150px 130px', ['Name', 'Adressen', ''], [['Kartenverkauf', '3'], ['Sommerfest', '2'], ['Adventsmarkt', '0']].map(([n, z]) => [
  `<b>${n}</b>`, `<a>${z} Personen</a>`, knopf ? '<span class="btn">Bearbeiten</span>' : '']));
const filter = (handy, tag) => `<div class="filter ${handy ? '' : 'zeile'}" style="align-items:flex-end">
  <div class="feld suche" style="flex:1"><label>Suche</label>${sym('Lupe')}<div class="inp m">Teil der Adresse</div></div>
  <div class="feld" style="min-width:170px"><label>Status</label><div class="inp sel">Alle</div></div>
  <div class="feld" style="min-width:190px"><label>Tag</label><div class="inp sel">${tag}</div></div></div>`;
const empfKopf = kopf('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', `<span class="btn">${bs('Download')}Als Tabelle herunterladen</span><span class="btn p">${bs('Plus')}Empfänger hinzufügen</span>`);
const marke = '<span class="chip tag">Kartenverkauf</span>';
const sommer = '<span class="chip tag">Sommerfest</span>';
const daten = [
  ['anna@example.test', '<span class="chip ok">angemeldet</span>', 'Anmeldeseite', [marke], '01.07.2026'],
  ['bert@example.test', '<span class="chip">kein newsletter</span>', 'Website', [marke, sommer], '17.12.2026'],
  ['clara@example.test', '<span class="chip">abgemeldet</span>', 'Anmeldeseite', [marke, sommer], '10.01.2025'],
];
// Rechner: Tabelle wie Empfaenger.svelte (Herkunft und Datum grau), neu nur die Spalte „Tags“.
// Handy: Karte wie Empfaenger.svelte:171–181 (Adresse; darunter Status und „Herkunft · Datum“ klein und grau); neu nur eine Zeile mit den Tags.
const liste = (handy) => handy
  ? daten.map(([a, st, h, t, d]) => `<div class="karte" style="padding:12px;margin-bottom:8px"><b style="display:block">${a}</b><div class="zeile" style="gap:8px;margin-top:4px;flex-wrap:nowrap">${st}<span class="m" style="font-size:12px">${h} · ${d}</span></div><div class="zeile" style="gap:6px;margin-top:8px">${t.join(' ')}</div></div>`).join('')
  : tab('1.4fr 120px 110px 1fr 90px', ['Adresse', 'Status', 'Herkunft', 'Tags', 'Eingetragen am'], daten.map(([a, st, h, t, d]) => [`<b>${a}</b>`, st, `<span class="m">${h}</span>`, t.join(' '), `<span class="m">${d}</span>`]));
const einzeln = (darf) => `<p class="m">‹ Empfänger</p><h1 style="font-size:24px">bert@example.test</h1><p><span class="chip">kein newsletter</span></p>
  <div class="karte"><h2>Tags</h2><div class="zeile"><span class="chip tag">Kartenverkauf${darf ? ' &nbsp;✕' : ''}</span><span class="chip tag">Sommerfest${darf ? ' &nbsp;✕' : ''}</span></div>
  <p class="m klein" style="margin-top:8px">„Sommerfest“ wurde von Hand gesetzt, ohne eigene Bestätigung.</p>
  ${darf ? '<div class="inp sel" style="max-width:280px">Tag hinzufügen</div>' : '<p class="m klein">Sie dürfen Tags ansehen, aber nicht ändern.</p>'}</div>
  <div class="karte"><h2>Vormerkungen</h2><p><b>Kartenverkauf</b> · bestätigt am 17.12.2026, 21:40</p>
  <p class="m klein">Eingetragen am 17.12.2026, 21:38 · über die Website<br>Fassung der Einwilligung: PLATZHALTER_VERSION<br>Wortlaut: PLATZHALTER_EINWILLIGUNG (kommt von der Website)</p></div>`;
const dialog = (h) => tagsKopf() + tagTab() + `<div class="schleier"><div class="dlg">${h}</div></div>`;
const seite = (h) => `<div class="mitte"><p class="m">Beispielpraxis</p><div class="karte">${h}</div></div>`;

// [Datei, Überschrift, Inhalt(handy)]
const ansichten = [
  ['01-tags', 'Tags: Liste (Empfehlung: eigene Seite)', (h) => app('Tags', tagsKopf() + tagTab(), h)],
  ['02-tags-leer', 'Tags: noch keine', (h) => app('Tags', tagsKopf('') + '<div class="karte leer"><p><b>Noch keine Tags.</b></p><p class="m">Legen Sie einen an, zum Beispiel „Kartenverkauf“.</p><span class="btn p">+ Neuer Tag</span></div>', h)],
  ['03-tags-laden', 'Tags: lädt', (h) => app('Tags', tagsKopf() + [1, 2, 3].map(() => '<div class="karte"><div class="sk" style="width:45%"></div><div class="sk" style="width:25%;margin-top:10px"></div></div>').join(''), h)],
  ['04-tags-fehler', 'Tags: Laden fehlgeschlagen', (h) => app('Tags', tagsKopf('') + '<div class="hinweis"><p><b>Die Tags konnten nicht geladen werden.</b></p><p class="m">Bitte prüfen Sie Ihre Verbindung.</p><span class="btn">Erneut versuchen</span></div>', h)],
  ['05-tags-ohne-recht', 'Tags: ansehen ohne Änderungsrecht', (h) => app('Tags', tagsKopf('') + '<p class="m">Sie dürfen Tags ansehen, aber nicht ändern.</p>' + tagTab(false), h)],
  ['06-tag-dialog', 'Tag bearbeiten', (h) => app('Tags', dialog(`<h2>Tag bearbeiten</h2>
    <div class="feld"><label>Name</label><div class="inp">Kartenverkauf</div></div>
    <div class="feld"><label>Für die Website</label><div class="zeile"><div class="inp" style="flex:1">kartenverkauf</div><span class="btn">Kopieren</span></div><div class="m klein">Damit trägt Ihre Website Personen ein. Bleibt beim Umbenennen gleich.</div></div>
    <div class="feld"><label>Betreff der Bestätigungs-Mail</label><div class="inp m">Bitte bestätigen: {{tag}}</div></div>
    <div class="feld"><label>Text der Bestätigungs-Mail</label><div class="inp m" style="min-height:92px">Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren, müssen Sie nichts tun.</div><div class="m klein">Leer lassen für diesen Vorschlag. {{tag}} wird durch den Namen ersetzt. Die Links „Bestätigen“ und „Austragen“ kommen automatisch dazu.</div></div>
    <div class="ende" style="justify-content:space-between"><span class="btn r">Löschen</span><span class="zeile"><span class="btn">Abbrechen</span><span class="btn p">Speichern</span></span></div>`), h)],
  ['07-tag-doppelt', 'Neuer Tag: Name schon vergeben', (h) => app('Tags', dialog(`<h2>Neuer Tag</h2><div class="feld"><label>Name</label><div class="inp" style="border-color:var(--bad)">Kartenverkauf</div><div class="klein" style="color:var(--bad)">Diesen Tag gibt es schon.</div></div><div class="ende"><span class="btn">Abbrechen</span><span class="btn p">Anlegen</span></div>`), h)],
  ['08-tag-loeschen', 'Tag löschen: Rückfrage', (h) => app('Tags', dialog(`<h2>Tag „Kartenverkauf“ löschen?</h2><p>Er wird bei 3 Personen entfernt. Die Adressen selbst bleiben. Die Website kann danach niemanden mehr dafür eintragen.</p><div class="ende"><span class="btn">Abbrechen</span><span class="btn r">Löschen</span></div>`), h)],
  ['09-empfaenger-filter', 'Empfänger nach Tag gefiltert', (h) => app('Empfänger', empfKopf + filter(h, 'Kartenverkauf') + '<p class="m">3 Empfänger</p>' + liste(h), h)],
  ['10-empfaenger-leer', 'Empfänger: Filter ohne Treffer', (h) => app('Empfänger', empfKopf + filter(h, 'Adventsmarkt') + '<div class="karte leer"><p><b>Niemand hat diesen Tag.</b></p><span class="btn">Suche und Filter zurücksetzen</span></div>', h)],
  ['11-einzeln', 'Empfänger einzeln: Tags und Vormerkungen', (h) => app('Empfänger', einzeln(true), h)],
  ['12-einzeln-ohne-recht', 'Empfänger einzeln ohne Änderungsrecht', (h) => app('Empfänger', einzeln(false), h)],
  ['13-mail', 'Bestätigungs-Mail (neutraler Vorschlag)', () => seite('<p class="m klein">Betreff: Bitte bestätigen: Kartenverkauf</p><p>Bitte bestätigen Sie Ihren Eintrag „Kartenverkauf“. Wenn Sie das nicht waren, müssen Sie nichts tun.</p><p><span class="btn p">Bestätigen</span></p><p class="m klein">Später wieder austragen: <a>Austragen</a></p>')],
  ['14-link-bestaetigen', 'Link aus der Mail: bestätigen', () => seite('<h2>Eintrag bestätigen</h2><p>Kartenverkauf</p><span class="btn p">Bestätigen</span>')],
  ['15-link-bestaetigt', 'Nach dem Bestätigen', () => seite('<h2>Ihr Eintrag ist bestätigt.</h2><p class="m">Sie können diese Seite schließen.</p>')],
  ['16-link-austragen', 'Link aus der Mail: austragen', () => seite('<h2>Austragen</h2><p>Kartenverkauf</p><span class="btn p">Austragen</span>')],
  ['17-link-ausgetragen', 'Nach dem Austragen', () => seite('<h2>Sie sind ausgetragen.</h2><p class="m">Sie können diese Seite schließen.</p>')],
  ['18-link-ungueltig', 'Link ungültig oder abgelaufen (Bestätigen)', () => seite('<h2>Dieser Link ist nicht mehr gültig.</h2><p class="m">Bitte tragen Sie sich auf der Website noch einmal ein.</p>')],
  ['18b-austragen-ungueltig', 'Austragen-Link ungültig oder abgelaufen', () => seite('<h2>Dieser Link ist nicht mehr gültig.</h2><p class="m">Wenn Sie keine Mails mehr möchten, antworten Sie auf die Mail, die Sie bekommen haben.</p>')],
  ['19-variante-b', 'Variante B (nicht empfohlen): Tags nur als Fenster in „Empfänger“', (h) => app('Empfänger', empfKopf + filter(h, 'alle') + liste(h) + `<div class="schleier"><div class="dlg"><h2>Tags verwalten</h2>${['Kartenverkauf', 'Sommerfest'].map((n) => `<div class="zeile" style="justify-content:space-between;margin-bottom:10px"><b>${n}</b><span class="btn">Bearbeiten</span></div>`).join('')}<div class="ende"><span class="btn">Schließen</span><span class="btn p">+ Neuer Tag</span></div></div></div>`, h).replace(eintrag('Tags', ''), '')],
];

await zeichne(ansichten, ziel);
