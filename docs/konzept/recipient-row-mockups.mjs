// Picture for card D69A42C9: recipient rows on the phone, today beside the proposal, light and dark. Renders the built
// administration with a faked API and invented data; the proposal only rewrites the rendered rows, no source changes.
// Usage: node docs/konzept/recipient-row-mockups.mjs <frontend/dist> <output directory>
// (needs scripts/node_modules/playwright, or PLAYWRIGHT=<path to playwright/index.mjs>)
import { readFile } from 'node:fs/promises';
import { extname, join } from 'node:path';

const { chromium } = await import(process.env.PLAYWRIGHT ?? '../../scripts/node_modules/playwright/index.mjs');
const [dist, out] = process.argv.slice(2);
const newsletter = 'Beispielpraxis Sonnenschein';

const mark = (state) => ({ id: null, newsletter: true, name: newsletter, state });
const staff = 'Von Mitarbeitern eingetragen';
const row = (id, email, status, herkunft_text, tags) => ({
  id, email, status, herkunft: '', herkunft_text, angemeldet_am: '2027-01-01T09:00:00Z', bestaetigt_am: null,
  abgemeldet_am: null, unzustellbar: false, tags,
});
const recipients = [
  row(9, 'anna.muster@example.test', 'pending', staff, [mark('waiting')]),
  row(8, 'ben.beispiel@example.test', 'pending', 'Anmeldeseite', [mark('waiting')]),
  row(7, 'clara.sommer@example.test', 'subscribed', 'Anmeldeseite', [mark('active')]),
  row(6, 'david.winter@example.test', 'subscribed', 'Import', [mark('active'), { id: 1, newsletter: false, name: 'Stammkunden', state: 'active' }]),
  row(5, 'eva.herbst@example.test', 'unsubscribed', 'Anmeldeseite', [mark('waiting')]),
  row(4, 'friederike.lange-beispiel@example.test', 'pending', staff, [mark('waiting')]),
  row(3, 'gustav.fruehling@example.test', 'subscribed', 'Anmeldeseite', [mark('active')]),
  row(2, 'hanna.regen@example.test', 'subscribed', 'Anmeldeseite', [mark('active')]),
  row(1, 'ida.wolke@example.test', 'subscribed', 'Import', [mark('active')]),
];

const api = {
  session: {
    all_contacts: false, benutzer: { id: 1, email: 'admin@example.test', name: 'Alex Beispiel', gesperrt: false },
    rechte: ['kontakte.lesen', 'kontakte.anlegen', 'kontakte.aendern', 'kontakte.loeschen'], rechte_namen: [], csrf: 'x',
    superadmin: false, mandant: { id: 1, name: newsletter }, mandanten: [{ id: 1, name: newsletter }],
  },
  recipients: { sentence: '', empfaenger: recipients, gesamt: recipients.length, seite: 1, pro_seite: 50 },
  branding: { logo: false }, tags: [], 'contact-groups': [], 'saved-views': { views: [], total: 0 },
};

const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };

function propose() {
  const list = document.querySelector('ul.md\\:hidden');
  for (const card of list.children) {
    const link = card.querySelector('a');
    const text = link.parentElement;
    const symbol = text.previousElementSibling;
    const status = symbol.querySelector('button').getAttribute('aria-label');
    const pending = status === 'Status: unbestätigt';
    const meta = link.nextElementSibling;
    Object.assign(meta.style, { fontSize: '14px', lineHeight: '20px', minHeight: '0', marginTop: '0', display: 'block' });
    // Narrower symbol column: the address gets the width and the words stand right beside the symbol.
    Object.assign(symbol.style, { width: '28px', marginLeft: '-8px', justifyContent: 'center', height: pending ? '20px' : '24px' });
    const badges = meta.nextElementSibling;
    for (const badge of [...(badges?.children ?? [])]) {
      if (!badge.querySelector('[aria-label="Newsletter"]')) continue;
      const waiting = badge.textContent.includes('unbestätigt');
      // The chosen newsletter says nothing new if it only repeats what the symbol says.
      if (waiting ? pending : status === 'Status: angemeldet') badge.remove();
      else if (waiting) badge.lastElementChild.textContent = '· wartet auf Bestätigung';
    }
    if (badges && !badges.children.length) badges.remove();
    else if (badges) badges.style.marginTop = '4px';
    if (pending) {
      const words = document.createElement('span');
      words.textContent = 'wartet auf Bestätigung';
      words.setAttribute('aria-hidden', 'true'); // the symbol button already reads the status
      Object.assign(words.style, { display: 'block', fontSize: '14px', lineHeight: '20px', fontWeight: '500', color: 'var(--status-pending)' });
      text.prepend(words);
    }
  }
}

