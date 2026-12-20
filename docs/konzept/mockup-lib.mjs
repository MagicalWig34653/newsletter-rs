// Shared frame for concept mockups (no product code): colours, icons and navigation like the real admin UI.
// Needs Playwright in scripts/node_modules (run scripts/konzept-pdf.sh once).
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync, writeFileSync } from 'node:fs';

// Colours as in frontend/src/verwaltung/verwaltung.css
export const css = `
:root{--bg:oklch(1 0 0);--fg:oklch(.141 .005 285.823);--pri:oklch(.21 .006 285.885);--prifg:#fafafa;--mut:oklch(.5 .016 285.938);--line:oklch(.92 .004 286.32);--soft:oklch(.967 .001 286);--side:oklch(.985 0 0);--card:#fff;--bad:#b42318}
.dark{--bg:oklch(.141 .005 285.823);--fg:oklch(.985 0 0);--pri:oklch(.92 .004 286.32);--prifg:#18181b;--mut:oklch(.75 .015 286.067);--line:oklch(1 0 0/12%);--soft:oklch(.274 .006 286);--side:oklch(.21 .006 285.885);--card:oklch(.18 .005 286);--bad:#ff8a80}
*{box-sizing:border-box}body{margin:0;background:var(--bg);color:var(--fg);font:15px/1.45 -apple-system,"Helvetica Neue",Arial,sans-serif}
.app{display:flex;min-height:100vh}aside{width:220px;background:var(--side);border-right:1px solid var(--line);padding:18px 12px;flex:none}
aside{display:flex;flex-direction:column}.logo{display:flex;align-items:center;gap:10px;margin:0 8px 14px}.tile{width:36px;height:36px;border-radius:8px;background:#0054a3;color:#fff;font-weight:700;display:flex;align-items:center;justify-content:center;flex:none}.tile.k{width:24px;height:24px;border-radius:6px;font-size:12px}
aside small{display:block;color:var(--mut);margin:14px 8px 4px}aside .item{display:flex;align-items:center;gap:10px;padding:8px 10px;border-radius:8px}aside .active{background:var(--soft);font-weight:600}aside svg{width:18px;height:18px;fill:none;stroke:var(--mut);stroke-width:1.8;stroke-linecap:round;stroke-linejoin:round;flex:none}.bottom{margin-top:auto;border-top:1px solid var(--line);padding-top:10px}.bottom .item svg{width:16px;height:16px}.top{display:flex;justify-content:space-between;align-items:center;gap:8px}.top .path{display:flex;align-items:center;gap:6px}.top svg{width:18px;height:18px;fill:none;stroke:var(--mut);stroke-width:1.8}
main{flex:1;min-width:0}.top{border-bottom:1px solid var(--line);padding:16px 28px;color:var(--mut)}.content{padding:24px 28px}
h1{margin:0 0 4px;font-size:30px;letter-spacing:-.01em}h2{font-size:18px;margin:0 0 10px}p{margin:0 0 12px}.m{color:var(--mut)}.small{font-size:13px}
.head{display:flex;justify-content:space-between;gap:16px;align-items:flex-end;margin-bottom:20px}
.btn{display:inline-flex;align-items:center;justify-content:center;min-height:40px;padding:0 16px;border:1px solid var(--line);border-radius:10px;font-weight:600;background:var(--card);white-space:nowrap}
.btn svg.bs{width:16px;height:16px;margin-right:8px;fill:none;stroke:currentColor;stroke-width:2;stroke-linecap:round}.search{position:relative}.search svg{position:absolute;left:12px;bottom:12px;width:16px;height:16px;fill:none;stroke:var(--mut);stroke-width:2}.search .inp{padding-left:36px}.btn.p{background:var(--pri);color:var(--prifg);border-color:var(--pri)}.btn.r{color:var(--bad)}
.row{display:flex;gap:12px;align-items:center;flex-wrap:wrap}.field{display:block;margin-bottom:14px}.field>label{display:block;font-weight:600;margin-bottom:5px}
.inp{border:1px solid var(--line);border-radius:10px;padding:9px 12px;min-height:40px;background:var(--card)}
.sel:after{content:"▾";float:right;margin-left:14px}
.tab{border:1px solid var(--line);border-radius:12px;overflow:hidden}.tr{display:grid;grid-template-columns:var(--sp);gap:12px;align-items:center;padding:12px 16px;border-top:1px solid var(--line)}
.tr:first-child{border-top:0}.th{background:var(--side);color:var(--mut);font-weight:600;font-size:13px}
.chip{display:inline-block;border:1px solid var(--line);border-radius:99px;padding:2px 10px;font-size:12px;font-weight:600;white-space:nowrap}
.chip.ok{color:#15803d;border-color:#15803d66}.dark .chip.ok{color:#6ee7a0}.chip.tag{background:var(--soft);border-color:transparent}
.card{border:1px solid var(--line);border-radius:12px;background:var(--card);padding:18px;margin-bottom:14px}
.empty{text-align:center;padding:44px 20px}.skeleton{background:var(--soft);border-radius:8px;height:14px}
.alert{border:1px solid var(--bad);border-radius:12px;padding:16px}
.scrim{position:fixed;inset:0;background:#0009;display:flex;align-items:flex-start;justify-content:center;padding:28px 16px}
.dlg{background:var(--bg);border:1px solid var(--line);border-radius:14px;padding:22px;width:520px;max-width:100%}
.head .row{flex:none}.actions{display:flex;flex-wrap:wrap;align-items:flex-end;justify-content:flex-end;gap:10px;margin-top:6px}
.center{max-width:460px;margin:60px auto;padding:0 16px}a{color:inherit;text-decoration:underline}
.phone aside{display:none}.phone .desktop-only{display:none}.phone .top{padding:14px 18px}.phone .content{padding:18px}.phone .head{display:block}.phone .head .row{margin-top:10px}
.phone .btn{min-height:44px}.phone .tab{border:0}.phone .tab .th{display:none}
.phone .tr{display:flex;flex-direction:column;align-items:flex-start;gap:6px;border:1px solid var(--line);border-radius:12px;margin-bottom:10px}
.phone .filter{display:block}.phone .center{margin:28px auto}`;

