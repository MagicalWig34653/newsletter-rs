// Mockups for docs/konzept/zustellbarkeit.md (sketches, no product code): one sheet for desktop and one for
// phone per view, each light and dark, written to docs/bilder/zustellbarkeit-konzept/. Invented sample data only.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/zustellbarkeit-skizzen.mjs
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';
import { fileURLToPath } from 'node:url';

const outDir = fileURLToPath(new URL('../bilder/zustellbarkeit-konzept/', import.meta.url));
mkdirSync(outDir, { recursive: true });

// Colours as in frontend/src/verwaltung/verwaltung.css
const css = `
:root{--bg:oklch(1 0 0);--fg:oklch(.141 .005 285.823);--pri:oklch(.21 .006 285.885);--prifg:#fafafa;--mut:oklch(.5 .016 285.938);--line:oklch(.92 .004 286.32);--soft:oklch(.967 .001 286);--side:#fafafa;--card:#fff;--bad:oklch(.53 .22 27.3);--warn:oklch(.45 .11 70);--warnbg:oklch(.97 .05 90);--ok:oklch(.45 .12 150)}
.dark{--bg:oklch(.141 .005 285.823);--fg:oklch(.985 0 0);--pri:oklch(.92 .004 286.32);--prifg:#18181b;--mut:oklch(.75 .015 286.067);--line:oklch(1 0 0/12%);--soft:oklch(.274 .006 286);--side:#18181b;--card:oklch(.141 .005 286);--bad:oklch(.72 .18 22);--warn:oklch(.85 .12 85);--warnbg:oklch(.3 .06 80);--ok:oklch(.78 .14 150)}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.45 -apple-system,"Helvetica Neue",Arial,sans-serif}
.app{display:flex;min-height:100vh}aside{width:220px;background:var(--side);border-right:1px solid var(--line);padding:18px 12px;flex:none}
.logo{display:flex;align-items:center;gap:10px;margin:0 8px 14px}.tile{width:36px;height:36px;border-radius:8px;background:#0054a3;color:#fff;font-weight:700;display:flex;align-items:center;justify-content:center;flex:none}.tile.s{width:24px;height:24px;border-radius:6px;font-size:12px}
aside small{display:block;color:var(--mut);margin:14px 8px 4px}aside .item{display:block;padding:7px 10px;border-radius:8px}aside .on{background:var(--soft);font-weight:600}
main{flex:1;min-width:0}.top{border-bottom:1px solid var(--line);padding:16px 28px;color:var(--mut);display:flex;gap:8px;align-items:center}.in{padding:22px 28px;max-width:820px}
h1{margin:0 0 4px;font-size:28px}h2{font-size:17px;margin:0 0 8px}p{margin:0 0 10px}.m{color:var(--mut)}.small{font-size:13px}
.card{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:18px;margin-bottom:14px}
.row{display:flex;gap:12px;align-items:center;flex-wrap:wrap}.between{justify-content:space-between}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 16px;border:1px solid var(--line);border-radius:10px;font-weight:600;white-space:nowrap}
.btn.primary{background:var(--pri);color:var(--prifg);border-color:var(--pri)}.btn.off{opacity:.45}
.check{display:flex;gap:12px;padding:11px 0;border-top:1px solid var(--line)}.dot{width:22px;height:22px;border-radius:99px;flex:none;display:flex;align-items:center;justify-content:center;font-size:13px;font-weight:700;border:2px solid currentColor}
.ok{color:var(--ok)}.warn{color:var(--warn)}.bad{color:var(--bad)}.check b{display:block}
.box{background:var(--warnbg);border-radius:10px;padding:12px 14px;margin-top:8px}
.badge{display:inline-block;border:1px solid currentColor;border-radius:99px;padding:1px 10px;font-size:12px;font-weight:700;white-space:nowrap}
.note{border:1px solid currentColor;border-radius:12px;padding:14px}
.sk{background:var(--soft);border-radius:8px;height:14px;margin-top:10px}
.field{border:1px solid var(--line);border-radius:10px;min-height:40px;padding:9px 12px;color:var(--mut)}
.veil{position:fixed;inset:0;background:#0009;display:flex;align-items:flex-start;justify-content:center;padding:60px 16px}
.dialog{background:var(--bg);border:1px solid var(--line);border-radius:14px;padding:22px;width:500px;max-width:100%}
.dark .dialog{background:#27272a;border-color:#71717a}.dark .veil{background:#000c}
.phone aside{display:none}.phone .top{padding:14px 18px}.phone .in{padding:16px}.phone .btn{min-height:44px}.phone .card{padding:14px}.phone .actions .btn{width:100%}`;

