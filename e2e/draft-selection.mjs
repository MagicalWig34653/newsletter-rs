// Browser E2E: ticking several drafts to delete or assign them (card 706E4407), and the selection bar that drafts
// share with the recipients. Started by scripts/e2e.sh (own instance; sets BASE, MAILPIT_API, SMTP_ADDR,
// ADMIN_LINK, DB_CONTAINER, DB_NAME, APP_BIN …). With SELECTION_IMAGES=<dir> it also writes the images (390 px and
// desktop, light and dark). Addresses only under example.test.
import { chromium, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { foto, setScreenshotColorScheme, useWideFont, mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, MEMBER_LINK, SELECTION_IMAGES: IMAGES } = process.env;
const { DB_CONTAINER, DB_NAME, DB_ROOT_PW = 'testpw' } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK && MEMBER_LINK && DB_CONTAINER && DB_NAME, 'environment incomplete');
const sql = (statement) =>
  execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', `-p${DB_ROOT_PW}`, DB_NAME, '-e', statement]);
const DESKTOP = { width: 1280, height: 800 };
const PHONE = { width: 390, height: 844 };
const NORTH = 'Beispielverein Nord';
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const browser = await chromium.launch();
mailJa(browser);
const errors = [];
async function page() {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport: DESKTOP });
  const p = await ctx.newPage();
  // 4xx are produced on purpose; the lost connection in the error case is logged by the browser itself.
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d|ERR_FAILED|blocked|sandboxed/i.test(m.text()) && errors.push(m.text()));
  p.on('pageerror', (e) => errors.push(String(e)));
  return p;
}
const p = await page();

const h1 = (s, text) => s.locator('h1').filter({ hasText: text }).first().waitFor();
const dialog = () => p.getByRole('dialog');
const button = (name, scope = p) => scope.getByRole('button', { name, exact: true }).filter({ visible: true }).first();
const tick = (subject) => p.getByRole('checkbox', { name: `Entwurf „${subject}“ auswählen`, exact: true });
const bar = () => p.getByTestId('selection-bar');
const row = (subject) => p.getByRole('link', { name: new RegExp(`^${subject}`) });
const chosen = (n) => bar().getByText(`${n} ausgewählt`, { exact: true }).waitFor();

