// Browser E2E: the phone has no bar at the bottom (card 6623D0B7). The four everyday areas are reached through „Menü“,
// also with few rights, nothing keeps room for a bar, the selection bar sits at the lower edge, and no content is
// ever painted over the top bar, the selection bar or a dialog. Chromium and WebKit. Started by scripts/e2e.sh (own
// instance; sets BASE, SMTP_ADDR, ADMIN_LINK, READER_LINK, CONTACTS_LINK). With PHONE_MENU_IMAGES=<dir> it also writes
// the images (phone, light and dark, WebKit). Invented data only, addresses under example.test.
import { chromium, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync } from 'node:fs';
import { foto, mailJa, menuOf, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, READER_LINK, CONTACTS_LINK, PHONE_MENU_IMAGES: IMAGES } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && READER_LINK && CONTACTS_LINK, 'environment incomplete');
const PHONE = { width: 390, height: 844 };
// The same phone while Safari shows its own bar.
const PHONE_WITH_TOOLBAR = { width: 390, height: 664 };
const TABLET = { width: 820, height: 1180 };
const AREAS = [['Übersicht', ''], ['Empfänger', 'recipients'], ['Entwürfe', 'drafts'], ['Versände', 'campaigns']];
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const chrome = await chromium.launch();
mailJa(chrome);
const errors = [];
const watch = (p) => {
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|Blocked script execution/.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
};

/** Signs in with a new passkey and returns the session, which also works in the other engine. */
async function signIn(link) {
  const ctx = await chrome.newContext({ locale: 'de-DE', viewport: { width: 1280, height: 800 } });
  const p = watch(await ctx.newPage());
  await passkeyEinrichten(p, link);
  await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
  await p.locator('main h1').first().waitFor();
  return ctx;
}

// ---------------------------------------------------------------- Data: a list longer than the phone, two drafts
const admin = await signIn(ADMIN_LINK);
const { post, get } = await verwaltungsApi(admin, BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('customers/1', { name: 'Beispielpraxis' });
for (const name of ['anna', 'ben', 'clara', 'david', 'emma', 'felix', 'greta', 'hannes', 'ida', 'jonas', 'klara', 'lukas']) {
  await post('recipients', { email: `${name}.beispiel@example.test` });
}
await post('campaigns', { betreff: 'Einladung zum Herbstfest', text: 'Liebe Familien, wir feiern am Freitag.' });
await post('campaigns', { betreff: 'Neues aus der Praxis', text: 'Guten Tag, hier sind unsere Neuigkeiten.' });

// Two people with few rights: one only reads recipients, one only reads mails.
const users = (await get('users')).benutzer;
const sessionWith = async (role, rights, email, link) => {
  await post('roles', { name: role, rights });
  await post(`users/${users.find((u) => u.email === email).id}/roles`, { roles: [role] });
  return (await signIn(link)).storageState();
};
const people = [
  { who: 'all rights', state: await admin.storageState(), areas: AREAS },
  { who: 'only recipients', state: await sessionWith('Nur Empfänger', ['kontakte.lesen'], 'mia.muster@example.test', CONTACTS_LINK), areas: AREAS.slice(0, 2) },
  { who: 'only mails', state: await sessionWith('Nur Versand', ['versand.lesen'], 'noah.neu@example.test', READER_LINK), areas: AREAS.slice(2) },
];

// ---------------------------------------------------------------- Helpers
async function phone(engine, state, viewport = PHONE, checked = true) {
  const ctx = await engine.newContext({
    locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport, storageState: state, hasTouch: true, isMobile: true, deviceScaleFactor: 2,
  });
  const p = await ctx.newPage();
  return checked ? watch(p) : p;
}
const settle = async (p) => {
  await p.locator('main h1').first().waitFor();
  // A placeholder appears only after 200 ms. No wait for a quiet network: WebKit does not report it after a page
  // change inside the app.
  await p.waitForTimeout(400);
  await p.waitForFunction(() => !document.querySelector('[data-testid="platzhalter"]')
    && !document.getAnimations().some((a) => a.playState === 'running' && a.effect.getTiming().iterations !== Infinity));
};
const open = async (p, path) => {
  await p.goto(`${BASE}/admin/${path}`);
  await settle(p);
};
const selectionBar = (p) => p.getByTestId('selection-bar');
const tick = async (p) => {
  await p.getByRole('checkbox', { name: 'anna.beispiel@example.test auswählen' }).filter({ visible: true }).click();
  await selectionBar(p).waitFor();
};
/** Is `selector` what the finger would hit in the middle of the element (nothing is painted over it)? */
const onTop = (locator) => locator.evaluate((e) => {
  const r = e.getBoundingClientRect();
  return e.contains(document.elementFromPoint(r.left + r.width / 2, r.top + r.height / 2));
});

const safari = await webkit.launch();
mailJa(safari);

// ---------------------------------------------------------------- Images first, so a failing check leaves them too
if (IMAGES) {
  // Not watched: for a screenshot WebKit adds a stylesheet of its own, which the content security policy reports.
  const p = await phone(safari, people[0].state, PHONE, false);
  const shot = async (name, caption) => {
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(p, mode);
      await foto(p, `${IMAGES}/${name}-phone-${mode}.png`, { voll: false, handy: true, caption });
    }
  };
  await open(p, 'recipients');
  await shot('recipients', 'Hier prüfen: Empfänger am Handy, unterer Rand');
  await open(p, '');
  await shot('overview', 'Hier prüfen: Übersicht am Handy, unterer Rand');
  await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
  await p.waitForTimeout(300);
  await shot('menu', 'Hier prüfen: die vier Bereiche stehen im Menü');
  await open(p, 'recipients');
  await tick(p);
  await settle(p);
  await shot('selection', 'Hier prüfen: Auswahlleiste am unteren Rand');
  await p.route(/\/admin\/api\/(?!session)/, () => {});
  await p.goto(`${BASE}/admin/recipients`);
  await p.getByTestId('platzhalter').first().waitFor();
  await p.waitForTimeout(600);
  await shot('loading', 'Hier prüfen: Empfänger beim Laden, unterer Rand');
  await p.context().close();
}