const shell = (active, title, body, phone) => `<div class="app"><aside><div class="logo"><span class="tile">B</span><span><b>Beispielpraxis</b><br><span class="m small">Newsletter</span></span></div>
<small>Newsletter</small>${['Übersicht', 'Empfänger', 'Tags', 'Formulare', 'Entwürfe', 'Versände', 'Zustellung', 'Import'].map((n) => `<span class="item ${n === active ? 'on' : ''}">${n}</span>`).join('')}
<small>Verwaltung</small>${['Personen & Rechte', 'Mailserver', 'Einstellungen'].map((n) => `<span class="item ${n === active ? 'on' : ''}">${n}</span>`).join('')}</aside>
<main><div class="top">${phone ? '☰' : ''}<span class="tile s">B</span>${phone ? title : `Newsletter › ${title}`}</div><div class="in">${body}</div></main></div>`;

const head = '<h1>Zustellung</h1><p class="m">Kommt unsere Post gut an, und was ist angekommen?</p>';
const mark = { ok: '✓', warn: '!', bad: '✕', none: '?' };
const check = (state, title, text, extra = '') => `<div class="check"><span class="dot ${state === 'none' ? 'm' : state}">${mark[state]}</span><div style="min-width:0"><b>${title}</b><span class="m">${text}</span>${extra}</div></div>`;
const server = (name, address, badge, inner, button = '<span class="btn">Jetzt prüfen</span>') => `<div class="card"><div class="row between"><div><h2 style="margin:0">${name}</h2><span class="m small">${address}</span></div>${badge}</div>${inner}${button ? `<div class="actions row" style="margin-top:12px">${button}</div>` : ''}</div>`;
const badge = (cls, text) => `<span class="badge ${cls}">${text}</span>`;
const arrived = `<div class="card"><h2>Was ist angekommen</h2><div class="field" style="margin-bottom:12px">Versand: „Dezember-Brief“, 17.12. ▾</div>
<p><b>196 von 200 ohne Fehlermeldung</b><br><span class="m small">4 nicht angekommen · 0 übersprungen · 0 noch offen · Rückläufer zuletzt gelesen vor 5 Minuten</span></p>
<p class="m small">Warum nicht? 2 Postfach gibt es nicht · 1 Postfach ist voll · 1 als unerwünscht abgelehnt</p></div>`;

const problem = server('Praxis-Postfach', 'newsletter@example.test · geprüft heute, 09:12', badge('warn', '1 Punkt offen'), [
  check('ok', 'Der Postausgang darf für example.test senden', 'Freigabe in der Domain ist eingetragen und in der Prüf-Mail bestätigt (SPF).'),
  check('ok', 'Die Mails sind unterschrieben', 'Die digitale Unterschrift der Prüf-Mail ist gültig und passt zum Absender (DKIM).'),
  check('warn', 'Keine Regel gegen gefälschte Absender', 'Große Postfach-Anbieter verlangen diese Regel bei vielen Empfängern (DMARC).',
    '<div class="box"><b>Was tun?</b>Die Person, die Ihre Domain verwaltet, legt einen Eintrag an. Die Anleitung enthält alles Nötige.<div style="margin-top:8px"><span class="btn">Anleitung kopieren</span></div></div>'),
  check('ok', 'Der Postausgang weist sich richtig aus', 'Zu seiner Adresse gehört ein Name, der zurück zur selben Adresse führt (Rückwärtsauflösung).'),
  check('ok', 'Steht auf keiner Sperrliste', 'Abgefragt: SpamCop.'),
  check('ok', 'Antworten an die Domain kommen an', 'Ein Postfach-Server ist eingetragen.'),
].join(''));

