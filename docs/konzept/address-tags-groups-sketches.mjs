// Mockups for docs/konzept/address-tags-groups.md (draft only, no product code): every view as desktop and phone,
// light and dark, written to docs/bilder/address-tags-groups/. Invented sample data only.
// Usage (after `scripts/konzept-pdf.sh …` installed Playwright once): node docs/konzept/address-tags-groups-sketches.mjs
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync, readFileSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const out = fileURLToPath(new URL('../bilder/address-tags-groups/', import.meta.url));
mkdirSync(out, { recursive: true });

// Colours as in frontend/src/verwaltung/verwaltung.css
const css = `
:root{--bg:oklch(1 0 0);--fg:oklch(.141 .005 285.823);--pri:oklch(.21 .006 285.885);--prifg:#fafafa;--mut:oklch(.5 .016 285.938);--line:oklch(.92 .004 286.32);--soft:oklch(.967 .001 286);--side:oklch(.985 0 0);--card:#fff;--bad:#b42318;--ok:#15803d;--warn:#92580a}
.dark{--bg:oklch(.141 .005 285.823);--fg:oklch(.985 0 0);--pri:oklch(.92 .004 286.32);--prifg:#18181b;--mut:oklch(.75 .015 286.067);--line:oklch(1 0 0/12%);--soft:oklch(.274 .006 286);--side:oklch(.21 .006 285.885);--card:oklch(.18 .005 286);--bad:#ff8a80;--ok:#6ee7a0;--warn:#f5c26b}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.45 -apple-system,"Helvetica Neue",Arial,sans-serif}
svg{width:18px;height:18px;fill:none;stroke:currentColor;stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;flex:none}
.app{display:flex;min-height:100vh}aside{width:240px;background:var(--side);border-right:1px solid var(--line);padding:18px 12px;flex:none;display:flex;flex-direction:column}
.brand{display:flex;align-items:center;gap:10px;margin:0 8px 8px;font-weight:700}.brand img{width:34px;height:34px}.top img{width:24px;height:24px}
aside small{display:flex;justify-content:space-between;align-items:center;color:var(--mut);margin:14px 8px 4px;font-size:13px}
aside .item{display:flex;align-items:center;gap:10px;padding:7px 10px;border-radius:8px}aside .item svg{color:var(--mut)}aside .on{background:var(--soft);font-weight:600}
aside .sub{padding-left:38px}.count{margin-left:auto;color:var(--mut);font-size:12px;font-weight:400}
.bottom{margin-top:auto;border-top:1px solid var(--line);padding-top:10px}
main{flex:1;min-width:0}.top{border-bottom:1px solid var(--line);padding:16px 28px;color:var(--mut);display:flex;gap:8px;align-items:center}.in{padding:24px 28px}
h1{margin:0 0 4px;font-size:30px;letter-spacing:-.01em;overflow-wrap:anywhere}h2{font-size:17px;margin:0 0 12px}h3{font-size:19px;margin:0 0 8px}p{margin:0 0 12px}.muted{color:var(--mut)}.small{font-size:13px}
.head{display:flex;justify-content:space-between;gap:16px;align-items:flex-end;margin-bottom:20px}.row{display:flex;gap:10px;align-items:center;flex-wrap:wrap}
.btn{display:inline-flex;align-items:center;justify-content:center;gap:8px;min-height:40px;padding:0 16px;border:1px solid var(--line);border-radius:10px;font-weight:600;background:var(--card);white-space:nowrap}
.btn.primary{background:var(--pri);color:var(--prifg);border-color:var(--pri)}.btn.danger{color:var(--bad)}.btn.off{opacity:.45}
.filters{display:flex;gap:12px}.field{margin-bottom:14px}.field>label{display:block;font-weight:600;margin-bottom:5px}
.input{border:1px solid var(--line);border-radius:10px;padding:9px 12px;min-height:40px;background:var(--card);min-width:150px}.select:after{content:"▾";float:right;margin-left:14px}
.table{border:1px solid var(--line);border-radius:12px;overflow:hidden}.tr{display:grid;grid-template-columns:var(--cols);gap:12px;align-items:center;padding:11px 16px;border-top:1px solid var(--line)}
.tr:first-child{border-top:0}.th{background:var(--side);color:var(--mut);font-weight:600;font-size:13px}.tr.sel{background:var(--soft)}
.box{display:inline-flex;width:18px;height:18px;border:1.5px solid var(--mut);border-radius:5px;align-items:center;justify-content:center;font-size:13px;flex:none}.box.on{background:var(--pri);border-color:var(--pri);color:var(--prifg)}
.chip{display:inline-flex;align-items:center;gap:5px;border:1px solid transparent;background:var(--soft);border-radius:99px;padding:2px 10px;font-size:12px;font-weight:600;white-space:nowrap;margin:2px 4px 2px 0}.sel .chip{border-color:var(--line);background:var(--card)}
.chip svg{width:13px;height:13px}.chip.wait{background:none;border:1px dashed var(--warn);color:var(--warn)}.chip.gone{background:none;border-color:var(--line);color:var(--mut);text-decoration:line-through}
.status{background:none;border-color:var(--line)}
.bar{display:flex;gap:10px;align-items:center;flex-wrap:wrap;border:1px solid var(--pri);border-radius:12px;padding:10px 14px;margin-bottom:12px}
.card{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:18px;margin-bottom:14px}.grid{display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:start}
.line{display:flex;justify-content:space-between;gap:12px;padding:8px 0;border-top:1px solid var(--line);align-items:center}
.empty{text-align:center;padding:44px 20px;border:1px solid var(--line);border-radius:12px}
.veil{position:fixed;inset:0;background:#000a;display:flex;align-items:flex-start;justify-content:center;padding:24px 14px}
.dialog{background:var(--bg);border:1px solid var(--line);border-radius:14px;padding:22px;width:540px;max-width:100%}
.choice{display:flex;gap:12px;border:1px solid var(--line);border-radius:12px;padding:12px 14px;margin-bottom:10px}.choice.on{border:2px solid var(--pri)}
.dot{width:18px;height:18px;border-radius:50%;border:1.5px solid var(--mut);flex:none;margin-top:2px}.on>.dot{border:6px solid var(--pri)}
.note{background:var(--soft);border-radius:10px;padding:10px 14px;margin:4px 0 14px}.note.warn{background:none;border:1px solid var(--warn)}
.actions{display:flex;justify-content:flex-end;gap:10px;margin-top:6px}
.phone aside{display:none}.phone .top{padding:14px 18px}.phone .in{padding:18px}.phone .head{display:block}.phone .head .row{margin-top:10px}
.phone .filters{display:block}.phone .grid{display:block}.phone .btn{min-height:44px}.phone .table{border:0;border-radius:0}.phone .table .tr.th{display:none}
.phone .tr{display:flex;gap:10px;align-items:flex-start;border:1px solid var(--line);border-radius:12px;margin-bottom:10px}
.phone .actions{flex-direction:column-reverse}
.all{display:none}.phone .all{display:flex;gap:10px;align-items:center;font-weight:600;padding:2px 14px 12px}
.compact{display:flex;gap:10px;align-items:center;margin-bottom:12px}.compact .input{flex:1;min-width:0}
.phone .head .btn.primary{width:100%}.remove{display:inline-flex;align-items:center;justify-content:center;width:36px;height:36px;border:1px solid var(--line);border-radius:8px;flex:none;font-size:16px}
.chip.x{font-size:13px;padding:5px 12px}.ok{border:1px solid var(--ok);border-radius:12px;padding:12px 14px;margin-bottom:12px}.ok .btn{margin-top:8px}.ok.part{border-color:var(--warn)}
.check{display:flex;gap:10px;align-items:flex-start;margin:0 0 14px}
.drawer .veil aside{display:flex;width:300px;min-height:100vh;background:var(--side)}.drawer .veil{padding:0;justify-content:flex-start;align-items:stretch}`;

