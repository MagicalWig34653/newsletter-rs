// Mockups for the eight concepts of HITL 20.12. (points 5–12; concept only, no product code).
// One sheet per view and device, light and dark, written to target/concept-images/ (not committed; the PDFs go to the cards).
// Invented example values only. Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright):
//   node docs/konzept/hitl-1220-mockups.mjs [prefix]
import { fileURLToPath } from 'node:url';
import { app, btn, buttonIcon, chip, pageHead, render, table } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../../target/concept-images/', import.meta.url));
const only = process.argv[2] ?? '';

// ------------------------------------------------------------------ shared pieces
const svg = (d, size = 16) => `<svg viewBox="0 0 24 24" width="${size}" height="${size}" style="fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round;stroke-linejoin:round;vertical-align:-3px" aria-hidden="true">${d}</svg>`;
const I = {
  max: svg('<path d="M15 3h6v6M9 21H3v-6M21 3l-7 7M3 21l7-7"/>'),
  min: svg('<path d="M4 14h6v6M20 10h-6V4M14 10l7-7M3 21l7-7"/>'),
  undo: svg('<path d="M9 14 4 9l5-5"/><path d="M4 9h10.5a5.5 5.5 0 0 1 0 11H11"/>'),
  redo: svg('<path d="m15 14 5-5-5-5"/><path d="M20 9H9.5a5.5 5.5 0 0 0 0 11H13"/>'),
  phone: svg('<rect x="7" y="2" width="10" height="20" rx="2"/><path d="M11 18h2"/>'),
  desk: svg('<rect x="2" y="4" width="20" height="13" rx="2"/><path d="M8 21h8M12 17v4"/>'),
  up: svg('<path d="m18 15-6-6-6 6"/>', 14),
  down: svg('<path d="m6 9 6 6 6-6"/>', 14),
  copy: svg('<rect x="9" y="9" width="12" height="12" rx="2"/><path d="M5 15V5a2 2 0 0 1 2-2h10"/>', 14),
  trash: svg('<path d="M3 6h18M8 6V4h8v2M6 6l1 14h10l1-14"/>', 14),
  grip: svg('<circle cx="9" cy="6" r="1"/><circle cx="15" cy="6" r="1"/><circle cx="9" cy="12" r="1"/><circle cx="15" cy="12" r="1"/><circle cx="9" cy="18" r="1"/><circle cx="15" cy="18" r="1"/>', 14),
  grid: svg('<rect x="3" y="3" width="7" height="7" rx="1"/><rect x="14" y="3" width="7" height="7" rx="1"/><rect x="3" y="14" width="7" height="7" rx="1"/><rect x="14" y="14" width="7" height="7" rx="1"/>'),
  list: svg('<path d="M8 6h13M8 12h13M8 18h13M3 6h.01M3 12h.01M3 18h.01"/>'),
  x: svg('<path d="M18 6 6 18M6 6l12 12"/>', 12),
  plus: svg('<path d="M12 5v14M5 12h14"/>', 14),
  filter: svg('<path d="M3 5h18l-7 8v6l-4 2v-8z"/>'),
  check: svg('<path d="m5 12 5 5 9-10"/>', 14),
  warn: svg('<path d="M12 3 2 21h20zM12 10v5M12 18h.01"/>', 14),
  bold: '<b style="font-family:Georgia,serif">B</b>',
  italic: '<i style="font-family:Georgia,serif">I</i>',
  link: svg('<path d="M10 14a5 5 0 0 0 7 0l3-3a5 5 0 0 0-7-7l-1 1M14 10a5 5 0 0 0-7 0l-3 3a5 5 0 0 0 7 7l1-1"/>', 14),
  eye: svg('<path d="M2 12s4-7 10-7 10 7 10 7-4 7-10 7S2 12 2 12z"/><circle cx="12" cy="12" r="3"/>'),
  globe: svg('<circle cx="12" cy="12" r="9"/><path d="M3 12h18M12 3a14 14 0 0 1 0 18M12 3a14 14 0 0 0 0 18"/>'),
};
const extraCss = `<style>
.seg{display:inline-flex;gap:2px;background:var(--soft);border-radius:10px;padding:3px}.seg span{padding:6px 12px;border-radius:8px;font-weight:600;color:var(--mut);white-space:nowrap}.seg .on{background:var(--bg);color:var(--fg);box-shadow:0 1px 2px #0002}
.ib{display:inline-flex;align-items:center;justify-content:center;width:36px;height:36px;border:1px solid var(--line);border-radius:10px;background:var(--card)}
.panel{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:14px}.panel h3{margin:0 0 10px;font-size:13px;text-transform:uppercase;letter-spacing:.04em;color:var(--mut)}
.brick{display:flex;align-items:center;gap:8px;border:1px solid var(--line);border-radius:10px;padding:8px 10px;margin-bottom:6px;background:var(--bg);font-weight:600;font-size:14px}
.canvas{background:var(--soft);border-radius:12px;padding:22px;display:flex;justify-content:center;overflow:hidden}
.mail{width:520px;max-width:100%;background:#fff;color:#1c2a33;border-radius:4px;box-shadow:0 1px 4px #0002;font:15px/1.5 Arial,Helvetica,sans-serif}
.mail .bar{background:#0054a3;color:#fff;padding:14px 22px;font-weight:700}.mail .b{padding:10px 22px;position:relative}.mail h4{font-size:22px;margin:6px 0;color:#0b2540}
.mail .img{height:120px;border-radius:4px;background:linear-gradient(135deg,#9cc3e6,#0054a3 70%);display:flex;align-items:flex-end;color:#fff;font-size:12px;padding:8px}
.mail .cta{display:inline-block;background:#0054a3;color:#fff;border-radius:6px;padding:9px 18px;font-weight:700}
.mail .foot{color:#68737d;font-size:12px;border-top:1px solid #e3e8ec;margin-top:8px;padding:12px 22px;background:#f6f8fa}
.picked{outline:2px solid #2f80ed;outline-offset:2px;border-radius:4px}.hov{outline:1.5px dashed #2f80ed;outline-offset:3px;border-radius:3px}
.tools{position:absolute;right:16px;top:-18px;display:flex;gap:2px;background:#2f80ed;color:#fff;border-radius:7px;padding:3px 5px}.tools span{display:inline-flex;padding:2px 4px}
.ins{display:flex;align-items:center;justify-content:center;color:#2f80ed;font-size:12px;font-weight:700;margin:0 22px;border-top:1.5px dashed #2f80ed80;height:0}.ins span{background:#fff;border:1.5px solid #2f80ed;border-radius:99px;padding:0 8px;transform:translateY(-1px)}
.caret{display:inline-block;width:2px;height:18px;background:#2f80ed;vertical-align:-3px;animation:none}
.lbl{font-size:13px;font-weight:600;margin:10px 0 4px}.code{font:12px/1.55 "SF Mono",Menlo,monospace;background:var(--card);border:1px solid var(--line);border-radius:12px;padding:12px;white-space:pre;overflow:hidden;color:var(--fg)}
.code .t{color:#2563eb}.dark .code .t{color:#7fb2ff}.code .a{color:#b45309}.dark .code .a{color:#fbbf24}.code .n{color:var(--mut)}
.hint{border:1px solid var(--line);border-left:4px solid #2f80ed;border-radius:10px;padding:10px 12px;background:var(--card)}
.okc{color:#15803d}.dark .okc{color:#6ee7a0}.warnc{color:#b45309}.dark .warnc{color:#fbbf24}
.steps{display:flex;gap:14px;align-items:center;font-size:13px}.steps .s{display:flex;gap:6px;align-items:center;color:var(--mut)}.steps .n{width:20px;height:20px;border-radius:99px;border:1px solid var(--line);display:inline-flex;align-items:center;justify-content:center;font-size:11px;font-weight:700}.steps .cur{color:var(--fg);font-weight:600}.steps .cur .n{background:var(--pri);color:var(--prifg);border-color:var(--pri)}
.fchip{display:inline-flex;align-items:center;gap:6px;border:1px solid var(--line);border-radius:99px;padding:5px 10px;font-size:13px;background:var(--card)}.fchip b{font-weight:600}.fchip.add{border-style:dashed;color:var(--mut)}
.pop{position:absolute;background:var(--bg);border:1px solid var(--line);border-radius:12px;box-shadow:0 8px 30px #0003;padding:14px;width:330px;z-index:5}
.tiles{display:grid;grid-template-columns:repeat(3,1fr);gap:14px}.dtile{border:1px solid var(--line);border-radius:12px;background:var(--card);overflow:hidden}.dtile .thumb{height:190px;align-items:flex-start;background:var(--soft);display:flex;justify-content:center;overflow:hidden;padding-top:10px}.dtile .meta{padding:10px 12px;border-top:1px solid var(--line)}
.wgrid{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}.w{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:14px;position:relative}.w .t{font-size:13px;color:var(--mut)}.w .v{font-size:28px;font-weight:600;letter-spacing:-.01em}
.edit .w{border-style:dashed;border-color:#2f80ed99}.wbar{position:absolute;top:8px;right:8px;display:flex;gap:4px;color:var(--mut)}.wbar span{border:1px solid var(--line);border-radius:6px;padding:1px 5px;font-size:11px;background:var(--bg)}
.axis{font-size:11px;fill:var(--mut)}.gridl{stroke:var(--line);stroke-width:1}
.dns{font:12px/1.4 "SF Mono",Menlo,monospace}
.log .day{font-size:13px;font-weight:700;color:var(--mut);margin:14px 0 6px}.av{display:inline-flex;width:24px;height:24px;border-radius:99px;background:var(--soft);font-size:11px;font-weight:700;align-items:center;justify-content:center;margin-right:6px;flex:none}
.phone .tiles{grid-template-columns:1fr}.phone .wgrid{grid-template-columns:1fr 1fr}.phone .wide2,.phone .wide4{grid-column:1/-1!important}
</style>`;
const shell = (active, html, phone) => extraCss + app(active, html, phone, 'Beispielpraxis');
// Sidebar with the new entry „Domains & Website“ below „Mailserver“ (concept 12).
const withDomains = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Mailserver<\/span>)/s, `$1<span class="item ${active ? 'active' : ''}">${I.globe.replace('width="16" height="16"', 'width="18" height="18"')}Domains &amp; Website</span>`);
// Protocol moves into the sidebar (concept 11).
const withLog = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Einstellungen<\/span>)/s, `<span class="item ${active ? 'active' : ''}">${svg('<path d="M4 4h16v16H4z"/><path d="M8 9h8M8 13h8M8 17h5"/>', 18)}Protokoll</span>$1`);