const allGood = [
  server('Praxis-Postfach', 'newsletter@example.test · geprüft gerade eben', badge('ok', 'Alles in Ordnung'),
    '<p class="ok" style="margin:12px 0 0">Geprüft: Versand erlaubt, Unterschrift gültig, Regel gegen Fälschungen vorhanden, Postausgang weist sich aus, auf keiner Sperrliste (abgefragt: SpamCop), Antworten möglich.</p>', '<span class="btn">Jetzt prüfen</span><span class="m">Einzelheiten anzeigen ▸</span>'),
  server('Zweites Postfach', 'aktuell@example.test · geprüft heute, 06:00', badge('ok', 'Alles in Ordnung'), '<p class="m small" style="margin:10px 0 0">Alle sechs Punkte geprüft. Sperrliste abgefragt: SpamCop.</p>', '<span class="btn">Jetzt prüfen</span><span class="m">Einzelheiten anzeigen ▸</span>'),
].join('');

const confirmDialog = `<div class="veil"><div class="dialog"><h2>Prüf-Mail senden?</h2><p>Eine kurze Mail ohne Inhalte Ihres Newsletters geht an <b>newsletter@example.test</b>, also an Ihr eigenes Absender-Postfach. Daran lassen sich Unterschrift, Versand-Adresse und Sperrlisten prüfen.</p><p class="m small">Die Mail bleibt im Postfach liegen und kann gelöscht werden.</p><div class="row" style="justify-content:flex-end"><span class="btn">Abbrechen</span><span class="btn primary">Prüf-Mail senden</span></div></div></div>`;

const states = [
  '<p class="m small">Noch nie geprüft</p>', server('Praxis-Postfach', 'newsletter@example.test', badge('m', 'Noch nicht geprüft'), '<p class="m" style="margin:12px 0 0">Die Prüfung zeigt, ob Postfach-Anbieter Ihrer Absender-Adresse vertrauen können.</p>'),
  '<p class="m small">Prüfung läuft</p>', server('Praxis-Postfach', 'newsletter@example.test · Prüf-Mail unterwegs …', badge('m', 'Wird geprüft'), '<div class="sk" style="width:80%"></div><div class="sk" style="width:55%"></div>', '<span class="btn off">Jetzt prüfen</span>'),
  '<p class="m small">Prüf-Mail nicht lesbar (Abruf aus)</p>', server('Praxis-Postfach', 'newsletter@example.test · geprüft gerade eben', badge('warn', 'Teilweise geprüft'), check('none', 'Unterschrift, Rückwärtsauflösung und Sperrlisten nicht geprüft', 'Dafür muss unter „Mailserver“ der Abruf von Rückläufern eingeschaltet sein.', '<div><u>Zum Mailserver</u></div>')),
  '<p class="m small">Auf einer Sperrliste</p>', server('Praxis-Postfach', 'newsletter@example.test · geprüft heute, 06:00', badge('warn', '1 Punkt offen'), check('warn', 'Steht auf der Sperrliste von SpamCop', 'Manche Postfächer nehmen dann keine Mails an. Bitte beim Mail-Anbieter melden.', '<div style="margin-top:8px"><span class="btn">Anleitung kopieren</span></div>')),
  '<p class="m small">Sperrliste antwortet nicht verwertbar (Variante 4b)</p>', server('Praxis-Postfach', 'newsletter@example.test · geprüft heute, 06:00', badge('warn', 'Teilweise geprüft'), check('none', 'Spamhaus nicht geprüft', 'Der Namensdienst des Servers wird von Spamhaus nicht angenommen. Bitte die technische Betreuung informieren.')),
  '<p class="m small">Prüf-Mail kommt nicht an</p>', server('Praxis-Postfach', 'newsletter@example.test · geprüft gerade eben', badge('warn', 'Teilweise geprüft'), check('none', 'Prüf-Mail nicht im abgerufenen Postfach angekommen', 'Ruft das Programm ein anderes Postfach ab als das der Absenderadresse? Bitte beim Mailserver nachsehen.', '<div><u>Zum Mailserver</u></div>')),
  '<p class="m small">Domain nicht erreichbar</p>', '<div class="note bad"><b>Praxis-Postfach: Die Prüfung hat nicht geklappt.</b><p class="m">Die Angaben zu example.test waren nicht abrufbar. Das Ergebnis von gestern, 06:00, bleibt stehen.</p><span class="btn">Erneut versuchen</span></div>',
  '<p class="m small" style="margin-top:14px">Ohne Recht „Mailserver verwalten“</p>', server('Praxis-Postfach', 'newsletter@example.test · geprüft heute, 06:00', badge('ok', 'Alles in Ordnung'), '<p class="m small" style="margin:10px 0 0">Alle sechs Punkte geprüft. Sperrliste abgefragt: SpamCop.<br>Neu prüfen darf, wer Mailserver verwaltet.</p>', ''),
  '<p class="m small">Noch kein Mailserver</p>', '<div class="card"><p><b>Noch kein Mailserver eingerichtet.</b></p><p class="m">Ohne Absender-Adresse gibt es nichts zu prüfen.</p><span class="btn primary">Mailserver anlegen</span></div>',
].join('');