const icons = {
  home: '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
  people: '<path d="M4 4a2 2 0 0 1 2-2h13v18H6a2 2 0 0 0-2 2z"/><circle cx="12" cy="9" r="2"/><path d="M8.5 15a3.5 3.5 0 0 1 7 0"/>',
  tag: '<path d="M3 12V4h8l10 10-8 8z"/><circle cx="7.5" cy="8.5" r="1"/>',
  form: '<path d="M6 2h9l5 5v15H6zM10 12l-2 2 2 2M14 12l2 2-2 2"/>',
  draft: '<path d="M12 20h9"/><path d="M16.4 3.6a2.1 2.1 0 0 1 3 3L7 19l-4 1 1-4z"/>',
  send: '<path d="M22 2 11 13M22 2l-7 20-4-9-9-4z"/>',
  mail: '<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/>',
  upload: '<path d="M12 15V3M7 8l5-5 5 5M4 15v4a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2v-4"/>',
  users: '<circle cx="9" cy="8" r="3.5"/><path d="M2.5 20a6.5 6.5 0 0 1 13 0"/><circle cx="17" cy="9" r="2.5"/><path d="M17 14.5a5 5 0 0 1 4.5 5"/>',
  gear: '<circle cx="12" cy="12" r="3"/><circle cx="12" cy="12" r="8" stroke-dasharray="3 2.5"/>',
  folder: '<path d="M3 6a2 2 0 0 1 2-2h4l2 3h8a2 2 0 0 1 2 2v9a2 2 0 0 1-2 2H5a2 2 0 0 1-2-2z"/>',
  plus: '<path d="M12 5v14M5 12h14"/>',
  person: '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  menu: '<path d="M4 6h16M4 12h16M4 18h16"/>',
};
const icon = (n) => `<svg viewBox="0 0 24 24" aria-hidden="true">${icons[n]}</svg>`;
const logo = `data:image/png;base64,${readFileSync(new URL('../../frontend/public/icon/icon-192.png', import.meta.url)).toString('base64')}`;