// The example mail (Beispielpraxis). `mode`: build | text | plain
const mail = ({ mode = 'plain', foreign = false } = {}) => {
  const block = (inner, i) => {
    if (mode !== 'build') return `<div class="b">${inner}</div>`;
    const sel = i === 4;
    return `${i === 3 ? '<div class="ins"><span>+ Baustein</span></div>' : ''}<div class="b ${sel ? 'picked' : ''}">${sel ? `<div class="tools"><span>${I.up}</span><span>${I.down}</span><span>${I.copy}</span><span>${I.trash}</span></div>` : ''}${inner}</div>`;
  };
  const t = (s, hot) => (mode === 'text' && hot ? `<span class="hov">${s}</span>` : s);
  const head = foreign ? '<div class="bar" style="background:#264653">PRAXIS-NEWS · Dezember</div>' : '<div class="bar">Beispielpraxis</div>';
  return `<div class="mail">${head}
  ${block(`<h4>${t('Unsere Sprechzeiten zwischen den Jahren', false)}</h4>`, 1)}
  ${block('<div class="img">Foto: unser Wartezimmer</div>', 2)}
  ${block(`<p style="margin:6px 0">${mode === 'text' ? 'Vom 27. bis 30. Dezember sind wir <b>vormittags von 8 bis 12 Uhr</b> für Sie da.<span class="caret"></span> In dringenden Fällen erreichen Sie den ärztlichen Bereitschaftsdienst unter 116 117.' : 'Vom 27. bis 30. Dezember sind wir vormittags von 8 bis 12 Uhr für Sie da. In dringenden Fällen erreichen Sie den ärztlichen Bereitschaftsdienst unter 116 117.'}</p>`, 3)}
  ${block(`<span class="cta">${t('Termin online buchen', true)}</span>`, 4)}
  ${block(`<p style="margin:6px 0;color:#41505b">${t('Wir wünschen Ihnen erholsame Feiertage!', true)}<br>Ihr Praxisteam</p>`, 5)}
  <div class="foot">Sie erhalten diese Mail, weil Sie den Newsletter der Beispielpraxis abonniert haben. <u>Abmelden</u>${mode === 'build' ? '<br><i>Fußzeile mit Abmeldelink kommt immer automatisch dazu.</i>' : ''}</div></div>`;
};
const toolbar = (mode, extra = '') => `<div class="row" style="justify-content:space-between;margin:10px 0 12px"><div class="seg">${['Gestalten', 'Text ändern', 'HTML'].map((m) => `<span class="${m === mode ? 'on' : ''}">${m}</span>`).join('')}</div>
  <div class="row" style="gap:8px">${extra}<span class="ib">${I.undo}</span><span class="ib">${I.redo}</span><div class="seg"><span>${I.phone} Handy</span><span class="on">${I.desk} Rechner</span></div><span class="btn">${I.max}&nbsp; Vollbild</span></div></div>`;
const draftHead = (saved = 'Automatisch gespeichert um 10:42') => `<p class="m small" style="margin:0 0 4px">‹ Alle Entwürfe</p>
  <div class="row" style="justify-content:space-between;align-items:flex-start"><div style="min-width:0"><h1 style="font-size:24px">Unsere Sprechzeiten zwischen den Jahren</h1>
  <div class="m small">${saved} · Geht an <b style="color:var(--fg)">1.234 Personen</b> mit Tag „Patienteninfo“ · <u>Liste ansehen</u></div></div>
  <div class="row" style="gap:14px"><div class="steps"><span class="s cur"><span class="n">1</span>Test-Mail</span><span class="s"><span class="n">2</span>Code</span><span class="s"><span class="n">3</span>Freigabe</span></div>${btn('Test-Mail an mich', 'p')}</div></div>`;
const checkPanel = `<div class="panel"><h3>Prüfen</h3>
  <div class="small"><b>Spam-Einschätzung</b><div class="okc" style="margin:2px 0 8px">${I.check} Keine Auffälligkeiten</div>
  <b>Absender</b><div class="m" style="margin-bottom:8px">Beispielpraxis &lt;news@beispielpraxis.example.test&gt;</div>
  <b>Betreff</b><div class="inp" style="min-height:34px;padding:6px 10px;margin:4px 0 8px">Unsere Sprechzeiten zwischen den Jahren</div>
  <b>Textfassung</b><div class="m">Wird automatisch aus der Mail erzeugt. <u>Ansehen oder selbst schreiben</u></div></div></div>`;

