// Concept "grouped menu entries": regroups the menu of the running admin UI in the browser (prototype, no product
// code), clicks through both variants and writes labelled comparison pictures. Started by menu-groups-mockups.sh.
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { rmSync, writeFileSync } from 'node:fs';
import { mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../../scripts/browser-hilfen.mjs';

const { BASE, OUT, CHEF_LINK } = process.env;
assert.ok(BASE && OUT && CHEF_LINK, 'environment incomplete');

// Runs in the page. localStorage 'proto.variant': today | fixed | collapsible.
function prototype() {
  const GROUPS = [
    [null, ['Übersicht']],
    ['Adressen', ['Empfänger', 'Tags', 'Formulare', 'Import']],
    ['E-Mails', ['Entwürfe', 'Versände', 'Vorlagen', 'Medien', 'Mails an Leser']],
    ['Verwaltung', ['Personen & Rechte', 'Mailserver', 'Newsletter', 'Server', 'Protokoll', 'Einstellungen']],
  ];
  const CHEVRON = '<svg width="14" height="14" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m6 9 6 6 6-6"/></svg>';
  const closed = () => JSON.parse(localStorage.getItem('proto.closed') ?? '[]');
  let lastPath = '';
  const apply = () => {
    const variant = localStorage.getItem('proto.variant') ?? 'today';
    const nav = document.querySelector('nav[aria-label="Hauptnavigation"]');
    if (!nav || variant === 'today' || nav.querySelectorAll('a').length < 16) return;
    const collapsedStrip = document.getElementById('leiste')?.dataset.state === 'collapsed';
    const moved = !lastPath || lastPath !== location.pathname;
    if (!nav.dataset.grouped) {
      nav.dataset.grouped = variant;
      // The old dividers and headings of the strip are replaced by the group dividers.
      document.head.insertAdjacentHTML('beforeend', '<style>nav[data-grouped] > div:not([data-group]) { display: none !important }</style>');
      const links = new Map([...nav.querySelectorAll('a')].map((a) => [a.textContent.trim(), a]));
      for (const el of [...nav.children]) if (el.tagName !== 'A') el.style.display = 'none';
      for (const [title, names] of GROUPS) {
        const box = document.createElement('div');
        box.dataset.group = title ?? '';
        const list = document.createElement('div');
        list.id = `group-${title ?? 'top'}`.replace(/[^\w-]/g, '');
        if (title) {
          const head = document.createElement(variant === 'collapsible' ? 'button' : 'div');
          head.className = 'px-2.5 pt-4 pb-1.5 text-xs font-medium text-muted-foreground';
          head.textContent = title;
          if (variant === 'collapsible') {
            head.type = 'button';
            head.className += ' flex w-full items-center justify-between rounded-md hover:bg-muted min-h-10';
            head.setAttribute('aria-controls', list.id);
            head.insertAdjacentHTML('beforeend', CHEVRON);
            head.onclick = () => {
              const c = closed();
              localStorage.setItem('proto.closed', JSON.stringify(c.includes(title) ? c.filter((t) => t !== title) : [...c, title]));
              paint();
            };
          }
          box.append(head);
        }
        for (const name of names) if (links.has(name)) list.append(links.get(name));
        box.append(list);
        nav.append(box);
      }
      paint();
    }
    // Opening a page inside a closed group opens that group.
    if (moved && !collapsedStrip) {
      lastPath = location.pathname;
      const group = nav.querySelector('a[aria-current="page"]')?.closest('[data-group]')?.dataset.group;
      if (group && closed().includes(group)) localStorage.setItem('proto.closed', JSON.stringify(closed().filter((t) => t !== group)));
      paint();
    }
  };
  function paint() {
    // The strip of icons has no headings to open: it always shows every icon.
    const strip = document.getElementById('leiste')?.dataset.state === 'collapsed';
    for (const box of document.querySelectorAll('[data-group]')) {
      const head = box.querySelector('button[aria-controls]');
      if (!head) continue;
      const open = strip || !closed().includes(box.dataset.group);
      head.setAttribute('aria-expanded', String(open));
      head.querySelector('svg').style.transform = open ? '' : 'rotate(-90deg)';
      box.lastElementChild.hidden = !open;
      // A closed group that holds the open page is marked like the open page itself.
      const here = !open && !!box.querySelector('a[aria-current="page"]');
      head.classList.toggle('bg-secondary', here);
      head.classList.toggle('text-foreground', here);
      head.classList.toggle('text-muted-foreground', !here);
      head.classList.toggle('font-semibold', here);
      // In the strip a heading is only a dividing line (its name stays for screen readers).
      head.classList.toggle('sr-only', strip);
      box.classList.toggle('border-t', strip);
      box.classList.toggle('mx-1', strip);
      box.classList.toggle('my-2', strip);
    }
  }
  new MutationObserver(() => {
    apply();
    paint();
  }).observe(document, { subtree: true, childList: true, attributes: true, attributeFilter: ['aria-current', 'data-state'] });
}

const browser = await chromium.launch();
mailJa(browser);
const context = async (viewport) => {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport, deviceScaleFactor: 2 });
  await ctx.addInitScript(prototype);
  return ctx;
};
const desktop = await context({ width: 1280, height: 800 });
const p = await desktop.newPage();
await passkeyEinrichten(p, CHEF_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await p.locator('h1').filter({ hasText: 'Übersicht' }).waitFor();
const { post } = await verwaltungsApi(desktop, BASE);
for (const email of ['anna', 'ben', 'cleo', 'dora']) await post('empfaenger', { email: `${email}@example.test` });
for (const betreff of ['Frühlingsfest im April', 'Neue Kurse ab Mai', 'Sommeröffnungszeiten']) {
  await post('versaende', { betreff, text: 'Neues aus der Beispielpraxis.' });
}
const state = await desktop.storageState();
const cookies = state.cookies;

const nav = (page) => page.getByRole('navigation', { name: 'Hauptnavigation' });
const set = async (page, variant, closedGroups = []) => {
  await page.evaluate(([v, c]) => {
    localStorage.setItem('proto.variant', v);
    localStorage.setItem('proto.closed', JSON.stringify(c));
  }, [variant, closedGroups]);
  await page.reload();
  await page.locator('main h1').first().waitFor();
  if (variant !== 'today') await page.locator('nav[data-grouped]').waitFor({ state: 'attached' });
  await page.waitForLoadState('networkidle', { timeout: 2000 }).catch(() => {});
  await page.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]'));
};