const groups = [['Stammgäste', 112], ['Verein', 48], ['Presse', 6], ['Lieferanten', 0]];
const item = (label, ic, on, count = '') => `<span class="item ${label === on ? 'on' : ''}">${ic ? icon(ic) : ''}${label}${count !== '' ? `<span class="count">${count}</span>` : ''}</span>`;
const sidebar = (on, canEdit = true, list = groups) => `<aside><div class="brand"><img src="${logo}" alt="">Newsletter</div><small>Newsletter</small>
${item('Übersicht', 'home', on)}${item('Empfänger', 'people', on)}
<small>Gruppen ${canEdit ? icon('plus') : ''}</small>${list.map(([n, c]) => item(n, 'folder', on, c)).join('') || '<span class="item muted small">Noch keine Gruppe</span>'}
<small></small>${[['Tags', 'tag'], ['Formulare', 'form'], ['Entwürfe', 'draft'], ['Versände', 'send'], ['Import', 'upload']].map(([l, i]) => item(l, i, on)).join('')}
<small>Verwaltung</small>${item('Personen & Rechte', 'users', on)}${item('Einstellungen', 'gear', on)}
<div class="bottom">${item('Clara Chef', 'person', on)}</div></aside>`;
const app = (on, crumb, body, phone, canEdit, list) => `<div class="app">${sidebar(on, canEdit, list)}<main><div class="top">${phone ? icon('menu') : ''}<img src="${logo}" alt="">${phone ? '' : 'Newsletter › '}${crumb}</div><div class="in">${body}</div></main></div>`;
const head = (title, text, buttons = '') => `<div class="head"><div><h1>${title}</h1><div class="muted">${text}</div></div><div class="row">${buttons}</div></div>`;
const field = (label, value, select = true) => `<div class="field" style="${select ? '' : 'flex:1'}"><label>${label}</label><div class="input ${select ? 'select' : 'muted'}">${value}</div></div>`;
const filters = (phone, tag = 'Alle', group = 'Alle', status = 'Alle') => {
  const active = [tag, group, status].filter((v) => v !== 'Alle');
  return phone
    ? `<div class="compact"><div class="input muted">Teil der Adresse</div><span class="btn">Filter${active.length ? ` (${active.length})` : ''}</span></div>${active.length ? `<p>${active.map((v) => `<span class="chip x">${v} ✕</span>`).join('')}</p>` : ''}`
    : `<div class="filters">${field('Suche', 'Teil der Adresse', false)}${field('Status', status)}${field('Tag', tag)}${field('Gruppe', group)}</div>`;
};

