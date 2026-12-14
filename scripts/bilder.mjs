// Erzeugt Screenshots aller Seitenzustände (hell/dunkel, Desktop/Handy).
// Aufruf nur über scripts/bilder.sh (setzt BASE, MAILPIT_API, OUT).
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const BASE = process.env.BASE;
const API = process.env.MAILPIT_API;
const OUT = process.env.OUT;
mkdirSync(OUT, { recursive: true });

const DESKTOP = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };
const schemes = { hell: 'light', dunkel: 'dark' };

let ip = 1;
const browser = await chromium.launch();
mailJa(browser);

async function neueSeite(scheme, viewport) {
  const ctx = await browser.newContext({
    colorScheme: scheme,
    viewport,
    deviceScaleFactor: viewport === HANDY ? 2 : 1,
    locale: 'de-DE',
    extraHTTPHeaders: { 'X-Forwarded-For': `198.51.100.${ip++}` },
  });
  return ctx.newPage();
}

async function bild(page, name, titel) {
  await page.locator('h1', { hasText: titel }).waitFor();
  await page.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  const file = join(OUT, `${name}.png`);
  await page.screenshot({ path: file, fullPage: true, animations: 'disabled' });
  console.log('  ' + file);
}

let n = 0;
const addr = (tag) => `bilder-${tag}-${Date.now().toString(36)}-${n++}@example.test`;

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 100; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject.startsWith(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Mail ${subject} an ${to} nicht gefunden`);
}

function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`));
  if (!m) throw new Error(`kein Link ${path} in:\n${text}`);
  return m[0];
}

async function bestaetigungsLink(page) {
  const email = addr('b');
  const r = await page.request.post(`${BASE}/api/anmelden`, { data: { email, einwilligung: true, quelle: 'bilder' } });
  if (r.status() !== 200) throw new Error(`Anmeldung: ${r.status()}`);
  return { email, url: link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen') };
}

// Unbekannte Seite, Drosselung (Anmeldung und Abmelde-Link) und Störung; jede Serie mit eigener Absender-IP.
async function sonderfaelle(scheme, viewport, suffix) {
  const u = await neueSeite(scheme, viewport);
  await u.goto(`${BASE}/gibtsnicht`);
  await bild(u, `seite-unbekannt-${suffix}`, 'Seite nicht gefunden');

  // Zu viele Versuche: die Grenze von dieser Absender-IP aus ausschöpfen, dann über die Seite anmelden.
  const d = await neueSeite(scheme, viewport);
  for (let i = 0; i < 5; i++) {
    await d.request.post(`${BASE}/api/anmelden`, { data: { email: addr('viel'), einwilligung: true } });
  }
  await d.goto(`${BASE}/anmelden`);
  await d.fill('#email', addr('drosselung'));
  await d.click('#einwilligung');
  await d.click('button[type=submit]');
  await bild(d, `drosselung-${suffix}`, 'Einen Moment bitte');

  // Zu viele Anfragen nach einem neuen Abmelde-Link (eigener Zähler).
  const da = await neueSeite(scheme, viewport);
  for (let i = 0; i < 5; i++) {
    await da.request.post(`${BASE}/api/abmeldelink`, { data: { email: addr('viel') } });
  }
  await da.goto(`${BASE}/abmelden`);
  await da.fill('#email', addr('drosselung'));
  await da.click('button[type=submit]');
  await bild(da, `abmeldelink-drosselung-${suffix}`, 'Einen Moment bitte');

  // Störung (z. B. Datenbank weg): Ein Versandfehler zeigt sie nicht mehr (die Mail geht im Hintergrund
  // raus), daher liefert hier der Browser selbst die Antwort des Programms bei einem Datenbankfehler.
  const s = await neueSeite(scheme, viewport);
  await s.route('**/api/anmelden', (r) =>
    r.fulfill({ status: 503, contentType: 'application/json', body: JSON.stringify({ fehler: 'stoerung' }) }),
  );
  await s.goto(`${BASE}/anmelden`);
  await s.fill('#email', addr('stoerung'));
  await s.click('#einwilligung');
  await s.click('button[type=submit]');
  await bild(s, `stoerung-${suffix}`, 'Das hat leider nicht geklappt');
}

for (const [label, scheme] of Object.entries(schemes)) {
  console.log(`${label}:`);
  const p = await neueSeite(scheme, DESKTOP);

  await p.goto(`${BASE}/anmelden`);
  await bild(p, `anmelden-${label}`, 'Newsletter');

  await p.fill('#email', 'keine-adresse');
  await p.click('#einwilligung');
  await p.$eval('form', (f) => (f.noValidate = true));
  await p.click('button[type=submit]');
  await p.locator('#fehler').waitFor();
  await bild(p, `anmelden-fehler-${label}`, 'Newsletter');

  await p.fill('#email', addr('danke'));
  await p.click('button[type=submit]');
  await bild(p, `anmelden-danke-${label}`, 'Bitte prüfen Sie Ihr Postfach');

  const { email, url } = await bestaetigungsLink(p);
  await p.goto(url);
  await bild(p, `bestaetigen-${label}`, 'Anmeldung bestätigen');
  await p.click('button[type=submit]');
  await bild(p, `bestaetigt-${label}`, 'Sie sind angemeldet');

  await p.goto(url);
  await bild(p, `link-ungueltig-${label}`, 'Dieser Link ist nicht mehr gültig');

  const ab = link(await mail(email, 'Willkommen'), '/abmelden');
  await p.goto(ab);
  await bild(p, `abmelden-${label}`, 'Newsletter abbestellen');
  await p.click('button[type=submit]');
  await bild(p, `abgemeldet-${label}`, 'Sie sind abgemeldet');

  await p.goto(`${BASE}/abmelden?token=gibtsnicht`);
  await bild(p, `abmeldelink-ungueltig-${label}`, 'Dieser Link ist nicht mehr gültig');
  await p.fill('#email', email);
  await p.click('button[type=submit]');
  await bild(p, `abmeldelink-danke-${label}`, 'Bitte prüfen Sie Ihr Postfach');

  await sonderfaelle(scheme, DESKTOP, label);
  await sonderfaelle(scheme, HANDY, `${label}-handy`);

  const h = await neueSeite(scheme, HANDY);
  await h.goto(`${BASE}/anmelden`);
  await bild(h, `anmelden-${label}-handy`, 'Newsletter');
  await h.fill('#email', addr('danke'));
  await h.click('#einwilligung');
  await h.click('button[type=submit]');
  await bild(h, `anmelden-danke-${label}-handy`, 'Bitte prüfen Sie Ihr Postfach');
  const b2 = await bestaetigungsLink(h);
  await h.goto(b2.url);
  await bild(h, `bestaetigen-${label}-handy`, 'Anmeldung bestätigen');
  await h.click('button[type=submit]');
  await bild(h, `bestaetigt-${label}-handy`, 'Sie sind angemeldet');
  await h.goto(link(await mail(b2.email, 'Willkommen'), '/abmelden'));
  await bild(h, `abmelden-${label}-handy`, 'Newsletter abbestellen');
  await h.click('button[type=submit]');
  await bild(h, `abgemeldet-${label}-handy`, 'Sie sind abgemeldet');
  await h.goto(`${BASE}/abmelden?token=gibtsnicht`);
  await bild(h, `abmeldelink-ungueltig-${label}-handy`, 'Dieser Link ist nicht mehr gültig');
}

await browser.close();
