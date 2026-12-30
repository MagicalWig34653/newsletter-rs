// Browser E2E: the defects found while clicking through 1.0.0 (card 13A8087A), in Chromium, Firefox and WebKit,
// on a desktop and on a phone. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK).
// With UI_FIXES_IMAGES=<dir> it also writes the pictures; with UI_FIXES_KEEP_GOING=1 it reports all failures.
// Invented data only, addresses under example.test.
import { chromium, firefox, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync } from 'node:fs';
import { mailJa, passkeyEinrichten, setScreenshotColorScheme, verwaltungsApi, fromMenu } from '../scripts/browser-hilfen.mjs';
import { assertStatus } from './status-appearance.mjs';

const { BASE, SMTP_ADDR, ADMIN_LINK, UI_FIXES_IMAGES: IMAGES, UI_FIXES_KEEP_GOING: KEEP_GOING } = process.env;
assert.ok(BASE && SMTP_ADDR && ADMIN_LINK, 'environment incomplete');
const DESKTOP = { width: 1280, height: 800 };
const TABLET = { width: 820, height: 1180 };
const PHONE = { width: 390, height: 844 };
if (IMAGES) mkdirSync(IMAGES, { recursive: true });

const PASTED = '<div style="background:#1e332b;padding:24px"><div style="background:#fffdf7;padding:24px;font-family:Arial">'
  + '<h1 style="color:#7f2a2f">Herbstfest im Garten</h1><p>Liebe Familien, wir feiern am Freitag.</p></div></div>';

// ---------- set up once, signed in with a passkey (Chromium); the other engines take over the session ----------
const chrome = await chromium.launch();
mailJa(chrome);
const owner = await chrome.newContext({ locale: 'de-DE', viewport: DESKTOP });
const first = await owner.newPage();
await passkeyEinrichten(first, ADMIN_LINK);
const { post, get } = await verwaltungsApi(owner, BASE);
const [host, port] = SMTP_ADDR.split(':');
await post('mail-servers', { bezeichnung: 'Post', host, port: Number(port), tls: 'none', absender_name: 'Beispielpraxis', absender_adresse: 'post@example.test', standard: true });
await post('customers', { name: 'Nord' });
await post('customers', { name: 'Beispielpraxis' });
await post('recipients', { email: 'anna.beispiel@example.test' });
const draft = (await post('campaigns', { betreff: 'Einladung zum Herbstfest', text: 'Liebe Familien, wir feiern.', html: PASTED })).id;
await post('campaigns', { betreff: 'Neues aus der Praxis', text: 'Guten Tag, hier sind unsere Neuigkeiten.' });
const mailKey = JSON.stringify(await get('signup-mails')).match(/"key":"([^"]*confirm)"/)[1];
await post(`signup-mails/${mailKey}`, { subject: 'Bitte bestätigen', text: 'Guten Tag,\n\n{{confirm_link}}', html: '<p>Guten Tag,</p><p><a href="{{confirm_link}}">Bestätigen</a></p>', blocks: null, text_manual: true, revision: null });
// Long, invented values: what the measured pages of 1.1.0 did not fit (UI check of card 6623D0B7).
const LONG_NAME = 'Maximiliane Theodora von Langenfeld-Ostermann';
const LONG_EMAIL = 'maximiliane-theodora.von-langenfeld-ostermann@beispielverein-am-stadtpark.example.test';
await post('recipients', { email: LONG_EMAIL });
for (const name of ['Kartenverkauf', 'Sommerfest', 'Rückenkurs am Dienstagabend']) await post('tags', { name });
await post('roles', { name: 'Theke', description: 'Pflegt die Empfängerliste', rights: ['kontakte.lesen'] });
await post('users', { name: LONG_NAME, email: 'maximiliane@example.test', roles: ['Theke'] });
// One picture that was fetched once: its page then draws the days of the fetches.
await first.goto(`${BASE}/admin/drafts`);
const picture = await post('media', { filename: 'logo-beispiel.png', data: (await first.screenshot({ clip: { x: 0, y: 0, width: 120, height: 60 } })).toString('base64'), alt_text: 'Logo Beispielpraxis' });
const pictureInfo = await get(`media/${picture.id}`);
assert.equal((await owner.request.get(pictureInfo.url)).status(), 200);
const tested = (await post('campaigns', { betreff: 'Winterpause', text: 'Guten Tag, wir machen Pause.' })).id;
await post(`campaigns/${tested}/test`);
const state = await owner.storageState();