const finding = (state, title, text) => check(state, title, text);
const release = (inner, button = '<span class="btn">✈ Test-Mail an mich</span>') => `<h1 style="font-size:22px">Praxis am 2. Januar geschlossen</h1><p class="m">Entwurf</p><div class="card"><h2>Test und Freigabe</h2><p class="m">Absender: Beispielpraxis &lt;newsletter@example.test&gt;</p>${inner}<div class="actions row" style="margin-top:12px">${button}</div><p style="margin:14px 0 4px"><b>Code aus der Test-Mail</b></p><div class="field">6 Ziffern</div><div class="actions row" style="margin-top:12px"><span class="btn primary off">Freigeben</span></div></div>`;
const hintRows = [
  finding('bad', 'Ein Link zeigt woanders hin, als er sagt', 'Im Text steht „www.example.test“, der Link führt zu „shop.example.test“. Postfach-Anbieter werten das als Täuschung.'),
  finding('warn', 'Betreff in Großbuchstaben', '„JETZT TERMINE SICHERN!!!“ wirkt wie Werbung.'),
  finding('warn', 'Fast nur Bilder, kaum Text', 'Mails aus Bildern landen öfter im Spam-Ordner.'),
].join('');
const hints = release(`<div class="row between"><h2 style="margin:0">Spam-Einschätzung</h2>${badge('bad', 'Bitte ansehen · 3 Hinweise')}</div><div style="margin-top:8px">${hintRows}</div><p class="m small">Freigeben geht trotzdem. Die Einschätzung ist keine Garantie, dass eine Mail ankommt.</p>`);
const clean = release(`<div class="row between"><h2 style="margin:0">Spam-Einschätzung</h2>${badge('ok', 'Unauffällig')}</div><p class="m small" style="margin:8px 0 0">Betreff, Links und Bilder geprüft. Keine Garantie, dass eine Mail ankommt.</p>`);
const draftStates = `<p class="m small">Wird geprüft</p><div class="card"><h2>Spam-Einschätzung</h2><div class="sk" style="width:60%"></div></div>
<p class="m small">Nicht gespeichert</p><div class="card"><h2>Spam-Einschätzung</h2><p class="m" style="margin:0">Gilt für den gespeicherten Stand. Bitte zuerst speichern.</p></div>
<p class="m small">Fehlgeschlagen</p><div class="note bad"><b>Die Einschätzung hat nicht geklappt.</b><p class="m">Test-Mail und Freigabe gehen trotzdem.</p><span class="btn">Erneut versuchen</span></div>`;
const points = release(`<div class="row between"><h2 style="margin:0">Spam-Einschätzung</h2>${badge('warn', '6,2 von 15 Punkten')}</div><p class="m small">Ab 6 Punkten sortieren viele Filter aus. Punkte aus einem eigenen Prüfdienst auf unserem Server.</p>${hintRows}`);
const mailserverAside = `<h1>Mailserver</h1><p class="m">Postausgang und Absender</p>${server('Praxis-Postfach', 'newsletter@example.test · smtp.example.test', badge('warn', 'Zustellung: 1 Punkt offen'), '<p style="margin:10px 0 0"><u>Prüfung unter „Zustellung“ ansehen</u></p>', '<span class="btn">Bearbeiten</span><span class="btn">Test-Mail</span>')}`;

