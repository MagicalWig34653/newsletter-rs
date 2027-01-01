// Shared helpers of the browser scripts (pictures and E2E): confirmation before mails, Mailpit, passkey, theme,
// picture.

import dgram from 'node:dgram';
import { readFileSync } from 'node:fs';

// Browser scripts that do not want to show the confirmation before a mail answer it with "Ja": every changing
// request of the page goes to the administration with the header `X-Mail-Bestaetigt: ja` (as after "Ja, senden").
// With `zustand.zeigen = true` the confirmation stays, so the tests check the dialog itself.
// Calls through `context.request` do not go through the page; they set the header themselves.
export function mailJa(browser, zustand = { zeigen: false }) {
  const neu = browser.newContext.bind(browser);
  browser.newContext = async (...args) => {
    const ctx = await neu(...args);
    await ctx.route('**/admin/api/**', (route) => {
      const r = route.request();
      const headers = zustand.zeigen || r.method() !== 'POST' ? undefined : { ...r.headers(), 'x-mail-bestaetigt': 'ja' };
      // A request that another handler or a removed route already answered must not end the whole script.
      return route.continue({ headers }).catch((e) => {
        if (!e.message.includes('Route is already handled')) throw e;
      });
    });
    return ctx;
  };
  return zustand;
}

export const warte = (ms) => new Promise((r) => setTimeout(r, ms));

/** Access to the mails in Mailpit (`api` = its address). */
export function postfach(api) {
  const mailListe = async (to, subject) => {
    const sr = await (await fetch(`${api}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)).json();
    return (sr.messages ?? []).filter((x) => x.Subject.includes(subject));
  };
  /** Text of the newest mail to `to` with `subject`; with `nach` only one with a different ID. */
  const mail = async (to, subject, nach = new Set()) => {
    for (let i = 0; i < 200; i++) {
      const m = (await mailListe(to, subject)).find((x) => !nach.has(x.ID));
      if (m) return (await (await fetch(`${api}/api/v1/message/${m.ID}`)).json()).Text;
      await warte(100);
    }
    throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
  };
  const bekannte = async (to, subject) => new Set((await mailListe(to, subject)).map((x) => x.ID));
  return { mail, bekannte };
}

export function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+(?:\\.\\d+)?`));
  if (!m) throw new Error(`kein Link ${path} in:\n${text}`);
  return m[0];
}

/** Virtual authenticator (CDP WebAuthn) for a page, like a device with a fingerprint reader. */
export async function authenticator(p, schluessel = [], geprueft = true) {
  // The virtual authenticator would pick an offered passkey at once, so these scripts use the button.
  await p.addInitScript(() => (window.PublicKeyCredential && (window.PublicKeyCredential.isConditionalMediationAvailable = async () => false)));
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: geprueft, automaticPresenceSimulation: true },
  });
  for (const credential of schluessel) await cdp.send('WebAuthn.addCredential', { authenticatorId, credential });
  return async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
}