// ---------- the checks ----------
const failures = [];
async function check(name, run) {
  try {
    await run();
  } catch (e) {
    if (!KEEP_GOING) throw new Error(`${name}: ${e.message}`);
    failures.push(`${name}: ${e.message.split('\n').slice(0, 4).join(' | ')}`);
  }
}
const settle = (p) => p.evaluate(() => new Promise((done) => setTimeout(() => requestAnimationFrame(() => requestAnimationFrame(done)), 350)));
/** Colour of an element's own background and of the surface it lies on. */
const surfaces = (locator) => locator.evaluate((el) => {
  let below = el.parentElement;
  while (below && getComputedStyle(below).backgroundColor === 'rgba(0, 0, 0, 0)') below = below.parentElement;
  return { own: getComputedStyle(el).backgroundColor, below: getComputedStyle(below ?? document.body).backgroundColor };
});
/** How much of a preview frame's visible width the page inside it really paints (1 = all of it). WebKit scaled the
 * content of a zoomed frame a second time: the box looked right, the mail filled only its left half. */
async function painted(p, frame) {
  await frame.scrollIntoViewIfNeeded();
  await (await (await frame.elementHandle()).contentFrame()).evaluate(() => {
    const bar = document.createElement('div');
    // One property at a time: Firefox holds `cssText` against the page's style policy.
    Object.assign(bar.style, { position: 'fixed', top: '0', left: '0', width: '100%', height: '40px', background: '#f0f', zIndex: '9999' });
    document.body.append(bar);
  });
  await settle(p);
  const box = await frame.boundingBox();
  const clip = { x: box.x, y: box.y + 4, width: Math.min(box.width, p.viewportSize().width - box.x), height: 1 };
  const png = (await p.screenshot({ clip })).toString('base64');
  // Counted in an empty page: the administration's policy does not let its own page load a data: URL.
  const blank = await p.context().newPage();
  const share = await blank.evaluate(async (data) => {
    const img = await createImageBitmap(await (await fetch(`data:image/png;base64,${data}`)).blob());
    const canvas = new OffscreenCanvas(img.width, 1).getContext('2d');
    canvas.drawImage(img, 0, 0);
    const pixels = canvas.getImageData(0, 0, img.width, 1).data;
    let hit = 0;
    for (let i = 0; i < pixels.length; i += 4) if (pixels[i] > 180 && pixels[i + 1] < 90 && pixels[i + 2] > 180) hit++;
    return hit / img.width;
  }, png);
  await blank.close();
  return share;
}
/** Contrast ratio of two opaque sRGB colours (WCAG). */
const contrast = (one, two) => {
  const [hi, lo] = [one, two].map((c) => c.slice(0, 3).map((v) => v / 255 <= 0.04045 ? v / 255 / 12.92 : ((v / 255 + 0.055) / 1.055) ** 2.4)
    .reduce((sum, v, i) => sum + v * [0.2126, 0.7152, 0.0722][i], 0)).sort((a, b) => b - a);
  return (hi + 0.05) / (lo + 0.05);
};
/** Any CSS colour (rgb, oklab, display-p3 …) as sRGB numbers. */
const rgb = (p, colour) => p.evaluate((c) => {
  const canvas = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d');
  canvas.fillStyle = c;
  canvas.fillRect(0, 0, 1, 1);
  return [...canvas.getImageData(0, 0, 1, 1).data];
}, colour);

