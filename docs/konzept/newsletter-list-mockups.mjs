// Concept mockups "customers become newsletters" (no product code, invented data only).
// Run: node docs/konzept/newsletter-list-mockups.mjs → target/concept-images/newsletter-list/
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';
import { css, icon, navItem, buttonIcon, pageHead, chip, btn, check, footer, success, table } from './mockup-lib.mjs';

const extra = `
.tile{background:#0054a3}.pick{border:2px solid #0054a3!important}
.menu{border:1px solid var(--line);border-radius:10px;background:var(--card);margin-top:6px;padding:6px;box-shadow:0 8px 24px #0003}
.menu .g{color:var(--mut);font-size:12px;font-weight:600;padding:8px 8px 2px}.menu .o{padding:6px 8px 6px 18px;border-radius:6px}.menu .o.on{background:var(--soft);font-weight:600}
.drawer{position:fixed;inset:0 56px 0 0;background:var(--side);border-right:1px solid var(--line);padding:16px 12px;overflow:hidden}
.drawer small{display:block;color:var(--mut);margin:12px 8px 4px}.drawer .item{display:flex;align-items:center;gap:10px;padding:9px 10px;border-radius:8px}
.drawer svg{width:18px;height:18px;fill:none;stroke:var(--mut);stroke-width:1.8}.drawer .active{background:var(--soft);font-weight:600}
.shade{position:fixed;inset:0;background:#0007}
.group{font-weight:700;margin:18px 0 8px;display:flex;align-items:center;gap:10px}.group .btn{min-height:32px;font-weight:500;font-size:13px}
.warn{border:1px solid #b45309;border-radius:10px;padding:10px 12px;margin:0 0 12px}.dark .warn{border-color:#fbbf24}
.phone .dlg{padding:18px}.phone .dlg .btn{white-space:normal;text-align:center}.phone h1{font-size:26px}.phone .actions .btn{flex:1}`;

const PAGES = ['Übersicht', 'Empfänger', 'Tags', 'Formulare', 'Entwürfe', 'Versände', 'Import'];
const ADMIN = ['Personen & Rechte', 'Mailserver', 'Newsletter', 'Server', 'Einstellungen'];
const ico = (n) => (n === 'Newsletter' ? icon('Versände') : icon(n));
const item = (n, active) => (n === 'Newsletter' ? `<span class="item ${n === active ? 'active' : ''}">${ico(n)}${n}</span>` : navItem(n, active));

const switcher = (current, open) => `<small>Newsletter wählen</small><div class="inp sel ${open ? 'pick' : ''}">${current}</div>${open
  ? `<div class="menu"><div class="g">Praxen</div><div class="o on">Praxis Nord</div><div class="o">Praxis Süd</div><div class="g">Vereine</div><div class="o">Kulturverein</div><div class="o">Sportverein</div><div class="g">Ohne Gruppe</div><div class="o">Hofladen</div></div>`
  : ''}`;
const side = (active, current, open) => `<div class="logo"><span class="tile">N</span><b>Newsletter</b></div>${switcher(current, open)}<div style="height:10px"></div>${PAGES.map((n) => item(n, active)).join('')}${open ? '' : `<small>Verwaltung</small>${ADMIN.map((n) => item(n, active)).join('')}`}`;
const app = (active, content, phone, current = 'Praxis Nord', open = false) =>
  `<div class="app"><aside>${side(active, current, open)}</aside><main><div class="top"><span class="path">${phone ? '☰ &nbsp;' : ''}<span class="tile k">N</span>${phone ? `${active} · ${current}` : `Newsletter › ${ADMIN.includes(active) ? 'Verwaltung' : current} › ${active}`}</span>${icon('Appearance')}</div><div class="content">${content}</div></main></div>`;
const dialog = (behind, html) => `${behind}<div class="scrim"><div class="dlg">${html}</div></div>`;
const persons = (n) => `${n} ${n === 1 ? 'Person' : 'Personen'}`;
const cards = (rows) => rows.map(([title, lines, right = '']) => `<div class="card" style="padding:12px 14px;margin-bottom:8px"><b>${title}</b><div class="m small">${lines}</div>${right ? `<div style="margin-top:8px">${right}</div>` : ''}</div>`).join('');