/** The current state in four versions; also checks that nothing scrolls sideways. */
async function images(name, s = p) {
  for (const [device, viewport] of [['desktop', DESKTOP], ['phone', PHONE]]) {
    await s.setViewportSize(viewport);
    // The page lays itself out once more after a resize: shoot only when that is done (else the first card is cut off).
    await s.evaluate(() => new Promise((done) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(done)), 300)));
    assert.ok(await s.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${name} scrolls sideways on ${device}`);
    const open = (await s.getByRole('dialog').count()) > 0;
    if (!IMAGES) continue;
    for (const mode of ['light', 'dark']) {
      await setScreenshotColorScheme(s, mode);
      await foto(s, `${IMAGES}/${name}-${device}-${mode}.png`, { voll: !open && device === 'desktop', handy: device === 'phone' });
    }
  }
  await s.emulateMedia({ colorScheme: 'light' });
  await s.setViewportSize(DESKTOP);
}

/** The bar stays in sight below the top bar, with nothing lying over it, also at the end of the list. */
async function barStaysVisible(s, scroller) {
  await scroller();
  const b = s.getByTestId('selection-bar');
  await b.waitFor();
  const seen = await b.evaluate((el) => {
    const r = el.getBoundingClientRect();
    const head = document.querySelector('header').getBoundingClientRect();
    const at = (y) => document.elementFromPoint(r.left + r.width / 2, y);
    const hit = (y) => el.contains(at(y));
    const over = [r.top + 2, r.bottom - 2].map(at).filter((e) => !el.contains(e)).map((e) => `${e.tagName}.${e.className}`);
    return { top: r.top, bottom: r.bottom, head: head.bottom, height: window.innerHeight, width: window.innerWidth, over, clear: hit(r.top + 2) && hit(r.bottom - 2) };
  });
  assert.ok(seen.top >= seen.head && seen.bottom <= seen.height && seen.clear, `selection bar hidden: ${JSON.stringify(seen)}`);
}
const toTheEnd = (s) => async () => {
  await s.evaluate(() => {
    for (const el of document.querySelectorAll('.page-scroll')) el.scrollTop = el.scrollHeight;
    window.scrollTo({ top: document.documentElement.scrollHeight });
  });
};

await passkeyEinrichten(p, ADMIN_LINK);
await p.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
await h1(p, 'Übersicht');
const { post, get } = await verwaltungsApi(p.context(), BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('customers', { name: NORTH });
await post('roles', { name: 'Lesende', rights: ['versand.lesen'] });
const mia = (await get('users')).benutzer.find((u) => u.email === 'mia.muster@example.test');
await post(`users/${mia.id}/roles`, { roles: ['Lesende'] });

const subjects = [
  'Herbstsprechstunde: neue Zeiten ab November',
  'Grippeschutz: jetzt Termin sichern',
  'Praxis geschlossen am Brückentag',
  'Neu im Team: Verstärkung am Empfang',
  'Rezepte bestellen ohne Wartezeit',
  'Sommerpause vom 3. bis 14. August',
  'Vorsorge-Wochen im Frühjahr',
  'Parkplätze: Hof bis Ende März gesperrt',
  'Ernährungsberatung wieder am Donnerstag',
  'Kinderimpfungen: Sprechstunde am Samstag',
  'Umbau im Wartezimmer',
  'Frohe Feiertage und ein gutes neues Jahr',
  'Befunde künftig online abholen',
  'Telefonzeiten ändern sich',
];
for (const betreff of subjects) await post('campaigns', { betreff, text: 'Guten Tag,\n\nhier sind unsere Neuigkeiten.' });
// Newest first, as the list shows them.
const [first, second, third, fourth, fifth] = [...subjects].reverse();

// ---------------------------------------------------------------- Hover greys the whole entry, pages slide in
// (card FCE7E435). The picture comes first, so that a run against the old state leaves the "before" image.
await p.goto(`${BASE}/admin/drafts`);
await h1(p, 'Entwürfe');
const entry = p.locator('li').filter({ has: row(second) });
const background = (locator) => locator.evaluate((el) => getComputedStyle(el).backgroundColor);
const frames = () => p.evaluate(() => new Promise((done) => setTimeout(done, 400)));
await row(second).hover();
await frames();
if (IMAGES) {
  await p.screenshot({ path: `${IMAGES}/hover-desktop-light.png` });
  await setScreenshotColorScheme(p, 'dark');
  await row(second).hover();
  await p.screenshot({ path: `${IMAGES}/hover-desktop-dark.png` });
  await setScreenshotColorScheme(p, 'light');
}
const grey = await p.evaluate(() => {
  const probe = document.body.appendChild(document.createElement('div'));
  probe.style.background = 'var(--muted)';
  const colour = getComputedStyle(probe).backgroundColor;
  probe.remove();
  return colour;
});
for (const [where, target] of [['the text', row(second)], ['the tick area', tick(second)]]) {
  await target.hover();
  await frames();
  assert.equal(await background(entry), grey, `hovering ${where}: the whole entry is grey`);
  assert.equal(await background(row(second)), 'rgba(0, 0, 0, 0)', `hovering ${where}: no second grey box inside the entry`);
}
await p.mouse.move(2, 2);
await frames();
assert.equal(await background(entry), 'rgba(0, 0, 0, 0)', 'grey only while hovering');

/** Notes the direction of every page transition the app starts. */
await p.evaluate(() => {
  window.slides = [];
  const start = document.startViewTransition.bind(document);
  document.startViewTransition = (update) => {
    window.slides.push(document.documentElement.dataset.slide);
    return start(update);
  };
});
const slides = () => p.evaluate(() => window.slides.splice(0));
const settledSlide = () => p.waitForFunction(() => !document.documentElement.dataset.slide);
await row(second).click();
await p.getByRole('link', { name: 'Zurück zu den Entwürfen' }).or(p.getByLabel('Betreff')).first().waitFor();
await settledSlide();
assert.deepEqual(await slides(), ['forward'], 'opening an entry slides forward');
await p.goBack();
await h1(p, 'Entwürfe');
await settledSlide();
assert.deepEqual(await slides(), ['back'], 'going back slides the other way');
// Menu entries: further down slides forward, further up back.
for (const [area, title, way] of [['Versände', 'Versände', 'forward'], ['Entwürfe', 'Entwürfe', 'back']]) {
  await p.locator('aside').getByRole('link', { name: area, exact: true }).click();
  await h1(p, title);
  await settledSlide();
  assert.deepEqual(await slides(), [way], `menu entry ${area}`);
}
// Reduced motion: the page changes without any transition.
await p.emulateMedia({ reducedMotion: 'reduce' });
await row(second).click();
await p.getByLabel('Betreff').first().waitFor();
await p.goBack();
await h1(p, 'Entwürfe');
assert.deepEqual(await slides(), [], 'no transition with reduced motion');
await p.emulateMedia({ reducedMotion: null });

// The browser may give up a transition ("aborted because of timeout in DOM update"): the page must still change and
// nothing may surface as an unhandled error (CI failure on main, card f-4df4eaef).
await p.evaluate(() => {
  window.realStart = document.startViewTransition.bind(document);
  document.startViewTransition = () => {
    const fail = () => Promise.reject(new DOMException('Transition was aborted because of timeout in DOM update', 'TimeoutError'));
    return { ready: fail(), updateCallbackDone: fail(), finished: fail(), skipTransition() {} };
  };
});
await p.locator('aside').getByRole('link', { name: 'Versände', exact: true }).click();
await h1(p, 'Versände');
await p.locator('aside').getByRole('link', { name: 'Entwürfe', exact: true }).click();
await h1(p, 'Entwürfe');
await p.evaluate(() => { document.startViewTransition = window.realStart; });

// Every list looks the same: the entry is grey under the pointer (not only the draft list).
for (const [path, heading] of [['newsletter', 'Newsletter'], ['mail-servers', 'Mailserver'], ['people', 'Personen & Rechte'], ['audit-log', 'Protokoll']]) {
  await p.goto(`${BASE}/admin/${path}`);
  await h1(p, heading);
  const entryRow = p.locator('main li.list-row').first();
  await entryRow.waitFor();
  await entryRow.hover();
  await frames();
  assert.equal(await background(entryRow), grey, `${path}: the entry is grey under the pointer`);
}

// ---------------------------------------------------------------- Never two pages on top of each other (card 2B88EEE3)
const WIDE = { width: 1920, height: 1080 };
/** Every page transition from now on stops as soon as its animations exist. */
const freezeTransitions = (s) =>
  s.evaluate(() => {
    window.realStart ??= document.startViewTransition.bind(document);
    document.startViewTransition = (update) => {
      const t = window.realStart(update);
      void t.ready.then(() => {
        document.getAnimations().forEach((a) => a.pause());
        window.frozen = true;
      });
      return t;
    };
  });
const seek = (s, at) => s.evaluate((time) => document.getAnimations().forEach((a) => { a.currentTime = time; }), at);
const release = async (s) => {
  await s.evaluate(() => {
    window.frozen = false;
    document.getAnimations().forEach((a) => { if (a.effect?.pseudoElement) a.finish(); });
  });
  await s.waitForFunction(() => !document.documentElement.dataset.slide);
};
const entryOf = (s) => s.getByRole('link', { name: new RegExp(`^${second}`) }).filter({ visible: true });
/** A link of the app, followed like a menu entry (on a phone the side menu is closed). */
const follow = (s, path) =>
  s.evaluate((href) => {
    const link = document.body.appendChild(Object.assign(document.createElement('a'), { href }));
    link.click();
    link.remove();
  }, path);
const WAYS = [
  ['open', (s) => entryOf(s).click(), (s) => s.getByLabel('Betreff').first().waitFor()],
  ['back', (s) => s.goBack(), (s) => h1(s, 'Entwürfe')],
  ['menu', (s) => follow(s, '/admin/campaigns'), (s) => h1(s, 'Versände')],
];

/** Every API answer arrives late: the placeholder is on the screen for a while. */
const slow = async (route) => {
  await new Promise((done) => setTimeout(done, 1500));
  // The page may be gone or the route removed by now.
  await route.continue().catch(() => {});
};
/** Pages that are wide: where their list is, its first entry, and what shows that the content arrived. */
const WIDE_PAGES = [
  ['draft', 'drafts', (s) => entryOf(s)],
  ['reader-mail', 'reader-mails', (s) => s.locator('main li.list-row a').first()],
];

// The slide itself, frozen at a few moments (for the card), in Chromium and WebKit.
if (IMAGES) {
  const other = await webkit.launch();
  for (const [engine, device, viewport] of ['chromium', 'webkit'].flatMap((e) => [[e, 'desktop', WIDE], [e, 'phone', PHONE]])) {
    const ctx = await (engine === 'webkit' ? other : browser).newContext({ locale: 'de-DE', viewport, storageState: await p.context().storageState() });
    const s = await ctx.newPage();
    await s.goto(`${BASE}/admin/drafts`);
    await entryOf(s).waitFor();
    for (const [way, go, arrived] of WAYS) {
      await s.waitForTimeout(600);
      await s.screenshot({ path: `${IMAGES}/slide-${engine}-${device}-${way}-before.png` });
      await freezeTransitions(s);
      await go(s);
      await s.waitForFunction(() => window.frozen);
      await arrived(s);
      for (const time of [40, 80]) {
        await seek(s, time);
        await s.screenshot({ path: `${IMAGES}/slide-${engine}-${device}-${way}-${time}ms.png` });
      }
      await release(s);
    }
    // A slow network, unfrozen: during the page change, the placeholder, the arrived content.
    await s.reload();
    for (const [name, list, entry] of WIDE_PAGES) {
      await s.goto(`${BASE}/admin/${list}`);
      await entry(s).waitFor();
      await s.route('**/api/**', slow);
      await entry(s).click();
      await s.waitForTimeout(80);
      await s.screenshot({ path: `${IMAGES}/slow-${engine}-${device}-${name}-1-change.png` });
      await s.getByTestId('platzhalter').first().waitFor();
      await s.waitForTimeout(400);
      await s.screenshot({ path: `${IMAGES}/slow-${engine}-${device}-${name}-2-loading.png` });
      await s.locator('.mail-editor').waitFor({ timeout: 20000 });
      await s.waitForTimeout(600);
      await s.screenshot({ path: `${IMAGES}/slow-${engine}-${device}-${name}-3-loaded.png` });
      await s.unroute('**/api/**', slow);
    }
    await ctx.close();
  }
  await other.close();
}

await p.setViewportSize(WIDE);
await p.goto(`${BASE}/admin/drafts`);
await row(second).waitFor();
for (const [way, go, arrived] of WAYS) {
  await freezeTransitions(p);
  await go(p);
  await p.waitForFunction(() => window.frozen);
  await arrived(p);
  for (const time of [0, 40, 80, 130]) {
    await seek(p, time);
    const old = await p.evaluate(() =>
      ['page', 'root'].filter((name) => {
        const style = getComputedStyle(document.documentElement, `::view-transition-old(${name})`);
        return style.display !== 'none' && Number(style.opacity) > 0;
      }),
    );
    assert.deepEqual(old, [], `${way} at ${time} ms: the old page still shows through the new one`);
  }
  await release(p);
}

// A page with the mail editor or with columns is wide already while it loads: nothing jumps when the content arrives.
const width = () => p.evaluate(() => document.getElementById('inhalt').getBoundingClientRect().width);
for (const viewport of [{ width: 1920, height: 600 }, WIDE]) {
  await p.setViewportSize(viewport);
  for (const [name, list, entry] of WIDE_PAGES) {
    const entryLink = () => entry(p);
    await p.goto(`${BASE}/admin/${list}`);
    await entryLink().waitFor();
    await p.route('**/api/**', slow);
    await entryLink().click();
    await p.getByTestId('platzhalter').first().waitFor();
    const loading = await width();
    await p.locator('.mail-editor').waitFor({ timeout: 20000 });
    assert.equal(await width(), loading, `${name} at ${viewport.width}x${viewport.height}: width jumps after loading`);
    await p.unroute('**/api/**', slow);
  }
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Nothing ticked: no bar
await p.goto(`${BASE}/admin/drafts`);
await h1(p, 'Entwürfe');
await tick(first).waitFor();
assert.equal(await bar().count(), 0, 'selection bar without a tick');
await images('drafts');

// ---------------------------------------------------------------- The first tick moves no row, the bar is compact
const top = (subject) => row(subject).evaluate((el) => el.getBoundingClientRect().top);
// After a resize the page lays itself out once more: measure only when that is done.
const settled = () => p.evaluate(() => new Promise((done) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(done)), 300)));
const scrolledBy = () => p.evaluate(() => [...document.querySelectorAll('.page-scroll')].map((e) => e.scrollTop));
for (const viewport of [DESKTOP, PHONE]) {
  await p.setViewportSize(viewport);
  await p.evaluate(() => window.scrollTo(0, 0));
  await settled();
  const before = await top(second);
  await tick(first).click();
  await chosen(1);
  const after = await top(second);
  assert.ok(Math.abs(after - before) < 1, `the first tick moved the list on ${viewport.width} px: ${before} -> ${after} (scrolled by ${await scrolledBy()})`);
  assert.ok((await scrolledBy()).every((y) => y === 0), `the first tick scrolled the list on ${viewport.width} px: ${await scrolledBy()}`);
  const height = await bar().evaluate((el) => el.getBoundingClientRect().height);
  assert.ok(height <= (viewport === PHONE ? 110 : 70), `selection bar too tall on ${viewport.width} px: ${height}`);
  await button('Auswahl aufheben', bar()).click();
  await bar().waitFor({ state: 'detached' });
}
await p.setViewportSize(DESKTOP);

// ---------------------------------------------------------------- Three ticks
for (const s of [first, second, third]) await tick(s).click();
await chosen(3);
await button('Löschen', bar()).waitFor();
await button('Newsletter zuweisen', bar()).waitFor();
assert.equal(await bar().getByRole('button', { name: /Test|Freigeben/ }).count(), 0, 'test mail and release are never bulk actions');
// Ticking the third card may have scrolled the list; the picture starts at the top.
await p.evaluate(() => document.querySelectorAll('.page-scroll').forEach((e) => { e.scrollTop = 0; }));
await images('three-ticked');
// "All" ticks every draft shown, "Auswahl aufheben" removes every tick.
await p.getByRole('checkbox', { name: 'Alle auswählen' }).click();
await chosen(subjects.length);
await button('Auswahl aufheben', bar()).click();
await bar().waitFor({ state: 'detached' });
for (const s of [first, second, third]) await tick(s).click();

// ---------------------------------------------------------------- The bar stays in sight while scrolling
for (const viewport of [DESKTOP, { width: 1024, height: 700 }, { width: 768, height: 700 }, PHONE]) {
  await p.setViewportSize(viewport);
  await settled();
  await barStaysVisible(p, toTheEnd(p));
}
await useWideFont(p);
await settled();
await barStaysVisible(p, toTheEnd(p));
await images('scrolled');
if (IMAGES) {
  await p.setViewportSize(PHONE);
  await toTheEnd(p)();
  await foto(p, `${IMAGES}/scrolled-to-end-phone-light.png`, { handy: true });
  await p.setViewportSize(DESKTOP);
}
await p.reload();
await h1(p, 'Entwürfe');
for (const s of [first, second, third]) await tick(s).click();

// ---------------------------------------------------------------- Asking first, cancelling keeps everything
await button('Löschen', bar()).click();
await dialog().getByRole('heading', { name: '3 Entwürfe löschen?' }).waitFor();
for (const s of [first, second, third]) await dialog().getByText(s, { exact: true }).waitFor();
await dialog().getByText('Das lässt sich nicht rückgängig machen.').waitFor();
await images('confirm');
await button('Abbrechen', dialog()).click();
await dialog().waitFor({ state: 'detached' });
await chosen(3);
assert.equal((await get('campaigns')).versaende.length, subjects.length);

// ---------------------------------------------------------------- No connection: drafts and ticks stay
await p.route('**/admin/api/drafts/delete', (route) => route.abort());
await button('Löschen', bar()).click();
await button('Endgültig löschen', dialog()).click();
await dialog().getByRole('alert').getByText('Nichts wurde gelöscht.', { exact: false }).waitFor();
await images('error');
await button('Abbrechen', dialog()).click();
await p.unroute('**/admin/api/drafts/delete');
await chosen(3);
for (const s of [first, second, third]) await row(s).waitFor();

// ---------------------------------------------------------------- One was released meanwhile: it stays and is named
sql(`UPDATE campaigns SET status = 'approved' WHERE subject = '${third}'`);
await button('Löschen', bar()).click();
await button('Endgültig löschen', dialog()).click();
await p.getByText('2 Entwürfe gelöscht.', { exact: false }).waitFor();
await p.getByText(`Nicht gelöscht, weil schon freigegeben: „${third}“.`, { exact: false }).waitFor();
await row(first).waitFor({ state: 'detached' });
await row(third).waitFor({ state: 'detached' });
await bar().waitFor({ state: 'detached' });
assert.equal((await get('campaigns')).versaende.filter((v) => v.status === 'draft').length, subjects.length - 3);
// The button that was used is gone: the keyboard focus must not fall back to the page.
assert.notEqual(await p.evaluate(() => document.activeElement?.tagName), 'BODY', 'focus lost after deleting');
await images('deleted-one-released');

// ---------------------------------------------------------------- Assign several to another customer
for (const s of [fourth, fifth]) await tick(s).click();
// The result of the earlier action does not stay beside the next one.
await p.getByText('2 Entwürfe gelöscht.', { exact: false }).waitFor({ state: 'detached' });
await button('Newsletter zuweisen', bar()).click();
await dialog().getByText(/^2 Entwürfe\./).waitFor();
await dialog().getByLabel('Ziel-Newsletter').selectOption({ label: NORTH });
await dialog().getByTestId('assign-preview').getByText('2 Entwürfe', { exact: false }).first().waitFor();
await images('assign-preview');
await button('Zuweisen', dialog()).click();
await dialog().getByText(`2 Entwürfe gehören jetzt zu „${NORTH}“.`, { exact: true }).waitFor();
await button('Schließen', dialog()).click();
await row(fourth).waitFor({ state: 'detached' });
await bar().waitFor({ state: 'detached' });
// The dialog gives focus back on its way out; wait for that before looking where the focus is.
await p.waitForTimeout(800);
assert.equal(await p.evaluate(() => document.activeElement?.id), 'inhalt', 'focus not on the page after assigning');

// ---------------------------------------------------------------- A single draft, in the opened draft
const remaining = [...subjects].reverse()[5];
await row(remaining).click();
await h1(p, remaining);
await button('Löschen').click();
await dialog().getByRole('heading', { name: 'Entwurf löschen?' }).waitFor();
await dialog().getByText(remaining, { exact: true }).waitFor();
await images('confirm-single');
await button('Endgültig löschen', dialog()).click();
await h1(p, 'Entwürfe');
await p.getByText('1 Entwurf gelöscht.', { exact: true }).waitFor();
assert.equal(await row(remaining).count(), 0);
await images('deleted-single');

// ---------------------------------------------------------------- Recipients: the same bar, also while scrolling
sql(`INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token)
  SELECT CONCAT('leser', seq, '@example.test'), 'subscribed', 'website', NOW(), UUID() FROM seq_1_to_40`);
await p.goto(`${BASE}/admin/recipients`);
await h1(p, 'Empfänger');
for (const viewport of [PHONE, { width: 768, height: 700 }, DESKTOP]) {
  await p.setViewportSize(viewport);
  await settled();
  const box = p.getByRole('checkbox', { name: 'leser40@example.test auswählen' }).filter({ visible: true });
  await box.waitFor();
  if (!(await box.isChecked())) await box.click();
  await chosen(1);
  await barStaysVisible(p, toTheEnd(p));
}
await images('recipients');

// ---------------------------------------------------------------- Without the right: no ticks, no buttons
const m = await page();
await passkeyEinrichten(m, MEMBER_LINK);
await m.getByRole('button', { name: 'Weiter zur Verwaltung' }).click();
// Which page a person lands on depends on their rights.
await m.locator('h1').first().waitFor();
await m.goto(`${BASE}/admin/drafts`);
await h1(m, 'Entwürfe');
await m.getByRole('link', { name: new RegExp(`^${[...subjects].reverse()[6]}`) }).waitFor();
assert.equal(await m.getByRole('checkbox').count(), 0, 'ticks without the right');
assert.equal(await m.getByRole('button', { name: /Löschen|zuweisen/ }).count(), 0);
await images('no-right', m);
await m.getByRole('link', { name: new RegExp(`^${[...subjects].reverse()[6]}`) }).click();
await h1(m, [...subjects].reverse()[6]);
assert.equal(await m.getByRole('button', { name: /Löschen|zuweisen/ }).count(), 0, 'delete without the right');
await images('no-right-draft', m);

// ---------------------------------------------------------------- The log says who deleted what
await p.goto(`${BASE}/admin/audit-log`);
await p.locator('li').filter({ hasText: 'Entwurf gelöscht' }).filter({ hasText: `„${remaining}“` }).first().waitFor();

assert.deepEqual(errors, [], 'console errors');
await browser.close();
console.log('Browser E2E (draft selection) green.');