async function walkThrough(engine, browser, device, viewport) {
  const ctx = await browser.newContext({ locale: 'de-DE', timezoneId: 'Europe/Berlin', viewport, storageState: state });
  await ctx.addInitScript(() => {
    window.__viewTransitions = 0;
    const start = document.startViewTransition?.bind(document);
    if (start) document.startViewTransition = (update) => (window.__viewTransitions++, start(update));
  });
  const p = await ctx.newPage();
  p.setDefaultTimeout(10_000);
  const phone = device === 'phone';
  const drawer = viewport.width < 1024; // the sidebar lies behind „Menü“
  const tag = `${engine} ${device}`;
  const open = async (path) => {
    await p.goto(`${BASE}/admin${path}`);
    await p.locator('h1').first().waitFor();
    await settle(p);
  };
  const switcher = p.getByRole('combobox', { name: 'Newsletter' });
  // Choosing a newsletter loads the page anew. Without waiting for it the next goto meets that load and is aborted.
  const chooseNewsletter = async (option) => {
    await Promise.all([p.waitForEvent('load'), switcher.selectOption(option)]);
    await p.locator('h1').first().waitFor();
    await settle(p);
  };
  const shot = async (name, target) => {
    if (!IMAGES) return;
    await (target ?? p).screenshot({ path: `${IMAGES}/${name}-${engine}-${device}.png` });
  };
  /** The picture in the light and in the dark view. */
  const shotBoth = async (name, target) => {
    if (!IMAGES) return;
    await shot(name, target);
    await p.emulateMedia({ colorScheme: 'dark' });
    await settle(p);
    await shot(`${name}-dark`, target);
    await p.emulateMedia({ colorScheme: 'light' });
    await settle(p);
  };

  // Drafts: a real preview of the mail on the tile, also for pasted HTML.
  await check(`${tag} draft preview`, async () => {
    await open('/drafts');
    const card = p.getByRole('link', { name: /^Einladung zum Herbstfest/ });
    await card.locator('iframe').waitFor({ timeout: 4000 });
    await card.frameLocator('iframe').getByText('Herbstfest im Garten').waitFor({ timeout: 4000 });
    await p.waitForTimeout(400);
    await shot('drafts-preview');
  });

  // Main button: white on the darker orange, light and dark.
  await check(`${tag} orange button`, async () => {
    await open('/drafts');
    for (const colorScheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme });
      await settle(p);
      const look = await p.getByRole('link', { name: 'Neuen Newsletter schreiben' }).evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, ink: getComputedStyle(el).color }));
      assert.deepEqual((await rgb(p, look.ink)).slice(0, 3), [255, 255, 255], `white label (${colorScheme})`);
      const [r, g, b] = await rgb(p, look.bg);
      assert.ok(Math.abs(r - 207) <= 14 && Math.abs(g - 68) <= 14 && b <= 20, `orange #cf4400 (${colorScheme}), is ${look.bg}`);
      if (colorScheme === 'dark') await shot('orange-button-dark');
      const button = p.getByRole('link', { name: 'Neuen Newsletter schreiben' });
      await button.hover();
      await settle(p);
      const hover = await rgb(p, await button.evaluate((el) => getComputedStyle(el).backgroundColor));
      const ratio = contrast(hover, [255, 255, 255]);
      await shot(`orange-button-hover-${colorScheme}`);
      await p.mouse.move(0, 0);
      assert.ok(ratio >= 4.5, `white on the hovered button (${colorScheme}): ${ratio.toFixed(2)}`);
    }
    await p.emulateMedia({ colorScheme: 'light' });
  });

  // Selection bar: no white box behind it, and air to the cards above.
  await check(`${tag} selection bar`, async () => {
    await open('/drafts');
    await p.getByRole('button', { name: 'Auswählen', exact: true }).click();
    await p.getByRole('checkbox', { name: 'Entwurf „Einladung zum Herbstfest“ auswählen' }).click();
    const bar = p.getByTestId('selection-bar');
    await bar.waitFor();
    await settle(p);
    await shotBoth('selection-bar');
    const s = await surfaces(bar.locator('..'));
    assert.equal(s.own, s.below, 'the backdrop has the colour of the page');
    if (viewport.width >= 1024) {
      const cards = await p.locator('.page-scroll li').evaluateAll((all) => Math.max(...all.map((li) => li.getBoundingClientRect().bottom)));
      const top = (await bar.boundingBox()).y;
      // The gap is 12 px by layout; Firefox measures tiles at fractions of a pixel.
      assert.ok(top - cards >= 11.5, `gap to the cards is ${Math.round(top - cards)} px`);
    }
  });

  // Editor toolbar: same surface as the page, nothing cut off.
  await check(`${tag} editor toolbar`, async () => {
    await open(`/drafts/${draft}`);
    const toolbar = p.getByRole('toolbar', { name: 'Mail bearbeiten' });
    await toolbar.waitFor();
    await toolbar.evaluate((el) => el.scrollIntoView({ block: 'center' }));
    await settle(p);
    await shotBoth('editor-toolbar');
    const s = await surfaces(toolbar);
    assert.equal(s.own, s.below, 'the toolbar has the colour of the page');
    const cut = await toolbar.evaluate((bar) => {
      let box = bar.parentElement;
      while (box && getComputedStyle(box).overflowX === 'visible') box = box.parentElement;
      const edge = (box ?? document.documentElement).getBoundingClientRect();
      return [...bar.querySelectorAll('button')].filter((b) => {
        const r = b.getBoundingClientRect();
        return r.width > 0 && (r.left < edge.left + 1 || r.right > edge.right - 1);
      }).map((b) => b.textContent.trim());
    });
    assert.deepEqual(cut, [], 'controls at or beyond the edge');
  });

  // „Liste ansehen“ has a way back to the draft.
  await check(`${tag} back from the recipient list`, async () => {
    await open(`/drafts/${draft}`);
    // The list of the recipients is offered under „Ändern“.
    await p.getByRole('button', { name: 'Ändern', exact: true }).click();
    const list = p.getByRole('button', { name: /^(Liste ansehen|Wer nicht dabei ist, ansehen)$/ }).first();
    await list.click();
    const back = p.getByRole('link', { name: 'Zurück zum Entwurf' });
    await back.waitFor({ timeout: 4000 });
    await settle(p);
    await shotBoth('recipient-list-back');
    assert.equal(await back.count(), 1, 'one way back, not two');
    assert.ok((await back.boundingBox()).y < (await p.locator('h1').first().boundingBox()).y, 'the way back stands above the title');
    await back.click();
    await p.waitForURL(`**/admin/drafts/${draft}`);
  });

  // Page change: no browser snapshot of the old page, the new one slides in by itself and is never scaled.
  await check(`${tag} page change`, async () => {
    for (const [from, to] of [['/drafts', '/campaigns'], ['/drafts', '/settings']]) {
      await open(from);
      const seen = await p.evaluate(async (path) => {
        window.__viewTransitions = 0;
        const link = Object.assign(document.createElement('a'), { href: `/admin${path}` });
        document.getElementById('inhalt').append(link);
        link.click();
        await new Promise((r) => requestAnimationFrame(() => requestAnimationFrame(r)));
        const frames = document.getElementById('inhalt').getAnimations().flatMap((a) => a.effect.getKeyframes());
        return { transitions: window.__viewTransitions, transforms: frames.map((f) => f.transform).filter(Boolean), headings: document.querySelectorAll('h1').length };
      }, to);
      assert.equal(seen.transitions, 0, `no view transition to ${to}`);
      assert.ok(seen.transforms.some((t) => t.includes('translateX')), `${to} slides in`);
      assert.ok(!seen.transforms.some((t) => t.includes('scale')), `${to} is not scaled`);
      assert.equal(seen.headings, 1, 'only one page');
      assert.ok(await p.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth), `${to} scrolls sideways while sliding`);
      await settle(p);
      if (IMAGES) {
        // Freeze the movement in its first third and let the content arrive, so the picture shows it mid-way.
        await open(from);
        await p.evaluate((path) => {
          // The slide starts after the page is swapped: stop it at the moment it is created.
          const animate = Element.prototype.animate;
          Element.prototype.animate = function (...args) {
            const animation = animate.apply(this, args);
            if (this.id === 'inhalt') {
              animation.pause();
              animation.currentTime = 50;
            }
            return animation;
          };
          const link = Object.assign(document.createElement('a'), { href: `/admin${path}` });
          document.getElementById('inhalt').append(link);
          link.click();
        }, to);
        await p.waitForTimeout(900);
        const moving = await p.evaluate(() => Number(getComputedStyle(document.getElementById('inhalt')).opacity));
        assert.ok(moving > 0 && moving < 1, `picture not taken during the movement, opacity ${moving}`);
        await shot(`page-moving${to.replace('/', '-')}`);
      }
    }
  });

  // Settings: another category swaps only the right column, the page stays.
  if (viewport.width >= 768) {
    await check(`${tag} settings category`, async () => {
      await open('/settings/branding');
      const nav = p.getByRole('navigation', { name: 'Kategorien' });
      await nav.evaluate((el) => (el.__kept = true));
      await nav.getByRole('link', { name: /^Versand/ }).click();
      await p.waitForURL('**/admin/settings/sending');
      const moving = await p.evaluate(() => document.getElementById('inhalt').getAnimations().length);
      assert.equal(moving, 0, 'the page does not slide');
      assert.equal(await nav.evaluate((el) => el.__kept === true), true, 'the categories stay where they are');
      await p.getByRole('heading', { name: /Versand/ }).first().waitFor();
      await settle(p);
      await shot('settings-category');
    });
  }

  // Head of the sidebar: the symbol sits evenly inside the grey surface.
  await check(`${tag} sidebar head`, async () => {
    await open('/drafts');
    if (drawer) await p.getByRole('button', { name: /Navigation öffnen/ }).click();
    const tile = p.getByTestId('app-tile');
    await tile.waitFor();
    await settle(p);
    const inset = await tile.evaluate((el) => {
      const head = el.closest('a, label').getBoundingClientRect();
      const r = el.getBoundingClientRect();
      return { left: r.left - head.left, top: r.top - head.top, bottom: head.bottom - r.bottom };
    });
    await p.locator('#leiste label').hover();
    await shot('sidebar-head', p.locator('#leiste'));
    assert.ok(inset.top >= 4 && inset.bottom >= 4 && Math.abs(inset.left - inset.top) <= 2, `insets ${JSON.stringify(inset)}`);
  });

  // Narrow sidebar: the newsletter's name is whole or a short sign, never cut off.
  if (!drawer) {
    await check(`${tag} narrow sidebar`, async () => {
      await open('/drafts');
      for (const [name, shown] of [['Nord', 'Nord'], ['Beispielpraxis', 'BE']]) {
        await chooseNewsletter({ label: name });
        for (const key of ['Meta+b', 'Control+b']) if ((await p.locator('#leiste').getAttribute('data-state')) !== 'collapsed') await p.keyboard.press(key);
        const sign = p.getByRole('button', { name: `Newsletter wechseln: ${name}` }).locator('span');
        await sign.waitFor();
        await settle(p);
        if (IMAGES) {
          // Enlarged, the strip is only 64 px wide: a second view of the same page with four device pixels per pixel.
          const large = await browser.newContext({ locale: 'de-DE', viewport, deviceScaleFactor: 4, storageState: await ctx.storageState() });
          // The chosen newsletter belongs to the tab, not to the stored session.
          await large.addInitScript((tab) => Object.entries(tab).forEach(([k, v]) => sessionStorage.setItem(k, v)), await p.evaluate(() => ({ ...sessionStorage })));
          const q = await large.newPage();
          await q.goto(`${BASE}/admin/drafts`);
          await q.getByRole('button', { name: `Newsletter wechseln: ${name}` }).waitFor();
          await settle(q);
          await q.screenshot({ path: `${IMAGES}/sidebar-narrow-${name.toLowerCase()}-${engine}-${device}.png`, clip: { x: 0, y: 0, width: 80, height: 200 } });
          await large.close();
        }
        assert.equal((await sign.innerText()).trim(), shown);
        assert.ok(await sign.evaluate((el) => el.scrollWidth <= el.clientWidth), `${name} is cut off`);
        for (const key of ['Meta+b', 'Control+b']) if ((await p.locator('#leiste').getAttribute('data-state')) === 'collapsed') await p.keyboard.press(key);
      }
    });
    // Back to the first newsletter for the following pages.
    if (await switcher.count()) await chooseNewsletter({ index: 0 });
  }

  // „Newsletter bearbeiten“: the address does not break inside a word.
  await check(`${tag} address in the dialog`, async () => {
    await open('/newsletter');
    await p.getByRole('button', { name: 'Beispielpraxis bearbeiten' }).click();
    const dialog = p.getByRole('dialog');
    await dialog.waitFor();
    await settle(p);
    await shotBoth('newsletter-dialog');
    const lines = await dialog.evaluate((el) => {
      const walker = document.createTreeWalker(el, NodeFilter.SHOW_TEXT);
      const out = [];
      for (let node = walker.nextNode(); node; node = walker.nextNode()) {
        for (const word of node.textContent.matchAll(/[A-Za-zÄÖÜäöüß]{2,}/g)) {
          const range = document.createRange();
          range.setStart(node, word.index);
          range.setEnd(node, word.index + word[0].length);
          if (new Set([...range.getClientRects()].filter((r) => r.width > 0).map((r) => Math.round(r.top))).size > 1) out.push(word[0]);
        }
      }
      return { broken: out, address: /subscribe/.test(el.textContent) };
    });
    assert.ok(lines.address, 'the dialog names the signup address');
    assert.deepEqual(lines.broken, [], 'words broken across lines');
  });

  // „Verbindung testen“: a passed step shows the shared green tick beside a readable word.
  await check(`${tag} connection check`, async () => {
    await open('/mail-servers');
    await p.getByRole('button', { name: /^Verbindung testen/ }).first().click();
    const step = p.getByRole('dialog').locator('[data-status="ok"]').first();
    await step.waitFor();
    await p.getByRole('dialog').getByText('Verbindung in Ordnung').waitFor();
    await p.waitForTimeout(900);
    await shot('connection-check');
    await step.locator('svg.lucide-circle-check').waitFor();
    await assertStatus(p, step, 'success', 'in Ordnung');
    if (IMAGES) {
      await setScreenshotColorScheme(p, 'dark');
      await shot('connection-check-dark');
      await setScreenshotColorScheme(p, 'light');
    }
  });

  // Screens with the wider colour range keep the lighter red and green in the dark view (only Chromium can emulate one).
  if (engine === 'chromium') {
    await check(`${tag} dark view on a wide-gamut screen`, async () => {
      await open('/reader-mails');
      const cdp = await ctx.newCDPSession(p);
      await cdp.send('Emulation.setEmulatedMedia', { features: [{ name: 'color-gamut', value: 'p3' }, { name: 'prefers-color-scheme', value: 'dark' }] });
      await settle(p);
      assert.ok(await p.evaluate(() => matchMedia('(color-gamut: p3)').matches && document.documentElement.classList.contains('dark')), 'not emulated');
      const token = async (name) => rgb(p, await p.evaluate((n) => getComputedStyle(document.documentElement).getPropertyValue(n), name));
      const paper = await token('--paper');
      const red = contrast(await token('--alert'), paper);
      const green = contrast(await token('--ok-mark'), paper);
      await shot('pending-change-dark-p3');
      await cdp.send('Emulation.setEmulatedMedia', { features: [] });
      await cdp.detach();
      assert.ok(red >= 3 && green >= 5, `red ${red.toFixed(2)}, green ${green.toFixed(2)} against the card`);
    });
  }

  // „Anmelden und verbinden“ on the sign-in pages of the assistant: the real style sheet, hovered.
  await check(`${tag} assistant sign-in button`, async () => {
    const css = readFileSync(new URL('../src/oauth.css', import.meta.url), 'utf8').replace(/@font-face\s*{[^}]*}/, '');
    // A page of its own: the content security policy of the administration would refuse an inline style sheet.
    const q = await ctx.newPage();
    for (const colorScheme of ['light', 'dark']) {
      await q.setContent(`<style>${css}</style><main><button class="primaer">Anmelden und verbinden</button></main>`);
      await q.emulateMedia({ colorScheme });
      const button = q.locator('button');
      await button.hover();
      await settle(q);
      const ratio = contrast(await rgb(q, await button.evaluate((el) => getComputedStyle(el).backgroundColor)), [255, 255, 255]);
      if (IMAGES) {
        const box = await button.boundingBox();
        await q.screenshot({ path: `${IMAGES}/assistant-button-hover-${colorScheme}-${engine}-${device}.png`, clip: { x: box.x - 16, y: box.y - 16, width: box.width + 32, height: box.height + 32 } });
      }
      await q.mouse.move(0, 0);
      assert.ok(ratio >= 4.5, `white on the hovered button (${colorScheme}): ${ratio.toFixed(2)}`);
    }
    await q.close();
  });

  // ----- Found by the UI check before 1.1.0 (card 6623D0B7) -----
  /** Containers that hold more than they show sideways. */
  const tooWide = (selector) => p.locator(selector).evaluateAll((all) => all.filter((el) => el.clientWidth && el.scrollWidth > el.clientWidth + 1)
    .map((el) => `${el.tagName} ${el.scrollWidth}px in ${el.clientWidth}px: ${el.textContent.trim().slice(0, 60)}`));
  const noSidewaysPage = async () => assert.equal(await p.evaluate(() => Math.max(0, document.documentElement.scrollWidth - window.innerWidth)), 0, 'the page is wider than the screen');

  await check(`${tag} delete button is red`, async () => {
    await open('/drafts');
    await p.getByRole('button', { name: 'Auswählen', exact: true }).click();
    await p.getByRole('checkbox', { name: 'Entwurf „Neues aus der Praxis“ auswählen' }).click();
    await p.getByTestId('selection-bar').getByRole('button', { name: /löschen/i }).click();
    const button = p.getByRole('dialog').getByRole('button', { name: 'Endgültig löschen' });
    await button.waitFor();
    await p.mouse.move(0, 0);
    for (const colorScheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme });
      await settle(p);
      const [r, g, b] = await rgb(p, await button.evaluate((el) => getComputedStyle(el).color));
      await shot(`delete-red-${colorScheme}`);
      assert.ok(r > g + 60 && r > b + 30, `red label without hovering (${colorScheme}), is ${r},${g},${b}`);
    }
    await p.emulateMedia({ colorScheme: 'light' });
  });

  await check(`${tag} long name on the people page`, async () => {
    await open('/people');
    await p.getByText(LONG_NAME).first().waitFor();
    await settle(p);
    await shot('people-long-name');
    await noSidewaysPage();
    assert.deepEqual(await tooWide('.list-row strong'), [], 'the name is cut off');
  });

  await check(`${tag} tables at 1024 px`, async () => {
    if (viewport.width !== DESKTOP.width) return;
    await p.setViewportSize({ width: 1024, height: 768 });
    try {
      for (const path of ['/tags', '/recipients']) {
        await open(path);
        await p.locator('table').first().waitFor();
        await settle(p);
        await shot(`table-1024${path.replace('/', '-')}`);
        await noSidewaysPage();
        assert.deepEqual(await p.locator('table').evaluateAll((all) => all.filter((t) => t.getBoundingClientRect().width > t.parentElement.clientWidth + 1)
          .map((t) => `${Math.round(t.getBoundingClientRect().width)}px in ${t.parentElement.clientWidth}px`)), [], `the table on ${path} is cut off`);
        // Buttons of one row stand next to each other.
        if (path === '/tags') assert.deepEqual(await p.locator('tbody tr td:last-child').evaluateAll((all) => all.map((td) => new Set([...td.querySelectorAll('button, a')].map((b) => Math.round(b.getBoundingClientRect().top))).size).filter((rows) => rows > 1)), [], 'row buttons are stacked');
        if (path === '/tags') assert.deepEqual(await p.locator('tbody tr td:last-child button').evaluateAll((all) => all.map((b) => Math.round(b.getBoundingClientRect().height)).filter((h) => h > 44)), [], 'a label breaks inside its button');
      }
    } finally {
      await p.setViewportSize(viewport);
    }
  });

  await check(`${tag} toolbar in the reader mail`, async () => {
    await open('/reader-mails');
    await p.getByRole('link', { name: /Bestätig/ }).first().click();
    const toolbar = p.getByRole('toolbar', { name: 'Mail bearbeiten' });
    await toolbar.waitFor();
    await settle(p);
    await shotBoth('reader-mail-toolbar');
    for (const colorScheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme });
      await settle(p);
      const s = await surfaces(toolbar);
      assert.equal(s.own, s.below, `the toolbar has the colour of its card (${colorScheme})`);
    }
    await p.emulateMedia({ colorScheme: 'light' });
  });

  await check(`${tag} done step is green`, async () => {
    await open(`/drafts/${tested}`);
    const step = p.locator('.draft-release li').first();
    await assertStatus(p, step, 'success', /Test-Mail$/);
  });

  await check(`${tag} days of the fetches`, async () => {
    const errors = [];
    const note = (e) => errors.push(e.message);
    p.on('pageerror', note);
    try {
      await open(`/media/${picture.id}`);
      await p.getByText(/Abrufe? insgesamt/).waitFor();
      await settle(p);
      await shot('media-fetches');
    } finally {
      p.off('pageerror', note);
    }
    assert.deepEqual(errors, []);
  });

  await check(`${tag} mail preview in the branding`, async () => {
    const errors = [];
    const note = (e) => errors.push(e.message.slice(0, 80));
    p.on('pageerror', note);
    try {
      await open('/settings/branding');
      const tab = p.getByRole('tab', { name: 'Mail' });
      // On narrow screens the preview is folded away behind its own button.
      if (!(await tab.isVisible())) await p.getByRole('button', { name: /Vorschau/ }).first().click();
      await tab.click();
      await p.getByTestId('preview-mail').locator('iframe').waitFor();
      await p.waitForTimeout(1200);
    } finally {
      p.off('pageerror', note);
    }
    assert.deepEqual(errors, []);
  });

  if (device === 'desktop') {
    await check(`${tag} tag bucket in the send column`, async () => {
      await p.setViewportSize({ width: 1440, height: 900 });
      try {
        await open(`/drafts/${draft}`);
        const recipients = p.locator('.draft-release, main').first();
        await recipients.getByRole('button', { name: 'Ändern', exact: true }).click();
        const box = p.getByRole('checkbox', { name: /Kartenverkauf/ });
        await box.check();
        const select = p.getByLabel('Fach für Tag „Kartenverkauf“');
        // As wide as its longest entry needs, measured on a copy left to size itself.
        const [has, needs] = await select.evaluate((el) => {
          el.value = 'any';
          // The fonts of a Linux desktop are wider than those of a Mac; Verdana stands in for them.
          el.style.fontFamily = 'Verdana';
          const copy = el.cloneNode(true);
          Object.assign(copy.style, { position: 'absolute', width: 'max-content', margin: '0' });
          el.after(copy);
          const widths = [el.getBoundingClientRect().width, copy.getBoundingClientRect().width];
          copy.remove();
          return widths;
        });
        await shot('send-column-tags');
        await box.uncheck();
        await settle(p);
        assert.ok(has >= needs - 0.5, `the choice is cut off: ${has} of ${needs} px`);
      } finally {
        await p.setViewportSize(viewport);
      }
    });
  }

  await check(`${tag} texts are whole`, async () => {
    if (viewport.width === DESKTOP.width) await p.setViewportSize({ width: 1024, height: 768 });
    try {
      for (const [path, selector] of [['/import', '[id^="datei-"][id$="-name"]'], ['/mail-servers', '.text-muted-foreground.text-sm'], ['/senders', '.text-muted-foreground.text-sm']]) {
        await open(path);
        await settle(p);
        assert.deepEqual(await tooWide(selector), [], `cut off on ${path}`);
      }
    } finally {
      await p.setViewportSize(viewport);
    }
  });

  await ctx.close();
}