/* 1 – switcher */
const overview = (phone) => `${pageHead('Übersicht', 'Praxis Nord · nur die Zahlen dieses Newsletters')}
<div class="row" style="align-items:stretch">${[['1.284', 'Angemeldet'], ['17', 'Warten auf Bestätigung'], ['46', 'Abgemeldet']].map(([n, l]) => `<div class="card" style="flex:1;min-width:${phone ? 140 : 180}px"><h1>${n}</h1><div class="m">${l}</div></div>`).join('')}</div>`;
const m1 = (phone) => (phone
  ? `${app('Übersicht', overview(true), true)}<div class="shade"></div><div class="drawer">${side('Übersicht', 'Praxis Nord', true)}</div>`
  : app('Übersicht', overview(false), false, 'Praxis Nord', true));

/* 2 – administration page "Newsletter" */
const groupBlock = (phone, name, rows) => {
  const head = `<div class="group">${name}${name === 'Ohne Gruppe' ? '' : btn('Gruppe ändern')}</div>`;
  if (phone) return head + cards(rows.map(([n, a, p]) => [n, `${a} angemeldet · Zugriff: ${persons(p)}`, btn('Verwalten')]));
  return head + table('2fr 1fr 1fr auto', ['Newsletter', 'Angemeldet', 'Zugriff', ''], rows.map(([n, a, p]) => [`<b>${n}</b>`, a, persons(p), btn('Verwalten')]));
};
const newsletters = (phone) => app('Newsletter', `${pageHead('Newsletter', 'Jeder Newsletter hat seine eigene Adressliste. Gruppen ordnen sie und regeln den Zugriff.', `${btn('Neue Gruppe')}${btn('Neuer Newsletter', 'p')}`)}
${groupBlock(phone, 'Praxen', [['Praxis Nord', '1.284', 3], ['Praxis Süd', '962', 2]])}
${groupBlock(phone, 'Vereine', [['Kulturverein', '410', 2], ['Sportverein', '233', 1]])}
${groupBlock(phone, 'Ohne Gruppe', [['Hofladen', '87', 1]])}`, phone);

/* 3 – access of one person */
const person = (phone) => {
  const rows = [
    ['Gruppe „Praxen“', 'Praxis Nord, Praxis Süd und jeder Newsletter, der dazukommt', 'Adresspflege'],
    ['Newsletter „Hofladen“', 'nur dieser Newsletter', 'Verwaltung'],
  ];
  return app('Personen & Rechte', `${pageHead('Erika Muster', 'erika.muster@example.test')}
<h2>Zugriff</h2>
${phone ? cards(rows.map(([t, s, r]) => [t, s, `<div class="row"><span class="inp sel">${r}</span>${btn('Entfernen', 'r')}</div>`]))
    : table('2.4fr 1.3fr auto', ['Worauf', 'Rolle', ''], rows.map(([t, s, r]) => [`<b>${t}</b><div class="m small">${s}</div>`, `<span class="inp sel" style="display:inline-block">${r}</span>`, btn('Entfernen', 'r')]))}
<div style="margin:12px 0 18px">${btn(`${buttonIcon('Plus')}Zugriff geben`)}</div>
<div class="card"><b>Kann Adressen sehen von</b><div class="row" style="margin-top:8px">${['Praxis Nord', 'Praxis Süd', 'Hofladen'].map((n) => chip(n)).join('')}</div><div class="m small" style="margin-top:8px">Alle anderen Newsletter sieht Erika nicht, auch nicht deren Namen.</div></div>`, phone);
};

/* 4 – move a newsletter into a group */
const groupConfirm = (phone) => dialog(newsletters(phone), `<h2>„Hofladen“ in die Gruppe „Praxen“ legen?</h2>
<div class="warn"><b>2 Personen sehen danach die Adressen von „Hofladen“:</b><br>Max Beispiel (Verwaltung), Kim Vorlage (Adresspflege)</div>
<p>Grund: Beide haben Zugriff auf die ganze Gruppe „Praxen“.</p>
<p class="m small">Wird der Newsletter wieder herausgenommen, endet dieser Zugriff sofort.</p>
${footer(btn('Abbrechen'), btn('In Gruppe legen', 'p'))}`);