// A newsletter tag carries the envelope; a plain tag does not.
const nl = (name, state = '') => `<span class="chip ${state}">${icon('mail')}${name}${{ wait: ' · wartet', gone: ' · abgemeldet' }[state] ?? ''}</span>`;
const tg = (name) => `<span class="chip">${name}</span>`;
const status = (s) => `<span class="chip status">${s}</span>`;
const people = [
  ['anna.berg@example.test', 'angemeldet', nl('Praxis-Neuigkeiten') + nl('Rezepte'), 'Stammgäste'],
  ['ben.wolf@example.test', 'angemeldet', nl('Praxis-Neuigkeiten') + tg('Kartenverkauf'), 'Verein'],
  ['carla.stein@example.test', 'angemeldet', nl('Praxis-Neuigkeiten') + nl('Rezepte', 'wait'), 'Stammgäste, Presse'],
  ['david.kurz@example.test', 'abgemeldet', nl('Praxis-Neuigkeiten', 'gone') + tg('Sommerfest'), ''],
];
const club = [
  ['ben.wolf@example.test', 'angemeldet', nl('Praxis-Neuigkeiten') + tg('Kartenverkauf'), 'Verein'],
  ['emil.haas@example.test', 'angemeldet', nl('Praxis-Neuigkeiten') + nl('Rezepte'), 'Verein'],
  ['frieda.lang@example.test', 'angemeldet', nl('Praxis-Neuigkeiten'), 'Verein, Stammgäste'],
];
const cols = (check) => `${check ? '24px ' : ''}minmax(190px,1.3fr) 110px minmax(220px,1.6fr) 130px`;
const table = (rows, check, selected = [], phone = false, total = 248) => `${check ? `<div class="all"><span class="box ${selected.length ? 'on' : ''}">${selected.length ? '✓' : ''}</span>Alle ${total} auswählen</div>` : ''}<div class="table" style="--cols:${cols(check)}"><div class="tr th">${check ? `<span class="box ${selected.length ? 'on' : ''}">${selected.length ? '✓' : ''}</span>` : ''}<div>Adresse</div><div>Status</div><div>Tags</div><div>Gruppen</div></div>${rows.map(([mail, s, tags, g], i) => {
  const box = check ? `<span class="box ${selected.includes(i) ? 'on' : ''}">${selected.includes(i) ? '✓' : ''}</span>` : '';
  return `<div class="tr ${selected.includes(i) ? 'sel' : ''}">${box}${phone
    ? `<div><b>${mail}</b><div>${status(s)}${tags}</div><div class="muted small">${g}</div></div>`
    : `<div><b>${mail}</b></div><div>${status(s)}</div><div>${tags}</div><div class="muted">${g}</div>`}</div>`;
}).join('')}</div>`;

const dialog = (inner) => `<div class="veil"><div class="dialog">${inner}</div></div>`;
const listHead = (phone, canEdit = true) => head('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', canEdit ? `${phone ? '' : '<span class="btn">Als Tabelle herunterladen</span>'}<span class="btn primary">${icon('plus')}Empfänger hinzufügen</span>` : '');
const list = (phone, canEdit = true, rows = people) => `${listHead(phone, canEdit)}${filters(phone)}<p class="muted">248 Empfänger</p>${table(rows, canEdit, [], phone)}`;
const bar = (phone) => `<div class="bar"><b>48 ausgewählt</b><span class="muted">Alle 48 Treffer dieses Filters</span><span class="row" style="${phone ? '' : 'margin-left:auto'}"><span class="btn">Tag setzen</span><span class="btn">Tag entfernen</span><span class="btn">In Gruppe</span><span class="btn">Aus Gruppe</span></span></div>`;
const selection = (phone, notice = '', rows = club) => `${listHead(phone)}${filters(phone, 'Alle', 'Verein')}${notice || bar(phone)}${table(rows, true, notice ? [] : [0, 1, 2], phone, 48)}`;
const done = (phone) => selection(phone, `<div class="ok part"><b>Bestätigungs-Mails für „Rezepte“: 40 verschickt, 2 nicht.</b><div class="small muted">6 Adressen übersprungen: 3 haben den Tag schon oder warten, 2 haben sich selbst abgemeldet, 1 ist unzustellbar.</div><span class="btn">2 Mails erneut senden</span></div>`, club.map(([mail, s, tags, g]) => [mail, s, tags.includes('Rezepte') ? tags : tags + nl('Rezepte', 'wait'), g]));
const unsubscribed = (phone) => `${listHead(phone)}${filters(phone, 'Rezepte', 'Alle', 'abgemeldet')}<p class="muted">2 Empfänger</p>${table([
  ['gerd.moll@example.test', 'abgemeldet', nl('Rezepte', 'gone'), ''],
  ['hanna.roth@example.test', 'abgemeldet', nl('Rezepte', 'gone') + nl('Praxis-Neuigkeiten'), 'Verein'],
], true, [], phone, 2)}`;
// Phone only: what the "Filter" button opens.
const filterPanel = dialog(`<h3>Filter</h3>${field('Status', 'Alle')}${field('Tag', 'Alle')}${field('Gruppe', 'Alle')}<p><span class="btn">Als Tabelle herunterladen</span></p><div class="actions"><span class="btn">Zurücksetzen</span><span class="btn primary">248 Empfänger zeigen</span></div>`);