// Lino 29.12. (card E0F04C3A): a change that is not applied yet, and a mail that cannot go out, are solid red badges
// with white text, in both themes. Do not weaken this to the grey status symbol. „ausgeschaltet“ stays grey.
// Before the walk: changing the settings needs a freshly confirmed sign-in, which lasts only a few minutes.
async function readerMailBadges(engine, browser, device, viewport) {
  const ctx = await browser.newContext({ locale: 'de-DE', viewport, storageState: state });
  const p = await ctx.newPage();
  p.setDefaultTimeout(10_000);
  const tag = `${engine} ${device}`;
  const open = async () => {
    await p.goto(`${BASE}/admin/reader-mails`);
    await p.locator('h1').first().waitFor();
    await settle(p);
  };
  const shot = async (name) => {
    if (IMAGES) await p.screenshot({ path: `${IMAGES}/${name}-${engine}-${device}.png` });
  };
  const assertRedBadges = async (word, count, name) => {
    const badges = p.getByText(word, { exact: true });
    await badges.first().waitFor();
    assert.equal(await badges.count(), count, name);
    for (const colorScheme of ['light', 'dark']) {
      await setScreenshotColorScheme(p, colorScheme);
      await settle(p);
      await shot(`${name}-${colorScheme}`);
      for (const badge of await badges.all()) {
        const look = await badge.evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, ink: getComputedStyle(el).color }));
        const [r, g, b, a] = await rgb(p, look.bg);
        assert.ok(a === 255 && r > 130 && g < 60 && b < 90, `red badge "${name}" (${colorScheme}), is ${look.bg}`);
        assert.deepEqual((await rgb(p, look.ink)).slice(0, 3), [255, 255, 255], `white text "${name}" (${colorScheme})`);
      }
    }
    await setScreenshotColorScheme(p, 'light');
  };
  await check(`${tag} pending change`, async () => {
    await open();
    await assertRedBadges('Änderung noch nicht übernommen', 1, 'pending-change');
  });
  await check(`${tag} mail that cannot go out`, async () => {
    await post('settings', { bestaetigungsmail: false });
    try {
      await open();
      await assertRedBadges('geht gerade nicht raus', 2, 'not-sent');
    } finally {
      await post('settings', { bestaetigungsmail: true });
    }
  });
  await check(`${tag} switched-off mail stays grey`, async () => {
    const welcomeKey = mailKey.replace(/confirm$/, 'welcome');
    await post(`signup-mails/${welcomeKey}/enabled`, { enabled: false });
    try {
      await open();
      await assertStatus(p, p.getByRole('link', { name: /^Willkommens-Mail/ }), 'neutral', 'ausgeschaltet');
      await shot('switched-off');
    } finally {
      await post(`signup-mails/${welcomeKey}/enabled`, { enabled: true });
    }
  });
  await ctx.close();
}

