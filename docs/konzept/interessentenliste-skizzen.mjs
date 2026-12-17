// Mockups zu docs/konzept-interessentenliste.md (Entwurf, kein Produktcode): je Ansicht ein Bild Rechner und eines
// Handy, jeweils hell und dunkel, nach docs/bilder/tags-konzept/. Nur erfundene Beispielwerte.
// Aufruf (nach einmal `scripts/konzept-pdf.sh …`, das Playwright installiert): node docs/konzept/interessentenliste-skizzen.mjs
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const ziel = fileURLToPath(new URL('../bilder/tags-konzept/', import.meta.url));
mkdirSync(ziel, { recursive: true });

// Farben wie frontend/src/verwaltung/verwaltung.css
const css = `
:root{--bg:oklch(1 0 0);--fg:oklch(.141 .005 285.823);--pri:oklch(.21 .006 285.885);--prifg:#fafafa;--mut:oklch(.5 .016 285.938);--line:oklch(.92 .004 286.32);--soft:oklch(.967 .001 286);--side:oklch(.985 0 0);--card:#fff;--bad:#b42318}
.dunkel{--bg:oklch(.141 .005 285.823);--fg:oklch(.985 0 0);--pri:oklch(.92 .004 286.32);--prifg:#18181b;--mut:oklch(.75 .015 286.067);--line:oklch(1 0 0/12%);--soft:oklch(.274 .006 286);--side:oklch(.21 .006 285.885);--card:oklch(.18 .005 286);--bad:#ff8a80}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.45 -apple-system,"Helvetica Neue",Arial,sans-serif}
.app{display:flex;min-height:100vh}aside{width:220px;background:var(--side);border-right:1px solid var(--line);padding:18px 12px;flex:none}
aside{display:flex;flex-direction:column}.logo{display:flex;align-items:center;gap:10px;margin:0 8px 14px}.kachel{width:36px;height:36px;border-radius:8px;background:#0054a3;color:#fff;font-weight:700;display:flex;align-items:center;justify-content:center;flex:none}.kachel.k{width:24px;height:24px;border-radius:6px;font-size:12px}
aside small{display:block;color:var(--mut);margin:14px 8px 4px}aside .l{display:flex;align-items:center;gap:10px;padding:8px 10px;border-radius:8px}aside .an{background:var(--soft);font-weight:600}aside svg{width:18px;height:18px;fill:none;stroke:var(--mut);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;flex:none}.unten{margin-top:auto;border-top:1px solid var(--line);padding-top:10px}.unten .l svg{width:16px;height:16px}.top{display:flex;justify-content:space-between;align-items:center;gap:8px}.top .pf{display:flex;align-items:center;gap:6px}.top svg{width:18px;height:18px;fill:none;stroke:var(--mut);stroke-width:1.8}
main{flex:1;min-width:0}.top{border-bottom:1px solid var(--line);padding:16px 28px;color:var(--mut)}.in{padding:24px 28px}
h1{margin:0 0 4px;font-size:30px;letter-spacing:-.01em}h2{font-size:18px;margin:0 0 10px}p{margin:0 0 12px}.m{color:var(--mut)}.klein{font-size:13px}
.kopf{display:flex;justify-content:space-between;gap:16px;align-items:flex-end;margin-bottom:20px}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 16px;border:1px solid var(--line);border-radius:10px;font-weight:600;background:var(--card);white-space:nowrap}
.btn svg.bs{width:16px;height:16px;margin-right:8px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round}.suche{position:relative}.suche svg{position:absolute;left:12px;bottom:12px;width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2}.suche .inp{padding-left:36px}.btn.p{background:var(--pri);color:var(--prifg);border-color:var(--pri)}.btn.r{color:var(--bad)}
.zeile{display:flex;gap:12px;align-items:center;flex-wrap:wrap}.feld{display:block;margin-bottom:14px}.feld>label{display:block;font-weight:600;margin-bottom:5px}
.inp{border:1px solid var(--line);border-radius:10px;padding:9px 12px;min-height:40px;background:var(--card)}
.sel:after{content:"▾";float:right;margin-left:14px}
.tab{border:1px solid var(--line);border-radius:12px;overflow:hidden}.tr{display:grid;grid-template-columns:var(--sp);gap:12px;align-items:center;padding:12px 16px;border-top:1px solid var(--line)}
.tr:first-child{border-top:0}.th{background:var(--side);color:var(--mut);font-weight:600;font-size:13px}
.chip{display:inline-block;border:1px solid var(--line);border-radius:99px;padding:2px 10px;font-size:12px;font-weight:600;white-space:nowrap}
.chip.ok{color:#15803d;border-color:#15803d66}.dunkel .chip.ok{color:#6ee7a0}.chip.tag{background:var(--soft);border-color:transparent}
.karte{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:18px;margin-bottom:14px}
.leer{text-align:center;padding:44px 20px}.sk{background:var(--soft);border-radius:8px;height:14px}
.hinweis{border:1px solid var(--bad);border-radius:12px;padding:16px}
.schleier{position:fixed;inset:0;background:#0009;display:flex;align-items:flex-start;justify-content:center;padding:28px 16px}
.dlg{background:var(--bg);border:1px solid var(--line);border-radius:14px;padding:22px;width:520px;max-width:100%}
.kopf .zeile{flex:none}.ende{display:flex;align-items:flex-end;justify-content:flex-end;gap:10px;margin-top:6px}
.mitte{max-width:460px;margin:60px auto;padding:0 16px}a{color:inherit;text-decoration:underline}
.handy aside{display:none}.handy .nur-gross{display:none}.handy .top{padding:14px 18px}.handy .in{padding:18px}.handy .kopf{display:block}.handy .kopf .zeile{margin-top:10px}
.handy .btn{min-height:44px}.handy .tab{border:0}.handy .tab .th{display:none}
.handy .tr{display:flex;flex-direction:column;align-items:flex-start;gap:6px;border:1px solid var(--line);border-radius:12px;margin-bottom:10px}
.handy .filter{display:block}.handy .mitte{margin:28px auto}`;

