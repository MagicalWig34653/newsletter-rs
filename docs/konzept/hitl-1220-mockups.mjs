// Mockups for the concepts of HITL 20.12. (points 5–12 and media, card E2271F17; concept only, no product code).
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
.edit .w{border-style:dashed;border-color:#2f80ed99}.wbar{position:absolute;top:8px;right:8px;display:flex;gap:4px;color:var(--mut)}.wbar span{border:1px solid var(--line);border-radius:6px;padding:1px 5px;font-size:11px;background:var(--bg)}.edit .wbar{position:static;justify-content:flex-end;margin:-6px -6px 6px 0}
.axis{font-size:11px;fill:var(--mut)}.gridl{stroke:var(--line);stroke-width:1}
.dns{font:12px/1.4 "SF Mono",Menlo,monospace}
.log .day{font-size:13px;font-weight:700;color:var(--mut);margin:14px 0 6px}.av{display:inline-flex;width:24px;height:24px;border-radius:99px;background:var(--soft);font-size:11px;font-weight:700;align-items:center;justify-content:center;margin-right:6px;flex:none}
.phone .tiles{grid-template-columns:1fr}.phone .wgrid{grid-template-columns:1fr 1fr}.phone .wide2,.phone .wide4{grid-column:1/-1!important}
</style>`;
const shell = (active, html, phone) => extraCss + filterCss + app(active, html, phone, 'Beispielpraxis');
// Sidebar with the new entry „Domains & Website“ below „Mailserver“ (concept 12).
const withDomains = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Mailserver<\/span>)/s, `$1<span class="item ${active ? 'active' : ''}">${I.globe.replace('width="16" height="16"', 'width="18" height="18"')}Domains &amp; Website</span>`);
// Protocol moves into the sidebar (concept 11).
const withLog = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Einstellungen<\/span>)/s, `<span class="item ${active ? 'active' : ''}">${svg('<path d="M4 4h16v16H4z"/><path d="M8 9h8M8 13h8M8 17h5"/>', 18)}Protokoll</span>$1`);

// The example mail (Beispielpraxis). `mode`: build | text | plain
const mail = ({ mode = 'plain', foreign = false, title = 'Unsere Sprechzeiten zwischen den Jahren', body = '', img = 'Foto: unser Wartezimmer', grad = '', cta = 'Termin online buchen' } = {}) => {
  const block = (inner, i) => {
    if (mode !== 'build') return `<div class="b">${inner}</div>`;
    const sel = i === 4;
    return `${i === 3 ? '<div class="ins"><span>+ Baustein</span></div>' : ''}<div class="b ${sel ? 'picked' : ''}">${sel ? `<div class="tools"><span>${I.up}</span><span>${I.down}</span><span>${I.copy}</span><span>${I.trash}</span></div>` : ''}${inner}</div>`;
  };
  const t = (s, hot) => (mode === 'text' && hot ? `<span class="hov">${s}</span>` : s);
  const head = foreign ? '<div class="bar" style="background:#264653">PRAXIS-NEWS · Dezember</div>' : '<div class="bar">Beispielpraxis</div>';
  return `<div class="mail">${head}
  ${block(`<h4>${t(title, false)}</h4>`, 1)}
  ${block(`<div class="img"${grad ? ` style="background:${grad}"` : ''}>${img}</div>`, 2)}
  ${block(`<p style="margin:6px 0">${body ? body : mode === 'text' ? 'Vom 27. bis 30. Dezember sind wir <b>vormittags von 8 bis 12 Uhr</b> für Sie da.<span class="caret"></span> In dringenden Fällen erreichen Sie den ärztlichen Bereitschaftsdienst unter 116 117.' : 'Vom 27. bis 30. Dezember sind wir vormittags von 8 bis 12 Uhr für Sie da. In dringenden Fällen erreichen Sie den ärztlichen Bereitschaftsdienst unter 116 117.'}</p>`, 3)}
  ${block(`<span class="cta">${t(cta, true)}</span>`, 4)}
  ${block(`<p style="margin:6px 0;color:#41505b">${t('Wir wünschen Ihnen erholsame Feiertage!', true)}<br>Ihr Praxisteam</p>`, 5)}
  <div class="foot">Sie erhalten diese Mail, weil Sie den Newsletter der Beispielpraxis abonniert haben. <u>Abmelden</u>${mode === 'build' ? '<br><i>Fußzeile mit Abmeldelink kommt immer automatisch dazu.</i>' : ''}</div></div>`;
};
const scaledMail = (opts, scale, h) => `<div style="width:${Math.round(520 * scale)}px;height:${h}px;overflow:hidden;flex:none"><div style="width:520px;transform:scale(${scale});transform-origin:top left">${mail(opts).replace('max-width:100%', '')}</div></div>`;
const toolbar = (mode, extra = '') => `<div class="row" style="justify-content:space-between;margin:10px 0 12px"><div class="seg">${['Gestalten', 'Text ändern', 'HTML'].map((m) => `<span class="${m === mode ? 'on' : ''}">${m}</span>`).join('')}</div>
  <div class="row" style="gap:8px">${extra}<span class="ib">${I.undo}</span><span class="ib">${I.redo}</span><div class="seg"><span>${I.phone} Handy</span><span class="on">${I.desk} Rechner</span></div><span class="btn">${I.max}&nbsp; Vollbild</span></div></div>`;
const draftHead = (saved = 'Automatisch gespeichert um 10:42', who = '<b style="color:var(--fg)">1.234 Personen</b> mit Tag „Patienteninfo“') => `<p class="m small" style="margin:0 0 4px">‹ Alle Entwürfe</p>
  <div class="row" style="justify-content:space-between;align-items:flex-start"><div style="min-width:0"><h1 style="font-size:24px">Unsere Sprechzeiten zwischen den Jahren</h1>
  <div class="m small">${saved} · Geht an ${who}</div></div>
  <div class="row" style="gap:14px"><div class="steps"><span class="s cur"><span class="n">1</span>Test-Mail</span><span class="s"><span class="n">2</span>Code</span><span class="s"><span class="n">3</span>Freigabe</span></div>${btn('Test-Mail an mich', 'p')}</div></div>`;
const recipientsBlock = (mode = 'short') => mode === 'edit'
  ? `<b>Empfänger</b><div class="seg" style="font-size:13px;margin:6px 0"><span>An alle Abonnenten</span><span class="on">Nach Tags</span></div>${tagEditor(false, false)}<div class="m small" style="margin-top:6px">Abgemeldete, Unzustellbare und Unbestätigte bekommen ihn nie. <u>Liste ansehen</u></div><div class="actions"><span class="btn">Abbrechen</span><span class="btn p">Übernehmen</span></div>`
  : `<b>Empfänger</b> <u class="small" style="float:right">Ändern</u><div style="font-size:${mode === 'long' ? 22 : 18}px;font-weight:600;margin-top:2px">1.234 Personen</div><div class="m">Tag „Patienteninfo“ · <u>Liste ansehen</u></div>
    ${mode === 'long' ? `<div style="margin-top:8px"><b>Nicht dabei: 47</b> mit diesem Tag</div><div class="m">31 abgemeldet<br>9 unzustellbar<br>5 Tag nur von Hand gesetzt<br>2 unbestätigt<br><u>Diese 47 ansehen</u></div><div class="m" style="margin-top:6px">Dieselbe Regel wie bei der Freigabe: wer hier steht, bekommt die Mail.</div>` : '<div class="m">Nicht dabei: 47 <u>warum?</u></div>'}`;
const sidePanel = (mode = 'short') => `<div class="panel"><h3>Versand</h3><div class="small">${recipientsBlock(mode)}
  ${mode === 'edit' ? '' : `<div style="border-top:1px solid var(--line);margin:10px 0;padding-top:10px"><b>Absender</b><div class="m">Beispielpraxis &lt;news@beispielpraxis.example.test&gt;</div></div>
  <b>Spam-Einschätzung</b><div class="okc" style="margin:2px 0 8px">${I.check} Keine Auffälligkeiten</div>
  <b>Textfassung</b><div class="m">Wird automatisch aus der Mail erzeugt. <u>Ansehen oder selbst schreiben</u></div>`}</div></div>`;
const checkPanel = sidePanel();

// ------------------------------------------------------------------ 6: draft as one tool
const studioBuild = (phone, side = 'short', head = draftHead()) => phone
  ? `${head}<div class="seg" style="margin:12px 0;display:flex"><span class="on">Gestalten</span><span>Text</span><span>HTML</span><span>Vorschau</span></div>
    ${side === 'short' ? '' : sidePanel(side)}<p class="m small">Bausteine der Mail. Ziehen zum Verschieben, Tippen zum Bearbeiten.</p>
    ${['Überschrift · Unsere Sprechzeiten …', 'Bild · unser Wartezimmer', 'Text · Vom 27. bis 30. Dezember …', 'Knopf · Termin online buchen', 'Text · Wir wünschen Ihnen …'].map((b, i) => `<div class="brick" style="${i === 3 ? 'border-color:#2f80ed' : ''}">${I.grip}<span style="flex:1;min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${b}</span>${I.down}</div>`).join('')}
    <div class="brick" style="border-style:dashed;color:var(--mut);justify-content:center">${I.plus} Baustein hinzufügen</div>`
  : `${head}${toolbar('Gestalten')}
  <div style="display:grid;grid-template-columns:${side === 'edit' ? '230px 1fr 330px' : '230px 1fr 250px'};gap:14px;align-items:start">
    <div class="panel"><h3>Bausteine</h3>${['Überschrift', 'Text', 'Bild', 'Knopf', 'Zwei Spalten', 'Hinweis-Kasten', 'Trennlinie'].map((b) => `<div class="brick">${I.grip}${b}</div>`).join('')}
      <h3 style="margin-top:14px">Knopf</h3><div class="lbl" style="margin-top:0">Beschriftung</div><div class="inp" style="min-height:34px;padding:6px 10px">Termin online buchen</div>
      <div class="lbl">Link</div><div class="inp" style="min-height:34px;padding:6px 10px;overflow:hidden;white-space:nowrap">https://beispielpraxis.example.test/termin</div>
      <div class="lbl">Ausrichtung</div><div class="seg" style="font-size:13px"><span class="on">links</span><span>Mitte</span><span>volle Breite</span></div></div>
    <div class="canvas">${mail({ mode: 'build' })}</div>
    ${sidePanel(side)}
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

const studioFull = (phone) => phone
  ? `${draftHead()}<div class="seg" style="margin:12px 0;display:flex"><span>Gestalten</span><span>Text</span><span>HTML</span><span class="on">Vorschau</span></div>
    <div class="row small" style="justify-content:space-between;margin-bottom:8px"><span class="m">So sieht die Mail auf dem Handy aus.</span><div class="seg"><span class="on">${I.phone}</span><span>${I.desk}</span></div></div>
    <div class="canvas" style="padding:10px">${mail()}</div>`
  : `<div style="padding:16px 24px">
  <div class="row" style="justify-content:space-between;margin-bottom:12px"><div style="min-width:0"><b>Unsere Sprechzeiten zwischen den Jahren</b><div class="m small">Vollbild · Automatisch gespeichert um 10:42</div></div>
  <div class="row" style="gap:8px"><div class="seg">${['Gestalten', 'Text ändern', 'HTML'].map((m, i) => `<span class="${i === 0 ? 'on' : ''}">${m}</span>`).join('')}</div><span class="ib">${I.undo}</span><span class="ib">${I.redo}</span><div class="seg"><span>${I.phone} Handy</span><span class="on">${I.desk} Rechner</span></div><span class="btn">${I.min}&nbsp; Vollbild beenden (Esc)</span></div></div>
  <div style="display:grid;grid-template-columns:230px 1fr;gap:14px;align-items:start">
    <div class="panel"><h3>Bausteine</h3>${['Überschrift', 'Text', 'Bild', 'Knopf', 'Zwei Spalten', 'Hinweis-Kasten', 'Trennlinie'].map((b) => `<div class="brick">${I.grip}${b}</div>`).join('')}
      <h3 style="margin-top:14px">Knopf</h3><div class="lbl" style="margin-top:0">Beschriftung</div><div class="inp" style="min-height:34px;padding:6px 10px">Termin online buchen</div></div>
    <div class="canvas">${mail({ mode: 'build' })}</div></div></div>`;

const studioConvert = (phone) => {
  const behind = studioText(phone);
  const before = scaledMail({ foreign: true }, phone ? 0.6 : 0.62, phone ? 300 : 330);
  const after = scaledMail({ mode: 'build', foreign: true }, phone ? 0.6 : 0.62, phone ? 300 : 330);
  const col = (title, note, m) => `<div style="min-width:0"><b>${title}</b><div class="m small" style="margin-bottom:6px">${note}</div><div class="canvas" style="padding:8px;min-height:0;justify-content:flex-start">${m}</div></div>`;
  return `${behind}<div class="scrim"><div class="dlg" style="width:${phone ? 'auto' : '760px'}"><h2>In Bausteine umwandeln?</h2>
  <p class="small">Erkannt: <b>5 Bausteine</b> (Überschrift, Bild, zwei Texte, Knopf). Die Kopfzeile „PRAXIS-NEWS“ bleibt als eingefügtes HTML-Stück und lässt sich weiter direkt ändern.</p>
  ${phone ? `<div class="seg" style="display:flex;margin-bottom:8px"><span>Vorher</span><span class="on">Nachher</span></div>${col('Nachher', 'als Bausteine', after)}` : `<div style="display:grid;grid-template-columns:1fr 1fr;gap:14px">${col('Vorher', 'eingefügtes HTML, wie jetzt', before)}${col('Nachher', 'als Bausteine, sieht gleich aus', after)}</div>`}
  <p class="m small" style="margin-top:10px">Erst mit „Übernehmen“ wird gespeichert. Rückgängig geht danach mit ${I.undo} oder über „Frühere Fassung“.</p>
  <div class="actions"><span class="btn">Abbrechen</span><span class="btn p">Übernehmen</span></div></div></div>`;
};

// ------------------------------------------------------------------ 8: filters in every list
const filterBar = (chips, count) => `<div class="row" style="gap:8px;margin-bottom:10px"><div class="search" style="flex:1;min-width:200px"><span class="inp" style="display:block;color:var(--mut)">${buttonIcon('Search').replace('class="bs"', 'style="width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2;vertical-align:-3px;margin-right:6px"')}Adresse suchen</span></div>${chips.map((c) => `<span class="fchip">${c} ${I.x}</span>`).join('')}<span class="fchip add">${I.filter} Filter</span></div>
  <div class="row small" style="justify-content:space-between;margin-bottom:10px"><span><b>${count}</b> passen zu diesen Filtern · <u>Filter zurücksetzen</u></span><span class="m">Treffer auswählen · Tag setzen · Herunterladen</span></div>`;
const tagChips = (...n) => n.map((x) => chip(x, 'class="chip tag"')).join(' ');
const ON = chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"');
const RULE_ROWS = [
  ['anna.beispiel@example.test', ON, tagChips('Patienteninfo', 'Konzerte'), '03.11.2026'],
  ['ben.muster@example.test', ON, tagChips('Patienteninfo', 'Vorstand'), '28.10.2026'],
  ['carla.test@example.test', ON, tagChips('Patienteninfo', 'Konzerte', 'Vorstand'), '14.09.2026'],
  ['dirk.probe@example.test', ON, tagChips('Patienteninfo', 'Konzerte'), '02.09.2026'],
];
const recipients = (phone, chips, count, pop = '', top = '', given = null) => {
  const rows = given ?? [
    ['anna.beispiel@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), `${chip('Patienteninfo', 'class="chip tag"')} ${chip('Konzerte', 'class="chip tag"')}`, '03.11.2026'],
    ['ben.muster@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '28.10.2026'],
    ['carla.test@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), `${chip('Konzerte', 'class="chip tag"')}`, '14.09.2026'],
    ['dirk.probe@example.test', chip('angemeldet', 'style="color:#15803d;border-color:#15803d66"'), chip('Patienteninfo', 'class="chip tag"'), '02.09.2026'],
  ];
  return pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', phone ? '' : btn(`${buttonIcon('Plus')}Empfänger hinzufügen`)) +
    `<div style="position:relative">${top}${filterBar(chips, count)}${pop}</div>` +
    table('2fr 1fr 1.6fr 1fr', ['Adresse', 'Status', 'Tags', 'Eingetragen am'], rows);
};
// Tag rule as three „buckets“ instead of an and/or select (Lino 20.12. 10:32): all of / at least one of / none of.
const tchip = (n, kind = '') => `<span class="tchip ${kind}">${n} ${I.x}</span>`;
const addTag = (typing = '') => typing
  ? `<span class="tadd typing">${typing}<span class="caret" style="height:14px;margin-left:1px"></span></span>`
  : `<span class="tadd">${I.plus} Tag</span>`;
const bucket = (title, hint, chips, kind, typing = '') => `<div class="bucket ${kind}"><div class="bh"><b>${title}</b><span class="m small">${hint}</span></div><div class="bc">${chips.map((c) => tchip(c, kind)).join('')}${addTag(typing)}</div></div>`;
const sentence = (count, text = '<b>Patienteninfo</b> und (<b>Konzerte</b> oder <b>Vorstand</b>), ohne <b>Ehemalige</b>') => `<div class="sentence"><span>${text}</span><span class="cnt">${count}</span></div>`;
const filterCss = `<style>
.bucket{border:1px solid var(--line);border-radius:10px;padding:8px 10px;margin-top:8px;background:var(--bg)}.bucket.none{border-style:dashed}
.bh{display:flex;justify-content:space-between;gap:8px;align-items:baseline;margin-bottom:6px}.bc{display:flex;flex-wrap:wrap;gap:6px;align-items:center}
.tchip{display:inline-flex;align-items:center;gap:5px;border-radius:99px;padding:3px 9px;font-size:13px;font-weight:600;background:#e6effa;color:#0b3f78}.dark .tchip{background:#1d3550;color:#cfe3fb}
.tchip.none{background:var(--soft);color:var(--fg);text-decoration:line-through;text-decoration-color:var(--mut)}
.tadd{display:inline-flex;align-items:center;gap:4px;border:1px dashed var(--line);border-radius:99px;padding:3px 9px;font-size:13px;color:var(--mut)}.tadd.typing{border-style:solid;border-color:#2f80ed;color:var(--fg);min-width:90px}
.sentence{display:flex;justify-content:space-between;gap:10px;align-items:center;margin-top:10px;padding:9px 11px;border-radius:10px;background:var(--soft);font-size:14px}.sentence .cnt{font-weight:700;white-space:nowrap}
.sugg{position:absolute;background:var(--bg);border:1px solid var(--line);border-radius:10px;box-shadow:0 8px 24px #0003;padding:6px;width:220px;z-index:6;font-size:14px}.sugg div{display:flex;justify-content:space-between;padding:6px 8px;border-radius:6px}.sugg .on{background:var(--soft)}
.viewsel{display:inline-flex;align-items:center;gap:6px;border:1px solid var(--line);border-radius:10px;padding:7px 12px;background:var(--card);font-weight:600;white-space:nowrap}
.phone .sugg{left:auto!important;right:8px}
.rowb{display:flex;gap:8px;align-items:center;margin:6px 0}.rowb .inp{min-height:34px;padding:6px 10px;display:inline-flex;align-items:center;gap:6px}
</style>`;
const tagEditor = (typing = false, label = true) => `${label ? '<b>Tags</b>' : ''}
  ${bucket('Muss alle haben', 'und', ['Patienteninfo'], '')}
  <div style="position:relative">${bucket('Muss mindestens einen haben', 'oder', ['Konzerte', 'Vorstand'], '', typing ? 'Ko' : '')}${typing ? `<div class="sugg" style="left:250px;top:84px;width:190px"><div class="on"><span><b>Ko</b>chkurs</span><span class="m">21</span></div><div><span><b>Ko</b>nzerte 2027</span><span class="m">58</span></div></div>` : ''}</div>
  ${bucket('Darf keinen haben', 'ohne', ['Ehemalige'], 'none')}
  ${sentence('312 Personen')}`;
const tagPop = (phone, typing = false) => phone
  ? `<div style="position:fixed;left:0;right:0;bottom:0;background:var(--bg);border-top:1px solid var(--line);border-radius:16px 16px 0 0;box-shadow:0 -8px 30px #0003;padding:16px;z-index:5">${tagEditor(typing)}<div class="actions"><span class="btn">Leeren</span><span class="btn p">312 anzeigen</span></div></div>`
  : `<div class="pop" style="left:250px;top:96px;width:470px">${tagEditor(typing)}<div class="actions"><span class="btn">Leeren</span><span class="btn p">312 anzeigen</span></div></div>`;
const viewBar = (name, changed) => `<div class="row" style="gap:10px;margin-bottom:10px"><span class="viewsel">Ansicht: ${name} ${I.down}</span>${changed ? '<span class="small"><u>Als Ansicht speichern</u></span>' : ''}</div>`;
const RULE = '<b>Tags:</b> Patienteninfo und (Konzerte oder Vorstand), ohne Ehemalige';
const filters1 = (phone) => recipients(phone, ['<b>Status:</b> angemeldet', RULE], '312', '', viewBar('Alle Empfänger', true), RULE_ROWS);
const filters2 = (phone) => recipients(phone, ['<b>Status:</b> angemeldet'], '2.310', tagPop(phone, true), viewBar('Alle Empfänger', false));
const viewsMenu = (phone) => recipients(phone, ['<b>Status:</b> angemeldet', RULE], '312', `<div class="pop" style="${phone ? 'left:0;right:0;width:auto' : 'left:0;width:380px'};top:46px"><b>Ansichten</b>
  ${[['Alle Empfänger', 'Standard', false], ['Patienteninfo, angemeldet', 'für alle', true], ['Konzert-Freunde ohne Vorstand', 'nur für mich', false]].map(([n, w, open]) => `<div style="display:flex;justify-content:space-between;gap:8px;padding:8px 0;border-top:1px solid var(--line);position:relative"><span style="flex:1">${n}</span><span class="m small">${w}</span>${w === 'Standard' ? '<span style="width:22px"></span>' : `<span class="ib" style="padding:0 6px;${open ? 'background:var(--soft)' : ''}" aria-label="Mehr">⋯</span>`}${open ? '<div class="sugg" style="right:0;left:auto;top:34px;width:200px"><div class="on">Umbenennen</div><div>Nur für mich sichtbar</div><div>Mit aktuellen Filtern überschreiben</div><div style="color:var(--bad)">Löschen …</div></div>' : ''}</div>`).join('')}
  <div style="border-top:1px solid var(--line);padding-top:10px;margin-top:4px"><b class="small">Aktuelle Filter speichern</b><div class="inp" style="min-height:34px;padding:6px 10px;margin:6px 0">Konzert-Freunde Patienteninfo</div>
  <div class="small" style="display:flex;gap:8px;align-items:center"><span style="width:16px;height:16px;border:1.5px solid #0054a3;border-radius:4px;background:#0054a3;color:#fff;display:inline-flex;align-items:center;justify-content:center">${I.check.replace('width="14" height="14"', 'width="12" height="12"')}</span>Für alle Personen dieses Kunden sichtbar</div>
  <div class="actions"><span class="btn p">Speichern</span></div></div></div>`, viewBar('Alle Empfänger', true), RULE_ROWS);
// Step before 8.2: choose which kind of filter to add.
const filterKinds = (phone) => recipients(phone, ['<b>Status:</b> angemeldet'], '2.310', `<div class="pop" style="${phone ? 'left:0;right:0;width:auto' : 'right:0;left:auto;width:320px'};top:96px"><b>Filter hinzufügen</b>
  ${[['Tags', 'hat bestimmte Tags oder nicht'], ['Gruppen', 'gehört zu einer Gruppe'], ['Herkunft', 'Formular, Import, von Hand'], ['Eingetragen', 'Zeitraum der Anmeldung'], ['Zustellbar', 'ja oder nein']].map(([n, d], i) => `<div style="display:flex;justify-content:space-between;gap:8px;padding:8px;border-radius:8px;${i === 0 ? 'background:var(--soft)' : ''}"><span><b>${n}</b><br><span class="m small">${d}</span></span>${I.down.replace('<svg', '<svg style="transform:rotate(-90deg)"')}</div>`).join('')}</div>`, viewBar('Alle Empfänger', false));
// The same tag rule at the draft (03B32A13 extended): who gets this newsletter.
const draftAudience = (phone) => shell('Entwürfe', studioBuild(phone, 'edit', draftHead(undefined, '<b style="color:var(--fg)">312 Personen</b> nach Tag-Regel')), phone);
const rowBuilder = (phone) => {
  const sel = (v) => `<span class="inp">${v} ${I.down}</span>`;
  const cond = (a, b, c) => `<div class="rowb">${sel(a)}${sel(b)}${sel(c)}<span>${I.x}</span></div>`;
  const op = (v) => `<div class="rowb">${sel(v)}</div>`;
  return recipients(phone, [], '312', `<div class="pop" style="${phone ? 'left:0;right:0;width:auto' : 'left:200px;width:540px'};top:46px"><b>Filter</b>
  ${cond('Tag', 'ist', 'Patienteninfo')}${op('UND')}
  <div style="border:1px dashed var(--line);border-radius:10px;padding:4px 10px;margin:4px 0"><span class="m small">Gruppe</span>${cond('Tag', 'ist', 'Konzerte')}${op('ODER')}${cond('Tag', 'ist', 'Vorstand')}</div>
  ${op('UND')}${cond('Tag', 'ist nicht', 'Ehemalige')}
  <div class="row small" style="margin-top:8px"><u>+ Bedingung</u><u>+ Gruppe</u></div></div>`, '');
};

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
    ${logRow('16:20', 'Mia Muster', 'Versand fortgesetzt', 'Neujahrsgruß 2027')}
    ${logRow('16:05', 'Mia Muster', 'Versand angehalten nach 412 von 2.310 Mails', 'Neujahrsgruß 2027')}</div></div>
    <p class="m small" style="margin-top:10px">Ältere Einträge: <u>Mehr laden</u></p>`, phone), true);
const auditObject = (phone) => withLog(shell('Protokoll', `<p class="m small" style="margin:0 0 4px">‹ Zurück zum Entwurf</p>${pageHead('Protokoll', 'Wer wann was getan hat, bei diesem Kunden. Ohne Adressen von Empfängern.', '')}
  <div class="row" style="gap:8px;margin-bottom:12px"><span class="fchip"><b>Entwurf:</b> Unsere Sprechzeiten zwischen den Jahren ${I.x}</span><span class="fchip add">${I.filter} Filter</span></div>
  <div class="m small" style="margin-bottom:6px">4 Einträge · aufgerufen über „Verlauf ansehen“ am Entwurf</div>
  <div class="log"><div class="day">Heute</div><div class="tab">
  ${logRow('10:42', 'Mia Muster', 'Entwurf geändert (Text, Bild)', '')}
  ${logRow('10:31', 'Mia Muster', 'Test-Mail verschickt an 1 Adresse', '', 'über den Assistenten')}
  ${logRow('10:05', 'Clara Chef', 'Empfänger geändert: Tag „Patienteninfo“', '')}
  ${logRow('09:58', 'Mia Muster', 'Entwurf angelegt', '')}</div></div>`, phone), true);

// ------------------------------------------------------------------ 7: who gets the draft
const audienceBox = (phone) => shell('Entwürfe', studioBuild(phone, 'long'), phone);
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
  ['Unsere Sprechzeiten zwischen den Jahren', 'Patienteninfo · 1.234', 'Test-Mail verschickt', 'Mia Muster, heute 10:42', true, {}],
  ['Impftermine im Januar', 'alle Abonnenten · 2.310', 'noch nicht getestet', 'Clara Chef, gestern', false, { body: 'Ab dem 7. Januar impfen wir wieder gegen Grippe. Termine gibt es online oder am Telefon.', img: 'Foto: Impfpass und Spritze', grad: 'linear-gradient(135deg,#d9f2e6,#8fd1b0)', cta: 'Impftermin buchen' }],
  ['Neue Kollegin in der Praxis: Dr. Erika Beispiel übernimmt die Donnerstags-Sprechstunde', 'alle Abonnenten · 2.310', 'noch nicht getestet', 'Mia Muster, 12.12.2026', false, { body: 'Seit Dezember verstärkt Dr. Erika Beispiel unser Team. Sie ist donnerstags für Sie da.', img: 'Foto: Dr. Erika Beispiel', grad: 'linear-gradient(135deg,#fde6d2,#f4b183)', cta: 'Unser Team kennenlernen' }],
];
const draftsHead = (mode, phone) => pageHead('Entwürfe', 'Newsletter schreiben, in der Vorschau ansehen, Test-Mail schicken und freigeben.', `<div class="seg"><span class="${mode === 'list' ? 'on' : ''}">${I.list}${phone ? '' : ' Liste'}</span><span class="${mode === 'tiles' ? 'on' : ''}">${I.grid}${phone ? '' : ' Kacheln'}</span></div>${btn(`${buttonIcon('Plus')}Neuer Entwurf`, 'p')}`);
const thumbMail = (i, scale = 0.42) => `<div style="width:${520 * scale}px;height:100%;flex:none"><div style="width:520px;transform:scale(${scale});transform-origin:top left">${mail({ title: DRAFTS[i][0], ...DRAFTS[i][5] }).replace('max-width:100%', '')}</div></div>`;
const clamp2 = 'display:-webkit-box;-webkit-line-clamp:2;-webkit-box-orient:vertical;overflow:hidden';
const draftsBar = `<div class="row" style="gap:8px;margin-bottom:12px"><div class="search" style="flex:1;min-width:180px"><span class="inp" style="display:block;color:var(--mut)">${buttonIcon('Search').replace('class="bs"', 'style="width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2;vertical-align:-3px;margin-right:6px"')}Betreff suchen</span></div><span class="fchip"><b>Stand:</b> alle</span><span class="fchip add">${I.filter} Filter</span></div>`;
const draftTiles = (phone) => shell('Entwürfe', draftsHead('tiles', phone) + draftsBar + `<div class="tiles">${DRAFTS.map((d, i) => `<div class="dtile"><div class="thumb">${thumbMail(i)}</div><div class="meta"><b style="${clamp2}" title="${d[0]}">${d[0]}</b><div class="m small">${d[1]}</div><div class="small ${d[4] ? 'okc' : 'm'}">${d[4] ? I.check : ''} ${d[2]}</div><div class="m small">Geändert: ${d[3]}</div></div></div>`).join('')}</div>`, phone);
const draftList = (phone) => shell('Entwürfe', draftsHead('list', phone) + draftsBar + table('64px 2fr 1.3fr 1.2fr 1.3fr', ['', 'Betreff', 'Empfänger', 'Stand', 'Geändert'], DRAFTS.map((d, i) => [`<div style="width:56px;height:56px;overflow:hidden;border:1px solid var(--line);border-radius:6px;background:var(--soft)">${thumbMail(i, 0.105)}</div>`, `<b style="${clamp2}">${d[0]}</b>`, d[1], `<span class="${d[4] ? 'okc' : 'm'}">${d[2]}</span>`, d[3]])), phone);

// ------------------------------------------------------------------ 9 + 10: charts and widgets on the overview
const MONTHS = ['Jan', 'Feb', 'Mär', 'Apr', 'Mai', 'Jun', 'Jul', 'Aug', 'Sep', 'Okt', 'Nov', 'Dez'];
const SUBS = [1712, 1748, 1790, 1851, 1880, 1902, 1935, 1990, 2068, 2140, 2251, 2310];
const IN = [52, 48, 61, 77, 45, 39, 50, 71, 96, 88, 130, 81];
const OUT = [14, 12, 19, 16, 16, 17, 17, 16, 18, 16, 19, 22];
const lineChart = (w, h, labelEvery = 1, hl = -1) => {
  const pad = { l: 40, r: 44, t: 10, b: 22 };
  const min = 1600, max = 2400;
  const x = (i) => pad.l + (i * (w - pad.l - pad.r)) / (SUBS.length - 1);
  const y = (v) => pad.t + (1 - (v - min) / (max - min)) * (h - pad.t - pad.b);
  const ticks = [1600, 2000, 2400];
  return `<svg viewBox="0 0 ${w} ${h}" width="100%" role="img" aria-label="Angemeldete Empfänger je Monat, von 1.712 auf 2.310">
    ${ticks.map((t) => `<line class="gridl" x1="${pad.l}" x2="${w - pad.r}" y1="${y(t)}" y2="${y(t)}"/><text class="axis" x="${pad.l - 6}" y="${y(t) + 4}" text-anchor="end">${t.toLocaleString('de-DE')}</text>`).join('')}
    <polyline points="${SUBS.map((v, i) => `${x(i)},${y(v)}`).join(' ')}" fill="none" stroke="var(--s1)" stroke-width="2"/>
    <circle cx="${x(11)}" cy="${y(SUBS[11])}" r="4" fill="var(--s1)" stroke="var(--card)" stroke-width="2"/>
    <text x="${x(11) + 7}" y="${y(SUBS[11]) + 4}" style="font-size:12px;font-weight:700;fill:var(--fg)">2.310</text>
    ${MONTHS.map((m, i) => (i % labelEvery === 0 || i === hl ? `<text class="axis" x="${x(i)}" y="${h - 6}" text-anchor="middle" ${i === hl ? 'style="font-weight:700;fill:var(--fg)"' : ''}>${m}</text>` : '')).join('')}
    ${hl < 0 ? '' : (() => {
      const bw = 172, bh = 62, px = x(hl), py = y(SUBS[hl]);
      const right = px + 12 + bw < w - 4;
      const bx = right ? px + 12 : px - 12 - bw;
      const by = right ? Math.min(py + 14, h - pad.b - bh - 2) : Math.max(pad.t, py - bh - 12);
      return `<line x1="${px}" x2="${px}" y1="${pad.t}" y2="${h - pad.b}" stroke="var(--mut)" stroke-dasharray="3 3"/>
      <circle cx="${px}" cy="${py}" r="5" fill="var(--s1)" stroke="var(--card)" stroke-width="2"/>
      <rect x="${bx}" y="${by}" width="${bw}" height="${bh}" rx="8" fill="var(--bg)" stroke="var(--line)"/>
      <text x="${bx + 10}" y="${by + 19}" style="font-size:13px;font-weight:700;fill:var(--fg)">${MONTHS[hl] === 'Sep' ? 'September' : MONTHS[hl]} 2026</text>
      <text x="${bx + 10}" y="${by + 36}" style="font-size:12px;fill:var(--fg)">${SUBS[hl].toLocaleString('de-DE')} angemeldet</text>
      <text x="${bx + 10}" y="${by + 52}" style="font-size:12px;fill:var(--mut)">+${IN[hl]} neu · −${OUT[hl]} abgemeldet</text>`;
    })()}</svg>`;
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
const CAMPAIGNS = [['Adventsgruß', 2240, 31], ['Neue Kollegin', 2198, 24], ['Grippeschutz', 2105, 40], ['Urlaub im Sommer', 1960, 18], ['Neue Website', 1875, 22]];
const campaignBars = () => `<div class="small">${CAMPAIGNS.map(([n, ok, bad]) => `<div style="display:grid;grid-template-columns:130px 1fr 110px;gap:8px;align-items:center;margin:6px 0"><span style="white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${n}</span><span style="display:flex;gap:2px;height:12px"><span style="width:${(ok / 2400) * 100}%;background:var(--s1);border-radius:3px 0 0 3px"></span><span style="width:${(bad / 2400) * 100}%;background:var(--s2);border-radius:0 3px 3px 0"></span></span><span class="m" style="text-align:right">${bad} gescheitert</span></div>`).join('')}</div>`;
const legend = (a, b) => `<div class="row small" style="gap:14px;margin:4px 0 2px"><span><span style="display:inline-block;width:10px;height:10px;border-radius:2px;background:var(--s1);margin-right:5px"></span>${a}</span><span><span style="display:inline-block;width:10px;height:10px;border-radius:2px;background:var(--s2);margin-right:5px"></span>${b}</span></div>`;
const chartCss = '<style>:root{--s1:#257de0;--s2:#f47230}.dark{--s1:#338ced;--s2:#e76624}</style>';
const stat = (t, v, s, extra = '') => `<div class="w"${extra}><div class="t">${t}</div><div class="v">${v}</div><div class="m small">${s}</div></div>`;
const warnLine = `<div class="hint small" style="border-left-color:#b45309;margin-bottom:12px;display:flex;gap:10px;justify-content:space-between;align-items:center"><span class="warnc" style="min-width:0;overflow:hidden;text-overflow:ellipsis;white-space:nowrap">${I.warn} 2 Hinweise: 1 DNS-Eintrag fehlt · 9 Adressen unzustellbar</span><u style="white-space:nowrap">Ansehen</u></div>`;
const overview = (phone, edit = false) => {
  const bar = (size) => (edit ? `<div class="wbar">${phone ? `<span>${I.up}</span><span>${I.down}</span>` : `<span>${I.grip}</span>`}<span>${size}</span><span>${I.x}</span></div>` : '');
  const ranges = `<div class="seg"><span>30 Tage</span><span class="on">12 Monate</span></div>`;
  const head = pageHead('Übersicht', 'Wie es um den Newsletter steht.', edit ? `${btn('Kachel hinzufügen')}${btn('Fertig', 'p')}` : `${phone ? '' : ranges}${btn('Anpassen')}`);
  const st = (a, b, c) => edit ? `<div class="w">${bar('S')}<div class="t">${a}</div><div class="v">${b}</div><div class="m small">${c}</div></div>` : stat(a, b, c);
  return chartCss + shell('Übersicht', head + warnLine +
    (edit ? `<div class="hint small" style="margin-bottom:12px">${phone ? 'Mit ↑ ↓ verschieben' : 'Ziehen zum Verschieben'}, Größe mit S/M/L, entfernen mit ×. Die Hinweis-Zeile oben bleibt immer. <u>Auf Standard zurücksetzen</u></div>` : '') +
    `<div class="wgrid ${edit ? 'edit' : ''}">
      ${st('Angemeldet', '2.310', '+59 in 30 Tagen')}${st('Unbestätigt', '41', 'warten auf Bestätigung')}${st('Abgemeldet', '214', '22 in 30 Tagen')}${st('Unzustellbar', '9', 'letzte Sendung gescheitert')}
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Angemeldete Empfänger</div>${lineChart(460, 150, phone ? 3 : 1)}</div>
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Neue Anmeldungen und Abmeldungen je Monat</div>${legend('Anmeldungen', 'Abmeldungen')}${barChart(460, 128, phone ? 3 : 1)}</div>
      <div class="w wide2" style="grid-column:span 2">${bar('M')}<div class="t">Letzte Versände: zugestellt und gescheitert</div>${legend('zugestellt', 'gescheitert')}${campaignBars()}</div>
      <div class="w" >${bar('S')}<div class="t">Laufender Versand</div><div style="font-weight:600;margin:4px 0">Neujahrsgruß 2027</div><div style="height:8px;border-radius:99px;background:var(--soft);overflow:hidden"><div style="width:62%;height:100%;background:var(--s1)"></div></div><div class="m small" style="margin-top:4px">1.432 von 2.310 · <u>Anhalten</u></div></div>
      <div class="w">${bar('S')}<div class="t">Entwürfe in Arbeit</div><div class="v">3</div><div class="m small">1 bereit zur Freigabe</div></div>
    </div>`, phone);
};
// 10: catalog of tiles
const CATALOG = [
  ['Angemeldet, Unbestätigt, Abgemeldet, Unzustellbar', 'Zahlen', true],
  ['Angemeldete Empfänger', 'Linie über 12 Monate', true],
  ['Neue Anmeldungen und Abmeldungen', 'Balken je Monat', true],
  ['Letzte Versände', 'zugestellt und gescheitert', true],
  ['Laufender Versand', 'Fortschritt, Anhalten', true],
  ['Entwürfe in Arbeit', 'Zahl und Stand', true],
  ['Letzter Versand', 'Zustell- und Abmeldequote', false],
  ['Neueste Einträge im Protokoll', 'wer zuletzt was geändert hat', false],
  ['Stand der Domains', 'sind alle DNS-Einträge da?', false],
  ['Heute versendet', 'und Grenzen des Mailservers', false],
];
const catalog = (phone) => overview(phone, true) + `<div class="scrim"><div class="dlg" style="width:${phone ? 'auto' : '560px'}"><h2>Kachel hinzufügen</h2>
  ${CATALOG.map(([n, d, on]) => `<div style="display:flex;justify-content:space-between;gap:10px;align-items:center;padding:8px 0;border-top:1px solid var(--line)"><div style="min-width:0"><b>${n}</b><div class="m small">${d}</div></div>${on ? `<span class="m small" style="white-space:nowrap">${I.check} schon da</span>` : btn('Hinzufügen')}</div>`).join('')}
  <div class="actions"><span class="btn">Schließen</span></div></div></div>`;
const chartDetail = (phone) => chartCss + shell('Übersicht', `<p class="m small" style="margin:0 0 4px">‹ Übersicht</p>${pageHead('Angemeldete Empfänger', 'Entwicklung der Abonnenten. Zeigen Sie auf einen Monat (oder tippen Sie ihn an) für die genauen Zahlen.', `<div class="seg"><span>30 Tage</span><span class="on">12 Monate</span><span>Alles</span></div>`)}
  <div class="w">${lineChart(phone ? 360 : 900, phone ? 220 : 260, phone ? 3 : 1, 8)}</div>
  <div class="row small" style="justify-content:space-between;margin-top:10px"><span class="m">Darunter dieselben Zahlen als Tabelle (für Bildschirmleser und zum Abschreiben).</span><u>Tabelle zeigen</u></div>`, phone);

// ------------------------------------------------------------------ 12: domains and website
const state = (ok, text) => `<span class="${ok ? 'okc' : 'warnc'}" style="white-space:nowrap">${ok ? I.check : I.warn} ${text}</span>`;
const copy = `<span class="m" title="Kopieren" style="margin-left:6px">${I.copy}</span>`;
const dnsTable = (rows) => table('70px 1.2fr 2fr 170px', ['Art', 'Name', 'Wert', 'Stand'], rows.map(([t, n, v, ok, s]) => [`<b class="dns">${t}</b>`, `<span class="dns">${n}</span>${copy}`, `<span class="dns" style="word-break:break-all">${v}</span>${copy}`, state(ok, s)]));
const domains = (phone) => withDomains(shell('Domains &amp; Website', pageHead('Domains &amp; Website', 'Ihre Domains, die nötigen DNS-Einträge und die Anbindung Ihrer Website. Alles an einer Stelle.', btn(`${buttonIcon('Plus')}Domain hinzufügen`)) +
  `<div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">beispielpraxis.example.test</b><div class="small" style="margin-top:4px">${chip('Absender: news@…')} ${chip('Senden im Namen dieser Domain')}</div></div><span class="row" style="gap:8px">${state(false, '1 Eintrag fehlt')}${btn('Jetzt prüfen')}<span class="m small"><u>Entfernen</u></span></span></div>
   <p class="m small" style="margin:10px 0">Diese Einträge legen Sie beim Anbieter Ihrer Domain an. Danach prüft das System sie selbst, jeden Tag und auf Knopfdruck.</p>
   ${dnsTable([
    ['TXT', '@', 'v=spf1 include:mail.example.test ~all', true, 'gefunden'],
    ['CNAME', 'nl1._domainkey', 'nl1.dkim.news.example.test', false, 'fehlt'],
    ['TXT', '_dmarc', 'v=DMARC1; p=none; rua=mailto:…', true, 'gefunden'],
  ])}</div>
  <div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">news.beispielpraxis.example.test</b><div class="small" style="margin-top:4px">${chip('Adresse in E-Mails (Standard)')} ${chip('Formular „Website“')}</div></div><span class="row" style="gap:8px">${state(true, 'eingerichtet')}${btn('Jetzt prüfen')}</span></div>
   ${dnsTable([['CNAME', 'news', 'newsletter.example.test', true, 'gefunden, HTTPS gültig']])}
   <p class="m small" style="margin:8px 0 0">Entfernen geht erst, wenn kein Formular und keine Adresse in E-Mails diese Domain mehr nutzt.</p></div>
  <div class="card"><b style="font-size:17px">Adresse in E-Mails</b><div class="m small" style="margin:2px 0 8px">Über diese Adresse laufen Abmelde- und Bestätigungslinks sowie Bilder in Ihren Mails.</div>
   ${[['Systemadresse', 'newsletter.example.test', false], ['Eigene Subdomain', 'news.beispielpraxis.example.test', true], ['Seite auf Ihrer Website', 'beispielpraxis.example.test/newsletter (PHP-Baustein)', false]].map(([a, b, on]) => `<div class="small" style="display:flex;gap:8px;align-items:center;margin:5px 0"><span style="width:16px;height:16px;border-radius:99px;border:2px solid ${on ? '#0054a3' : 'var(--line)'};box-shadow:inset 0 0 0 3px var(--card);background:${on ? '#0054a3' : 'transparent'};flex:none"></span><span><b>${a}</b> <span class="m">${b}</span></span></div>`).join('')}</div>
  <div class="card"><div class="row" style="justify-content:space-between"><div><b style="font-size:17px">Website-Anbindung</b><div class="m small">Anmeldeformulare und Bestätigungsseiten auf Ihrer eigenen Website (PHP-Baustein)</div></div>${state(true, 'zuletzt Kontakt heute 09:14')}</div>
   <div class="small" style="margin-top:8px">Schlüssel: eingerichtet · <u>Neuen Schlüssel erzeugen</u> · <u>Anleitung und Download</u> · Sicherheitsprüfung (Turnstile): an</div></div>`, phone), true);

const domainAdd = (phone) => domains(phone) + `<div class="scrim"><div class="dlg" style="width:${phone ? 'auto' : '560px'}"><h2>Domain hinzufügen</h2>
  <div class="lbl" style="margin-top:0">Domain</div><div class="inp" style="min-height:36px;padding:7px 10px">praxis-news.example.test</div>
  <div class="lbl">Wofür?</div>
  ${[['Absender', 'Mails kommen von einer Adresse dieser Domain', true], ['Adresse in E-Mails', 'Links und Bilder laufen über diese Domain', false], ['Website', 'Anmeldeformulare auf dieser Website', false]].map(([a, b, on]) => `<div class="small" style="display:flex;gap:8px;align-items:flex-start;margin:6px 0"><span style="width:16px;height:16px;border:1.5px solid ${on ? '#0054a3' : 'var(--line)'};border-radius:4px;background:${on ? '#0054a3' : 'transparent'};color:#fff;display:inline-flex;align-items:center;justify-content:center;flex:none">${on ? I.check.replace('width="14" height="14"', 'width="12" height="12"') : ''}</span><span><b>${a}</b><br><span class="m">${b}</span></span></div>`).join('')}
  <p class="m small">Danach zeigt die Seite die DNS-Einträge, die Sie beim Anbieter Ihrer Domain anlegen. Das System prüft sie dann selbst.</p>
  <div class="actions"><span class="btn">Abbrechen</span><span class="btn p">Weiter: DNS-Einträge zeigen</span></div></div></div>`;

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
const noHits = (phone) => shell('Empfänger', pageHead('Empfänger', 'Wer den Newsletter bekommt und wer nicht.', '') + filterBar(['<b>Tags:</b> Vorstand und Konzerte', '<b>Eingetragen:</b> 2026'], '0').replace('Treffer auswählen · Tag setzen · Herunterladen', '') + `<div class="card empty"><b>Keine Adresse passt zu allen Filtern.</b><p class="m small" style="margin-top:6px">Niemand hat „Vorstand“ und „Konzerte“ zugleich. Reicht einer von beiden, wären es 415.</p>${btn('Einer von beiden reicht')} ${btn('Filter zurücksetzen')}</div>`, phone);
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
// ------------------------------------------------------------------ media (card E2271F17)
const mediaIcon = svg('<rect x="3" y="3" width="18" height="18" rx="2"/><circle cx="9" cy="9" r="2"/><path d="m21 15-5-5L5 21"/>', 18);
// Sidebar entry „Medien“ in the Newsletter group, right below „Versände“.
const withMedia = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Versände<\/span>)/s, `$1<span class="item ${active ? 'active' : ''}">${mediaIcon}Medien</span>`);
const mediaCss = `<style>
.mgrid{display:grid;grid-template-columns:repeat(4,1fr);gap:12px}.phone .mgrid{grid-template-columns:1fr 1fr}
.mt{border:1px solid var(--line);border-radius:12px;background:var(--card);overflow:hidden}.mt.on{outline:2px solid #2f80ed;outline-offset:1px}
.mt .ph{height:118px;display:flex;align-items:flex-end;justify-content:flex-start;padding:6px 8px;color:#fff;font-size:11px;font-weight:700}
.mt .mm{padding:8px 10px;border-top:1px solid var(--line)}.mt .mm b{display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis;font-size:14px}
.badge{display:inline-block;border:1px solid var(--line);border-radius:6px;padding:0 6px;font-size:11px;font-weight:700;color:var(--mut);background:var(--bg)}
.meter{height:8px;border-radius:99px;background:var(--soft);overflow:hidden}.meter span{display:block;height:100%;background:var(--pri)}
.kv{display:grid;grid-template-columns:120px 1fr;gap:6px 12px;font-size:14px}.kv dt{color:var(--mut)}.kv dd{margin:0;min-width:0}
.drop{border:2px dashed var(--line);border-radius:12px;padding:22px;text-align:center;background:var(--soft)}
.urow{display:grid;grid-template-columns:44px 1fr auto;gap:10px;align-items:center;padding:10px 0;border-top:1px solid var(--line);font-size:14px}
.sbar{display:flex;align-items:flex-end;gap:3px;height:46px}.sbar span{flex:1;background:var(--s1);border-radius:2px 2px 0 0;min-height:2px}
</style>`;
const PH = {
  wartezimmer: 'linear-gradient(135deg,#9cc3e6,#0054a3 70%)',
  team: 'linear-gradient(135deg,#f2c48d,#b5651d 75%)',
  logo: 'repeating-conic-gradient(#e4e8ec 0 25%,#fff 0 50%) 0/16px 16px',
  pdf: 'linear-gradient(#f6f8fa,#e3e8ec)',
  impfung: 'linear-gradient(135deg,#a7e0c4,#1f7a52 75%)',
  gruss: 'linear-gradient(135deg,#f5a3a3,#a3122f 75%)',
};
// name, kind, size, dims, uses, fetches, last, placeholder
const MEDIA = [
  ['wartezimmer.jpg', 'Bild', '184 KB', '1200 × 800', 'in 2 Newslettern', '1.912 Abrufe', 'zuletzt heute 09:14', 'wartezimmer'],
  ['team-2026.jpg', 'Bild', '156 KB', '1200 × 675', 'in 1 Newsletter', '2.044 Abrufe', 'zuletzt gestern', 'team'],
  ['logo.png', 'Bild', '12 KB', '600 × 160', 'in 14 Newslettern', '18.230 Abrufe', 'zuletzt heute 10:02', 'logo'],
  ['sprechzeiten-feiertage.pdf', 'PDF', '240 KB', '2 Seiten', 'in 1 Newsletter (Link)', '96 Abrufe', 'zuletzt 18.12.2026', 'pdf'],
  ['impfung-januar.jpg', 'Bild', '201 KB', '1200 × 900', 'noch nicht verwendet', 'keine Abrufe', '', 'impfung'],
  ['weihnachtsgruss.gif', 'Animation', '890 KB', '600 × 300', 'noch nicht verwendet', 'keine Abrufe', '', 'gruss'],
];
const thumb = (k, label = '', h = 118) => `<div class="ph" style="height:${h}px;background:${PH[k]};${k === 'logo' ? 'align-items:center;justify-content:center;color:#0054a3;font-size:20px' : ''}${k === 'pdf' ? 'align-items:center;justify-content:center;color:#a3122f;font-size:16px' : ''}">${k === 'logo' ? (h < 60 ? 'B' : 'Beispielpraxis') : k === 'pdf' ? 'PDF' : label}</div>`;
const mediaTile = (m, on = false) => `<div class="mt ${on ? 'on' : ''}">${thumb(m[7])}<div class="mm"><b>${m[0]}</b><div class="m small">${m[1]} · ${m[2]}</div><div class="small">${m[4]}</div><div class="m small">${m[5]}${m[6] ? ` · ${m[6]}` : ''}</div></div></div>`;
const storage = (phone) => `<div class="card" style="padding:12px 14px;margin-bottom:12px"><div class="row" style="justify-content:space-between;margin-bottom:6px"><b>Speicher: 1,7 MB von 500 MB belegt</b><span class="m small">6 Medien · ${phone ? '' : 'beim Hochladen automatisch verkleinert, '}gespart: 21,4 MB</span></div><div class="meter"><span style="width:2%"></span></div></div>`;
const mediaHead = () => pageHead('Medien', 'Bilder und PDFs für Ihre Newsletter. Jedes Medium bekommt einen festen Link über Ihre Adresse.', btn(`${buttonIcon('Plus')}Hochladen`, 'p'));
const mediaBar = `<div class="row" style="gap:8px;margin-bottom:12px"><div class="search" style="flex:1;min-width:180px"><span class="inp" style="display:block;color:var(--mut)">${buttonIcon('Search').replace('class="bs"', 'style="width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2;vertical-align:-3px;margin-right:6px"')}Name suchen</span></div><span class="fchip"><b>Art:</b> alle</span><span class="fchip add">${I.filter} Filter</span><div class="seg"><span class="on">${I.grid}</span><span>${I.list}</span></div></div>`;
const mediaPage = (phone) => mediaCss + withMedia(shell('Medien', mediaHead() + storage(phone) + mediaBar + `<div class="mgrid">${MEDIA.map((m) => mediaTile(m)).join('')}</div>`, phone), true);

const mediaDetail = (phone) => mediaCss + chartCss + withMedia(shell('Medien', `<p class="m small" style="margin:0 0 4px">‹ Alle Medien</p>
  <div class="row" style="justify-content:space-between;align-items:flex-start;margin-bottom:14px"><h1 style="font-size:24px;margin:0">wartezimmer.jpg</h1><div class="row" style="gap:8px">${btn('Ersetzen')}${btn(`${buttonIcon('Download')}Herunterladen`)}${btn(`${I.trash}&nbsp; Löschen`)}</div></div>
  <div style="display:grid;grid-template-columns:${phone ? 'minmax(0,1fr)' : 'minmax(0,1fr) minmax(0,1.15fr)'};gap:16px;align-items:start">
    <div class="mt">${thumb('wartezimmer', 'unser Wartezimmer', phone ? 200 : 300)}</div>
    <div>
      <div class="panel" style="margin-bottom:12px"><h3>Link für Mails</h3>
        <div style="display:flex;gap:8px;${phone ? 'flex-direction:column;align-items:flex-start' : ''}"><span class="inp dns" style="display:block;${phone ? 'width:100%;box-sizing:border-box;word-break:break-all' : 'flex:1;min-width:0;overflow:hidden;white-space:nowrap;text-overflow:ellipsis'};padding:8px 10px">https://news.beispielpraxis.example.test/media/q7Kd2xLm/wartezimmer.jpg</span>${btn(`${I.copy}&nbsp; Kopieren`)}</div>
        <div class="m small" style="margin-top:6px">Läuft über Ihre Adresse in E-Mails (<u>Domains &amp; Website</u>). Ändert sich die Adresse, passen sich neue Mails an; alte Links bleiben gültig.</div></div>
      <div class="panel" style="margin-bottom:12px"><h3>Beschreibung</h3><div class="inp" style="min-height:34px;padding:6px 10px">Unser Wartezimmer mit neuen Stühlen und Pflanzen</div><div class="m small" style="margin-top:4px">Lesen Bildschirmleser vor; steht da, wenn ein Mail-Programm Bilder sperrt. Wird verlangt, bevor eine Test-Mail mit diesem Bild rausgeht.</div></div>
      <div class="panel" style="margin-bottom:12px"><h3>Abrufe</h3><div class="row" style="justify-content:space-between"><span><b style="font-size:22px">1.912</b> <span class="m small">insgesamt · zuletzt heute 09:14</span></span><span class="m small">letzte 30 Tage</span></div>
        <div class="sbar" style="margin:8px 0 4px">${[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 2, 41, 820, 412, 166, 98, 61, 40, 33, 52, 38, 21].map((v) => `<span style="height:${Math.max(2, (v / 820) * 46)}px"></span>`).join('')}</div>
        <div class="m small">Zahl der Abrufe, nicht der Personen: manche Mail-Programme laden Bilder vorab oder nur einmal für viele.</div></div>
      <div class="panel"><h3>Datei</h3><dl class="kv" style="margin:0"><dt>Gespeichert</dt><dd>184 KB · JPEG · 1200 × 800</dd><dt>Hochgeladen</dt><dd>4,2 MB · von Mia Muster, 14.12.2026</dd><dt>Verwendet in</dt><dd><u>Unsere Sprechzeiten zwischen den Jahren</u> (Entwurf), <u>Neue Kollegin in der Praxis</u> (verschickt)</dd><dt>Frühere Fassung</dt><dd>keine (nach „Ersetzen“ 30 Tage zum Zurückholen)</dd></dl></div>
    </div>
  </div>`, phone), true);

const uploadRow = (k, name, from, to, state, alt) => `<div class="urow"><div class="mt" style="width:44px;height:44px">${thumb(k, '', 44)}</div><div style="min-width:0"><b style="display:block;white-space:nowrap;overflow:hidden;text-overflow:ellipsis">${name}</b><div class="m small">${from}${to ? ` → ${to}` : ''}</div>${alt !== undefined ? `<div class="inp small" style="margin-top:6px;padding:5px 8px;${alt ? '' : 'color:var(--mut)'}">${alt || 'Beschreibung, z. B. „Impfteam im Januar“'}</div>` : ''}</div><div class="small" style="text-align:right">${state}</div></div>`;
const mediaUpload = (phone) => mediaCss + withMedia(shell('Medien', mediaHead() + storage(phone) + `<div style="height:300px"></div>`, phone), true) + `<div class="scrim"><div class="card" style="width:${phone ? '100%' : '600px'};background:var(--bg);padding:20px;max-height:100%;box-sizing:border-box;display:flex;flex-direction:column">
  <div class="row" style="justify-content:space-between"><h2 style="margin:0">Medien hochladen</h2>${I.x}</div>
  <div style="flex:1;min-height:0;overflow:auto;border-bottom:1px solid var(--line)">
  <div class="drop" style="margin:14px 0"><b>Dateien hierher ziehen</b> oder <u>auswählen</u><div class="m small" style="margin-top:4px">Bilder (JPEG, PNG, GIF, WebP) und PDF, höchstens 15 MB je Datei. Bilder werden für Mails verkleinert.</div></div>
  <div class="urow"><div class="mt" style="width:44px;height:44px;background:var(--soft)"></div><div style="min-width:0"><b>IMG_4021.heic</b><div class="small" style="color:var(--bad)">Dieses Format geht nicht. Am iPhone das Foto teilen und „Als JPEG sichern“ wählen, dann erneut hochladen.</div></div><div class="small" style="color:var(--bad);white-space:nowrap">${I.warn} nicht geladen</div></div>
  ${uploadRow('impfung', 'impfung-januar.jpg', '5,8 MB', '201 KB · JPEG, 1200 px breit', state(true, 'fertig'), '')}
  ${uploadRow('logo', 'logo-neu.png', '1,1 MB', '18 KB · PNG, Transparenz bleibt', state(true, 'fertig'), 'Logo der Beispielpraxis')}
  ${uploadRow('team', 'praxisfest.webp', '2,3 MB', 'wird verkleinert …', '<span class="m">62 %</span>')}
  </div>
  <p class="m small" style="margin:12px 0 0">Beschreibung jetzt oder später: Verlangt wird sie erst vor einer Test-Mail mit dem Bild.</p>
  <div class="row" style="justify-content:flex-end;margin-top:12px">${btn('Fertig', 'p')}</div></div></div>`;

// The image block in the draft (concept 6) picks from „Medien“ and decides link vs embedded.
const imageBlock = (phone) => {
  const panel = `<div class="panel"><h3>Bild</h3>
    <div class="row" style="gap:10px;flex-wrap:nowrap;margin-bottom:8px"><div class="mt" style="width:64px;flex:none">${thumb('wartezimmer', '', 48)}</div><div style="min-width:0"><b class="small" style="display:block">wartezimmer.jpg</b><span class="m small">184 KB · aus Medien</span> <u class="small">Ändern</u></div></div>
    <div class="lbl">Beschreibung</div><div class="inp small" style="min-height:34px;padding:6px 10px">Unser Wartezimmer mit neuen Stühlen …</div>
    <div class="lbl">Bild in der Mail</div>
    <div class="small" style="border:2px solid #2f80ed;border-radius:10px;padding:8px 10px;margin-bottom:6px"><b>◉ Über Link laden</b> <span class="m">(empfohlen)</span><div class="m">Mail bleibt klein, Abrufe werden gezählt.</div></div>
    <div class="small" style="border:1px solid var(--line);border-radius:10px;padding:8px 10px"><b>○ In die Mail einbetten</b><div class="m">Kommt auch ohne Nachladen an. Macht jede Mail 184 KB größer, keine Abrufzahlen.</div></div></div>`;
  return phone
    ? `${draftHead()}<div class="seg" style="margin:12px 0;display:flex"><span class="on">Gestalten</span><span>Text</span><span>HTML</span><span>Vorschau</span></div>${panel}`
    : `${draftHead()}${toolbar('Gestalten')}<div style="display:grid;grid-template-columns:1fr 290px;gap:14px;align-items:start"><div class="canvas">${mail({ mode: 'build' }).replace('<div class="b picked">', '<div class="b">').replace(/<div class="tools">.*?<\/div>/s, '').replace('<div class="img"', '<div class="img picked"')}</div>${panel}</div>`;
};
const mediaEmpty = (phone) => mediaCss + withMedia(shell('Medien', mediaHead() + `<div class="card empty" style="border-style:dashed"><b>Noch keine Medien.</b><p class="m small" style="margin-top:6px">Laden Sie Bilder oder PDFs hoch, die in Newslettern vorkommen sollen. Jedes bekommt einen Link über Ihre Adresse. Fotos, die der Assistent aus dem Chat übernimmt, erscheinen auch hier.</p>${btn(`${buttonIcon('Plus')}Hochladen`, 'p')}</div>`, phone), true);
const mediaDelete = (phone) => mediaCss + withMedia(shell('Medien', mediaHead() + storage(phone) + `<div style="height:300px"></div>`, phone), true) + `<div class="scrim"><div class="card" style="width:${phone ? '100%' : '520px'};background:var(--bg);padding:20px">
  <h2 style="margin:0 0 8px">„wartezimmer.jpg“ löschen?</h2>
  <p>Das Bild steckt in einem verschickten Newsletter (<u>Neue Kollegin in der Praxis</u>). Wer diese Mail später öffnet, sieht an der Stelle nur die Beschreibung.</p>
  <p class="m small">Im Entwurf „Unsere Sprechzeiten zwischen den Jahren“ fehlt es danach ebenfalls; die Test-Mail muss neu geschickt werden.</p>
  <div class="row" style="justify-content:flex-end;margin-top:12px">${btn('Behalten')}<span class="btn" style="background:#b3261e;color:#fff;border-color:#b3261e">Trotzdem löschen</span></div></div></div>`;

// Replacing keeps the link, so already sent mails show the new file too: ask first, keep the old file 30 days.
const mediaReplace = (phone) => mediaCss + withMedia(shell('Medien', mediaHead() + storage(phone) + `<div style="height:300px"></div>`, phone), true) + `<div class="scrim"><div class="card" style="width:${phone ? '100%' : '560px'};background:var(--bg);padding:20px">
  <h2 style="margin:0 0 8px">„wartezimmer.jpg“ ersetzen?</h2>
  <div class="row" style="gap:10px;flex-wrap:nowrap;margin:10px 0"><div class="mt" style="width:72px;flex:none">${thumb('wartezimmer', '', 48)}</div><span class="m">→</span><div class="mt" style="width:72px;flex:none">${thumb('team', '', 48)}</div><span class="small">wartezimmer-neu.jpg · 172 KB nach dem Verkleinern</span></div>
  <p>Der Link bleibt gleich. Darum zeigt auch die schon verschickte Mail <u>Neue Kollegin in der Praxis</u> ab dem nächsten Öffnen das neue Bild (manche Mail-Programme erst am nächsten Tag). Wo das Bild in die Mail eingebettet war, bleibt das alte.</p>
  <p class="m small">Die bisherige Fassung bleibt 30 Tage erhalten und lässt sich unter „Datei“ zurückholen. Soll die verschickte Mail unverändert bleiben, laden Sie das neue Bild stattdessen als eigenes Medium hoch.</p>
  <div class="row" style="justify-content:flex-end;margin-top:12px">${btn('Abbrechen')}${btn('Ersetzen', 'p')}</div></div></div>`;

// ------------------------------------------------------------------ signup mails (card DD603CB1)
const mailIcon = svg('<rect x="3" y="5" width="18" height="14" rx="2"/><path d="m3 7 9 6 9-6"/><path d="m15 17 2 2 4-4"/>', 18);
const lock = svg('<rect x="5" y="11" width="14" height="10" rx="2"/><path d="M8 11V7a4 4 0 0 1 8 0v4"/>', 13);
// New sidebar entry „Anmelde-Mails“ right below „Formulare“.
const withSignup = (html, active) => html.replace(/(<span class="item [^"]*">(?:(?!<\/span>).)*Formulare<\/span>)/s, `$1<span class="item ${active ? 'active' : ''}">${mailIcon}Anmelde-Mails</span>`);
const signupCss = `<style>
.ph-chip{display:inline-block;background:#e6effa;color:#0b4a8b;border:1px solid #b8d0ec;border-radius:6px;padding:0 6px;font-size:.92em;font-weight:600;white-space:nowrap}
.dark .panel .ph-chip{background:#16324f;color:#cfe3fb;border-color:#2c5580}
.fixed{position:relative;outline:1.5px dashed #94a3b8;outline-offset:3px;border-radius:4px}.fixed .lk{position:absolute;right:16px;top:-12px;background:#475569;color:#fff;border-radius:6px;padding:1px 7px;font-size:11px;font-weight:700;display:flex;gap:4px;align-items:center}
.switch{display:inline-block;width:38px;height:22px;border-radius:99px;background:#0054a3;position:relative;vertical-align:middle;flex:none}.switch:after{content:"";position:absolute;top:3px;left:19px;width:16px;height:16px;border-radius:99px;background:#fff}.switch.off{background:var(--line)}.switch.off:after{left:3px}
.srow{display:grid;grid-template-columns:1.3fr 2fr 1.3fr 150px;gap:12px;align-items:center;padding:12px 16px;border-top:1px solid var(--line)}.srow:first-child{border-top:0}
.phone .srow{display:flex;flex-direction:column;align-items:flex-start;gap:4px}
.sec{font-size:13px;font-weight:700;color:var(--mut);margin:18px 0 8px;text-transform:uppercase;letter-spacing:.04em}
.errl{border:1px solid var(--bad);border-left-width:4px;border-radius:10px;padding:10px 12px;background:var(--card)}
</style>`;
const ph = (t) => `<span class="ph-chip">${t}</span>`;
// The signup mails in the look of the customer. kind: confirm | welcome | tag; mode: build | text | plain
const signupMail = ({ kind = 'confirm', mode = 'plain', missing = false } = {}) => {
  const sel = (i, inner, pick) => (mode === 'build' && pick === i ? `<div class="b picked"><div class="tools"><span>${I.up}</span><span>${I.down}</span><span>${I.copy}</span><span>${I.trash}</span></div>${inner}</div>` : `<div class="b">${inner}</div>`);
  const p = (s) => (mode === 'plain' ? s.replace(/<span class="ph-chip">([^<]*)<\/span>/g, (_, t) => ({ Absender: 'Beispielpraxis', Newsletter: 'Patienteninfo', Gültigkeit: '7 Tage', Thema: 'Neuigkeiten aus der Praxis', 'Tag': 'Shop-Eröffnung' })[t] ?? t) : s);
  const fixedBtn = (label) => (mode === 'plain' ? `<div class="b"><span class="cta">${label}</span></div>` : mode === 'build' ? `<div class="b picked"><div class="tools"><span>${I.up}</span><span>${I.down}</span><span style="opacity:.55" title="Pflicht, nicht löschbar">${lock}</span></div><span class="cta">${label}</span></div>` : `<div class="b fixed"><span class="lk">${lock} Pflicht</span><span class="cta">${label}</span></div>`);
  const foot = (extra) => `<div class="foot ${mode === 'plain' ? '' : 'fixed'}" style="position:relative">${mode === 'plain' ? '' : `<span class="lk" style="position:absolute;right:16px;top:-12px;background:#475569;color:#fff;border-radius:6px;padding:1px 7px;font-size:11px;font-weight:700">${lock} fest</span>`}${extra} <u>Impressum</u> · <u>Datenschutz</u></div>`;
  if (kind === 'welcome') {
    return `<div class="mail"><div class="bar">Beispielpraxis</div>
      ${sel(1, p(`<h4>Willkommen bei ${ph('Newsletter')}</h4>`), 1)}
      ${sel(2, p(`<p style="margin:6px 0">Schön, dass Sie dabei sind! Ab jetzt erhalten Sie etwa einmal im Monat ${ph('Thema')} – Sprechzeiten, Impftermine und was sich bei uns ändert.</p>`), 1)}
      ${sel(3, '<p style="margin:6px 0;color:#41505b">Herzliche Grüße<br>Ihr Praxisteam</p>', 1)}
      ${foot(p(`Sie erhalten diese Mail, weil Sie ${ph('Newsletter')} von ${ph('Absender')} bestätigt haben. <u>Abmelden</u> ·`))}</div>`;
  }
  const tag = kind === 'tag';
  return `<div class="mail"><div class="bar">Beispielpraxis</div>
    ${sel(1, p(`<h4>${tag ? `Bitte bestätigen: ${ph('Tag')}` : 'Fast geschafft!'}</h4>`), 0)}
    ${sel(2, p(`<p style="margin:6px 0">${tag ? `Sie möchten erfahren, wann unser Online-Shop öffnet. Bitte bestätigen Sie das mit einem Klick.` : `Bitte bestätigen Sie mit einem Klick, dass Sie ${ph('Newsletter')} von ${ph('Absender')} erhalten möchten.`}</p>`), 0)}
    ${missing ? '' : fixedBtn(tag ? 'Ja, bitte benachrichtigen' : 'Anmeldung bestätigen')}
    ${sel(4, p(`<p style="margin:6px 0;color:#41505b;font-size:13px">Der Link ist ${ph('Gültigkeit')} gültig. Wenn Sie sich nicht eingetragen haben, ignorieren Sie diese Mail einfach.</p>`), 0)}
    ${foot(p(`Diese Adresse wurde ${tag ? 'auf der Website' : 'auf der Anmeldeseite'} von ${ph('Absender')} eingetragen.${tag ? ' <u>Austragen</u> ·' : ''}`))}</div>`;
};
const signupHead = (title, scope, saved, step = 1) => `<p class="m small" style="margin:0 0 4px">‹ Alle Anmelde-Mails</p>
  <div class="row" style="justify-content:space-between;align-items:flex-start"><div style="min-width:0"><h1 style="font-size:24px">${title}</h1>
  <div class="m small">${saved} · Gilt für ${scope}</div></div>
  <div class="row" style="gap:14px"><div class="steps"><span class="s ${step === 1 ? 'cur' : ''}"><span class="n">${step > 1 ? '✓' : '1'}</span>Test-Mail</span><span class="s ${step === 2 ? 'cur' : ''}"><span class="n">2</span>Übernehmen</span></div>${step === 1 ? btn('Test-Mail an mich', 'p') : btn('Übernehmen', 'p')}</div></div>`;
const placeholders = (kind) => `<b>Platzhalter</b><div class="m" style="margin:2px 0 6px">Antippen fügt ihn an der Schreibmarke ein.</div><div style="display:flex;flex-wrap:wrap;gap:6px">${(kind === 'welcome' ? ['Absender', 'Newsletter', 'Thema'] : kind === 'tag' ? ['Absender', 'Tag', 'Gültigkeit'] : ['Absender', 'Newsletter', 'Gültigkeit']).map(ph).join('')}</div>`;
const required = (kind) => `<b>Immer dabei</b><div class="m" style="margin:2px 0">${lock} ${kind === 'welcome' ? 'Abmeldelink' : kind === 'tag' ? 'Bestätigen-Knopf, Austragen-Link' : 'Bestätigen-Knopf'}, Impressum und Datenschutz im Fuß. Lassen sich verschieben und beschriften, nicht löschen (Schloss am Baustein).</div>`;
const signupPanel = (kind, scope, extra = '') => `<div class="panel"><h3>Diese Mail</h3><div class="small">
  ${kind === 'welcome' ? `<div class="row" style="gap:10px;flex-wrap:nowrap;margin-bottom:10px"><span class="switch"></span><span><b>Willkommens-Mail verschicken</b><br><span class="m">Aus: Nach der Bestätigung geht keine Mail raus.</span></span></div>` : ''}
  <b>Gilt für</b><div class="m" style="margin-bottom:10px">${scope} <u>ändern</u></div>
  <div style="border-top:1px solid var(--line);padding-top:10px;margin-bottom:10px">${placeholders(kind)}</div>
  <div style="border-top:1px solid var(--line);padding-top:10px;margin-bottom:10px">${required(kind)}</div>
  <div style="border-top:1px solid var(--line);padding-top:10px"><b>Absender</b><div class="m">Beispielpraxis &lt;news@beispielpraxis.example.test&gt;</div>
  <b style="display:block;margin-top:8px">Spam-Einschätzung</b><div class="okc" style="margin:2px 0 8px">${I.check} Keine Auffälligkeiten</div>
  <b>Textfassung</b><div class="m">Wird automatisch erzeugt. <u>Ansehen</u></div>${extra}
  <div style="margin-top:12px"><span class="btn" style="width:100%">Zurück auf Standard</span></div></div></div></div>`;
const signupToolbar = (mode) => toolbar(mode).replace(`<span class="btn">${I.max}&nbsp; Vollbild</span>`, `<span class="btn">${I.max}&nbsp; Vollbild</span>`);
const signupEditor = (phone, { kind = 'confirm', mode = 'Gestalten', title, scope, saved, step = 1, banner = '', missing = false } = {}) => {
  const mailMode = mode === 'Gestalten' ? 'build' : mode === 'Text ändern' ? 'text' : 'plain';
  const head = signupHead(title, scope, saved, step);
  if (phone) {
    return `${head}${banner}<div class="seg" style="margin:12px 0;display:flex"><span class="${mode === 'Gestalten' ? 'on' : ''}">Gestalten</span><span class="${mode === 'Text ändern' ? 'on' : ''}">Text</span><span>HTML</span><span>Vorschau</span></div>
      <div class="canvas" style="padding:10px;margin-bottom:12px">${signupMail({ kind, mode: mailMode, missing })}</div>${signupPanel(kind, scope)}`;
  }
  const left = mode === 'Gestalten'
    ? `<div class="panel"><h3>Bausteine</h3>${['Überschrift', 'Text', 'Bild', 'Knopf', 'Hinweis-Kasten', 'Trennlinie'].map((b) => `<div class="brick">${I.grip}${b}</div>`).join('')}
      <h3 style="margin-top:14px">Bestätigen-Knopf</h3><div class="lbl" style="margin-top:0">Beschriftung</div><div class="inp" style="min-height:34px;padding:6px 10px">Anmeldung bestätigen</div>
      <div class="lbl">Link</div><div class="m small">${lock} setzt das Programm für jede Person selbst</div></div>`
    : '';
  return `${head}${banner}${signupToolbar(mode)}
    <div style="display:grid;grid-template-columns:${left ? '230px 1fr 270px' : '1fr 270px'};gap:14px;align-items:start">${left}
    <div class="canvas" style="position:relative">${signupMail({ kind, mode: mailMode, missing })}</div>${signupPanel(kind, scope)}</div>`;
};
const SROWS = (phone) => [
  ['Bestätigungs-Mail', '„Fast geschafft!“', 'angepasst · Clara Chef, 18.12.2026', 'Bearbeiten'],
  ['Willkommens-Mail', '„Willkommen bei Patienteninfo“', 'Änderung von heute 17:20 noch nicht übernommen', 'Bearbeiten'],
];
const srows = (rows) => `<div class="tab">${rows.map(([a, b, c, d]) => `<div class="srow"><b>${a}</b><span>${b}</span><span class="m small">${c}</span><span>${btn(d)}</span></div>`).join('')}</div>`;
const signupList = (phone) => signupCss + withSignup(shell('Anmelde-Mails', pageHead('Anmelde-Mails', 'Die Mails, die Leser beim Anmelden und Vormerken bekommen. Jede lässt sich anpassen und mit einer Test-Mail prüfen.', '') +
  `<div class="sec">Newsletter · gilt für alle Newsletter von Beispielpraxis</div>${srows(SROWS(phone))}
  <div class="sec">Newsletter „Konzerte“ · eigene Fassung</div>${srows([['Bestätigungs-Mail', '„Bitte bestätigen: Konzerte“', 'eigene Fassung · Clara Chef, 19.12.2026', 'Bearbeiten'], ['Willkommens-Mail', 'wird nicht verschickt', '<span class="warnc">aus</span> · Clara Chef, 19.12.2026', 'Bearbeiten']])}
  <div class="sec">Vormerkungen (je Tag)</div>${srows([['Standard für alle Tags', '„Bitte bestätigen: (Name des Tags)“', 'Vorgabe des Programms', 'Bearbeiten'], ['Tag „Shop-Eröffnung“', '„Bitte bestätigen: Shop-Eröffnung“', 'angepasst · Mia Muster, 17.12.2026', 'Bearbeiten'], ['Tag „Kursangebote“', 'wie „Standard für alle Tags“', '', 'Eigene Fassung']])}
  <p class="m small" style="margin-top:10px">Ob überhaupt eine Bestätigungs-Mail rausgeht, stellen Sie wie bisher je Formular ein (Einstellungen, Formulare).</p>`, phone), true);
const signupConfirm = (phone) => signupCss + withSignup(shell('Anmelde-Mails', signupEditor(phone, { title: 'Bestätigungs-Mail', scope: 'alle Newsletter', saved: 'Änderung gespeichert um 17:12, noch nicht übernommen' }), phone), true);
const signupWelcome = (phone) => signupCss + withSignup(shell('Anmelde-Mails', signupEditor(phone, {
  kind: 'welcome', mode: 'Text ändern', title: 'Willkommens-Mail', scope: 'alle Newsletter', saved: 'Gespeichert um 17:20', step: 2,
  banner: `<div class="hint small" style="border-left-color:#15803d;margin:10px 0 0"><span class="okc">${I.check}</span> <b>Test-Mail an clara.chef@example.test geschickt.</b> Die Links darin melden niemanden an oder ab. Passt alles, machen Sie die Mail mit „Übernehmen“ für alle Leser gültig.</div>`,
}), phone), true);
const signupHtmlMissing = (phone) => signupCss + withSignup(shell('Anmelde-Mails', `${signupHead('Bestätigungs-Mail', 'alle Newsletter', '<span style="color:var(--bad)">Nicht übernehmbar</span>').replace('<span class="btn p">Test-Mail an mich</span>', '<span class="btn m" style="border-style:dashed">Test-Mail an mich</span>')}
  <div class="errl small" style="margin:10px 0 0"><b>Der Bestätigungslink fehlt.</b> Ohne ihn kann sich niemand anmelden. Fügen Sie <code>{{confirm_link}}</code> in einen Link ein, zum Beispiel <code>&lt;a href="{{confirm_link}}"&gt;Anmeldung bestätigen&lt;/a&gt;</code>. Bis dahin gilt weiter die bisherige Fassung; Test-Mail und Übernehmen sind gesperrt.</div>
  ${toolbar('HTML')}
  <div style="display:grid;grid-template-columns:1fr 1fr;gap:14px;align-items:start"><div class="code"><span class="t">&lt;h1&gt;</span>Fast geschafft!<span class="t">&lt;/h1&gt;</span>
<span class="t">&lt;p&gt;</span>Bitte bestätigen Sie mit einem Klick,
dass Sie <span class="a">{{newsletter}}</span> von <span class="a">{{customer}}</span>
erhalten möchten.<span class="t">&lt;/p&gt;</span>
<span class="t">&lt;p</span> <span class="a">style</span>=<span class="a">"font-size:13px"</span><span class="t">&gt;</span>Der Link ist
<span class="a">{{valid_days}}</span> gültig.<span class="t">&lt;/p&gt;</span>
<span class="n">&lt;!-- Fuß mit Impressum und Datenschutz
     setzt das Programm selbst dazu --&gt;</span></div>
  <div class="canvas">${signupMail({ kind: 'confirm', mode: 'plain', missing: true })}</div></div>`, phone), true);
const signupReset = (phone) => signupCss + withSignup(shell('Anmelde-Mails', `${signupHead('Bestätigungs-Mail', 'alle Newsletter', 'Übernommen am 18.12.2026')}<div style="height:360px"></div>`, phone), true) + `<div class="scrim"><div class="card" style="width:${phone ? '100%' : '540px'};background:var(--bg);padding:20px">
  <h2 style="margin:0 0 8px">Zurück auf den Standard?</h2>
  <p>Ab sofort bekommen alle, die sich bei Beispielpraxis anmelden, wieder die Bestätigungs-Mail in der Vorgabe des Programms. Ihre Fassung vom 18.12.2026 verschwindet nicht, sie steht unter „Frühere Fassungen“ und lässt sich zurückholen.</p>
  <p class="m small">Betrifft nur die Bestätigungs-Mail für alle Newsletter. Die eigene Fassung von „Konzerte“ bleibt.</p>
  <div class="row" style="justify-content:flex-end;margin-top:12px">${btn('Abbrechen')}${btn('Zurück auf Standard', 'p')}</div></div></div>`;
const settingsSignup = (phone) => signupCss + withSignup(shell('Einstellungen', pageHead('Einstellungen', 'Anmeldeseite und Versand. Zugangsdaten erscheinen hier nie.', '') + `<div class="card" style="padding:20px">
  <h2 style="font-size:16px;margin:0 0 2px">Anmeldeseite ändern</h2><p class="m small">Ein leeres Feld nimmt die Vorgabe.</p>
  <div class="row" style="gap:10px;flex-wrap:nowrap;margin:6px 0 14px"><span class="switch"></span><span class="small"><b>Bestätigungs-Mail</b> an: Wer sich anmeldet, ist erst nach dem Klick in der Mail angemeldet. <u>Texte der Mails bearbeiten (Anmelde-Mails)</u></span></div>
  <div class="field"><label>Überschrift</label><div class="inp">Neues aus der Beispielpraxis</div></div>
  <div class="field"><label>Einleitung <span class="m small" style="font-weight:400">· bis 1.000 Zeichen, Leerzeile beginnt einen Absatz</span></label><div class="inp" style="min-height:96px">Einmal im Monat schreiben wir Ihnen, was sich in der Praxis tut: Sprechzeiten an Feiertagen, Impftermine und neue Angebote.<br><br>Ihre Adresse nutzen wir nur dafür. Sie können sich jederzeit abmelden.</div><div class="m small" style="text-align:right;margin-top:4px">212 von 1.000</div></div>
  <div class="field"><label>Satz neben dem Häkchen <span class="m small" style="font-weight:400">· fest, Fassung vom 03.12.2026</span></label><div class="inp" style="background:var(--soft)">Ich möchte den Newsletter von Beispielpraxis per E-Mail erhalten. Die Abmeldung ist jederzeit über den Link in jeder E-Mail möglich.</div><div class="m small" style="margin-top:4px">Dieser Satz ist Ihr Nachweis der Einwilligung und wird mit jeder Anmeldung gespeichert. Eigene Sätze und weitere Felder kommen mit dem Formular-Gestalter.</div></div>
  </div>`, phone), false);
const tagDialog = (phone) => signupCss + withSignup(shell('Tags', pageHead('Tags', 'Merkmale an Adressen, zum Beispiel wer sich für den Kartenverkauf vorgemerkt hat.', '') + '<div style="height:380px"></div>', phone), false) + `<div class="scrim"><div class="dlg" style="width:${phone ? 'auto' : '540px'}"><h2>Tag „Shop-Eröffnung“</h2>
  <div class="field"><label>Name</label><div class="inp">Shop-Eröffnung</div></div>
  <div class="field"><label>Für die Website</label><div class="inp dns">shop-eroeffnung</div><div class="m small" style="margin-top:4px">Damit trägt Ihre Website Personen ein. Bleibt beim Umbenennen gleich.</div></div>
  <div class="row" style="gap:10px;flex-wrap:nowrap;margin:0 0 12px"><span class="switch"></span><span class="small"><b>Bestätigungs-Mail</b> an: Eingetragen ist erst, wer in der Mail klickt.</span></div>
  <div class="card" style="padding:12px 14px;margin:0;border-color:#2f80ed"><b class="small">Betreff und Text der Bestätigungs-Mail</b><div class="small" style="margin:2px 0 8px">„Bitte bestätigen: Shop-Eröffnung“ · angepasst am 17.12.2026</div>${btn('Mail bearbeiten')}<div class="m small" style="margin-top:6px">Öffnet diese Mail unter „Anmelde-Mails“ mit Vorschau und Test-Mail. Die beiden Felder für Betreff und Text entfallen hier.</div></div>
  <div class="actions" style="margin-top:14px">${btn('Abbrechen')}${btn('Speichern', 'p')}</div></div></div>`;

const wide = { desktop: [1280, 800] };
const views = [
  ['6-1-gestalten', 'Bild 6.1 · Entwurf: Gestalten im Baukasten', (p) => shell('Entwürfe', studioBuild(p), p), wide],
  ['6-2-text-aendern', 'Bild 6.2 · Entwurf: Text direkt in der Mail ändern (auch fremdes HTML)', (p) => shell('Entwürfe', studioText(p), p), wide],
  ['6-3-vollbild', 'Bild 6.3 · Entwurf: Vollbild zum Gestalten (Handy: Reiter „Vorschau“)', (p) => (p ? shell('Entwürfe', studioFull(p), p) : extraCss + studioFull(p)), wide],
  ['6-4-html', 'Bild 6.4 · Entwurf: HTML für Fachleute', (p) => shell('Entwürfe', studioHtml(p), p), { ...wide, phone: false }],
  ['6-5-umwandeln', 'Bild 6.5 · Entwurf: fremde Mail in Bausteine umwandeln', (p) => shell('Entwürfe', studioConvert(p), p), wide],
  ['8-1-filter', 'Bild 8.1 · Empfänger: Filter als Chips, Tag-Regel als Satz', (p) => shell('Empfänger', filters1(p), p)],
  ['8-7-filterart', 'Bild 8.7 · „Filter“: erst die Art wählen', (p) => shell('Empfänger', filterKinds(p), p)],
  ['8-2-tags', 'Bild 8.2 · Filter „Tags“: drei Fächer statt und/oder-Auswahl', (p) => shell('Empfänger', filters2(p), p)],
  ['8-4-ansichten', 'Bild 8.4 · Gespeicherte Ansichten', (p) => shell('Empfänger', viewsMenu(p), p)],
  ['8-5-entwurf', 'Bild 8.5 · Dieselbe Tag-Regel am Entwurf, im Versand-Bereich', (p) => draftAudience(p), wide],
  ['8-6-zeilen', 'Bild 8.6 · Verworfen: Zeilen mit Auswahlfeldern für UND/ODER', (p) => shell('Empfänger', rowBuilder(p), p)],
  ['11-1-protokoll', 'Bild 11.1 · Protokoll mit Filtern nach Person, Bereich und Zeit', (p) => audit(p)],
  ['11-2-verlauf', 'Bild 11.2 · Protokoll, gefiltert auf einen Entwurf', (p) => auditObject(p)],
  ['7-1-zahl', 'Bild 7.1 · Entwurf: Empfänger im Versand-Bereich aufgeklappt', (p) => audienceBox(p), wide],
  ['7-2-liste', 'Bild 7.2 · Empfänger mit dem Filter „bekommt Entwurf“', (p) => audienceList(p)],
  ['5-1-kacheln', 'Bild 5.1 · Entwürfe als Kacheln mit Mini-Vorschau', (p) => draftTiles(p)],
  ['5-2-liste', 'Bild 5.2 · Entwürfe als Liste', (p) => draftList(p)],
  ['9-1-uebersicht', 'Bild 9.1 · Übersicht mit Diagrammen', (p) => overview(p), wide],
  ['9-2-detail', 'Bild 9.2 · Ein Diagramm groß, mit genauen Zahlen', (p) => chartDetail(p)],
  ['10-2-katalog', 'Bild 10.2 · Kachel hinzufügen', (p) => catalog(p), wide],
  ['10-1-anpassen', 'Bild 10.1 · Übersicht anpassen: Kacheln verschieben, Größe, entfernen', (p) => overview(p, true), wide],
  ['12-1-domains', 'Bild 12.1 · Neuer Menüpunkt „Domains & Website“', (p) => domains(p)],
  ['12-3-hinzufuegen', 'Bild 12.3 · Domain hinzufügen', (p) => domainAdd(p)],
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
  ['m-1-medien', 'Bild M.1 · Neuer Menüpunkt „Medien“', (p) => mediaPage(p)],
  ['m-2-detail', 'Bild M.2 · Ein Medium: Link, Beschreibung, Abrufe, Verwendung', (p) => mediaDetail(p)],
  ['m-3-hochladen', 'Bild M.3 · Hochladen mit Verkleinerung und Fehler', (p) => mediaUpload(p)],
  ['m-4-baustein', 'Bild M.4 · Bild-Baustein im Entwurf: über Link oder eingebettet', (p) => withMedia(shell('Entwürfe', imageBlock(p), p), false), wide],
  ['m-5-leer', 'Bild M.5 · Zustand: noch keine Medien', (p) => mediaEmpty(p)],
  ['m-6-loeschen', 'Bild M.6 · Zustand: Löschen eines verwendeten Mediums', (p) => mediaDelete(p)],
  ['m-7-ersetzen', 'Bild M.7 · Ersetzen eines Bildes, das in einer verschickten Mail steckt', (p) => mediaReplace(p)],
  ['a-1-uebersicht', 'Bild A.1 · Neuer Menüpunkt „Anmelde-Mails“: je Kunde, je Newsletter, je Tag', (p) => signupList(p)],
  ['a-2-bestaetigung', 'Bild A.2 · Bestätigungs-Mail im Baukasten, Pflichtteile fest', (p) => signupConfirm(p), wide],
  ['a-3-willkommen', 'Bild A.3 · Willkommens-Mail: Text ändern, abschalten, nach der Test-Mail übernehmen', (p) => signupWelcome(p), wide],
  ['a-4-html-ohne-link', 'Bild A.4 · Zustand: HTML ohne Bestätigungslink', (p) => signupHtmlMissing(p), { ...wide, phone: false }],
  ['a-5-standard', 'Bild A.5 · Zurück auf Standard', (p) => signupReset(p)],
  ['a-6-einstellungen', 'Bild A.6 · Anmeldeseite bis zum Gestalter: längere Einleitung, Einwilligungssatz sichtbar', (p) => settingsSignup(p)],
  ['a-7-tag', 'Bild A.7 · Tag-Fenster: Mail-Text zieht nach „Anmelde-Mails“ um', (p) => tagDialog(p)],
].filter(([file]) => file.startsWith(only));

await render(target, views);