const browser = await chromium.launch();
for (const [scheme, title] of [['light', 'hell'], ['dark', 'dunkel']]) {
  const shots = {};
  for (const variant of ['before', 'after']) {
    const context = await browser.newContext({
      viewport: { width: 390, height: 1500 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true,
      locale: 'de-DE', timezoneId: 'Europe/Berlin', colorScheme: scheme, reducedMotion: 'reduce', serviceWorkers: 'block',
    });
    const page = await context.newPage();
    await page.route('**/*', async (route) => {
      const { pathname, host } = new URL(route.request().url());
      if (host !== 'news.example.test') return route.abort();
      if (pathname.startsWith('/admin/api/')) {
        const body = api[pathname.slice('/admin/api/'.length)];
        if (body === undefined) console.log('not faked:', pathname);
        return route.fulfill({ status: body === undefined ? 404 : 200, json: body ?? {} });
      }
      // The server builds the theme from the newsletter colour; the defaults of the build are enough here.
      const generated = { '/admin/theme.css': 'text/css', '/admin/theme.js': 'text/javascript' }[pathname];
      if (generated) return route.fulfill({ body: '', contentType: generated });
      const file = extname(pathname) ? pathname : '/verwaltung.html';
      return route.fulfill({ body: await readFile(join(dist, file)), contentType: types[extname(file)] });
    });
    page.on('pageerror', (e) => console.log('page error:', e.message));
    await page.goto('https://news.example.test/admin/recipients');
    await page.locator('ul.md\\:hidden > *').nth(recipients.length - 1).waitFor();
    await page.evaluate(() => document.fonts.ready);
    if (variant === 'after') await page.evaluate(propose);
    await page.waitForTimeout(600);
    const heights = await page.locator('ul.md\\:hidden > *').evaluateAll((cards) => cards.map((c) => Math.round(c.getBoundingClientRect().height)));
    console.log(title, variant, 'row heights', heights.join(' '));
    // Whole cards only: as many as fit below the count line on one phone screen.
    const top = (await page.getByText(`${recipients.length} Empfänger`, { exact: true }).boundingBox()).y - 12;
    const bottoms = await page.locator('ul.md\\:hidden > *').evaluateAll((cards) => cards.map((c) => c.getBoundingClientRect().bottom));
    const fitting = bottoms.filter((b) => b - top <= 700);
    const image = await page.screenshot({ clip: { x: 0, y: top, width: 390, height: fitting.at(-1) - top + 8 } });
    shots[variant] = { image: image.toString('base64'), count: fitting.length };
    await context.close();
  }
  const sheet = await browser.newPage({ viewport: { width: 828, height: 100 }, deviceScaleFactor: 2, colorScheme: scheme });
  const [bg, fg] = scheme === 'light' ? ['#ffffff', '#111111'] : ['#000000', '#f2f2f2'];
  const column = (label, shot) => `<figure style="margin:0;width:390px"><figcaption style="font-weight:700;margin-bottom:6px">${label}: ${shot.count} Personen sichtbar</figcaption><img width="390" style="border:1px solid #8886;border-radius:12px" src="data:image/png;base64,${shot.image}"></figure>`;
  await sheet.setContent(`<body style="margin:0;padding:16px;background:${bg};color:${fg};font:16px/1.4 -apple-system,sans-serif">
    <div style="font-size:20px;font-weight:700">Empfängerliste am Handy, ${title} (Vorschlag, noch nicht gebaut)</div>
    <div style="margin:4px 0 12px">Hier prüfen: Gefällt dir die kürzere Zeile mit „wartet auf Bestätigung“ und größerer zweiter Zeile?<br>Die Newsletter-Marke bleibt nur, wo sie mehr sagt als das Symbol (Eva: abgemeldet, hat sich neu angemeldet).</div>
    <div style="display:flex;gap:16px;align-items:flex-start">${column('Heute', shots.before)}${column('Vorschlag', shots.after)}</div>
  </body>`);
  await sheet.screenshot({ path: `${out}/recipients-phone-${scheme}.png`, fullPage: true });
  await sheet.close();
}
await browser.close();
