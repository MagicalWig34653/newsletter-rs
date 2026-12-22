// Mockups of the concept "visible bundle" (settings, branding, signup page, link preview, bot protection).
// Static HTML in the frame of mockup-lib.mjs, invented data only. Usage (needs Playwright in scripts/node_modules):
//   node docs/konzept/visible-bundle-mockups.mjs
// Writes one board per screen and colour scheme (computer left, phone right) to docs/bilder/visible-bundle-concept/.
import { mkdirSync, rmSync } from 'node:fs';
import { execFileSync } from 'node:child_process';
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { css, icon } from './mockup-lib.mjs';

const OUT = new URL('../bilder/visible-bundle-concept/', import.meta.url).pathname;
mkdirSync(OUT, { recursive: true });

const extra = `
.cols{display:grid;grid-template-columns:200px 1fr;gap:22px}.phone .cols,.phone .two{grid-template-columns:1fr}
.two{display:grid;grid-template-columns:1fr 330px;gap:16px;align-items:start}
.cat{padding:8px 10px;border-radius:8px}.cat.on{background:var(--soft);font-weight:600}.cat small{display:block;margin:0;color:var(--mut);font-weight:400}
.sw{display:inline-block;width:42px;height:24px;border-radius:99px;background:var(--line);position:relative;flex:none}
.sw.on{background:var(--pri)}.sw:after{content:"";position:absolute;width:18px;height:18px;border-radius:99px;background:var(--bg);top:3px;left:3px}.sw.on:after{left:21px}
.line{display:flex;justify-content:space-between;align-items:center;gap:12px;padding:10px 0;border-top:1px solid var(--line)}.line:first-of-type{border-top:0}
.drop{border:1px dashed var(--line);border-radius:10px;padding:10px;display:flex;align-items:center;gap:10px}
.mark{display:inline-flex;align-items:center;gap:8px;font-weight:700;color:#0054a3;white-space:nowrap}.dot{width:26px;height:26px;border-radius:7px;background:#0054a3;color:#fff;display:inline-flex;align-items:center;justify-content:center;font-size:14px;flex:none}
.dot.lg{width:44px;height:44px;font-size:22px}
.paper{background:#fff;color:#18181b;border:1px solid #e4e4e7;border-radius:12px;padding:18px}.paper .inp{background:#fff;border-color:#d4d4d8}
.dark .paper{background:#1b1b1f;color:#fafafa;border-color:#333}.dark .paper .inp{background:#1b1b1f;border-color:#444}.dark .mark{color:#7db4f0}
.blue{display:block;background:#0054a3;color:#fff;text-align:center;border-radius:8px;padding:10px;font-weight:600;margin-top:10px}
.warn{border:1px solid #b7791f;border-radius:10px;padding:8px 12px;color:#92600a;font-size:13px}.dark .warn{color:#f6c768}
.blk{border:1px solid var(--line);border-radius:10px;padding:12px;margin-bottom:8px}.blk.sel{border:2px solid #0054a3}.blk.sel:after{content:none}
.lock{font-size:12px;font-weight:600;color:var(--mut)}
.tabbar{display:flex;gap:6px;background:var(--soft);padding:8px 8px 0;border-radius:12px 12px 0 0}.btab{background:var(--bg);border-radius:8px 8px 0 0;padding:7px 12px;display:flex;gap:8px;align-items:center;font-size:13px;min-width:0;white-space:nowrap;overflow:hidden}
.url{border:1px solid var(--line);border-top:0;border-radius:0 0 12px 12px;padding:8px 14px;font-size:13px;color:var(--mut)}
.share{max-width:400px;border-radius:14px;overflow:hidden;border:1px solid var(--line);background:var(--soft)}.share .img{height:190px;background:#0054a3;color:#fff;display:flex;flex-direction:column;align-items:center;justify-content:center;gap:8px}
.share .txt{padding:10px 14px}
.bars{display:flex;align-items:flex-end;gap:3px;height:60px;margin:8px 0}.bars i{flex:1;background:#2f6fd6;border-radius:2px;position:relative}.bars i:before{content:"";position:absolute;left:0;right:0;bottom:100%;height:var(--r);background:#e08a1e;border-radius:2px}
.warn{margin-bottom:14px}.box{display:inline-block;width:18px;height:18px;border:1.5px solid var(--mut);border-radius:4px;flex:none}.group{margin:14px 10px 4px;color:var(--mut);font-size:12px;font-weight:600}.dark .admin-name{color:#e3a6d6!important}
.way{justify-content:flex-end}.phone .way{justify-content:flex-start}.phone .line{flex-wrap:wrap}.phone h1{font-size:25px}.phone .card{padding:14px}.phone .row>.btn{flex:1}`;