// [file, caption, active menu entry, page title, body]
const views = [
  ['01-zustellung-offen', 'Seite „Zustellung“: ein Punkt offen', 'Zustellung', 'Zustellung', head + problem + arrived],
  ['02-pruef-mail-rueckfrage', 'Nach „Jetzt prüfen“: Rückfrage', 'Zustellung', 'Zustellung', head + problem + confirmDialog],
  ['03-zustellung-ok', 'Nach der Prüfung: alles in Ordnung', 'Zustellung', 'Zustellung', head + allGood + arrived],
  ['04-zustellung-zustaende', 'Seite „Zustellung“: weitere Zustände', 'Zustellung', 'Zustellung', head + states],
  ['05-entwurf-hinweise', 'Entwurf: Spam-Einschätzung mit Hinweisen (Empfehlung)', 'Entwürfe', 'Entwürfe', hints],
  ['06-entwurf-unauffaellig', 'Entwurf: unauffällig', 'Entwürfe', 'Entwürfe', clean],
  ['07-entwurf-zustaende', 'Entwurf: weitere Zustände', 'Entwürfe', 'Entwürfe', draftStates],
  ['08-entwurf-variante-punkte', 'Variante zu Frage 1: zusätzlich mit Punktzahl', 'Entwürfe', 'Entwürfe', points],
  ['09-mailserver-verweis', 'Seite „Mailserver“: Erklärkasten ersetzt durch Verweis', 'Mailserver', 'Mailserver', mailserverAside],
];

const browser = await chromium.launch();
const tooWide = [];
for (const [file, caption, active, title, body] of views) {
  for (const [device, width, height] of [['rechner', 900, 640], ['handy', 390, 780]]) {
    const phone = device === 'handy';
    const shots = [];
    for (const theme of ['hell', 'dunkel']) {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2 });
      await page.setContent(`<meta charset="utf-8"><style>${css}</style><body class="${phone ? 'phone' : ''} ${theme === 'dunkel' ? 'dark' : ''}">${shell(active, title, body, phone)}</body>`);
      if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) tooWide.push(`${file} ${device} ${theme}`);
      // Dialogs are fixed to the window; everything else may be longer than the window.
      shots.push([theme, await page.screenshot({ fullPage: !(await page.$('.veil')) })]);
      await page.close();
    }
    // Light and dark on one labelled sheet: desktop stacked (stays readable in the PDF), phone side by side.
    const sheet = await browser.newPage({ viewport: { width: phone ? 830 : 930, height: 100 }, deviceScaleFactor: 1.5 });
    const shown = phone ? 390 : 900;
    await sheet.setContent(`<meta charset="utf-8"><body style="margin:0;padding:15px;background:#d9d9de;color:#111;font:bold 17px -apple-system,Arial">
      <div style="margin-bottom:10px">${caption} · ${phone ? 'Handy' : 'Rechner'} (Entwurf)</div>
      <div style="display:flex;gap:20px;flex-direction:${phone ? 'row' : 'column'};align-items:flex-start">${shots.map(([theme, png]) => `<figure style="margin:0"><figcaption style="font-size:14px;margin-bottom:4px">${theme}</figcaption><img style="display:block;width:${shown}px" src="data:image/png;base64,${png.toString('base64')}"></figure>`).join('')}</div>`);
    await sheet.screenshot({ path: `${outDir}${file}-${device}.png`, fullPage: true });
    await sheet.close();
  }
}
await browser.close();
console.log(`${views.length * 2} images, too wide: ${tooWide.join(', ') || 'none'}`);