/* 5 – address list of one newsletter, tags without confirmation */
const list = (phone) => {
  const rows = [
    ['anna@example.test', 'Angemeldet', ['Rezepte', 'Termine']],
    ['ben@example.test', 'Angemeldet', ['Termine']],
    ['cleo@example.test', 'Abgemeldet', []],
    ['dora@example.test', 'Wartet auf Bestätigung', ['Rezepte']],
  ];
  const status = (s) => chip(s, s === 'Angemeldet' ? 'style="color:#15803d;border-color:#15803d66"' : '');
  const tags = (t) => t.map((x) => chip(x, 'style="background:var(--soft);border-color:transparent"')).join(' ') || '<span class="m">–</span>';
  return app('Empfänger', `${pageHead('Empfänger', 'Adressliste von Praxis Nord. Andere Newsletter führen ihre eigene Liste.', `${btn(`${buttonIcon('Download')}Export`)}${btn('Adresse hinzufügen', 'p')}`)}
${success('Tag „Termine“ bei ben@example.test gesetzt. Es wurde keine Mail geschickt.')}
<div class="row" style="margin-bottom:12px"><span class="inp sel">Tag: Alle</span><span class="inp sel">Status: Alle</span></div>
${phone ? cards(rows.map(([e, s, t]) => [e, '', `<div class="row">${status(s)} ${tags(t)} ${btn('Tags')}</div>`]))
    : table('2fr 1.4fr 1.4fr auto', ['Adresse', 'Status', 'Tags', ''], rows.map(([e, s, t]) => [e, status(s), tags(t), btn('Tags')]))}`, phone);
};

/* 6 – move people to another newsletter */
const move = (phone) => dialog(list(phone), `<h2>In anderen Newsletter verschieben</h2>
<div class="field"><label>Ziel</label><div class="inp sel">Praxis Süd</div></div>
<div class="warn"><b>Diese 2 Empfänger haben sich bei „Praxis Nord“ angemeldet.</b> Nur verschieben, wenn sie wirklich Post von „Praxis Süd“ erwarten.</div>
<p><b>Geht mit:</b> Anmeldestand, Nachweis der Einwilligung, Tags „Rezepte“ und „Termine“.</p>
<p><b>Schon vorhanden:</b> 1 Adresse steht auch bei „Praxis Süd“. Beide werden zu einem Eintrag; eine Abmeldung bleibt eine Abmeldung.</p>
${check('Die Einwilligung gilt auch bei „Praxis Süd“.')}
${footer(btn('Abbrechen'), btn('2 Empfänger verschieben', 'p'))}`);

/* 7 – delete a newsletter */
const remove = (phone) => dialog(newsletters(phone), `<h2>„Sportverein“ endgültig löschen?</h2>
<p>Gelöscht werden <b>233 angemeldete und 41 weitere Adressen</b>, ihre Einwilligungsnachweise, 5 Entwürfe, 12 Versände, 3 Tags, 1 Formular und die Website-Anbindung.</p>
<p>${btn(`${buttonIcon('Download')}Adressen und Nachweise herunterladen`)}</p>
<div class="field"><label>Zum Bestätigen den Namen eintippen</label><div class="inp">Sportverein</div></div>
${check('Ich weiß: Das lässt sich nicht rückgängig machen.')}
<p class="m small">Nur vorübergehend aufhören? „Stilllegen“ hält Anmeldung und Versand an, die Daten bleiben.</p>
${footer(btn('Abbrechen'), btn('Stilllegen'), btn('Endgültig löschen', 'r'))}`);