const nav = (active) => `<aside><div class="logo"><span class="tile">B</span><span><b>Beispielpraxis</b><br><span class="m small">Newsletter</span></span></div>
<small>Newsletter</small>${['Übersicht', 'Empfänger', 'Formulare', 'Mails an Leser', 'Entwürfe', 'Versände'].map((n) => item(n, active)).join('')}
<small>Verwaltung</small>${['Personen & Rechte', 'Mailserver', 'Newsletter', 'Schutz vor Bots', 'Server', 'Einstellungen'].map((n) => item(n, active)).join('')}</aside>`;
const alias = { 'Mails an Leser': 'Versände', Newsletter: 'Kunden', 'Schutz vor Bots': 'Zustellung' };
const item = (n, active) => `<span class="item ${n === active ? 'active' : ''}">${icon(alias[n] ?? n)}${n}</span>`;
const page = (active, body, phone) => `<div class="app">${nav(active)}<main><div class="top"><span class="path">${phone ? '☰ &nbsp;<span class="tile k">B</span>' : 'Newsletter › '}${active}</span></div><div class="content">${body}</div></main></div>`;
const head = (h, t) => `<div class="head"><div><h1>${h}</h1><div class="m">${t}</div></div></div>`;
const sw = (on) => `<span class="sw ${on ? 'on' : ''}"></span>`;
const line = (title, hint, right) => `<div class="line"><span><b>${title}</b>${hint ? `<br><span class="m small">${hint}</span>` : ''}</span>${right}</div>`;
const field = (l, v, sel) => `<div class="field"><label>${l}</label><div class="inp ${sel ? 'sel' : ''}">${v}</div></div>`;
const save = (t = 'Speichern', note = 'Ungespeicherte Änderungen') => `<div class="row" style="margin-top:6px"><span class="btn p">${t}</span><span class="m small">${note}</span></div>`;

const CATS = [
  ['Branding', 'Logo, Farbe, Schrift'],
  ['Anmeldung', 'Seite, Bestätigung, Website'],
  ['Versand', 'Grenzen, Berichte, Tests'],
  ['Kontakt und Rechtliches', 'Fuß der Mails und Seiten'],
  ['Zuweisen', 'An anderen Newsletter'],
  ['Aussehen der Verwaltung', 'Name, Logo, Farbe'],
];
const ADMIN = 'Aussehen der Verwaltung';
const catRow = (n, t, on) => `${n === ADMIN ? '<div class="group">Für alle Newsletter</div>' : ''}<div class="cat ${n === on ? 'on' : ''}">${n}<small>${t}</small></div>`;
const settings = (on, body, phone) => {
  const scope = on === ADMIN ? 'Gilt für alle Newsletter dieser Installation' : 'Für den Newsletter „Beispielpraxis“';
  if (phone) return page('Einstellungen', `<div class="small" style="margin-bottom:8px">‹ Einstellungen</div>${head(on, scope)}${body}`, phone);
  const cats = CATS.map(([n, t]) => catRow(n, t, on)).join('');
  return page('Einstellungen', `${head('Einstellungen', scope)}<div class="cols"><div><div class="inp m" style="margin-bottom:10px">Einstellung suchen …</div>${cats}</div><div>${body}</div></div>`, phone);
};
const settingsList = () => page('Einstellungen', `${head('Einstellungen', 'Beispielpraxis')}<div class="inp m" style="margin-bottom:12px">Einstellung suchen …</div>${CATS.map(([n, t]) => `${n === ADMIN ? '<div class="group">Für alle Newsletter</div>' : ''}<div class="card" style="margin-bottom:8px;display:flex;justify-content:space-between"><span><b>${n}</b><br><span class="m small">${t}</span></span><span class="m">›</span></div>`).join('')}`, true);