const engines = [['chromium', chrome], ['firefox', await firefox.launch()], ['webkit', await webkit.launch()]];
for (const [engine, browser] of engines) {
  if (engine !== 'chromium') mailJa(browser);
  for (const [device, viewport] of [['desktop', DESKTOP], ['tablet', TABLET], ['phone', PHONE]]) await readerMailBadges(engine, browser, device, viewport);
}
for (const [engine, browser] of engines) {
  await walkThrough(engine, browser, 'desktop', DESKTOP);
  await walkThrough(engine, browser, 'tablet', TABLET);
  await walkThrough(engine, browser, 'phone', PHONE);
  console.log(`${engine} walked through`);
}

// A phone scales a wide mail down in three places; the mail has to fill its frame in each. After the walk: the wide
// draft would change the lists measured there.
const wide = (await post('campaigns', { betreff: 'Breite Einladung', text: 'Liebe Familien.', html: '<table width="700"><tr><td><h1>Herbstfest im Garten</h1></td></tr></table>' })).id;
for (const [engine, browser] of engines) {
  // Firefox does not paint the bar `painted` puts into a sandboxed frame; the defect was WebKit's.
  if (engine === 'firefox') { await browser.close(); continue; }
  const p = await (await browser.newContext({ locale: 'de-DE', viewport: PHONE, storageState: state })).newPage();
  p.setDefaultTimeout(10_000);
  const scaled = (name, path, show, frame) => check(`${engine} phone scaled mail ${name}`, async () => {
    await p.goto(`${BASE}/admin${path}`);
    await p.locator('h1').first().waitFor();
    await show();
    await p.locator(frame).first().waitFor();
    await p.waitForTimeout(800);
    if (IMAGES) await p.screenshot({ path: `${IMAGES}/scaled-${name.replace(/\W+/g, '-')}-${engine}.png` });
    const share = await painted(p, p.locator(frame).first());
    assert.ok(share > 0.9, `the mail fills ${Math.round(share * 100)} % of its frame`);
  });
  await scaled('in the text editing', `/drafts/${wide}`, () => p.frameLocator('iframe[title="Mail zum Ändern"]').getByText('Herbstfest im Garten').waitFor(), 'iframe[title="Mail zum Ändern"]');
  await scaled('in the reader mail preview', '/reader-mails', async () => {
    await p.getByRole('link', { name: /Bestätig/ }).first().click();
    await p.getByRole('button', { name: 'Vorschau', exact: true }).click();
  }, 'iframe[title="Vorschau der Mail (HTML)"]');
  await scaled('when converting into blocks', `/drafts/${draft}`, () => fromMenu(p, 'In Bausteine umwandeln …'), '[data-testid="convert-after"] iframe');
  await browser.close();
}
assert.deepEqual(failures, [], `${failures.length} checks failed:\n${failures.join('\n')}`);
console.log('UI fixes of 1.0.1: green in Chromium, Firefox and WebKit, desktop, tablet and phone.');