for (const [engine, browser] of [['chromium', chrome], ['webkit', safari]]) {
  // -------------------------------------------------------------- „Menü“ is the way, also with few rights
  for (const { who, state, areas } of people) {
    const p = await phone(browser, state);
    await open(p, areas[0][1]);
    // The drawer is out of reach until it is open.
    await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
    await p.getByRole('navigation', { name: 'Hauptnavigation' }).waitFor();
    const entries = (await menuOf(p)).flatMap(([, names]) => names).filter((n) => AREAS.some(([title]) => title === n));
    await p.getByRole('button', { name: 'Schließen', exact: true }).click();
    await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).waitFor();
    assert.deepEqual(entries, areas.map(([title]) => title), `${engine}, ${who}: areas in the menu`);
    // Every area from another one, so each tap really changes the page.
    for (const [title, path] of [...areas.slice(1), areas[0]]) {
      await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: title, exact: true }).click();
      await p.locator('main h1').filter({ hasText: title }).first().waitFor();
      await p.getByRole('button', { name: 'Menü: Navigation öffnen' }).waitFor();
      assert.equal(new URL(p.url()).pathname.replace(/\/$/, ''), `/admin/${path}`.replace(/\/$/, ''), `${engine}, ${who}: ${title}`);
      await settle(p);
      // No bar at the bottom and no room kept for one.
      assert.equal(await p.getByRole('navigation', { name: 'Hauptbereiche' }).filter({ visible: true }).count(), 0, `${engine}, ${who}, ${title}: a bar with the areas`);
      const room = await p.evaluate(() => {
        scrollTo(0, document.documentElement.scrollHeight);
        const html = getComputedStyle(document.documentElement);
        const fixed = [...document.querySelectorAll('body *')].filter((e) => {
          const s = getComputedStyle(e);
          const r = e.getBoundingClientRect();
          return ['fixed', 'sticky'].includes(s.position) && s.visibility !== 'hidden' && r.width > innerWidth / 2 && r.height < innerHeight / 2 && innerHeight - r.bottom < 40 && r.height > 0;
        }).map((e) => e.outerHTML.slice(0, 80));
        return {
          fixed,
          variable: html.getPropertyValue('--bottom-space').trim(),
          scrollPadding: html.scrollPaddingBottom,
          // Room kept for a bar is tens of pixels; 1 px is rounding (scrollHeight is whole, the draft tiles are not).
          below: ((gap) => (Math.abs(gap) <= 1 ? 0 : Math.round(gap)))(document.documentElement.scrollHeight - (document.getElementById('inhalt').getBoundingClientRect().bottom + scrollY)),
        };
      });
      assert.deepEqual(room, { fixed: [], variable: '', scrollPadding: 'auto', below: 0 }, `${engine}, ${who}, ${title}: the lower edge`);
    }
    await p.context().close();
  }

  // -------------------------------------------------------------- The selection bar at the lower edge
  for (const viewport of [PHONE, PHONE_WITH_TOOLBAR]) {
    const p = await phone(browser, people[0].state, viewport);
    const at = `${engine}, ${viewport.height} px high`;
    await open(p, 'recipients');
    await tick(p);
    await settle(p);
    const gap = () => selectionBar(p).evaluate((e) => Math.round(innerHeight - e.getBoundingClientRect().bottom));
    for (const y of [0, 300]) {
      await p.evaluate((y) => scrollTo(0, y), y);
      const below = await gap();
      // At the very top a short screen has no room for the whole bar under the filters: a sticky bar cannot rise above
      // the start of its list, so there it sits directly at that start and comes up with the first scroll.
      const atListStart = y === 0 && await selectionBar(p).evaluate((e) =>
        e.parentElement.getBoundingClientRect().top - e.parentElement.parentElement.getBoundingClientRect().top <= 1);
      assert.ok((below >= 0 && below <= 12) || (atListStart && below < 0), `${at}: the selection bar is ${below} px above the lower edge (scrolled ${y})`);
      assert.ok(await onTop(selectionBar(p)), `${at}: something lies over the selection bar`);
    }
    // At the end of the list it covers no recipient.
    await p.evaluate(() => scrollTo(0, document.documentElement.scrollHeight));
    const last = await p.locator('main ul li').filter({ visible: true }).last().boundingBox();
    assert.ok(last.y + last.height <= (await selectionBar(p).boundingBox()).y + 1, `${at}: the selection bar covers the last recipient`);
    await p.context().close();
  }

  // -------------------------------------------------------------- Fading and sliding content stays below the bars
  {
    const p = await phone(browser, people[0].state);
    await open(p, 'recipients');
    await tick(p);
    await p.evaluate(() => scrollTo(0, 300));
    // Hold the two animations of the content half-way: the fade-in of loaded content and the slide of a page change.
    const hold = () => p.evaluate(() => {
      const content = document.querySelector('main .inhalt-ein');
      const held = [content, document.getElementById('inhalt')].map((e, i) => e.animate(
        i ? [{ opacity: 0, transform: 'translateX(28px)' }, { opacity: 1, transform: 'translateX(0)' }] : [{ opacity: 0.3 }, { opacity: 1 }],
        { duration: 200 },
      ));
      for (const a of held) { a.pause(); a.currentTime = 100; }
    });
    await hold();
    assert.ok(await onTop(p.locator('.topbar-card')), `${engine}: content lies over the top bar while it moves`);
    assert.ok(await onTop(selectionBar(p)), `${engine}: content lies over the selection bar while it moves`);
    await selectionBar(p).getByRole('button', { name: 'Löschen' }).click();
    const dialog = p.getByRole('dialog');
    await dialog.waitFor();
    await p.waitForTimeout(300);
    await hold();
    assert.ok(await onTop(dialog.getByRole('button', { name: 'Abbrechen' })), `${engine}: content lies over the dialog while it moves`);
    await p.context().close();
  }

  // -------------------------------------------------------------- The tablet keeps the four buttons at the top
  const tablet = await phone(browser, people[0].state, TABLET);
  await open(tablet, '');
  const top = tablet.locator('.app-topbar nav[aria-label="Hauptbereiche"] a');
  assert.deepEqual((await top.allInnerTexts()).map((t) => t.trim()), AREAS.map(([title]) => title), `${engine}: top bar on the tablet`);
  assert.ok(await top.first().isVisible(), `${engine}: top bar hidden on the tablet`);
  await tablet.context().close();
  console.log(`phone menu: ${engine} done`);
}

assert.deepEqual(errors, [], 'no errors in the browser console');
await safari.close();
await chrome.close();
console.log('Phone without a bottom bar: green in Chromium and WebKit.');