const signupPaper = (small) => `<div class="paper"><span class="mark"><span class="dot">B</span> Beispielpraxis</span><h2 style="margin:12px 0 4px">Neues aus der Praxis</h2><p class="${small ? 'small' : ''}">Einmal im Monat: Sprechzeiten, Termine, Tipps.</p><b class="small">Ihre E-Mail-Adresse</b><div class="inp">anna@example.test</div><span class="blue">Anmelden</span></div>`;

const anmeldung = (phone) => settings('Anmeldung', `<div class="card">${line('Anmeldeseite', 'news.example.test/anmelden', sw(true))}${line('Bestätigungs-Mail', 'An: Anmeldungen gelten erst nach dem Klick in der Mail. <a>Text der Mail bearbeiten</a>', sw(true))}${line('Aufbau und Texte der Seite', 'Überschrift, Einleitung, Knopf und Bilder', '<span class="btn">Seite bearbeiten</span>')}${line('Thema', 'Steht nach der Bestätigung: „… mit Praxis-Tipps“', '<span class="inp">Praxis-Tipps</span>')}</div><div class="card"><h2>Eigene Website und Adresse</h2>${line('Adresse in E-Mails', 'news.example.test · eigene Domain, frühere Adressen', '<span class="btn">Ändern</span>')}${line('Schlüssel für die Website', 'Ein Schlüssel ist eingerichtet.', '<span class="row"><span class="btn">Neue Schlüsseldatei</span><span class="btn r">Anbindung entfernen</span></span>')}</div>${save()}`, phone);

const branding = (phone) => settings('Branding', `<div class="two"><div><div class="card"><p><b>Name:</b> Beispielpraxis<br><span class="m small">Geändert wird er unter <a>Newsletter</a>.</span></p>
<div class="field"><label>Logo (hell)</label><div class="drop"><span class="mark"><span class="dot">B</span> Beispielpraxis</span><span class="row" style="margin-left:auto"><span class="btn">Ändern</span><span class="btn">Entfernen</span></span></div></div>
<div class="field"><label>Logo für dunklen Hintergrund</label><div class="drop m">Ohne eigenes: helles Logo auf weißem Feld<span class="btn" style="margin-left:auto">Wählen</span></div></div>
<div class="field"><label>Kleines Symbol <span class="m small">(Browser-Tab, Lesezeichen)</span></label><div class="drop"><span class="dot lg">B</span><span class="m small">quadratisch, ab 180 Pixel</span><span class="row" style="margin-left:auto"><span class="btn">Ändern</span><span class="btn">Entfernen</span></span></div></div>
${field('Akzentfarbe', '<span style="display:inline-block;width:14px;height:14px;border-radius:3px;background:#0054a3"></span> #0054a3')}
${field('Schrift', 'Ohne Serifen (Standard)', true)}</div></div>
<div><div class="card"><div class="row small" style="margin-bottom:10px"><span class="chip tag">Anmeldeseite</span><span class="chip">Mail</span><span class="chip">Browser-Tab</span></div>${signupPaper(true)}</div>
<div class="warn">Heller Ton gewählt? Dann steht hier: „Weiße Schrift auf dieser Farbe ist schwer lesbar.“</div></div></div>
<div class="card"><h2>Link-Vorschau</h2><p class="m small">Erscheint, wenn jemand die Anmeldeseite in WhatsApp, Signal oder sozialen Netzen teilt.</p>${field('Titel', 'Neues aus der Praxis')}${field('Beschreibung', 'Einmal im Monat: Sprechzeiten, Termine, Tipps.')}${line('Bild', 'Ohne eigenes: Logo auf Akzentfarbe', '<span class="btn">Bild wählen</span>')}</div>
<div class="row">${save()}<span class="btn" style="margin-left:auto">Auf Standard zurücksetzen</span></div>`, phone);

