// Browser E2E: the defects found while clicking through 1.0.0 (card 13A8087A), in Chromium, Firefox and WebKit,
// on a desktop and on a phone. Started by scripts/e2e.sh (own instance; sets BASE, SMTP_ADDR, ADMIN_LINK).
// With UI_FIXES_IMAGES=<dir> it also writes the pictures; with UI_FIXES_KEEP_GOING=1 it reports all failures.
// Invented data only, addresses under example.test.
import { chromium, firefox, webkit } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { mkdirSync, readFileSync } from 'node:fs';
import { mailJa, passkeyEinrichten, verwaltungsApi } from '../scripts/browser-hilfen.mjs';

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
const systemKey = JSON.stringify(await get('signup-mails')).match(/"key":"([^"]*unsubscribe_link)"/)[1];
if (IMAGES) {
  // An invented logo, so the picture of the system mail shows what stands above and below it.
  await first.goto(`${BASE}/admin/settings/branding`);
  const png = await first.evaluate(() => {
    const c = Object.assign(document.createElement('canvas'), { width: 480, height: 120 });
    const g = c.getContext('2d');
    g.fillStyle = '#0054a3';
    g.font = 'bold 56px sans-serif';
    g.fillText('Beispielpraxis', 20, 80);
    return c.toDataURL().split(',')[1];
  });
  await first.getByRole('group', { name: 'Logo (hell)' }).getByRole('button', { name: 'Bild wählen' }).click();
  const picker = first.getByRole('dialog');
  await picker.getByRole('button', { name: 'Hochladen' }).click();
  await first.getByLabel('Bilder auswählen').setInputFiles({ name: 'logo-example.png', mimeType: 'image/png', buffer: Buffer.from(png, 'base64') });
  await first.getByText(/Hochgeladen:/).waitFor();
  await first.getByRole('button', { name: 'Fertig' }).click();
  await picker.getByRole('button', { name: /logo-example/ }).click();
  await picker.waitFor({ state: 'detached' });
  const saved = first.waitForResponse((r) => r.request().method() === 'POST' && r.url().endsWith('/admin/api/settings'));
  await first.getByRole('button', { name: 'Speichern' }).click();
  assert.ok((await saved).ok(), 'logo not saved');
}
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

  // Drafts: a real preview of the mail on the envelope, also for pasted HTML.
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
      const look = await p.getByRole('link', { name: 'Neuer Entwurf' }).evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, ink: getComputedStyle(el).color }));
      assert.deepEqual((await rgb(p, look.ink)).slice(0, 3), [255, 255, 255], `white label (${colorScheme})`);
      const [r, g, b] = await rgb(p, look.bg);
      assert.ok(Math.abs(r - 207) <= 14 && Math.abs(g - 68) <= 14 && b <= 20, `orange #cf4400 (${colorScheme}), is ${look.bg}`);
      if (colorScheme === 'dark') await shot('orange-button-dark');
      const button = p.getByRole('link', { name: 'Neuer Entwurf' });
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
      assert.ok(top - cards >= 12, `gap to the cards is ${Math.round(top - cards)} px`);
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
    // Below 1280 px the send column is folded away.
    if (viewport.width < 1280) await p.getByRole('button', { name: 'Empfänger, Absender und Spam-Einschätzung' }).click();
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
          const link = Object.assign(document.createElement('a'), { href: `/admin${path}` });
          document.getElementById('inhalt').append(link);
          link.click();
          for (const a of document.getElementById('inhalt').getAnimations()) {
            a.pause();
            a.currentTime = 70;
          }
        }, to);
        await p.waitForTimeout(900);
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
        await p.getByRole('combobox', { name: 'Newsletter' }).selectOption({ label: name });
        await p.waitForTimeout(400);
        for (const key of ['Meta+b', 'Control+b']) if ((await p.locator('#leiste').getAttribute('data-state')) !== 'collapsed') await p.keyboard.press(key);
        const sign = p.getByRole('button', { name: `Newsletter wechseln: ${name}` }).locator('span');
        await sign.waitFor();
        await settle(p);
        if (IMAGES) {
          // Enlarged, the strip is only 64 px wide: a second view of the same page with four device pixels per pixel.
          const large = await browser.newContext({ locale: 'de-DE', viewport, deviceScaleFactor: 4, storageState: await ctx.storageState() });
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
    const select = p.getByRole('combobox', { name: 'Newsletter' });
    if (await select.count()) await select.selectOption({ index: 0 }).catch(() => {});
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

  // „Verbindung testen“: passed steps carry a green tick on a grey circle.
  await check(`${tag} connection check`, async () => {
    await open('/mail-servers');
    await p.getByRole('button', { name: /^Verbindung testen/ }).first().click();
    const step = p.getByRole('dialog').locator('[data-status="ok"]').first();
    await step.waitFor();
    await p.getByRole('dialog').getByText('Verbindung in Ordnung').waitFor();
    await p.waitForTimeout(900);
    await shot('connection-check');
    for (const colorScheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme });
      await settle(p);
      const look = await step.locator('> span').filter({ has: p.locator('svg') }).evaluate((el) => ({ tick: getComputedStyle(el).color, circle: getComputedStyle(el).backgroundColor }));
      const [r, g, b] = await rgb(p, look.tick);
      assert.ok(g > r + 40 && g > b + 20, `green tick (${colorScheme}), is ${look.tick}`);
      const [cr, cg, cb] = await rgb(p, look.circle);
      assert.ok(Math.max(cr, cg, cb) - Math.min(cr, cg, cb) <= 16, `grey circle (${colorScheme}), is ${look.circle}`);
      if (colorScheme === 'dark') await shot('connection-check-dark');
    }
    await p.emulateMedia({ colorScheme: 'light' });
  });

  // A change that is not applied yet is clearly red.
  await check(`${tag} pending change`, async () => {
    await open('/reader-mails');
    const badge = p.getByText('Änderung noch nicht übernommen');
    await badge.waitFor();
    await shot('pending-change');
    for (const colorScheme of ['light', 'dark']) {
      await p.emulateMedia({ colorScheme });
      await settle(p);
      const look = await badge.evaluate((el) => ({ bg: getComputedStyle(el).backgroundColor, ink: getComputedStyle(el).color }));
      const [r, g, b, a] = await rgb(p, look.bg);
      assert.ok(a === 255 && r > 130 && g < 60 && b < 90, `red badge (${colorScheme}), is ${look.bg}`);
      assert.deepEqual((await rgb(p, look.ink)).slice(0, 3), [255, 255, 255]);
      if (colorScheme === 'dark') await shot('pending-change-dark');
    }
    await p.emulateMedia({ colorScheme: 'light' });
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

  // A system mail as delivered: no line under the logo (pictures only, the frame itself has its own Rust test).
  if (IMAGES) {
    await check(`${tag} system mail`, async () => {
      await open(`/reader-mails/${systemKey}`);
      const mail = p.locator('iframe').first();
      await mail.scrollIntoViewIfNeeded();
      await p.waitForTimeout(900);
      await shot('system-mail', mail);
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
      if (IMAGES) await q.screenshot({ path: `${IMAGES}/assistant-button-hover-${colorScheme}-${engine}-${device}.png`, clip: { x: 0, y: 0, width: viewport.width, height: 160 } });
      await q.mouse.move(0, 0);
      assert.ok(ratio >= 4.5, `white on the hovered button (${colorScheme}): ${ratio.toFixed(2)}`);
    }
    await q.close();
  });

  await ctx.close();
}

const engines = [['chromium', chrome], ['firefox', await firefox.launch()], ['webkit', await webkit.launch()]];
for (const [engine, browser] of engines) {
  if (engine !== 'chromium') mailJa(browser);
  await walkThrough(engine, browser, 'desktop', DESKTOP);
  await walkThrough(engine, browser, 'tablet', TABLET);
  await walkThrough(engine, browser, 'phone', PHONE);
  console.log(`${engine} walked through`);
  await browser.close();
}
assert.deepEqual(failures, [], `${failures.length} checks failed:\n${failures.join('\n')}`);
console.log('UI fixes of 1.0.1: green in Chromium, Firefox and WebKit, desktop, tablet and phone.');