// ---------------------------------------------------------------- Click-through of the collapsible variant
await p.goto(`${BASE}/verwaltung/drafts`);
await set(p, 'collapsible');
const head = (name) => nav(p).getByRole('button', { name });
const entry = (name) => nav(p).getByRole('link', { name, exact: true });
assert.equal(await head('Verwaltung').getAttribute('aria-expanded'), 'true', 'all groups open on the first visit');
await entry('Mailserver').waitFor();
await head('Verwaltung').click();
assert.equal(await entry('Mailserver').isVisible(), false, 'closed group hides its entries');
await p.reload();
await p.locator('nav[data-grouped]').waitFor({ state: 'attached' });
assert.equal(await entry('Mailserver').isVisible(), false, 'the choice survives a reload');
await head('E-Mails').focus();
await p.keyboard.press('Enter');
assert.equal(await entry('Entwürfe').isVisible(), false, 'works with the keyboard, also for the current group');
assert.match(await head('E-Mails').getAttribute('class'), /bg-secondary/, 'a closed group holding the open page is marked');
assert.equal(await nav(p).locator('a[aria-current="page"]').count(), 1, 'the open page stays in the menu, only hidden');
await p.goto(`${BASE}/verwaltung/templates`);
await p.locator('nav[data-grouped]').waitFor({ state: 'attached' });
await entry('Vorlagen').waitFor();
assert.equal(await head('E-Mails').getAttribute('aria-expanded'), 'true', 'the group of the opened page opens');
assert.equal(await entry('Mailserver').isVisible(), false, 'other groups stay as chosen');
// The strip of icons shows all 16 icons whatever is closed, and the choice is back when the sidebar opens again.
await head('Adressen').click();
await p.getByRole('button', { name: 'Seitenleiste einklappen' }).click();
await p.waitForFunction(() => document.getElementById('leiste').dataset.state === 'collapsed');
assert.equal(await nav(p).locator('a:visible').count(), 16, 'the strip shows every icon');
await p.getByRole('button', { name: 'Seitenleiste ausklappen' }).click();
await p.waitForFunction(() => document.getElementById('leiste').dataset.state === 'expanded');
assert.equal(await entry('Mailserver').isVisible(), false, 'the closed group is still closed after the strip');
console.log('click-through: ok');

