// Gemeinsame Hilfen der Browser-Skripte (Bilder und E2E): Rückfrage vor Mails, Mailpit, Passkey, Darstellung, Bild.

import dgram from 'node:dgram';
import { readFileSync } from 'node:fs';

// Browser-Skripte, die nicht die Rückfrage vor einer Mail zeigen wollen, beantworten sie mit „Ja“: Jede ändernde
// Anfrage der Seite geht mit der Kopfzeile `X-Mail-Bestaetigt: ja` an die Verwaltung (wie nach „Ja, senden“).
// Mit `zustand.zeigen = true` bleibt die Rückfrage stehen, so prüfen die Tests den Dialog selbst.
// Aufrufe über `context.request` laufen nicht über die Seite; sie setzen die Kopfzeile selbst.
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

/** Zugriff auf die Mails in Mailpit (`api` = dessen Adresse). */
export function postfach(api) {
  const mailListe = async (to, subject) => {
    const sr = await (await fetch(`${api}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)).json();
    return (sr.messages ?? []).filter((x) => x.Subject.includes(subject));
  };
  /** Text der neuesten Mail an `to` mit `subject`; mit `nach` nur eine mit anderer ID. */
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

/** Virtueller Authenticator (CDP WebAuthn) für eine Seite, wie ein Gerät mit Fingerabdruck. */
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

/** Passkey über den Einrichtungslink anlegen; liefert wie `authenticator` den Zugriff auf die Schlüssel. */
export async function passkeyEinrichten(s, url) {
  const schluessel = await authenticator(s);
  await s.goto(url);
  // Wer ein Passwort nehmen darf, wählt zuerst den Weg.
  await s.getByRole('button', { name: /^Passkey/ }).first().waitFor();
  if (await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
  await s.getByRole('button', { name: 'Passkey einrichten' }).click();
  await s.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  return schluessel;
}

/** Aufrufe der Verwaltung mit der Sitzung des Kontexts; `vorher` läuft vor jeder Änderung. */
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

/** Neue Seite in Darstellung `modus` (hell/dunkel) und Gerät (`handy` oder Rechner) mit deutscher Oberfläche. */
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

/** Bildschirmfoto ohne Fokus und Hover (außer `behalten`). `voll`: ganze Seite, sonst nur das Fenster; `caption`: Zeile darunter. */
export async function foto(p, file, { voll, handy, caption, behalten }) {
  // `behalten`: Fokus und Maus bleiben, wo sie sind (ein Tooltip soll im Bild stehen).
  if (!behalten) await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  // Maus aus dem Bild: sonst zeigt der zuletzt geklickte Knopf seinen Hover-Zustand (wirkt im Dunkeln grau).
  if (!handy && !behalten) { const v = p.viewportSize(); await p.mouse.move(v.width - 2, v.height - 2); }
  const vp = p.viewportSize();
  if (voll) {
    // Ganze Seite: Fenster so hoch wie der Inhalt, damit feste Teile (Seitenleiste) bis unten reichen.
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
 * A DNS server on 127.0.0.1 answering TXT and MX from `records` (`'TXT name': [values]`), read anew for every
 * question; other names do not exist. The program asks it via NEWSLETTER_DNS_SERVER (E2E build only).
 */
export async function fakeDns(port, records) {
  const TXT = 16;
  const MX = 15;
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
    const answers = records[`${kind === TXT ? 'TXT' : kind === MX ? 'MX' : ''} ${name}`] ?? [];
    const exists = Object.keys(records).some((k) => k.endsWith(` ${name}`));
    const body = answers.map((value) => {
      let data;
      if (kind === MX) {
        const [preference, host] = value.split(' ');
        data = Buffer.concat([u16(Number(preference)), wireName(host)]);
      } else {
        // A TXT string holds at most 255 bytes; long values (DKIM keys) come in pieces, as real DNS servers send them.
        data = Buffer.concat(value.match(/[^]{1,255}/g).map((piece) => Buffer.concat([Buffer.from([piece.length]), Buffer.from(piece)])));
      }
      return Buffer.concat([Buffer.from([0xc0, 0x0c]), u16(kind), Buffer.from([0, 1, 0, 0, 0, 0]), u16(data.length), data]);
    });
    const head = Buffer.concat([q.subarray(0, 2), Buffer.from([0x81, exists ? 0x80 : 0x83, 0, 1]), u16(answers.length), Buffer.from([0, 0, 0, 0])]);
    dns.send(Buffer.concat([head, q.subarray(12, i + 5), ...body]), peer.port, peer.address);
  });
  await new Promise((done) => dns.bind(Number(port), '127.0.0.1', done));
  return dns;
}