// ------------------------------------------------------------------ 6: draft as one tool
const studioBuild = (phone) => phone
  ? `${draftHead()}<div class="seg" style="margin:12px 0;display:flex"><span class="on">Gestalten</span><span>Text</span><span>HTML</span><span>Vorschau</span></div>
    <p class="m small">Bausteine der Mail. Ziehen zum Verschieben, Tippen zum Bearbeiten.</p>
    ${['Überschrift · Unsere Sprechzeiten …', 'Bild · unser Wartezimmer', 'Text · Vom 27. bis 30. Dezember …', 'Knopf · Termin online buchen', 'Text · Wir wünschen Ihnen …'].map((b, i) => `<div class="brick" style="${i === 3 ? 'border-color:#2f80ed' : ''}">${I.grip}<span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${b}</span>${I.down}</div>`).join('')}
    <div class="brick" style="border-style:dashed;color:var(--mut);justify-content:center">${I.plus} Baustein hinzufügen</div>`
  : `${draftHead()}${toolbar('Gestalten')}
  <div style="display:grid;grid-template-columns:230px 1fr 250px;gap:14px;align-items:start">
    <div class="panel"><h3>Bausteine</h3>${['Überschrift', 'Text', 'Bild', 'Knopf', 'Zwei Spalten', 'Hinweis-Kasten', 'Trennlinie'].map((b) => `<div class="brick">${I.grip}${b}</div>`).join('')}
      <h3 style="margin-top:14px">Knopf</h3><div class="lbl" style="margin-top:0">Beschriftung</div><div class="inp" style="min-height:34px;padding:6px 10px">Termin online buchen</div>
      <div class="lbl">Link</div><div class="inp" style="min-height:34px;padding:6px 10px;overflow:hidden;white-space:nowrap">https://beispielpraxis.example.test/termin</div>
      <div class="lbl">Ausrichtung</div><div class="seg" style="font-size:13px"><span class="on">links</span><span>Mitte</span><span>volle Breite</span></div></div>
    <div class="canvas">${mail({ mode: 'build' })}</div>
    ${checkPanel}
  </div>`;

const studioText = (phone) => phone
  ? `${draftHead()}<div class="seg" style="margin:12px 0;display:flex"><span>Gestalten</span><span class="on">Text</span><span>HTML</span><span>Vorschau</span></div>
    <div class="hint small" style="margin-bottom:10px">Tippen Sie auf einen Text in der Mail und ändern Sie ihn direkt.</div>
    <div class="canvas" style="padding:10px">${mail({ mode: 'text', foreign: true })}</div>`
  : `${draftHead()}${toolbar('Text ändern')}
  <div class="hint small" style="margin-bottom:12px"><b>Diese Mail wurde nicht im Baukasten gebaut</b> (eingefügtes HTML). Texte und Links ändern Sie direkt in der Mail; Aufbau und Gestaltung bleiben genau so. <u>In Bausteine umwandeln …</u></div>
  <div style="display:grid;grid-template-columns:1fr 250px;gap:14px;align-items:start">
    <div class="canvas" style="position:relative">${mail({ mode: 'text', foreign: true })}
      <div style="position:absolute;left:50%;top:262px;transform:translateX(-80px);display:flex;gap:2px;background:var(--pri);color:var(--prifg);border-radius:8px;padding:5px 8px;font-size:14px"><span style="padding:0 6px">${I.bold}</span><span style="padding:0 6px">${I.italic}</span><span style="padding:0 6px">${I.link}</span></div></div>
    <div><div class="panel" style="margin-bottom:12px"><h3>Geändert</h3><div class="small">3 Texte geändert, 1 Link geändert<div class="m" style="margin-top:6px">Jede Änderung lässt sich mit ${I.undo} zurücknehmen.</div></div></div>${checkPanel}</div>
  </div>`;

const studioHtml = () => `${draftHead()}${toolbar('HTML')}
  <div style="display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:start">
  <div class="code"><span class="n">1</span>  <span class="t">&lt;table</span> <span class="a">width</span>="100%" <span class="a">role</span>="presentation"<span class="t">&gt;</span>
<span class="n">2</span>    <span class="t">&lt;tr&gt;&lt;td</span> <span class="a">style</span>="background:#0054a3;color:#fff"<span class="t">&gt;</span>
<span class="n">3</span>      Beispielpraxis
<span class="n">4</span>    <span class="t">&lt;/td&gt;&lt;/tr&gt;</span>
<span class="n">5</span>    <span class="t">&lt;tr&gt;&lt;td&gt;&lt;h1&gt;</span>Unsere Sprechzeiten zwischen
<span class="n">6</span>      den Jahren<span class="t">&lt;/h1&gt;&lt;/td&gt;&lt;/tr&gt;</span>
<span class="n">7</span>    <span class="t">&lt;tr&gt;&lt;td&gt;&lt;img</span> <span class="a">src</span>="https://…/fotos/k3f9.jpg"
<span class="n">8</span>      <span class="a">alt</span>="unser Wartezimmer" <span class="a">width</span>="600"<span class="t">&gt;</span>
<span class="n">9</span>    <span class="t">&lt;/td&gt;&lt;/tr&gt;</span>
<span class="n">10</span>   <span class="t">&lt;tr&gt;&lt;td&gt;&lt;p&gt;</span>Vom 27. bis 30. Dezember …
<span class="n">11</span>   …</div>
  <div class="canvas" style="padding:14px">${mail()}</div></div>
  <p class="m small" style="margin-top:10px">Für Fachleute: Änderungen im Code erscheinen sofort rechts. Wer hier ändert, macht aus einer Baukasten-Mail eingefügtes HTML (mit Rückfrage).</p>`;

const studioFull = (phone) => `<div style="padding:${phone ? '12px' : '16px 24px'}">
  <div class="row" style="justify-content:space-between;margin-bottom:12px"><div style="min-width:0"><b>Unsere Sprechzeiten zwischen den Jahren</b><div class="m small">Vollbild · Vorschau</div></div>
  <span class="btn">${I.min}&nbsp; Vollbild beenden${phone ? '' : ' (Esc)'}</span></div>
  ${phone ? '' : `<div class="row" style="justify-content:center;margin-bottom:14px"><div class="seg"><span>Gestalten</span><span>Text ändern</span><span>HTML</span><span class="on">${I.eye} Vorschau</span></div><div class="seg"><span class="on">${I.phone} Handy</span><span>${I.desk} Rechner</span></div></div>`}
  <div class="canvas" style="min-height:${phone ? 600 : 640}px"><div style="width:${phone ? 340 : 390}px;border:10px solid #1f2328;border-radius:34px;overflow:hidden;background:#fff;height:fit-content">${mail().replace('width:520px', 'width:100%')}</div></div></div>`;