const choice = (on, title, text) => `<div class="choice ${on ? 'on' : ''}"><span class="dot"></span><div><b>${title}</b><div class="muted small">${text}</div></div></div>`;
const setDialog = (withMail) => dialog(`<h3>Tag setzen für 48 Adressen</h3>${field('Tag', 'Rezepte (Newsletter)')}
<p><b>Soll die Person vorher zustimmen?</b></p>
${choice(withMail, 'Mit Bestätigungs-Mail', 'Jede Person bekommt eine Mail und erhält „Rezepte“ erst, wenn sie auf den Link klickt.')}
${choice(!withMail, 'Ohne Bestätigung', 'Gilt sofort, keine Mail. Nur wählen, wenn die Zustimmung schon vorliegt.')}
${withMail
    ? `<div class="note row" style="flex-wrap:nowrap">${icon('mail')}<b>Beim Speichern gehen 42 Mails raus.</b></div>`
    : '<div class="note warn"><b>Es wird protokolliert:</b> „Ohne Bestätigung zugeordnet von Clara Chef“, mit Datum, Adresse und Tag. 41 Adressen erhalten „Rezepte“ sofort.</div>'}
<p class="small muted">Übersprungen: 3 haben den Tag schon oder warten · 2 haben sich selbst abgemeldet · 1 ist unzustellbar${withMail ? '' : ' · 1 hat die eigene Adresse noch nie bestätigt'}</p>
<div class="actions"><span class="btn">Abbrechen</span><span class="btn primary">${withMail ? '42 Mails senden' : 'Ohne Mail zuordnen'}</span></div>`);
// Question 2: a tag without newsletter.
const setPlainTag = dialog(`<h3>Tag setzen für 48 Adressen</h3>${field('Tag', 'Kartenverkauf')}
<p><b>Soll die Person vorher zustimmen?</b></p>
${choice(false, 'Mit Bestätigungs-Mail', 'Jede Person bekommt eine Mail und erhält den Tag erst, wenn sie auf den Link klickt.')}
${choice(true, 'Ohne Bestätigung', 'Gilt sofort, keine Mail. Nur wählen, wenn die Zustimmung schon vorliegt.')}
<div class="note warn"><b>43 Adressen bekommen ab jetzt die Mails an „Kartenverkauf“.</b> Protokolliert als „Ohne Bestätigung zugeordnet von Clara Chef“.</div>
<p class="small muted">Übersprungen: 3 haben den Tag schon · 1 ist unzustellbar · 1 hat die eigene Adresse noch nie bestätigt</p>
<div class="actions"><span class="btn">Abbrechen</span><span class="btn primary">Ohne Mail zuordnen</span></div>`);
const addRecipient = dialog(`<h3>Empfänger hinzufügen</h3><p class="muted">Für neue Adressen. Sie bekommen eine Bestätigungs-Mail; Newsletter gehen erst nach der Bestätigung hinaus.</p>${field('E-Mail-Adresse', 'neu@example.test', false)}${field('Newsletter', 'Praxis-Neuigkeiten')}<div class="actions"><span class="btn">Abbrechen</span><span class="btn primary">Hinzufügen</span></div>`);
const bulkRemove = dialog(`<h3>Tag bei 48 Adressen entfernen</h3>${field('Tag', 'Rezepte (Newsletter)')}<p>3 der 48 ausgewählten Adressen haben diesen Tag. Sie bekommen „Rezepte“ dann nicht mehr.</p><p class="muted">Das gilt als „falsch zugeordnet“, Sie können den Tag später wieder setzen. Möchte eine Person keine Mails mehr, entfernen Sie den Tag an ihrer Adresse.</p><div class="actions"><span class="btn">Abbrechen</span><span class="btn danger">Bei 3 entfernen</span></div>`);