const editor = (phone) => {
  const blocks = `<div class="paper"><div class="blk"><span class="mark"><span class="dot">B</span> Beispielpraxis</span></div>
<div class="blk"><h2 style="margin:0">Neues aus der Praxis</h2></div><div class="blk">Einmal im Monat: Sprechzeiten, Termine, Tipps.</div>
<div class="blk sel"><div class="lock">🔒 Anmeldeformular – fester Baustein</div><b class="small">Ihre E-Mail-Adresse</b><div class="inp"></div><div class="row small" style="flex-wrap:nowrap;align-items:flex-start;margin-top:10px"><span class="box"></span><span>Ich möchte den Newsletter von Beispielpraxis per E-Mail erhalten. Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.</span></div><span class="blue">Anmelden</span></div>
<div class="blk small">Impressum · Datenschutz <span class="lock">🔒 immer dabei</span></div></div>`;
  const panel = `<div class="card"><h2>Anmeldeformular</h2>${field('Text auf dem Knopf', 'Anmelden')}<p class="small m">Verschieben ja, löschen oder doppeln nein. Feld, Prüfung und Haken bleiben immer erhalten. Der Einwilligungssatz ist fest: Er ist Ihr Nachweis (Stand Dezember 2026) und wird mit jeder Anmeldung gespeichert.</p></div><div class="card"><b>Baustein hinzufügen</b><p class="small m" style="margin:6px 0 0">Überschrift · Text · Bild · Knopf · Trenner</p></div>`;
  return page('Mails an Leser', `<div class="small m">‹ Mails an Leser · Seiten</div>${head('Anmeldeseite', 'Die Seite, auf der sich Leser eintragen')}<div class="row" style="margin-bottom:14px"><span class="btn">Vorschau</span><span class="btn">Auf Standardseite zurücksetzen</span><span class="btn p">Veröffentlichen</span></div><p class="small m">Zurücksetzen verwirft Ihren eigenen Aufbau; vorher wird nachgefragt.</p><div class="two"><div>${blocks}</div><div>${panel}</div></div>`, phone);
};

const share = (phone) => {
  const tab = (dot, t) => `<div class="tabbar"><div class="btab">${dot}${t}</div></div><div class="url">news.example.test/anmelden</div>`;
  return `<div style="padding:${phone ? 16 : 32}px"><h1>Was Leser sehen</h1><p class="m">Auf der eigenen Adresse des Kunden, ohne unser Zeichen.</p>
<div class="${phone ? '' : 'two'}" style="grid-template-columns:1fr 1fr"><div><h2>Heute</h2>${tab('<span class="m">○</span>', 'Newsletter')}<p class="small m" style="margin-top:14px">Geteilter Link:</p><div class="share"><div class="txt"><a>news.example.test/anmelden</a></div></div></div>
<div><h2>Neu</h2>${tab('<span class="dot" style="width:16px;height:16px;font-size:10px;border-radius:4px">B</span>', 'Neues aus der Praxis')}<p class="small m" style="margin-top:14px">Geteilter Link:</p><div class="share"><div class="img"><span class="dot lg" style="background:#fff;color:#0054a3">B</span><b style="font-size:20px">Beispielpraxis</b></div><div class="txt"><b>Neues aus der Praxis</b><br><span class="small">Einmal im Monat: Sprechzeiten, Termine, Tipps.</span><br><span class="small m">news.example.test</span></div></div></div></div></div>`;
};