const studioConvert = (phone) => {
  const behind = studioText(phone);
  return `${behind}<div class="scrim"><div class="dlg" style="width:${phone ? 'auto' : '620px'}"><h2>In Bausteine umwandeln?</h2>
  <p>Der Baukasten hat in dieser Mail <b>5 Bausteine</b> erkannt: Überschrift, Bild, zwei Texte und einen Knopf.
  <b>1 Bereich</b> (die Kopfzeile „PRAXIS-NEWS“) bleibt als eingefügtes HTML-Stück erhalten und lässt sich weiter direkt im Text ändern.</p>
  <div class="hint small" style="margin-bottom:12px">Vorher und nachher sehen Sie nebeneinander, bevor etwas gespeichert wird. Rückgängig geht jederzeit über ${I.undo} oder „Frühere Fassung“.</div>
  <div class="actions"><span class="btn">Abbrechen</span><span class="btn">Vorher/nachher ansehen</span><span class="btn p">Umwandeln</span></div></div></div>`;
};

// ------------------------------------------------------------------ 8: filters in every list
const filterBar = (chips, count) => `<div class="row" style="gap:8px;margin-bottom:10px"><div class="search" style="flex:1;min-width:200px"><span class="inp" style="display:block;color:var(--mut)">${buttonIcon('Search').replace('class="bs"', 'style="width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2;vertical-align:-3px;margin-right:6px"')}Adresse suchen</span></div>${chips.map((c) => `<span class="fchip">${c} ${I.x}</span>`).join('')}<span class="fchip add">${I.filter} Filter</span></div>
  <div class="row small" style="justify-content:space-between;margin-bottom:10px"><span><b>${count}</b> passen zu diesen Filtern · <u>Filter zurücksetzen</u></span><span class="m">Treffer auswählen · Tag setzen · Herunterladen</span></div>`;