const views = [
  ['1-switcher', 'Bild 1 · Umschalter: Newsletter statt Kunde', 'Hier prüfen: Findest du deinen Newsletter, nach Gruppen sortiert?', m1],
  ['2-newsletters', 'Bild 2 · Seite „Newsletter“ (ersetzt „Kunden“)', 'Hier prüfen: Reichen Gruppen in einer Ebene?', newsletters],
  ['3-access', 'Bild 3 · Zugriff einer Person', 'Hier prüfen: Ist klar, wer welche Adresslisten sieht?', person],
  ['4-group-confirm', 'Bild 4 · Newsletter in eine Gruppe legen', 'Hier prüfen: Reicht diese Warnung, wenn dadurch Personen Adressen sehen?', groupConfirm],
  ['5-recipients', 'Bild 5 · Adressliste je Newsletter, Tag ohne Bestätigung', 'Hier prüfen: eigene Liste, Tag sofort gesetzt, keine Mail.', list],
  ['6-move', 'Bild 6 · Empfänger verschieben (ersetzt „Kunde zuweisen“)', 'Hier prüfen: Ist der Hinweis zur Einwilligung richtig?', move],
  ['7-delete', 'Bild 7 · Newsletter löschen (ersetzt „Kunden löschen“)', 'Hier prüfen: Herunterladen, Name eintippen, oder lieber nur stilllegen.', remove],
];

const out = 'target/concept-images/newsletter-list/';
mkdirSync(out, { recursive: true });
const browser = await chromium.launch();
const tooWide = [];
const shot = async (file, html, phone, dark) => {
  const page = await browser.newPage({ viewport: { width: phone ? 390 : 1000, height: phone ? 780 : 640 }, deviceScaleFactor: 2 });
  await page.setContent(`<meta charset="utf-8"><style>${css}${extra}</style><body class="${phone ? 'phone' : 'desktop'} ${dark ? 'dark' : ''}">${html(phone)}</body>`);
  if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) tooWide.push(`${file} ${phone ? 'phone' : 'desktop'}`);
  // Dialogs and the drawer are fixed in the window; other pages may be longer than the window.
  const png = await page.screenshot({ fullPage: !(await page.$('.scrim, .drawer')) });
  await page.close();
  return `data:image/png;base64,${png.toString('base64')}`;
};
for (const [file, title, question, html] of views) {
  const [dl, dd, pl, pd] = [await shot(file, html, false, false), await shot(file, html, false, true), await shot(file, html, true, false), await shot(file, html, true, true)];
  const figure = (label, src, width) => `<figure style="margin:0"><figcaption style="font-size:15px;margin-bottom:4px">${label}</figcaption><img style="display:block;width:${width}px;border:1px solid #999" src="${src}"></figure>`;
  const sheet = await browser.newPage({ viewport: { width: 1030, height: 100 }, deviceScaleFactor: 1.5 });
  await sheet.setContent(`<meta charset="utf-8"><body style="margin:0;padding:15px;background:#d9d9de;color:#111;font:17px -apple-system,Arial">
    <div style="font-weight:700;font-size:21px">${title}</div><div style="margin:2px 0 12px">${question}</div>
    ${figure('Rechner, hell', dl, 1000)}
    <div style="display:flex;gap:16px;margin-top:14px;align-items:flex-start">${figure('Rechner, dunkel', dd, 468)}${figure('Handy, hell', pl, 250)}${figure('Handy, dunkel', pd, 250)}</div>`);
  await sheet.screenshot({ path: `${out}${file}.png`, fullPage: true });
  // Phone only, side by side, for reading on the phone.
  await sheet.setViewportSize({ width: 826, height: 100 });
  await sheet.setContent(`<meta charset="utf-8"><body style="margin:0;padding:15px;background:#d9d9de;color:#111;font:17px -apple-system,Arial">
    <div style="font-weight:700;font-size:20px">${title}</div><div style="margin:2px 0 12px">${question}</div>
    <div style="display:flex;gap:16px">${figure('Handy, hell', pl, 390)}${figure('Handy, dunkel', pd, 390)}</div>`);
  await sheet.screenshot({ path: `${out}${file}-phone.png`, fullPage: true });
  await sheet.close();
}
await browser.close();
console.log(`${views.length * 2} images, too wide: ${tooWide.join(', ') || 'none'}`);