const bars = () => `<div class="bars" style="height:36px">${Array.from({ length: 30 }, (_, i) => `<i style="height:${10 + ((i * 7) % 18)}px;--r:${(i * 5) % 8}px"></i>`).join('')}</div>`;
const sel = (v, w = 190) => `<span class="inp sel" style="min-width:${w}px">${v}</span>`;
const bots = (phone) => {
  const way = (n, hint, v, status) => line(n, hint, `<span class="row way">${sel(v)}${status ? `<span class="row" style="flex-wrap:nowrap;gap:8px"><span class="small m">Statuszeile</span>${sel(status, 170)}</span>` : ''}</span>`);
  const stat = (n, passed, rejected, reasons) => `<div class="line" style="display:block"><b>${n}</b> <span class="m small">${passed} angenommen · ${rejected} abgewiesen</span>${bars()}<span class="small m">${reasons} · <a>Zahlen je Tag</a></span></div>`;
  return page('Schutz vor Bots', `${head('Schutz vor Bots', 'Hält Programme ab, die massenhaft Adressen eintragen')}
<div class="card">${line('Schutz einschalten', 'Aus: Anmeldungen werden nicht geprüft und nicht gezählt.', sw(true))}
${line('Statuszeile unter dem Knopf', 'Aus: Leser sehen nur etwas, wenn die Prüfung nicht klappt. Unten je Stelle abweichend.', sw(false))}
<p class="small m" style="margin:10px 0 0"><b>Eigene Prüfung (Torwache):</b> kurze Rechenaufgabe im Browser, kein fremder Dienst.<br><b>Turnstile:</b> Prüfung der Firma Cloudflare; die Schlüssel dafür stehen im Formular.</p></div>
<div class="card"><h2>Anmeldeseite</h2>${way('Unter der Adresse des Programms', 'mail.example.test/anmelden', 'Eigene Prüfung', 'Wie oben')}${way('Unter Ihrer eigenen Domain', 'news.example.test/anmelden', 'Eigene Prüfung', 'Zeigen')}</div>
<div class="card"><h2>Formulare auf Ihrer Website</h2>${way('„Website-Fuß“', 'Neuen Code kopieren nach dem Wechsel', 'Eigene Prüfung', 'Wie oben')}${way('„Kursanmeldung“', 'Schlüssel von Cloudflare hinterlegt', 'Turnstile')}${way('„Messe“', 'Jeder kann absenden', 'Keine')}
<div class="line" style="display:block"><b>Adressen Ihrer Website</b><div class="small m">Nur von dort nimmt die eigene Prüfung Formulare an. Eine Adresse je Zeile.</div><div class="inp" style="margin-top:6px">www.example.test<br>kurse.example.test</div></div>
<p class="small m" style="margin:8px 0 0">Meldet Ihre Website über die PHP-Bibliothek an, prüft sie wie heute selbst mit Turnstile.</p></div>
${save()}
<div class="card" style="margin-top:14px"><h2>Letzte 30 Tage</h2><p class="small m">Blau angenommen, orange abgewiesen. IP-Adressen werden dafür nicht gespeichert.</p>
${stat('Anmeldeseite (Programm)', 61, 12, 'Aufgabe nicht gelöst 9, verstecktes Feld 3')}${stat('Anmeldeseite (eigene Domain)', 214, 40, 'Aufgabe nicht gelöst 31, verstecktes Feld 7, zu viele Versuche 2')}${stat('Formulare', 137, 45, 'Aufgabe nicht gelöst 31, verstecktes Feld 9, zu viele Versuche 5')}</div>`, phone);
};

const admin = (phone) => settings('Aussehen der Verwaltung', `<div class="two"><div class="card"><p class="small m">Nur sichtbar mit dem Recht für Servereinstellungen.</p>${field('Name', 'Praxisverbund Nord')}${line('Logo', 'logo-praxisverbund.png', '<span class="row"><span class="btn">Ändern</span><span class="btn">Entfernen</span></span>')}${line('Symbol (Tab und App auf dem Handy)', 'quadratisch, ab 180 Pixel', '<span class="row"><span class="dot lg" style="background:#7a2e6b">P</span><span class="btn">Ändern</span><span class="btn">Entfernen</span></span>')}${field('Akzentfarbe', '#7a2e6b')}<div class="row"><span class="btn p">Speichern</span><span class="btn">Auf Standard zurücksetzen</span></div><p class="small m" style="margin:8px 0 0">Zurücksetzen: wieder Name, Zeichen und Farbe des Programms.</p></div>
<div class="card"><p class="small m">Vorschau Anmeldung der Verwaltung. Farbige Schrift wird je nach Hintergrund heller oder dunkler, damit man sie lesen kann.</p><div class="paper"><span class="mark admin-name" style="color:#7a2e6b"><span class="dot" style="background:#7a2e6b">P</span> Praxisverbund Nord</span><h2 style="margin:12px 0">Anmelden</h2><div class="inp">clara@example.test</div><span class="blue" style="background:#7a2e6b">Weiter</span></div></div></div>`, phone);