// ---------------------------------------------------------------- Heights and pictures
const VARIANTS = [
  ['today', 'Heute', 'today', []],
  ['fixed', 'A: feste Gruppen', 'fixed', []],
  ['open', 'B: einklappbar, alles offen (erster Besuch)', 'collapsible', []],
  ['closed', 'B: „Adressen“ und „Verwaltung“ zugeklappt', 'collapsible', ['Adressen', 'Verwaltung']],
];
const shots = {};
for (const [device, viewport] of [['desktop', { width: 1280, height: 800 }], ['phone', { width: 390, height: 780 }]]) {
  const ctx = await context(viewport);
  await ctx.addCookies(cookies);
  const page = await ctx.newPage();
  await page.goto(`${BASE}/verwaltung/drafts`);
  for (const scheme of ['light', 'dark']) {
    for (const [id, , variant, closedGroups] of VARIANTS) {
      await setScreenshotColorScheme(page, scheme);
      await set(page, variant, closedGroups);
      await setScreenshotColorScheme(page, scheme);
      if (device === 'phone') {
        await page.getByRole('button', { name: 'Navigation öffnen' }).click();
        await page.waitForFunction(() => Math.round(document.getElementById('leiste').getBoundingClientRect().x) === 0);
      }
      const size = await nav(page).evaluate((n) => ({ content: n.scrollHeight, room: n.clientHeight }));
      if (scheme === 'light') console.log(`${device} ${id}: menu ${size.content}px in ${size.room}px`);
      shots[`${device}-${id}-${scheme}`] = await page.locator('#leiste').screenshot();
      if (device === 'desktop' && id === 'closed') shots[`window-${scheme}`] = await page.screenshot();
      if (id === 'closed') {
        // Close the group of the open page by hand (opening the page itself would have opened it again).
        await nav(page).getByRole('button', { name: 'E-Mails' }).click();
        await nav(page).getByRole('button', { name: 'Verwaltung' }).waitFor();
        await page.waitForFunction(() => document.querySelector('button[aria-controls][aria-expanded="false"].bg-secondary'));
        shots[`${device}-current-${scheme}`] = await page.locator('#leiste').screenshot();
      }
    }
  }
  if (device === 'desktop') {
    await page.setViewportSize({ width: 1280, height: 1000 }); // tall enough to show all 16 icons
    for (const scheme of ['light', 'dark']) {
      await setScreenshotColorScheme(page, scheme);
      for (const [id, variant, closedGroups] of [['today', 'today', []], ['closed', 'collapsible', ['Adressen', 'Verwaltung']]]) {
        await set(page, variant, closedGroups);
        await setScreenshotColorScheme(page, scheme);
        await page.getByRole('button', { name: 'Seitenleiste einklappen' }).click();
        await page.waitForFunction(() => Math.round(document.getElementById('leiste').getBoundingClientRect().width) === 64);
        shots[`strip-${id}-${scheme}`] = await page.locator('#leiste').screenshot();
        await page.getByRole('button', { name: 'Seitenleiste ausklappen' }).click();
        await page.waitForFunction(() => Math.round(document.getElementById('leiste').getBoundingClientRect().width) === 256);
      }
    }
  }
  await ctx.close();
}