const tagLine = (chip, text, remove, extra = '') => `<div class="line"><div>${chip}<div class="small muted">${text}</div>${extra}</div>${remove ? '<span class="remove" aria-label="Entfernen">✕</span>' : ''}</div>`;
const facts = (rows) => rows.map(([a, b]) => `<div class="line"><div><div class="small muted">${a}</div>${b}</div></div>`).join('');
const entry = (title, detail) => `<div class="line"><div>${title}<div class="small muted">${detail}</div></div></div>`;
const single = (canEdit) => `<p class="muted">← Alle Empfänger</p><h1>carla.stein@example.test</h1><p class="row">${status('angemeldet')}${canEdit ? '<span class="btn">Adresse ändern</span>' : ''}</p><div class="grid"><div>
<div class="card"><h2>Tags</h2>${[
  [nl('Praxis-Neuigkeiten'), 'Bestätigt am 04.12.2026', true],
  [nl('Rezepte', 'wait'), 'Wartet auf die Bestätigung · Mail gesendet am 18.12.2026', true, canEdit ? '<span class="btn" style="margin-top:6px">Mail erneut senden</span>' : ''],
  [tg('Kartenverkauf'), 'Über die Website vorgemerkt', true],
  [tg('Sommerfest'), 'Ohne Bestätigung zugeordnet von Clara Chef am 18.12.2026', true],
  [nl('Seminare', 'gone'), 'Selbst abgemeldet am 02.12.2026', false],
].map(([c, t, r, x]) => tagLine(c, t, canEdit && r, x)).join('')}${canEdit ? `<p style="margin:12px 0 0"><span class="btn">${icon('plus')}Tag setzen</span></p>` : '<p class="small muted" style="margin:12px 0 0">Sie dürfen Tags und Gruppen ansehen, aber nicht ändern.</p>'}</div>
<div class="card"><h2>Gruppen</h2><p>${['Stammgäste', 'Presse'].map((g) => `<span class="chip x">${g}${canEdit ? ' &nbsp;✕' : ''}</span>`).join('')}</p><p class="small muted">Gruppen dienen nur zum Ordnen. Sie ändern nicht, wer Mails bekommt.</p>${canEdit ? `<span class="btn">${icon('plus')}In Gruppe aufnehmen</span>` : ''}</div>
<div class="card"><h2>Vormerkungen</h2>${entry('<b>Kartenverkauf</b> · bestätigt am 05.12.2026', 'Eingetragen am 05.12.2026 · über die Website<br>Wortlaut: Ich möchte zum Kartenverkauf eine E-Mail bekommen.')}</div></div>
<div><div class="card"><h2>Einwilligung</h2><p><b>Praxis-Neuigkeiten</b></p>${facts([['Herkunft', 'Anmeldeseite'], ['Eingetragen am', '04.12.2026, 18:58 · IP-Adresse 192.0.2.7'], ['Bestätigt', '04.12.2026, 19:03 · IP-Adresse 192.0.2.7'], ['Einwilligungstext', 'Fassung 2']])}
<p style="margin-top:14px"><b>Rezepte</b></p>${facts([['Bestätigt', 'noch nicht, Mail gesendet am 18.12.2026']])}
<p style="margin-top:14px"><b>Seminare</b></p>${facts([['Bestätigt', '12.11.2026, 09:15'], ['Abgemeldet', '02.12.2026, 08:41']])}</div>
<div class="card"><h2>Verlauf</h2>${[
  ['Von Clara Chef „Sommerfest“ ohne Bestätigung zugeordnet', '18.12.2026, 10:12'],
  ['Von Clara Chef Bestätigungs-Mail für „Rezepte“ gesendet', '18.12.2026, 10:10'],
  ['Für „Kartenverkauf“ vorgemerkt und bestätigt', '05.12.2026, 11:20'],
  ['Anmeldung bestätigt: „Praxis-Neuigkeiten“', '04.12.2026, 19:03'],
  ['Selbst von „Seminare“ abgemeldet', '02.12.2026, 08:41'],
].map(([a, b]) => entry(a, b)).join('')}</div></div></div>`;