const states = (phone) => `<div style="padding:${phone ? 16 : 32}px"><h1>Sonderfälle</h1><div class="two" style="grid-template-columns:${phone ? '1fr' : '1fr 1fr'}">
<div class="card"><b>Noch nichts eingestellt</b><div class="drop m" style="margin-top:8px">Noch kein Logo. Bis dahin steht der Name in der Akzentfarbe oben.</div></div>
<div class="card"><b>Bestätigungs-Mail ausgeschaltet</b><div class="warn" style="margin-top:8px">Ohne Bestätigungs-Mail braucht die Anmeldeseite eine bestandene Sicherheitsprüfung. Schalten Sie sie unter <a>Schutz vor Bots</a> ein. Bis dahin werden Anmeldungen abgewiesen.</div></div>
<div class="card"><b>Laden</b><div class="skeleton" style="margin:12px 0;width:60%"></div><div class="skeleton" style="margin:12px 0;height:40px"></div><div class="skeleton" style="height:40px"></div></div>
<div class="card"><b>Speichern scheitert</b><div class="alert" style="margin-top:8px">Das Logo ist zu groß (höchstens 1 MB). Ihre Eingaben bleiben stehen.</div></div>
<div class="card"><b>Nur Leserecht</b><p class="m" style="margin-top:8px">Sie können die Einstellungen ansehen. Ändern darf, wer den Newsletter verwaltet.</p><p>Akzentfarbe: #0054a3</p></div></div></div>`;

const rest = (phone) => {
  const cat = (name, body) => `<div class="card"><h2>${name}</h2>${body}</div>`;
  return `<div style="padding:${phone ? 16 : 32}px"><h1>Die übrigen Kategorien</h1><p class="m">Jede erscheint einzeln rechts neben der Liste.</p><div class="two" style="grid-template-columns:${phone ? '1fr' : '1fr 1fr 1fr'}">
${cat('Versand', `${line('Absender', 'Beispielpraxis · Postfach und Grenzen je <a>Mailserver</a>', '')}${line('Zustellversuche je Mail', '', '<b>4</b>')}${line('Bericht nach dem Versand an', '', '<span class="inp">clara@example.test</span>')}${line('Test-Mails des Assistenten an', '', '<span class="inp">test@example.test</span>')}${save()}`)}
${cat('Kontakt und Rechtliches', `${field('Firma', 'Beispielpraxis')}${field('Straße, Ort', 'Musterweg 1, 12345 Beispielstadt')}${field('Telefon, E-Mail, Website', '0123 456 · praxis@example.test')}${field('Link zur Datenschutzerklärung', 'https://example.test/datenschutz')}${field('Link zum Impressum', 'https://example.test/impressum')}<p class="small m">Einwilligungstext: Stand Dezember 2026</p>${save()}`)}
${cat('Zuweisen', `<p class="small m">Nur für die Verwaltung aller Newsletter. Sie sehen zuerst, was mitgeht.</p>${line('Newsletter', '', '<span class="btn">Zuweisen</span>')}${line('Adresse in E-Mails', '', '<span class="btn">Zuweisen</span>')}${line('Website-Anbindung', '', '<span class="btn">Zuweisen</span>')}`)}</div></div>`;
};

const SCREENS = [
  ['1-settings', 'Einstellungen gegliedert', 'Hier prüfen: sechs Kategorien links, am Handy erst eine Liste. Passt die Aufteilung?', anmeldung, settingsList],
  ['2-branding', 'Branding je Newsletter', 'Hier prüfen: Sind alle Angaben zum Aussehen dabei, und reicht die Vorschau rechts?', branding],
  ['3-signup-page', 'Anmeldeseite im Editor', 'Hier prüfen: Die Seite wird wie eine Mail gebaut, das Formular (blau umrandet) ist fest.', editor],
  ['4-tab-and-link', 'Tab-Symbol und Link-Vorschau', 'Hier prüfen: Vergleich „Heute“ und „Neu“.', share],
  ['5-bot-protection', 'Neue Seite „Schutz vor Bots“', 'Hier prüfen: je Stelle eine Prüfung und die Statuszeile, darunter der Verlauf.', bots],
  ['6-admin-look', 'Aussehen der Verwaltung', 'Hier prüfen: Name, Logo und Farbe der Verwaltung selbst.', admin],
  ['7-states', 'Leer, Laden, Fehler, nur Lesen', 'Hier prüfen: Meldungen in Alltagssprache.', states],
  ['8-other-categories', 'Versand, Kontakt, Zuweisen', 'Hier prüfen: Liegt jede Einstellung am richtigen Platz?', rest],
];