const ico = {
  'Übersicht': '<path d="M3 10.5 12 3l9 7.5V20a1 1 0 0 1-1 1h-5v-6H9v6H4a1 1 0 0 1-1-1z"/>',
  'Empfänger': '<path d="M4 4a2 2 0 0 1 2-2h13v18H6a2 2 0 0 0-2 2z"/><circle cx="12" cy="9" r="2"/><path d="M8.5 15a3.5 3.5 0 0 1 7 0"/>',
  'Tags': '<path d="M3 12V4h8l10 10-8 8z"/><circle cx="7.5" cy="8.5" r="1"/>',
  'Formulare': '<path d="M14 3H6a2 2 0 0 0-2 2v14a2 2 0 0 0 2 2h12a2 2 0 0 0 2-2V9z"/><path d="M14 3v6h6M9 13l-2 2 2 2M15 13l2 2-2 2"/>',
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
  'Search': '<circle cx="11" cy="11" r="7"/><path d="m20 20-4-4"/>',
  'Account': '<circle cx="12" cy="8" r="4"/><path d="M4 21a8 8 0 0 1 16 0"/>',
  'SignOut': '<path d="M9 21H5a2 2 0 0 1-2-2V5a2 2 0 0 1 2-2h4M16 17l5-5-5-5M21 12H9"/>',
  'Appearance': '<circle cx="12" cy="12" r="9"/><circle cx="8" cy="10" r="1"/><circle cx="12" cy="7.5" r="1"/><circle cx="16" cy="10" r="1"/>',
};
export const icon = (n) => `<svg viewBox="0 0 24 24" aria-hidden="true">${ico[n]}</svg>`;
export const buttonIcon = (n) => `<svg class="bs" viewBox="0 0 24 24" aria-hidden="true">${ico[n]}</svg>`;
export const navItem = (n, active) => `<span class="item ${n === active ? 'active' : ''}">${icon(n)}${n}</span>`;
// Sidebar as in Shell.svelte/navigation.ts; „Tags“ sits in the Newsletter group right below „Empfänger“.
export const nav = (active, customer) => `<aside><div class="logo"><span class="tile">B</span><span style="line-height:1.2;display:block"><b style="margin:0;display:block">Beispielpraxis</b><span class="m small" style="display:block;padding:0">Newsletter</span></span></div>${customer ? `<small>Kunde</small><div class="inp sel">${customer}</div>` : ''}<small>Newsletter</small>${
  ['Übersicht', 'Empfänger', 'Tags', 'Formulare', 'Entwürfe', 'Versände', 'Import'].map((n) => navItem(n, active)).join('')
}<small>Verwaltung</small>${['Personen & Rechte', 'Mailserver', 'Kunden', 'Server', 'Einstellungen'].map((n) => navItem(n, active)).join('')
}<div class="bottom"><span class="item">${icon('Account')}Clara Chef</span><span class="item">${icon('SignOut')}Abmelden</span></div></aside>`;
export const app = (active, content, phone, customer) => `<div class="app">${nav(active, customer)}<main><div class="top"><span class="path">${phone ? '☰ &nbsp;' : ''}<span class="tile k">B</span>${phone ? '' : 'Newsletter › '}${active}</span>${icon('Appearance')}</div><div class="content">${content}</div></main></div>`;
export const pageHead = (h, t, buttons = '') => `<div class="head"><div><h1>${h}</h1><div class="m">${t}</div></div><div class="row">${buttons}</div></div>`;
export const chip = (text, style = '') => `<span class="chip" ${style}>${text}</span>`;
export const btn = (text, cls = '') => `<span class="btn ${cls}">${text}</span>`;
export const buttons = (...b) => `<div class="row" style="gap:8px">${b.join('')}</div>`;
export const check = (label, on = true) => `<p style="margin:0 0 6px"><span style="display:inline-block;width:16px;height:16px;border:1px solid var(--line);border-radius:4px;vertical-align:-3px;margin-right:8px;${on ? 'background:#0054a3;border-color:#0054a3;color:#fff;font:700 12px/15px Arial;text-align:center' : ''}">${on ? '✓' : ''}</span>${label}</p>`;
export const dialog = (behind, html) => `${behind}<div class="scrim"><div class="dlg">${html}</div></div>`;
export const footer = (...b) => `<div class="actions">${b.join('')}</div>`;
export const success = (text) => `<div class="card" style="border-color:#15803d66">✓ ${text}</div>`;
export const table = (sp, th, rows) => `<div class="tab" style="--sp:${sp}"><div class="tr th">${th.map((x) => `<div>${x}</div>`).join('')}</div>${rows.map((z) => `<div class="tr">${z.map((x) => `<div>${x}</div>`).join('')}</div>`).join('')}</div>`;
// Public page of a customer; pass '' for a page that no longer belongs to any customer.
export const publicPage = (h, customer = 'Beispielpraxis') => `<div class="center">${customer ? `<p class=\"m\">${customer}</p>` : ''}<div class="card">${h}</div></div>`;