const removeDialog = dialog(`<h3>„Praxis-Neuigkeiten“ bei carla.stein@example.test entfernen?</h3><p class="muted">Die Person bekommt „Praxis-Neuigkeiten“ dann nicht mehr. Warum?</p>
${choice(false, 'Falsch zugeordnet', 'Sie können den Tag später wieder setzen.')}
${choice(true, 'Die Person möchte das nicht mehr', 'Zählt als Abmeldung. Wieder anmelden kann sich nur die Person selbst.')}
<div class="check"><span class="box"></span>Auch von allen anderen Newslettern abmelden</div>
<div class="actions"><span class="btn">Abbrechen</span><span class="btn danger">Entfernen</span></div>`);

const groupHead = (name, count) => head(name, `Gruppe · ${count} Adressen. Nur zum Ordnen, ohne Wirkung auf den Versand.`, '<span class="btn">Umbenennen</span><span class="btn danger">Gruppe löschen</span>');
const groupView = (phone) => `${groupHead('Stammgäste', 112)}${filters(phone, 'Alle', 'Stammgäste')}<p class="muted">112 Empfänger</p>${table([people[0], people[2]], true, [], phone, 112)}`;
const groupEmpty = `${groupHead('Lieferanten', 0)}<div class="empty"><h3>Noch niemand in dieser Gruppe</h3><p class="muted">Markieren Sie Adressen in der Empfängerliste und wählen Sie „In Gruppe“.</p><span class="btn primary">Zur Empfängerliste</span></div>`;
const noMatch = (phone) => `${listHead(phone)}${filters(phone, 'Kartenverkauf', 'Presse')}<div class="empty"><h3>Keine Adresse passt zu diesem Filter</h3><p class="muted">Ändern Sie Tag, Gruppe, Status oder Suche.</p><span class="btn">Filter zurücksetzen</span></div>`;
const newGroup = dialog(`<h3>Neue Gruppe</h3>${field('Name', 'Stammgäste', false)}<p class="small" style="color:var(--bad);margin-top:-8px">Diese Gruppe gibt es schon.</p><div class="actions"><span class="btn">Abbrechen</span><span class="btn primary">Anlegen</span></div>`);
const tagsPage = (phone) => `${head('Tags', 'Wer welche Mails bekommt.', `<span class="btn primary">${icon('plus')}Neuer Tag</span>`)}<div class="table" style="--cols:1.4fr 1.6fr 130px 130px"><div class="tr th"><div>Name</div><div>Art</div><div>Adressen</div><div></div></div>${[
  [nl('Praxis-Neuigkeiten'), 'Newsletter', '231', 'Einstellungen'], [nl('Rezepte'), 'Newsletter', '87', 'Einstellungen'], [nl('Seminare'), 'Newsletter', '19', 'Einstellungen'],
  [tg('Kartenverkauf'), 'Tag', '12', 'Bearbeiten'], [tg('Sommerfest'), 'Tag', '9', 'Bearbeiten'],
].map(([c, k, n, b]) => phone
  ? `<div class="tr"><div style="flex:1">${c}<div class="muted small">${k} · ${n} Adressen</div></div><span class="btn">${b}</span></div>`
  : `<div class="tr"><div>${c}</div><div class="muted">${k}</div><div>${n}</div><div><span class="btn">${b}</span></div></div>`).join('')}</div>`;

const deleteGroup = dialog(`<h3>Gruppe „Stammgäste“ löschen?</h3><p>Die 112 Adressen bleiben erhalten, mit ihren Tags. Nur die Gruppe verschwindet. Das lässt sich nicht rückgängig machen.</p><div class="actions"><span class="btn">Abbrechen</span><span class="btn danger">Gruppe löschen</span></div>`);
const addToGroup = dialog(`<h3>48 Adressen in eine Gruppe aufnehmen</h3>${field('Gruppe', 'Stammgäste')}<p class="small muted">Ändert nicht, wer Mails bekommt. Wer schon in der Gruppe ist, bleibt einfach darin.</p><div class="actions"><span class="btn">Abbrechen</span><span class="btn primary">48 aufnehmen</span></div>`);