const browser = await chromium.launch();
const shot = async (body, dark, phone) => {
  const p = await browser.newPage({ viewport: phone ? { width: 390, height: 800 } : { width: 1280, height: 800 } });
  await p.setContent(`<!doctype html><meta charset="utf-8"><style>${css}${extra}</style><body class="${dark ? 'dark' : ''} ${phone ? 'phone' : ''}">${body}</body>`);
  const wide = await p.evaluate(() => document.documentElement.scrollWidth - window.innerWidth);
  if (wide > 0) { process.exitCode = 1; console.error(`horizontal scrolling by ${wide}px (phone ${phone}): ${body.match(/<h1>(.*?)<\/h1>/)?.[1]}`); }
  const png = await p.screenshot({ fullPage: true });
  await p.close();
  return `data:image/png;base64,${png.toString('base64')}`;
};
// ONLY=1-settings,2-branding renders just those boards.
const only = process.env.ONLY?.split(',');
for (const [id, title, hint, view, phoneView] of SCREENS.filter(([id]) => !only || only.includes(id))) {
  for (const dark of [false, true]) {
    const desk = await shot(view(false), dark, false);
    const phone = await shot((phoneView ?? view)(true), dark, true);
    // Second phone screen of the settings: the sub page behind the list.
    const phone2 = phoneView ? await shot(view(true), dark, true) : null;
    const size = await browser.newPage();
    const height = (src) => size.evaluate((s) => new Promise((ok) => { const i = new Image(); i.onload = () => ok(i.height); i.src = s; }), src);
    const [dh, ph] = [await height(desk), await height(phone)];
    await size.close();
    const parts = !phone2 && ph > Math.max(dh, 900) * 1.15 ? Math.ceil(ph / Math.max(dh, 900)) : 1;
    const part = Math.ceil(ph / parts);
    const p = await browser.newPage({ viewport: { width: 1750 + 414 * ((phone2 ? 2 : parts) - 1), height: 400 } });
    const col = (label, src, w) => `<div style="width:${w}px"><b>${label}</b><img src="${src}" style="width:${w}px;display:block;margin-top:6px;border:1px solid #999"></div>`;
    const slice = (i) => `<div style="width:390px"><b>Handy (${i + 1} von ${parts})</b><div style="height:${Math.min(part, ph - i * part)}px;overflow:hidden;margin-top:6px;border:1px solid #999"><img src="${phone}" style="width:390px;display:block;margin-top:-${i * part}px"></div></div>`;
    const phones = parts > 1 ? Array.from({ length: parts }, (_, i) => slice(i)).join('') : col(phone2 ? 'Handy: Liste' : 'Handy', phone, 390);
    await p.setContent(`<body style="margin:0;padding:24px;background:${dark ? '#3a3a40' : '#e9e9ec'};color:${dark ? '#fff' : '#111'};font:18px -apple-system,Arial">
<div style="font-size:30px;font-weight:700">${title} · ${dark ? 'dunkel' : 'hell'} <span style="font-size:16px;font-weight:400">Entwurf mit Beispieldaten, noch nicht gebaut</span></div><div style="margin:6px 0 18px">${hint}</div>
<div style="display:flex;gap:24px;align-items:flex-start">${col('Rechner', desk, 1280)}${phones}${phone2 ? col('Handy: Unterseite', phone2, 390) : ''}</div></body>`);
    const png = `${OUT}${id}-${dark ? 'dark' : 'light'}.png`;
    await p.screenshot({ path: png, fullPage: true });
    await p.close();
    execFileSync('cwebp', ['-quiet', '-q', '82', png, '-o', png.replace('.png', '.webp')]);
    rmSync(png);
  }
}
await browser.close();