const recipients = (phone, chips, count, pop = '') => {
  const rows = [
    ['anna.beispiel@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), `${chip('Patienteninfo', 'class="chip tag"')} ${chip('Konzerte', 'class="chip tag"')}`, '03.11.2026'],
    ['ben.muster@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '28.10.2026'],
    ['carla.test@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), `${chip('Konzerte', 'class="chip tag"')}`, '14.09.2026'],
    ['dirk.probe@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '02.09.2026'],
  ];
  return pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', phone ? '' : btn(`${buttonIcon('Plus')}Empfänger hinzufügen`)) +
    `<div style="position:relative">${filterBar(chips, count)}${pop}</div>` +
    table('2fr 1fr 1.6fr 1fr', ['Adresse', 'Status', 'Tags', 'Eingetragen am'], rows);
};
const tagPop = (phone) => `<div class="pop" style="${phone ? 'left:0;right:0;width:auto;top:96px' : 'left:420px;top:48px'}"><b>Tags</b>
  ${[['Patienteninfo', true, '812'], ['Konzerte', true, '403'], ['Vorstand', false, '12'], ['Kartenverkauf 2027', false, '96']].map(([n, on, c]) => `<div style="display:flex;align-items:center;gap:8px;margin:8px 0"><span style="width:16px;height:16px;border:1.5px solid var(--mut);border-radius:4px;display:inline-flex;align-items:center;justify-content:center;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff' : ''}">${on ? I.check.replace('width="14" height="14"', 'width="12" height="12"') : ''}</span><span style="flex:1">${n}</span><span class="m small">${c}</span></div>`).join('')}
  <div style="border-top:1px solid var(--line);margin-top:10px;padding-top:10px" class="small"><b>Wer passt?</b>
  ${[['oder', 'mindestens einer dieser Tags', true], ['und', 'alle diese Tags', false], ['ohne', 'keiner dieser Tags', false]].map(([w, t, on]) => `<div style="display:flex;gap:8px;margin-top:6px"><span style="width:16px;height:16px;border:1.5px solid ${on ? '#0054a3' : 'var(--mut)'};border-radius:99px;display:inline-flex;align-items:center;justify-content:center;flex:none">${on ? '<span style="width:8px;height:8px;border-radius:99px;background:#0054a3"></span>' : ''}</span><span><b>${w}</b>: ${t}</span></div>`).join('')}</div>
  <div class="actions"><span class="btn">Leeren</span><span class="btn p">Anwenden</span></div></div>`;
const filters1 = (phone) => recipients(phone, ['<b>Status:</b> angemeldet', '<b>Tags:</b> Patienteninfo oder Konzerte', '<b>Eingetragen:</b> 2026'], '1.016');
const filters2 = (phone) => recipients(phone, ['<b>Status:</b> angemeldet'], '1.234', tagPop(phone));

// ------------------------------------------------------------------ 11: protocol for every action
const logRow = (time, who, what, obj, via = '') => `<div class="tr" style="grid-template-columns:70px 1fr"><div class="m small">${time}</div><div style="display:flex;align-items:flex-start;gap:6px;min-width:0"><span class="av">${who.split(' ').map((w) => w[0]).join('').slice(0, 2)}</span><div style="min-width:0"><b>${who}</b>${via ? ` <span class="m small">${via}</span>` : ''}: ${what}${obj ? ` · <u>${obj}</u>` : ''}</div></div></div>`;
const audit = (phone) => withLog(
  shell('Protokoll', pageHead('Protokoll', 'Wer wann was getan hat, bei diesem Kunden. Ohne Adressen von Empfängern.', phone ? '' : btn(`${buttonIcon('Download')}Als CSV`)) +
    `<div class="row" style="gap:8px;margin-bottom:12px">${['<b>Person:</b> Mia Muster', '<b>Bereich:</b> Entwürfe und Versände', '<b>Zeitraum:</b> letzte 7 Tage'].map((c) => `<span class="fchip">${c} ${I.x}</span>`).join('')}<span class="fchip add">${I.filter} Filter</span></div>
    <div class="m small" style="margin-bottom:6px">23 Einträge · <u>Filter zurücksetzen</u></div>
    <div class="log"><div class="day">Heute</div><div class="tab">
    ${logRow('10:42', 'Mia Muster', 'Entwurf geändert (Text, Bild)', 'Unsere Sprechzeiten zwischen den Jahren')}
    ${logRow('10:31', 'Mia Muster', 'Test-Mail verschickt', 'Unsere Sprechzeiten zwischen den Jahren', 'über den Assistenten')}
    ${logRow('09:58', 'Mia Muster', 'Entwurf angelegt', 'Unsere Sprechzeiten zwischen den Jahren')}</div>
    <div class="day">Gestern</div><div class="tab">
    ${logRow('16:20', 'Mia Muster', 'Versand angehalten nach 412 von 1.234 Mails', 'Impftermine im Januar')}
    ${logRow('16:05', 'Mia Muster', 'Versand freigegeben an 1.234 Personen', 'Impftermine im Januar')}</div></div>
    <p class="m small" style="margin-top:10px">Ältere Einträge: <u>Mehr laden</u></p>`, phone), true);
const auditObject = (phone) => shell('Entwürfe', `<p class="m small" style="margin:0 0 4px">‹ Alle Entwürfe</p><h1 style="font-size:24px">Unsere Sprechzeiten zwischen den Jahren</h1>
  <div class="m small">Automatisch gespeichert um 10:42 · Zuletzt geändert von <b style="color:var(--fg)">Mia Muster</b> · <u>Verlauf ansehen</u></div>
  <div class="hint small" style="margin-top:16px">„Verlauf ansehen“ öffnet das <b>Protokoll</b> mit dem Filter auf diesen Entwurf. Dieselbe Zeile steht auf der Seite eines Empfängers, einer Person, eines Tags, eines Formulars und eines Mailservers. Es gibt keine zweite Liste.</div>`, phone);

// ------------------------------------------------------------------ 7: who gets the draft
const audienceBox = (phone) => shell('Entwürfe', `${draftHead()}
  <div class="${phone ? '' : 'row'}" style="gap:14px;align-items:flex-start;margin-top:14px">
  <div class="panel" style="flex:1;min-width:0"><h3>Empfänger</h3>
    <div class="small" style="margin-bottom:8px">Tags: ${chip('Patienteninfo', 'class="chip tag"')} <span class="m">· ohne Haken: alle Abonnenten</span></div>
    <div style="font-size:22px;font-weight:600">1.234 Personen</div><div class="small" style="margin-bottom:8px">bekommen diesen Entwurf, Stand jetzt. <u>Liste ansehen</u></div>
    <div class="small m"><b style="color:var(--fg)">Nicht dabei: 47</b> mit diesem Tag<br>31 abgemeldet · 9 unzustellbar · 5 Tag nur von Hand gesetzt · 2 unbestätigt <u>Ansehen</u></div></div>
  ${phone ? '' : `<div class="panel" style="flex:1"><h3>So entsteht die Zahl</h3><div class="small">Es zählt, wer den Tag selbst eingetragen hat, angemeldet und zustellbar ist. Genau diese Liste bekommt die Mail bei der Freigabe. Ändert sich bis dahin etwas (Abmeldung, neue Anmeldung), stimmt die Liste beim Freigeben wieder.</div></div>`}</div>`, phone);
const audienceList = (phone) => shell('Empfänger', pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', '') +
  `<div class="hint small" style="margin-bottom:12px">Sie sehen, wer den Entwurf <b>„Unsere Sprechzeiten zwischen den Jahren“</b> bekäme. <u>Zurück zum Entwurf</u></div>` +
  `<div style="position:relative">${filterBar(['<b>Bekommt Entwurf:</b> Unsere Sprechzeiten …'], '1.234').replace('Treffer auswählen · Tag setzen · Herunterladen', '<span class="seg"><span class="on">bekommt ihn (1.234)</span><span>nicht dabei (47)</span></span>')}</div>` +
  table('2fr 1fr 1.6fr 1fr', ['Adresse', 'Status', 'Tags', 'Eingetragen am'], [
    ['anna.beispiel@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '03.11.2026'],
    ['ben.muster@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '28.10.2026'],
    ['dirk.probe@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '02.09.2026'],
  ]), phone);

// ------------------------------------------------------------------ 5: drafts as list or tiles
const DRAFTS = [
  ['Unsere Sprechzeiten zwischen den Jahren', 'Patienteninfo · 1.234', 'Test-Mail verschickt', 'Mia Muster, heute 10:42', true],
  ['Impftermine im Januar', 'alle Abonnenten · 2.310', 'noch nicht getestet', 'Clara Chef, gestern', false],
  ['Neue Kollegin in der Praxis', 'alle Abonnenten · 2.310', 'noch nicht getestet', 'Mia Muster, 12.12.2026', false],
];
const draftsHead = (mode, phone) => pageHead('Entwürfe', 'Newsletter schreiben, in der Vorschau ansehen, Test-Mail schicken und freigeben.', `<div class="seg"><span class="${mode === 'list' ? 'on' : ''}">${I.list}${phone ? '' : ' Liste'}</span><span class="${mode === 'tiles' ? 'on' : ''}">${I.grid}${phone ? '' : ' Kacheln'}</span></div>${btn(`${buttonIcon('Plus')}Neuer Entwurf`, 'p')}`);
const thumbMail = (i, scale = 0.42) => `<div style="width:${520 * scale}px;height:100%;flex:none"><div style="width:520px;transform:scale(${scale});transform-origin:top left">${mail().replace('Unsere Sprechzeiten zwischen den Jahren', DRAFTS[i][0]).replace('max-width:100%', '')}</div></div>`;
const draftTiles = (phone) => shell('Entwürfe', draftsHead('tiles', phone) + `<div class="tiles">${DRAFTS.map((d, i) => `<div class="dtile"><div class="thumb">${thumbMail(i)}</div><div class="meta"><b style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${d[0]}</b><div class="m small">${d[1]}</div><div class="small ${d[4] ? 'okc' : 'm'}">${d[4] ? I.check : ''} ${d[2]}</div><div class="m small">Geändert: ${d[3]}</div></div></div>`).join('')}</div>`, phone);
const draftList = (phone) => shell('Entwürfe', draftsHead('list', phone) + table('64px 2fr 1.3fr 1.2fr 1.3fr', ['', 'Betreff', 'Empfänger', 'Stand', 'Geändert'], DRAFTS.map((d, i) => [`<div style="width:56px;height:56px;overflow:hidden;border:1px solid var(--line);border-radius:6px;background:var(--soft)">${thumbMail(i, 0.105)}</div>`, `<b>${d[0]}</b>`, d[1], `<span class="${d[4] ? 'okc' : 'm'}">${d[2]}</span>`, d[3]])), phone);

// ------------------------------------------------------------------ 9 + 10: charts and widgets on the overview
const MONTHS = ['Jan', 'Feb', 'Mär', 'Apr', 'Mai', 'Jun', 'Jul', 'Aug', 'Sep', 'Okt', 'Nov', 'Dez'];
const SUBS = [1712, 1748, 1790, 1851, 1880, 1902, 1935, 1990, 2068, 2140, 2251, 2310];
const IN = [52, 48, 61, 77, 45, 39, 50, 71, 96, 88, 130, 81];
const OUT = [14, 12, 19, 16, 16, 17, 17, 16, 18, 16, 19, 22];
const lineChart = (w, h, labelEvery = 1) => {
  const pad = { l: 40, r: 44, t: 10, b: 22 };
  const min = 1600, max = 2400;
  const x = (i) => pad.l + (i * (w - pad.l - pad.r)) / (SUBS.length - 1);
  const y = (v) => pad.t + (1 - (v - min) / (max - min)) * (h - pad.t - pad.b);
  const ticks = [1600, 2000, 2400];
  return `<svg viewBox="0 0 ${w} ${h}" width="100%" role="img" aria-label="Angemeldete Empfänger je Monat, von 1.712 auf 2.310">
    ${ticks.map((t) => `<line class="gridl" x1="${pad.l}" x2="${w - pad.r}" y1="${y(t)}" y2="${y(t)}"/><text class="axis" x="${pad.l - 6}" y="${y(t) + 4}" text-anchor="end">${t.toLocaleString('de-DE')}</text>`).join('')}
    <path d="M${SUBS.map((v, i) => `${x(i)},${y(v)}`).join('L')}L${x(11)},${h - pad.b}L${x(0)},${h - pad.b}Z" fill="var(--s1)" opacity=".12"/>
    <polyline points="${SUBS.map((v, i) => `${x(i)},${y(v)}`).join(' ')}" fill="none" stroke="var(--s1)" stroke-width="2"/>
    <circle cx="${x(11)}" cy="${y(SUBS[11])}" r="4" fill="var(--s1)" stroke="var(--card)" stroke-width="2"/>
    <text x="${x(11) + 7}" y="${y(SUBS[11]) + 4}" style="font-size:12px;font-weight:700;fill:var(--fg)">2.310</text>
    ${MONTHS.map((m, i) => (i % labelEvery === 0 ? `<text class="axis" x="${x(i)}" y="${h - 6}" text-anchor="middle">${m}</text>` : '')).join('')}</svg>`;
};
const barChart = (w, h, labelEvery = 1) => {
  const pad = { l: 30, r: 8, t: 10, b: 22 };
  const max = 140;
  const bw = ((w - pad.l - pad.r) / 12) * 0.36;
  const cx = (i) => pad.l + ((i + 0.5) * (w - pad.l - pad.r)) / 12;
  const y = (v) => pad.t + (1 - v / max) * (h - pad.t - pad.b);
  const bar = (xx, v, c) => `<path d="M${xx},${y(0)}V${y(v) + 3}q0,-3 3,-3h${bw - 6}q3,0 3,3V${y(0)}Z" fill="${c}"/>`;
  return `<svg viewBox="0 0 ${w} ${h}" width="100%" role="img" aria-label="Neue Anmeldungen und Abmeldungen je Monat">
    ${[0, 70, 140].map((t) => `<line class="gridl" x1="${pad.l}" x2="${w - pad.r}" y1="${y(t)}" y2="${y(t)}"/><text class="axis" x="${pad.l - 6}" y="${y(t) + 4}" text-anchor="end">${t}</text>`).join('')}
    ${IN.map((v, i) => bar(cx(i) - bw - 1, v, 'var(--s1)') + bar(cx(i) + 1, OUT[i], 'var(--s2)')).join('')}
    ${MONTHS.map((m, i) => (i % labelEvery === 0 ? `<text class="axis" x="${cx(i)}" y="${h - 6}" text-anchor="middle">${m}</text>` : '')).join('')}</svg>`;
};
const CAMPAIGNS = [['Impftermine im Januar', 2240, 31], ['Neue Kollegin', 2198, 24], ['Grippeschutz', 2105, 40], ['Urlaub im Sommer', 1960, 18], ['Neue Website', 1875, 22]];
const campaignBars = () => `<div class="small">${CAMPAIGNS.map(([n, ok, bad]) => `<div style="display:grid;grid-template-columns:130px 1fr 110px;gap:8px;align-items:center;margin:6px 0"><span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${n}</span><span style="display:flex;gap:2px;height:12px"><span style="width:${(ok / 2400) * 100}%;background:var(--s1);border-radius:3px 0 0 3px"></span><span style="width:${(bad / 2400) * 100}%;background:var(--s2);border-radius:0 3px 3px 0"></span></span><span class="m" style="text-align:right">${bad} gescheitert</span></div>`).join('')}</div>`;
const legend = (a, b) => `<div class="row small" style="gap:14px;margin:4px 0 2px"><span><span style="display:inline-block;width:10px;height:10px;border-radius:2px;background:var(--s1);margin-right:5px"></span>${a}</span><span><span style="display:inline-block;width:10px;height:10px;border-radius:2px;background:var(--s2);margin-right:5px"></span>${b}</span></div>`;
const chartCss = '<style>:root{--s1:#257de0;--s2:#f47230}.dark{--s1:#338ced;--s2:#e76624}</style>';
const stat = (t, v, s, extra = '') => `<div class="w"${extra}><div class="t">${t}</div><div class="v">${v}</div><div class="m small">${s}</div></div>`;
const overview = (phone, edit = false) => {
  const bar = (size) => (edit ? `<div class="wbar"><span>${I.grip}</span><span>${size}</span><span>${I.x}</span></div>` : '');
  const ranges = `<div class="seg"><span>30 Tage</span><span class="on">12 Monate</span></div>`;
  const head = pageHead('Übersicht', 'Wie es um den Newsletter steht.', edit ? `${btn('Kachel hinzufügen')}${btn('Fertig', 'p')}` : `${phone ? '' : ranges}${btn('Anpassen')}`);
  return chartCss + shell('Übersicht', head +
    (edit ? '<div class="hint small" style="margin-bottom:12px">Kacheln ziehen zum Verschieben, Größe mit S/M/L, entfernen mit ×. Warnungen bleiben immer oben und lassen sich nicht ausblenden. <u>Auf Standard zurücksetzen</u></div>' : '') +
    `<div class="wgrid ${edit ? 'edit' : ''}">
      ${stat('Angemeldet', '2.310', '+59 in 30 Tagen', '')}${stat('Unbestätigt', '41', 'warten auf Bestätigung')}${stat('Abgemeldet', '214', '22 in 30 Tagen')}${stat('Unzustellbar', '9', 'letzte Sendung gescheitert')}
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Angemeldete Empfänger</div>${lineChart(460, 150, phone ? 3 : 1)}</div>
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Neue Anmeldungen und Abmeldungen je Monat</div>${legend('Anmeldungen', 'Abmeldungen')}${barChart(460, 128, phone ? 3 : 1)}</div>
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Letzte Versände: zugestellt und gescheitert</div>${legend('zugestellt', 'gescheitert')}${campaignBars()}</div>
      <div class="w" >${bar('S')}<div class="t">Laufender Versand</div><div style="font-weight:600;margin:4px 0">Impftermine im Januar</div><div style="height:8px;border-radius:99px;background:var(--soft);overflow:hidden"><div style="width:62%;height:100%;background:var(--s1)"></div></div><div class="m small" style="margin-top:4px">1.432 von 2.310 · <u>Anhalten</u></div></div>
      <div class="w">${bar('S')}<div class="t">Entwürfe in Arbeit</div><div class="v">3</div><div class="m small">1 bereit zur Freigabe</div></div>
    </div>`, phone);
};
const chartDetail = (phone) => chartCss + shell('Übersicht', `<p class="m small" style="margin:0 0 4px">‹ Übersicht</p>${pageHead('Angemeldete Empfänger', 'Entwicklung der Abonnenten. Zeigen Sie mit der Maus auf einen Monat für die genauen Zahlen.', `<div class="seg"><span>30 Tage</span><span class="on">12 Monate</span><span>Alles</span></div>`)}
  <div class="w" style="position:relative">${lineChart(phone ? 360 : 900, phone ? 200 : 260, phone ? 3 : 1)}
    ${phone ? '' : '<div style="position:absolute;left:640px;top:40px;background:var(--bg);border:1px solid var(--line);border-radius:8px;padding:8px 10px;box-shadow:0 4px 14px #0002" class="small"><b>September 2026</b><br>2.068 angemeldet<br>+96 neu · −18 abgemeldet</div>'}</div>
  <div class="row small" style="justify-content:space-between;margin-top:10px"><span class="m">Darunter dieselben Zahlen als Tabelle (für Bildschirmleser und zum Abschreiben).</span><u>Tabelle zeigen</u></div>`, phone);

// ------------------------------------------------------------------ 12: domains and website
const state = (ok, text) => `<span class="${ok ? 'okc' : 'warnc'}" style="white-space:nowrap">${ok ? I.check : I.warn} ${text}</span>`;
const dnsTable = (rows) => table('70px 1.2fr 2fr 170px', ['Art', 'Name', 'Wert', 'Stand'], rows.map(([t, n, v, ok, s]) => [`<b class="dns">${t}</b>`, `<span class="dns">${n}</span>`, `<span class="dns" style="word-break:break-all">${v}</span>`, state(ok, s)]));
const domains = (phone) => withDomains(shell('Domains &amp; Website', pageHead('Domains &amp; Website', 'Ihre Domains, die nötigen DNS-Einträge und die Anbindung Ihrer Website. Alles an einer Stelle.', btn(`${buttonIcon('Plus')}Domain hinzufügen`)) +
  `<div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">beispielpraxis.example.test</b><div class="small" style="margin-top:4px">${chip('Absender: news@…')} ${chip('Senden im Namen dieser Domain')}</div></div><span class="row" style="gap:8px">${state(false, '1 Eintrag fehlt')}${btn('Jetzt prüfen')}</span></div>
   <p class="m small" style="margin:10px 0">Diese Einträge legen Sie beim Anbieter Ihrer Domain an. Danach prüft das System sie selbst, jeden Tag und auf Knopfdruck.</p>
   ${dnsTable([
    ['TXT', '@', 'v=spf1 include:mail.example.test ~all', true, 'gefunden'],
    ['CNAME', 'nl1._domainkey', 'nl1.dkim.news.example.test', false, 'fehlt'],
    ['TXT', '_dmarc', 'v=DMARC1; p=none; rua=mailto:…', true, 'gefunden'],
  ])}</div>
  <div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">news.beispielpraxis.example.test</b><div class="small" style="margin-top:4px">${chip('Adresse in E-Mails (Standard)')} ${chip('Formular „Website“')}</div></div><span class="row" style="gap:8px">${state(true, 'eingerichtet')}${btn('Jetzt prüfen')}</span></div>
   ${dnsTable([['CNAME', 'news', 'newsletter.example.test', true, 'gefunden, HTTPS gültig']])}</div>
  <div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">Website-Anbindung</b><div class="m small">Anmeldeformulare und Bestätigungsseiten auf Ihrer eigenen Website (PHP-Baustein)</div></div>${state(true, 'zuletzt Kontakt heute 09:14')}</div>
   <div class="small" style="margin-top:8px">Schlüssel: eingerichtet · <u>Neuen Schlüssel erzeugen</u> · <u>Anleitung und Download</u> · Sicherheitsprüfung (Turnstile): an</div></div>`, phone), true);


// ------------------------------------------------------------------ alternatives and states
const bad = (t) => `<div class="hint small" style="border-left-color:var(--bad);margin-bottom:12px">${t}</div>`;
const skel = (w, h = 14) => `<div class="skeleton" style="width:${w};height:${h}px;margin:6px 0"></div>`;
// 6: variant B (rejected): slim draft page, the builder opens as a separate full-screen view
const variantB = (phone) => shell('Entwürfe', `${draftHead('Gespeichert um 10:42')}
  <div class="${phone ? '' : 'row'}" style="gap:14px;align-items:flex-start;margin-top:14px">
  <div class="panel" style="flex:1;min-width:0"><h3>Inhalt</h3><div class="canvas" style="padding:12px 12px 0;height:340px">${mail()}</div>
  <div class="row" style="margin-top:12px;gap:8px">${btn('Mail gestalten (Vollbild)', 'p')}${btn('Text ändern')}</div></div>
  ${phone ? '' : `<div style="width:260px">${checkPanel}</div>`}</div>`, phone);
const notSaved = (phone) => shell('Entwürfe', `${draftHead('<span style="color:var(--bad)">Nicht gespeichert</span>').replace('<span class="btn p">Test-Mail an mich</span>', '<span class="btn m" style="border-style:dashed">Test-Mail an mich</span>')}${bad('<b>Ihre letzte Änderung ist noch nicht gespeichert</b>: Die Verbindung zum Server ist unterbrochen. Die Änderung bleibt hier erhalten; das Speichern wird alle 10 Sekunden erneut versucht. Test-Mail und Freigabe gehen erst wieder, wenn gespeichert ist. <u>Jetzt erneut speichern</u>')}
  ${phone ? '' : toolbar('Gestalten')}<div class="canvas">${mail({ mode: phone ? 'plain' : 'build' })}</div>`, phone);
const readOnly = (phone) => shell('Entwürfe', `<p class="m small" style="margin:0 0 4px">‹ Alle Entwürfe</p><h1 style="font-size:24px">Unsere Sprechzeiten zwischen den Jahren</h1>
  <div class="hint small" style="margin:10px 0 12px">Sie können diesen Entwurf ansehen. Ändern, testen und freigeben darf eine Person mit dem Recht „Versand bearbeiten“.</div>
  <div class="row" style="justify-content:flex-end;margin-bottom:10px"><div class="seg"><span>${I.phone} Handy</span><span class="on">${I.desk} Rechner</span></div><span class="btn">${I.max}&nbsp; Vollbild</span></div>
  <div class="canvas">${mail()}</div>`, phone);
// 7: variant (rejected): own panel inside the draft
const audiencePanel = (phone) => shell('Entwürfe', `${draftHead()}<div style="height:420px"></div>`, phone) + `<div style="position:fixed;top:0;right:0;bottom:0;width:${phone ? '100%' : '440px'};background:var(--bg);border-left:1px solid var(--line);box-shadow:-8px 0 30px #0003;padding:20px;overflow:hidden"><div class="row" style="justify-content:space-between"><h2 style="margin:0">1.234 Empfänger</h2>${I.x}</div><p class="m small">Liste nur für diesen Entwurf</p>${['anna.beispiel@example.test', 'ben.muster@example.test', 'dirk.probe@example.test', 'eva.beispiel@example.test'].map((a) => `<div style="padding:10px 0;border-top:1px solid var(--line)">${a}</div>`).join('')}</div>`;
// 8: variant (rejected): filter column on the left; and the empty result
const filterSide = (phone) => shell('Empfänger', pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', '') + `<div style="display:grid;grid-template-columns:${phone ? '1fr' : '240px 1fr'};gap:14px"><div class="panel"><h3>Filter</h3><b class="small">Status</b>${['angemeldet', 'unbestätigt', 'abgemeldet'].map((x, i) => `<div class="small" style="margin:6px 0">${i === 0 ? '☑' : '☐'} ${x}</div>`).join('')}<b class="small">Tags</b>${['Patienteninfo', 'Konzerte', 'Vorstand'].map((x, i) => `<div class="small" style="margin:6px 0">${i < 2 ? '☑' : '☐'} ${x}</div>`).join('')}<b class="small">Gruppen</b><div class="small m">…</div></div>
  <div>${table('2fr 1fr', ['Adresse', 'Status'], [['anna.beispiel@example.test', 'angemeldet'], ['ben.muster@example.test', 'angemeldet']])}</div></div>`, phone);
const noHits = (phone) => shell('Empfänger', pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', '') + filterBar(['<b>Tags:</b> Vorstand und Konzerte', '<b>Eingetragen:</b> 2026'], '0').replace('Treffer auswählen · Tag setzen · Herunterladen', '') + `<div class="card empty"><b>Keine Adresse passt zu allen Filtern.</b><p class="m small" style="margin-top:6px">Niemand hat „Vorstand“ und „Konzerte“ zugleich. Mit „oder“ wären es 415.</p>${btn('Auf „oder“ umstellen')} ${btn('Filter zurücksetzen')}</div>`, phone);
// 11: empty filter result and loading
const auditEmpty = (phone) => withLog(shell('Protokoll', pageHead('Protokoll', 'Wer wann was getan hat, bei diesem Kunden. Ohne Adressen von Empfängern.', '') + `<div class="row" style="gap:8px;margin-bottom:12px"><span class="fchip"><b>Person:</b> Tom Test ${I.x}</span><span class="fchip"><b>Zeitraum:</b> heute ${I.x}</span><span class="fchip add">${I.filter} Filter</span></div><div class="card empty"><b>Tom Test hat heute nichts geändert.</b><p class="m small" style="margin-top:6px">Ältere Einträge zeigt ein längerer Zeitraum.</p>${btn('Letzte 30 Tage zeigen')}</div>`, phone), true);
// 5: no drafts yet
const draftsEmpty = (phone) => shell('Entwürfe', draftsHead('tiles', phone) + `<div class="card empty" style="border-style:dashed"><b>Noch keine Entwürfe.</b><p class="m small" style="margin-top:6px">Mit „Neuer Entwurf“ beginnt der nächste Newsletter. Schon verschickte stehen unter <u>Versände</u>.</p></div>`, phone);
// 9: new customer without data, and loading placeholders
const overviewNew = (phone) => chartCss + shell('Übersicht', pageHead('Übersicht', 'Wie es um den Newsletter steht.', btn('Anpassen')) + `<div class="wgrid">${stat('Angemeldet', '0', 'noch niemand')}${stat('Unbestätigt', '0', '')}${stat('Abgemeldet', '0', '')}${stat('Unzustellbar', '0', '')}
  <div class="w wide2" style="grid-column:span 2"><div class="t">Angemeldete Empfänger</div><div class="empty small m" style="padding:30px 10px">Das Diagramm füllt sich mit den ersten Anmeldungen. <u>Formular einrichten</u></div></div>
  <div class="w wide2" style="grid-column:span 2"><div class="t">Letzte Versände</div><div class="empty small m" style="padding:30px 10px">Noch kein Newsletter verschickt. <u>Ersten Entwurf schreiben</u></div></div></div>`, phone);
const overviewLoading = (phone) => shell('Übersicht', pageHead('Übersicht', 'Wie es um den Newsletter steht.', btn('Anpassen')) + `<div class="wgrid">${[1, 2, 3, 4].map(() => `<div class="w">${skel('60%')}${skel('40%', 26)}${skel('70%')}</div>`).join('')}
  ${[1, 2].map(() => `<div class="w wide2" style="grid-column:span 2">${skel('50%')}<div class="skeleton" style="height:130px;margin-top:10px"></div></div>`).join('')}</div>`, phone);
// 12: check could not run
const domainUnchecked = (phone) => withDomains(shell('Domains &amp; Website', pageHead('Domains &amp; Website', 'Ihre Domains, die nötigen DNS-Einträge und die Anbindung Ihrer Website. Alles an einer Stelle.', '') +
  `<div class="card"><div class="row" style="justify-content:space-between"><b style="font-size:17px">beispielpraxis.example.test</b><span class="row" style="gap:8px"><span class="m">nicht geprüft</span>${btn('Erneut prüfen')}</span></div>
  <p class="small" style="margin:10px 0">Die Prüfung hat nicht geklappt: Der Namensdienst hat nicht rechtzeitig geantwortet. Das heißt nicht, dass Einträge fehlen. Letzte erfolgreiche Prüfung: heute 06:00.</p>
  ${dnsTable([['TXT', '@', 'v=spf1 include:mail.example.test ~all', true, 'gefunden (06:00)'], ['CNAME', 'nl1._domainkey', 'nl1.dkim.news.example.test', false, 'fehlte (06:00)']])}</div>`, phone), true);

// ------------------------------------------------------------------ views
const wide = { desktop: [1280, 800] };
const views = [
  ['6-1-gestalten', 'Bild 6.1 · Entwurf: Gestalten im Baukasten', (p) => shell('Entwürfe', studioBuild(p), p), wide],
  ['6-2-text-aendern', 'Bild 6.2 · Entwurf: Text direkt in der Mail ändern (auch fremdes HTML)', (p) => shell('Entwürfe', studioText(p), p), wide],
  ['6-3-vollbild', 'Bild 6.3 · Entwurf: Vollbild mit Handy-Vorschau', (p) => extraCss + studioFull(p), wide],
  ['6-4-html', 'Bild 6.4 · Entwurf: HTML für Fachleute', (p) => shell('Entwürfe', studioHtml(p), p), { ...wide, phone: false }],
  ['6-5-umwandeln', 'Bild 6.5 · Entwurf: fremde Mail in Bausteine umwandeln', (p) => shell('Entwürfe', studioConvert(p), p), wide],
  ['8-1-filter', 'Bild 8.1 · Empfänger: mehrere Filter als Chips', (p) => shell('Empfänger', filters1(p), p)],
  ['8-2-tags', 'Bild 8.2 · Empfänger: Filter „Tags“ mit oder / und / ohne', (p) => shell('Empfänger', filters2(p), p)],
  ['11-1-protokoll', 'Bild 11.1 · Protokoll mit Filtern nach Person, Bereich und Zeit', (p) => audit(p)],
  ['11-2-verlauf', 'Bild 11.2 · Verlauf am Objekt führt ins Protokoll', (p) => auditObject(p)],
  ['7-1-zahl', 'Bild 7.1 · Entwurf: wer ihn bekommt, und wer nicht', (p) => audienceBox(p), wide],
  ['7-2-liste', 'Bild 7.2 · Empfänger mit dem Filter „bekommt Entwurf“', (p) => audienceList(p)],
  ['5-1-kacheln', 'Bild 5.1 · Entwürfe als Kacheln mit Mini-Vorschau', (p) => draftTiles(p)],
  ['5-2-liste', 'Bild 5.2 · Entwürfe als Liste', (p) => draftList(p)],
  ['9-1-uebersicht', 'Bild 9.1 · Übersicht mit Diagrammen', (p) => overview(p), wide],
  ['9-2-detail', 'Bild 9.2 · Ein Diagramm groß, mit genauen Zahlen', (p) => chartDetail(p)],
  ['10-1-anpassen', 'Bild 10.1 · Übersicht anpassen: Kacheln verschieben, Größe, entfernen', (p) => overview(p, true), wide],
  ['12-1-domains', 'Bild 12.1 · Neuer Menüpunkt „Domains & Website“', (p) => domains(p)],
  ['6-0-variante-b', 'Bild 6.0 · Verworfene Variante B: Baukasten als eigene Vollbild-Ansicht', (p) => variantB(p), wide],
  ['6-6-nicht-gespeichert', 'Bild 6.6 · Zustand: Änderung nicht gespeichert (Verbindung weg)', (p) => notSaved(p), wide],
  ['6-7-nur-ansehen', 'Bild 6.7 · Zustand: ohne Recht „Versand bearbeiten“', (p) => readOnly(p), wide],
  ['7-3-fenster', 'Bild 7.3 · Verworfene Variante: eigenes Fenster im Entwurf', (p) => audiencePanel(p), wide],
  ['8-0-seitenleiste', 'Bild 8.0 · Verworfene Variante: Filterspalte links', (p) => filterSide(p)],
  ['8-3-keine-treffer', 'Bild 8.3 · Zustand: kein Treffer', (p) => noHits(p)],
  ['11-3-leer', 'Bild 11.3 · Zustand: keine Einträge für diesen Filter', (p) => auditEmpty(p)],
  ['5-3-leer', 'Bild 5.3 · Zustand: noch keine Entwürfe', (p) => draftsEmpty(p)],
  ['9-3-neu', 'Bild 9.3 · Zustand: neuer Kunde ohne Daten', (p) => overviewNew(p), wide],
  ['9-4-laden', 'Bild 9.4 · Zustand: Laden mit Platzhaltern', (p) => overviewLoading(p), wide],
  ['12-2-nicht-geprueft', 'Bild 12.2 · Zustand: Prüfung hat nicht geklappt', (p) => domainUnchecked(p)],
].filter(([file]) => file.startsWith(only));

await render(target, views);