const uri = (png) => `data:image/png;base64,${png.toString('base64')}`;
const sheet = async (file, title, hint, figures, width, columns = figures.length) => {
  const page = await browser.newPage({ viewport: { width: columns * (width + 20) + 20, height: 100 }, deviceScaleFactor: 1.25 });
  await page.setContent(`<meta charset="utf-8"><body style="margin:0;padding:20px 10px;background:#c9c9d1;color:#111;font:15px -apple-system,Arial">
    <div style="padding:0 10px"><b style="font-size:19px">${title}</b><div style="margin:4px 0 14px">Hier prüfen: ${hint}</div></div>
    <div style="display:flex;flex-wrap:wrap;align-items:flex-start">${figures.map(([caption, png]) => `<figure style="margin:0 10px 14px;width:${width}px"><figcaption style="font-weight:600;min-height:40px">${caption}</figcaption><img style="display:block;width:${width}px;box-shadow:0 1px 6px #0004" src="${uri(png)}"></figure>`).join('')}</div>`);
  const png = `${OUT}/${file}.png`;
  writeFileSync(png, await page.screenshot({ fullPage: true }));
  execFileSync('cwebp', ['-quiet', '-q', '80', png, '-o', `${OUT}/${file}.webp`]);
  rmSync(png);
  await page.close();
};
// Two pictures per device and colour scheme with two columns each, so that the menu text stays readable in the PDF.
for (const [device, label] of [['desktop', 'Rechner'], ['phone', 'Handy']]) {
  for (const [scheme, mode] of [['light', 'hell'], ['dark', 'dunkel']]) {
    for (const [part, ids, hint] of [
      ['1', ['today', 'fixed'], 'Welche Überschriften ordnen das Menü besser: wie heute oder mit den drei festen Gruppen (A)?'],
      ['2', ['open', 'closed'], 'Würdest du die Gruppen zum Zuklappen (B) nutzen? Rechts sind „Adressen“ und „Verwaltung“ zu.'],
    ]) {
      await sheet(`${device}-${mode}-${part}`, `Menü ${label}, ${mode}`, hint,
        ids.map((id) => [VARIANTS.find((v) => v[0] === id)[1], shots[`${device}-${id}-${scheme}`]]), 256);
    }
  }
}
for (const [scheme, mode] of [['light', 'hell'], ['dark', 'dunkel']]) {
  await sheet(`window-${mode}`, `So sähe Variante B im ganzen Fenster aus (Seite „Entwürfe“, Rechner, ${mode})`,
    'Reicht dir das Menü so, mit „Adressen“ und „Verwaltung“ zugeklappt und „E-Mails“ offen?', [['', shots[`window-${scheme}`]]], 1000);
  await sheet(`strip-${mode}`, `Seitenleiste als schmaler Streifen (Rechner, ${mode})`,
    'Findest du rechts, mit zugeklappten Gruppen, alle 16 Symbole wie links heute wieder? (Höheres Fenster, damit nichts abgeschnitten ist.)',
    [['Heute', shots[`strip-today-${scheme}`]], ['B, zwei Gruppen zugeklappt', shots[`strip-closed-${scheme}`]]], 90, 4);
}
await sheet('current-group', 'B: Was passiert, wenn man die Gruppe der gerade offenen Seite zuklappt (Seite „Entwürfe“)',
  'Erkennst du an der hervorgehobenen Gruppe „E-Mails“, wo du gerade bist, obwohl sie zu ist?',
  [['Rechner, hell', shots['desktop-current-light']], ['Rechner, dunkel', shots['desktop-current-dark']], ['Handy, hell', shots['phone-current-light']], ['Handy, dunkel', shots['phone-current-dark']]], 256);
await browser.close();
console.log('pictures written');