/** Create a passkey through the setup link; returns access to the keys like `authenticator`. */
export async function passkeyEinrichten(s, url) {
  const schluessel = await authenticator(s);
  await s.goto(url);
  // Whoever may take a password chooses the way first.
  await s.getByRole('button', { name: /^Passkey/ }).first().waitFor();
  if (await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
  await s.getByRole('button', { name: 'Passkey einrichten' }).click();
  await s.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  return schluessel;
}

/** Calls to the administration with the context's session; `vorher` runs before every change. */
export async function verwaltungsApi(ctx, base, vorher = () => {}) {
  const rq = ctx.request;
  const { csrf } = await (await rq.get(`${base}/admin/api/session`)).json();
  const post = async (pfad, data = {}, kopf = {}) => {
    vorher();
    const a = await rq.post(`${base}/admin/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: base, 'X-Mail-Bestaetigt': 'ja', ...kopf } });
    if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
    return a.json();
  };
  const get = async (pfad) => (await rq.get(`${base}/admin/api/${pfad}`)).json();
  return { rq, post, get };
}

/** New page in theme `modus` (light/dark) and device (`handy` or desktop) with a German interface. */
export async function darstellung(browser, modus, geraet, viewport, storageState) {
  const handy = geraet === 'handy';
  const ctx = await browser.newContext({
    colorScheme: modus === 'dunkel' ? 'dark' : 'light',
    viewport,
    deviceScaleFactor: handy ? 2 : 1,
    isMobile: handy,
    hasTouch: handy,
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    storageState,
  });
  await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), modus);
  return ctx.newPage();
}

/** Appends the line `text` BELOW the saved screenshot, so it never covers the page. */
async function captionBelow(p, file, text) {
  const png = readFileSync(file);
  const ratio = await p.evaluate(() => window.devicePixelRatio);
  const width = png.readUInt32BE(16) / ratio;
  const ctx = await p.context().browser().newContext({ viewport: { width, height: 100 }, deviceScaleFactor: ratio });
  const page = await ctx.newPage();
  await page.setContent('<body style="margin:0"><img style="display:block;width:100%"><p style="margin:0;font:14px system-ui;padding:8px 12px;background:#0054a3;color:#fff;text-align:center"></p>');
  await page.locator('img').evaluate((img, src) => { img.src = src; return img.decode(); }, `data:image/png;base64,${png.toString('base64')}`);
  await page.locator('p').evaluate((e, t) => { e.textContent = t; }, text);
  await page.screenshot({ path: file, fullPage: true });
  await ctx.close();
}

// The admin theme follows the media query asynchronously and animates its color changes.
export async function setScreenshotColorScheme(page, colorScheme) {
  await page.emulateMedia({ colorScheme });
  await page.waitForFunction((dark) => (
    document.documentElement.classList.contains('dark') === dark &&
    !document.getAnimations().some((animation) => animation instanceof CSSTransition && animation.playState === 'running')
  ), colorScheme === 'dark');
}

// A Linux browser sets text wider and higher than a Mac does, so layouts are checked a second time in a wide font.
const WIDE_FONT = '* { font-family: Verdana, "DejaVu Sans", sans-serif !important; }';
export async function useWideFont(page) {
  await page.evaluate(async (css) => {
    const sheet = new CSSStyleSheet(); // an inserted <style> would be blocked by the content security policy
    sheet.replaceSync(css);
    document.adoptedStyleSheets = [...document.adoptedStyleSheets, sheet];
    await document.fonts.ready;
    // Two frames: size observers (the mail view) react after the new layout.
    await new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)));
  }, WIDE_FONT);
}

/**
 * Screenshot without focus and hover (unless `behalten`). `voll`: whole page, else window only; `caption`: line
 * below.
 */
export async function foto(p, file, { voll, handy, caption, behalten }) {
  // `behalten`: focus and mouse stay where they are (a tooltip should be in the picture).
  if (!behalten) await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  // Move the mouse out of the picture: otherwise the last clicked button shows its hover state (looks grey in dark
  // mode).
  if (!handy && !behalten) { const v = p.viewportSize(); await p.mouse.move(v.width - 2, v.height - 2); }
  const vp = p.viewportSize();
  if (voll) {
    // Whole page: window as tall as the content so that fixed parts (sidebar) reach the bottom.
    const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
    if (hoehe > vp.height) await p.setViewportSize({ width: vp.width, height: hoehe });
    await p.waitForTimeout(150);
  }
  await p.screenshot({ path: file, animations: 'disabled' });
  if (voll) await p.setViewportSize(vp);
  if (caption) await captionBelow(p, file, caption);
  console.log('  ' + file);
}

/** The main menu as [group heading, entry names] pairs; '' for the entry above the groups. */
export const menuOf = (page) => page.getByRole('navigation', { name: 'Hauptnavigation' }).locator(':scope > div')
  .evaluateAll((groups) => groups.map((g) => [g.getAttribute('aria-label') ?? '', [...g.querySelectorAll('a')].map((a) => a.textContent.trim())]));

/**
 * A DNS server on 127.0.0.1 answering TXT, MX, A and CNAME from `records` (`'TXT name': [values]`), read anew for every
 * question; other names do not exist. With the key `DOWN` every question ends in a server failure. The program asks
 * it via NEWSLETTER_DNS_SERVER (E2E build only).
 */
export async function fakeDns(port, records) {
  const TXT = 16;
  const MX = 15;
  const CNAME = 5;
  const wireName = (name) => Buffer.concat([...name.split('.').filter(Boolean).map((l) => Buffer.concat([Buffer.from([l.length]), Buffer.from(l)])), Buffer.from([0])]);
  const u16 = (n) => Buffer.from([n >> 8, n & 0xff]);
  const dns = dgram.createSocket('udp4');
  dns.on('message', (q, peer) => {
    let i = 12;
    const labels = [];
    while (q[i] !== 0) {
      labels.push(q.subarray(i + 1, i + 1 + q[i]).toString().toLowerCase());
      i += 1 + q[i];
    }
    const kind = q.readUInt16BE(i + 1);
    const name = labels.join('.');
    const down = 'DOWN' in records;
    const prefix = { [TXT]: 'TXT', [MX]: 'MX', [1]: 'A', [CNAME]: 'CNAME' }[kind] ?? '';
    const answers = down ? [] : (records[`${prefix} ${name}`] ?? []);
    const exists = Object.keys(records).some((k) => k.endsWith(` ${name}`));
    const body = answers.map((value) => {
      let data;
      if (kind === MX) {
        const [preference, host] = value.split(' ');
        data = Buffer.concat([u16(Number(preference)), wireName(host)]);
      } else if (kind === CNAME) {
        data = wireName(value);
      } else if (kind === 1) {
        data = Buffer.from(value.split('.').map(Number));
      } else {
        // A TXT string holds at most 255 bytes; long values (DKIM keys) come in pieces, as real DNS servers send them.
        data = Buffer.concat(value.match(/[^]{1,255}/g).map((piece) => Buffer.concat([Buffer.from([piece.length]), Buffer.from(piece)])));
      }
      return Buffer.concat([Buffer.from([0xc0, 0x0c]), u16(kind), Buffer.from([0, 1, 0, 0, 0, 0]), u16(data.length), data]);
    });
    const head = Buffer.concat([q.subarray(0, 2), Buffer.from([0x81, down ? 0x82 : exists ? 0x80 : 0x83, 0, 1]), u16(answers.length), Buffer.from([0, 0, 0, 0])]);
    dns.send(Buffer.concat([head, q.subarray(12, i + 5), ...body]), peer.port, peer.address);
  });
  await new Promise((done) => dns.bind(Number(port), '127.0.0.1', done));
  return dns;
}

// ---- The draft view shows only the next step (card BB05585F): the rest is in "⋯" and under "Erweitert".

/** Opens "⋯" of the page and chooses the entry `name` (a button or a link). */
export async function fromMenu(p, name) {
  await p.getByRole('button', { name: 'Mehr', exact: true }).click();
  const menu = p.getByTestId('more-menu');
  const exact = typeof name === 'string';
  await menu.getByRole('button', { name, exact }).or(menu.getByRole('link', { name, exact })).click();
}

/** The text version of the open draft, unfolded first where it is folded away. */
export async function plainVersion(p) {
  const box = p.getByRole('textbox', { name: 'Fassung ohne Gestaltung', exact: true });
  const more = p.getByRole('button', { name: /^Erweitert: Fassung ohne Gestaltung/ });
  await more.or(box).first().waitFor();
  if (!(await box.isVisible())) await more.click();
  await box.waitFor();
  return box;
}

/** The view `name` of the mail ("HTML", "Text ändern", "Vorschau", "Gestalten"). In a draft the other views are in "⋯"
 *  and "Zurück zur Mail" leads back; the pages for mails to readers keep their switch. */
export async function mailView(p, name) {
  const toggle = p.getByTestId('mail-editor').getByRole('group', { name: 'Art' }).getByRole('button', { name, exact: true });
  const back = p.getByTestId('mail-editor').getByRole('button', { name: 'Zurück zur Mail' });
  const more = p.getByRole('button', { name: 'Mehr', exact: true });
  await p.getByTestId('mail-editor').waitFor();
  await toggle.or(more).first().waitFor();
  if (await toggle.isVisible()) return toggle.click();
  if (name !== 'Gestalten') return fromMenu(p, name);
  if (await back.isVisible()) await back.click();
}

/** The names of the entries in "⋯". */
export async function menuEntries(p) {
  await p.getByRole('button', { name: 'Mehr', exact: true }).click();
  const menu = p.getByTestId('more-menu');
  await menu.waitFor();
  const names = (await menu.locator('button, a').allInnerTexts()).map((t) => t.trim());
  await p.keyboard.press('Escape');
  return names;
}

/** Shows the mail at the width of a phone ("Handy") or of a computer ("Rechner"). */
export async function mailWidth(p, name) {
  const toggle = p.getByTestId('mail-editor').getByRole('button', { name, exact: true });
  if (await toggle.isVisible()) return toggle.click();
  await p.getByRole('button', { name: 'Mehr', exact: true }).click();
  const entry = p.getByTestId('more-menu').getByRole('button', { name: `Ansicht am ${name}`, exact: true });
  // Only the other width is offered.
  if (await entry.isVisible()) await entry.click();
  else await p.keyboard.press('Escape');
}

/** Opens the choice of blocks at the end of the mail; in a draft it is not on the page before "+ Baustein". */
export async function blockPalette(p) {
  const palette = p.getByTestId('block-palette');
  const add = p.getByRole('button', { name: 'Baustein am Ende einfügen' }).or(p.getByRole('button', { name: 'Baustein hinzufügen' }));
  await palette.or(add).first().waitFor();
  if (!(await palette.isVisible())) await add.last().click();
  return palette;
}
