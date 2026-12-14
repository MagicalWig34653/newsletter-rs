// Kurze Bewegtbilder der Platzhalter beim Laden (Karte 23B1B90B): je Hauptansicht eine Aufnahme am Rechner (hell) und
// am Handy (dunkel), als animiertes WebP. Aufruf nur über scripts/bewegtbilder-laden.sh (setzt BASE, MAILPIT_API,
// OUT, VERWALTER_LINK, DB_CONTAINER, TMP). Braucht ffmpeg und img2webp (libwebp). Nur Testdaten unter example.test.
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync, readdirSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const { BASE, MAILPIT_API: API, OUT, VERWALTER_LINK, DB_CONTAINER, TMP } = process.env;
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
mkdirSync(OUT, { recursive: true });
const warte = (ms) => new Promise((r) => setTimeout(r, ms));
const sql = (befehl) => execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', '-ptestpw', 'bewegt', '-e', befehl]);

const browser = await chromium.launch({ args: ['--lang=de-DE'] });
mailJa(browser);

// ---------------------------------------------------------------- Testdaten
const daten = await browser.newContext();
const erste = await daten.newPage();
const cdp = await daten.newCDPSession(erste);
await cdp.send('WebAuthn.enable');
await cdp.send('WebAuthn.addVirtualAuthenticator', {
  options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
});
await erste.goto(VERWALTER_LINK);
await erste.getByRole('button', { name: 'Passkey einrichten' }).click();
await erste.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
const rq = daten.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
const post = async (pfad, data = {}) => {
  sql('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE, 'X-Mail-Bestaetigt': 'ja' } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};
await post('mandanten/1', { name: 'Beispielpraxis' });
const datei = (art, name) => ({ art, name, inhalt: readFileSync(join(FIXTURES, name), 'utf8') });
await post('import', {
  dateien: [datei('angemeldet', 'angemeldet.csv'), datei('abgemeldet', 'abgemeldet.csv'), datei('bereinigt', 'bereinigt.csv')],
  zeitzone: 'Europe/Berlin',
  ausfuehren: true,
});
const versand = await post('versaende', {
  betreff: 'Einladung zum Sommerfest',
  text: 'Guten Tag,\n\nam 12. Juli feiern wir unser Sommerfest im Garten der Beispielpraxis. Wir freuen uns auf Sie!\n\nFreundliche Grüße\nIhre Beispielpraxis',
  html: '<!doctype html><html lang="de"><head><meta charset="utf-8"><style>body{font-family:Arial,sans-serif;color:#1f2933}.k{max-width:600px;margin:0 auto;padding:24px}.band{background:#0054a3;color:#fff;padding:16px}</style></head><body><div class="k"><div class="band"><h1>Einladung zum Sommerfest</h1></div><p>Am 12. Juli feiern wir im Garten der Beispielpraxis. Wir freuen uns auf Sie!</p></div></body></html>',
});
const zustand = await daten.storageState();
await erste.close();

// ---------------------------------------------------------------- Aufnahmen
// Jede Aufnahme: Startseite laden, die Antwort der Zielseite festhalten, hinklicken, ca. 2,6 s Platzhalter zeigen,
// freigeben, Inhalt kurz stehen lassen. Der Anfang (Seite wird aufgebaut) wird abgeschnitten.
const geraete = {
  rechner: { viewport: { width: 1100, height: 680 }, modus: 'light', dunkel: 'hell', mobil: false },
  handy: { viewport: { width: 390, height: 720 }, modus: 'dark', dunkel: 'dunkel', mobil: true },
};
const ansichten = [
  { name: 'uebersicht', start: '/versaende', ziel: ['link', 'Übersicht'], api: /\/verwaltung\/api\/uebersicht(\?|$)/ },
  { name: 'empfaenger', start: '/versaende', ziel: ['link', 'Empfänger'], api: /\/verwaltung\/api\/empfaenger(\?|$)/ },
  { name: 'einstellungen', start: '/versaende', ziel: ['link', 'Einstellungen'], api: /\/verwaltung\/api\/einstellungen(\?|$)/ },
  { name: 'vorschau', start: '/versaende', ziel: ['versand'], api: /\/verwaltung\/api\/versaende\/vorschau(\?|$)/ },
];

for (const [gname, g] of Object.entries(geraete)) {
  for (const a of ansichten) {
    const dir = join(TMP, `video-${a.name}-${gname}`);
    const ctx = await browser.newContext({
      storageState: zustand,
      viewport: g.viewport,
      colorScheme: g.modus,
      isMobile: g.mobil,
      hasTouch: g.mobil,
      locale: 'de-DE',
      timezoneId: 'Europe/Berlin',
      recordVideo: { dir, size: g.viewport },
    });
    await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), g.dunkel === 'hell' ? 'hell' : 'dunkel');
    const p = await ctx.newPage();
    const t0 = Date.now();
    await p.goto(`${BASE}/verwaltung${a.start}`);
    await p.locator('h1', { hasText: 'Versände' }).waitFor();
    await warte(500);
    const anfang = (Date.now() - t0) / 1000 - 0.3;

    let frei;
    const tor = new Promise((ok) => (frei = ok));
    const halten = async (r) => {
      await tor;
      await r.continue().catch(() => {});
    };
    await p.route(a.api, halten);
    if (a.ziel[0] === 'versand') {
      await p.locator(`main a[href$="/versaende/${versand.id}"]`).first().click();
    } else {
      const menue = p.getByRole('button', { name: 'Navigation öffnen' });
      if (await menue.isVisible()) await menue.click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: a.ziel[1], exact: true }).click();
      if (await menue.isVisible()) await p.keyboard.press('Escape').catch(() => {});
    }
    await p.getByTestId('platzhalter').first().waitFor();
    await warte(2600);
    frei();
    await p.unroute(a.api, halten);
    await p.getByTestId('platzhalter').first().waitFor({ state: 'detached' });
    await warte(1400);
    const ende = (Date.now() - t0) / 1000;
    await ctx.close();

    const [webm] = readdirSync(dir).filter((f) => f.endsWith('.webm'));
    const quelle = join(dir, webm);
    const ziel = join(OUT, `laden-${a.name}-${gname}-${g.dunkel}.webp`);
    // 12 Bilder/s, nur der Teil ab dem Klick. ffmpeg hat hier keinen WebP-Encoder: Einzelbilder, dann img2webp (Schleife,
    // damit man das Einfliegen und Pulsieren mehrfach sieht).
    const bilder = join(dir, 'bilder');
    mkdirSync(bilder);
    execFileSync('ffmpeg', ['-y', '-v', 'error', '-ss', String(Math.max(0, anfang)), '-t', String(ende - anfang), '-i', quelle,
      '-vf', `fps=12${gname === 'rechner' ? ',scale=880:-2' : ''}`, join(bilder, 'b%03d.png')]);
    const reihe = readdirSync(bilder).sort().map((f) => join(bilder, f));
    execFileSync('img2webp', ['-loop', '0', '-lossy', '-q', '70', '-d', '83', ...reihe, '-o', ziel]);
    console.log(`  ${ziel}`);
  }
}
await browser.close();