const ico = {
  'Übersicht': '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
  'Empfänger': '<path d="M4 4a2 2 0 0 1 2-2h13v18H6a2 2 0 0 0-2 2z"/><circle cx="12" cy="9" r="2"/><path d="M8.5 15a3.5 3.5 0 0 1 7 0"/>',
  'Tags': '<path d="M3 12V4h8l10 10-8 8z"/><circle cx="7.5" cy="8.5" r="1"/>',
  'Entwürfe': '<path d="M12 20h9"/><path d="M16.4 3.6a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
  'Versände': '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/>',
  'Import': '<path d="M12 15V3M7 8l5-5 5 5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"/>',
  'Personen & Rechte': '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0"/><circle cx="17" cy="9" r="2.5"/><path d="M17 14.5a5 5 0 0 1 4.5 5"/>',
  'Mailserver': '<rect x="3" y="3" width="18" height="7" rx="2"/><rect x="3" y="14" width="18" height="7" rx="2"/>',
  'Kunden': '<rect x="5" y="3" width="14" height="18" rx="1"/><path d="M9 8h2M13 8h2M9 12h2M13 12h2M10 21v-4h4v4"/>',
  'Einstellungen': '<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8" stroke-dasharray="3 2.5"/>',
  'Server': '<rect x="3" y="3" width="18" height="7" rx="2"/><rect x="3" y="14" width="18" height="7" rx="2"/><circle cx="12" cy="17.5" r="1.5"/>',
  'Download': '<path d="M12 3v12M7 10l5 5 5-5M4 19h16"/>',
  'Plus': '<path d="M12 5v14M5 12h14"/>',
  'Lupe': '<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  'Konto': '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  'Abmelden': '<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/>',
  'Darstellung': '<circle cx="12" cy="12" r="9"/><circle cx="8" cy="10" r="1"/><circle cx="12" cy="7.5" r="1"/><circle cx="16" cy="10" r="1"/>',
};
const sym = (n) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ico[n]}</svg>`;
const bs = (n) => `<svg class="bs" viewBox="0 0 24 24" aria-hidden="true">${ico[n]}</svg>`;
const eintrag = (n, an) => `<span class="l ${n === an ? 'an' : ''}">${sym(n)}${n}</span>`;
// Leiste wie Shell.svelte/navigation.ts; „Tags“ steht in der Gruppe Newsletter direkt unter „Empfänger“.
const nav = (an) => `<aside><div class="logo"><span class="kachel">B</span><span style="line-height:1.2;display:block"><b style="margin:0;display:block">Beispielpraxis</b><span class="m klein" style="display:block;padding:0">Newsletter</span></span></div><small>Newsletter</small>${
  ['Übersicht', 'Empfänger', 'Tags', 'Entwürfe', 'Versände', 'Import'].map((n) => eintrag(n, an)).join('')
}<small>Verwaltung</small>${['Personen & Rechte', 'Mailserver', 'Kunden', 'Server', 'Einstellungen'].map((n) => eintrag(n, an)).join('')
}<div class="unten"><span class="l">${sym('Konto')}Clara Chef</span><span class="l">${sym('Abmelden')}Abmelden</span></div></aside>`;
const app = (an, inhalt, handy) => `<div class="app">${nav(an)}<main><div class="top"><span class="pf">${handy ? '☰ &nbsp;' : ''}<span class="kachel k">B</span>${handy ? '' : 'Newsletter › '}${an}</span>${sym('Darstellung')}</div><div class="in">${inhalt}</div></main></div>`;
const kopf = (h, t, knoepfe = '') => `<div class="kopf"><div><h1>${h}</h1><div class="m">${t}</div></div><div class="zeile">${knoepfe}</div></div>`;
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

const browser = await chromium.launch();
const zu_breit = [];
for (const [datei, titel, inhalt] of ansichten) {
  for (const [geraet, breite, hoehe] of [['rechner', 1000, 620], ['handy', 390, 780]]) {
    const bilder = [];
    for (const farbe of ['hell', 'dunkel']) {
      const s = await browser.newPage({ viewport: { width: breite, height: hoehe }, deviceScaleFactor: 2 });
      await s.setContent(`<meta charset="utf-8"><style>${css}</style><body class="${geraet} ${farbe === 'dunkel' ? 'dunkel' : ''}">${inhalt(geraet === 'handy')}</body>`);
      if (await s.evaluate(() => document.documentElement.scrollWidth > innerWidth)) zu_breit.push(`${datei} ${geraet} ${farbe}`);
      // Dialoge sind fest im Fenster; alles andere darf länger als das Fenster sein.
      const fest = await s.$('.schleier');
      bilder.push([farbe, await s.screenshot({ fullPage: !fest })]);
      await s.close();
    }
    // Hell und dunkel auf einem beschrifteten Blatt: Rechner untereinander, Handy nebeneinander.
    const handy = geraet === 'handy';
    const blatt = await browser.newPage({ viewport: { width: handy ? 830 : 1030, height: 100 }, deviceScaleFactor: 1.5 });
    await blatt.setContent(`<meta charset="utf-8"><body style="margin:0;padding:15px;background:#d9d9de;color:#111;font:bold 17px -apple-system,Arial">
      <div style="margin-bottom:10px">${titel} · ${handy ? 'Handy' : 'Rechner'}</div>
      <div style="display:flex;gap:20px;flex-direction:${handy ? 'row' : 'column'};align-items:flex-start">${bilder.map(([f, b]) => `<figure style="margin:0"><figcaption style="font-size:14px;margin-bottom:4px">${f}</figcaption><img style="display:block;width:${breite}px" src="data:image/png;base64,${b.toString('base64')}"></figure>`).join('')}</div>`);
    await blatt.screenshot({ path: `${ziel}${datei}-${geraet}.png`, fullPage: true });
    await blatt.close();
  }
}
await browser.close();
console.log(`${ansichten.length * 2} Bilder, zu breit: ${zu_breit.join(', ') || 'keine'}`);