// name, sidebar selection, breadcrumb, body(phone), dialog, may edit
const views = [
  ['01-list', 'Empfänger', 'Empfänger', (p) => list(p)],
  ['02-selection', 'Empfänger', 'Empfänger', (p) => selection(p)],
  ['03-set-with-mail', 'Empfänger', 'Empfänger', (p) => selection(p), setDialog(true)],
  ['04-set-without-mail', 'Empfänger', 'Empfänger', (p) => selection(p), setDialog(false)],
  ['05-recipient', 'Empfänger', 'Empfänger', () => single(true)],
  ['06-remove', 'Empfänger', 'Empfänger', () => single(true), removeDialog],
  ['07-group', 'Stammgäste', 'Gruppe Stammgäste', (p) => groupView(p)],
  ['08-group-empty', 'Lieferanten', 'Gruppe Lieferanten', () => groupEmpty],
  ['09-no-match', 'Empfänger', 'Empfänger', (p) => noMatch(p)],
  ['10-new-group', 'Empfänger', 'Empfänger', (p) => list(p), newGroup],
  ['11-tags', 'Tags', 'Tags', (p) => tagsPage(p)],
  ['12-recipient-read-only', 'Empfänger', 'Empfänger', () => single(false), '', false],
  ['14-add-recipient', 'Empfänger', 'Empfänger', (p) => list(p), addRecipient],
  ['15-bulk-remove', 'Empfänger', 'Empfänger', (p) => selection(p), bulkRemove],
  ['16-bulk-done', 'Empfänger', 'Empfänger', (p) => done(p)],
  ['18-set-plain-tag', 'Empfänger', 'Empfänger', (p) => selection(p), setPlainTag],
  ['19-unsubscribed', 'Empfänger', 'Empfänger', (p) => unsubscribed(p)],
  ['21-delete-group', 'Stammgäste', 'Gruppe Stammgäste', (p) => groupView(p), deleteGroup],
  ['22-add-to-group', 'Empfänger', 'Empfänger', (p) => selection(p), addToGroup],
];

const browser = await chromium.launch();
const shoot = async (name, phone, html, cls = '') => {
  for (const [theme, suffix] of [['', 'light'], ['dark', 'dark']]) {
    const page = await browser.newPage({ viewport: phone ? { width: 390, height: 844 } : { width: 1280, height: 800 }, deviceScaleFactor: phone ? 2 : 1 });
    await page.setContent(`<!doctype html><meta charset="utf-8"><style>${css}</style><body class="${theme} ${phone ? 'phone' : ''} ${cls}">${html}</body>`);
    const overflow = await page.evaluate(() => document.documentElement.scrollWidth > innerWidth);
    if (overflow) throw new Error(`${name}: horizontal overflow on ${phone ? 'phone' : 'desktop'}`);
    // Dialogs are captured as the viewport, pages in full.
    await page.screenshot({ path: `${out}${name}-${phone ? 'phone' : 'desktop'}-${suffix}.png`, fullPage: !html.includes('class="veil"') });
    await page.close();
  }
};
for (const [name, on, crumb, body, overlay = '', canEdit = true] of views) {
  for (const phone of [false, true]) await shoot(name, phone, app(on, crumb, body(phone), phone, canEdit) + overlay);
}
await shoot('17-filter', true, app('Empfänger', 'Empfänger', list(true), true) + filterPanel);
// First use: no group exists yet, the sidebar says so next to the "+" and no address has one.
const noGroups = people.map(([mail, s, tags]) => [mail, s, tags, '']);
for (const phone of [false, true]) {
  const page = phone
    ? `${app('Empfänger', 'Empfänger', list(true, true, noGroups), true)}<div class="veil">${sidebar('Empfänger', true, [])}</div>`
    : app('Empfänger', 'Empfänger', list(false, true, noGroups), false, true, []);
  await shoot('20-no-groups', phone, page, phone ? 'drawer' : '');
}
// Phone menu: the groups live in the same sidebar, opened over the page.
await shoot('13-menu', true, `${app('Empfänger', 'Empfänger', list(true), true)}<div class="veil">${sidebar('Stammgäste')}</div>`, 'drawer');
await browser.close();