// One sheet per view and device, light and dark, written to `target`. Views: [file, title, html(isPhone)].
export async function render(target, views) {
  mkdirSync(target, { recursive: true });
  const browser = await chromium.launch();
  const tooWide = [];
  // Optional fourth entry per view: { desktop: [width, height], phone: false } for wide editors or desktop-only views.
  for (const [file, title, html, opts = {}] of views) {
    const devices = [['desktop', ...(opts.desktop ?? [1000, 620])], ['phone', 390, 780]].filter(([d]) => d === 'desktop' || opts.phone !== false);
    for (const [device, width, height] of devices) {
      const phone = device === 'phone';
      const shots = [];
      for (const [label, scheme] of [['hell', ''], ['dunkel', 'dark']]) {
        const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2 });
        await page.setContent(`<meta charset="utf-8"><style>${css}</style><body class="${phone ? 'phone' : 'desktop'} ${scheme}">${html(phone)}</body>`);
        if (await page.evaluate(() => document.documentElement.scrollWidth > innerWidth)) tooWide.push(`${file} ${device} ${label}`);
        // Dialogs are fixed in the window; everything else may be longer than the window.
        const fixed = await page.$('.scrim');
        const shot = await page.screenshot({ fullPage: !fixed });
        // Single shots too: a desktop sheet with both schemes stacked is too small to read on A4.
        writeFileSync(`${target}${file}-${device}-${label}.png`, shot);
        shots.push([label, shot]);
        await page.close();
      }
      // Light and dark on one labelled sheet: desktop stacked, phone side by side.
      const sheet = await browser.newPage({ viewport: { width: phone ? 830 : width + 30, height: 100 }, deviceScaleFactor: 1.5 });
      await sheet.setContent(`<meta charset="utf-8"><body style="margin:0;padding:15px;background:#d9d9de;color:#111;font:bold 17px -apple-system,Arial">
        <div style="margin-bottom:10px">${title} · ${phone ? 'Handy' : 'Rechner'}</div>
        <div style="display:flex;gap:20px;flex-direction:${phone ? 'row' : 'column'};align-items:flex-start">${shots.map(([f, b]) => `<figure style="margin:0"><figcaption style="font-size:14px;margin-bottom:4px">${f}</figcaption><img style="display:block;width:${width}px" src="data:image/png;base64,${b.toString('base64')}"></figure>`).join('')}</div>`);
      await sheet.screenshot({ path: `${target}${file}-${device}.png`, fullPage: true });
      await sheet.close();
    }
  }
  await browser.close();
  console.log(`${views.length} views, too wide: ${tooWide.join(', ') || 'none'}`);
}
