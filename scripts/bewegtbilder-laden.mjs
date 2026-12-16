// Kurze Bewegtbilder der Platzhalter beim Laden (Karte 23B1B90B): je Hauptansicht eine Aufnahme am Rechner (hell) und
// am Handy (dunkel), als animiertes WebP. Aufruf nur über scripts/bewegtbilder-laden.sh (setzt BASE, MAILPIT_API,
// OUT, VERWALTER_LINK, DB_CONTAINER, TMP). Braucht img2webp (libwebp). Nur Testdaten unter example.test.
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './browser-hilfen.mjs';
import { execFileSync } from 'node:child_process';
import { cpSync, mkdirSync, readFileSync, readdirSync } from 'node:fs';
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
// Keine Videoaufnahme (VP8 macht große Flächen fleckig und frisst feine Unterschiede), sondern Einzelbilder: Die
// Antwort der Zielseite wird festgehalten, damit der Platzhalter steht. Dann werden nur die Animationen der Platzhalter
// (platz-ein, platz-puls) angehalten und in festen Schritten von 1/15 s durchgeschaltet; jedes Bild ist ein verlustfreier
// Screenshot. Zum Schluss wird die Antwort freigegeben und der fertige Inhalt als letztes Bild gezeigt.
const BILDER_PRO_SEKUNDE = 15;
const DAUER = Number(process.env.DAUER ?? 4.8); // Standard: zwei Pulse (je 2,4 s)
const geraete = {
  rechner: { viewport: { width: 1100, height: 680 }, modus: 'light', dunkel: 'hell', mobil: false },
  handy: { viewport: { width: 390, height: 720 }, modus: 'dark', dunkel: 'dunkel', mobil: true },
};
const ansichten = [
  { name: 'uebersicht', ziel: ['link', 'Übersicht'], api: /\/verwaltung\/api\/uebersicht(\?|$)/ },
  { name: 'empfaenger', ziel: ['link', 'Empfänger'], api: /\/verwaltung\/api\/empfaenger(\?|$)/ },
  { name: 'einstellungen', ziel: ['link', 'Einstellungen'], api: /\/verwaltung\/api\/einstellungen(\?|$)/ },
  {
    // Warnungen sind im laufenden Betrieb der Normalfall; die Antwort wird dafür um zwei Warnungen ergänzt (Nachforderung f-c4b59d57).
    name: 'uebersicht-warnung',
    ziel: ['link', 'Übersicht'],
    api: /\/verwaltung\/api\/uebersicht(\?|$)/,
    angepasst: (d) => ({
      ...d,
      warnungen: [
        { art: 'unzustellbar', text: '2 Empfänger sind zurzeit nicht erreichbar.' },
        { art: 'wartet', text: 'Der Versand „Einladung zum Sommerfest“ wartet. Die Freigabe fehlt noch, der Versand läuft danach von selbst weiter.' },
      ],
    }),
  },
  { name: 'personen', ziel: ['link', 'Personen & Rechte'], api: /\/verwaltung\/api\/benutzer(\?|$)/ },
  { name: 'vorschau', ziel: ['versand'], api: /\/verwaltung\/api\/versaende\/vorschau(\?|$)/ },
];

// ANSICHTEN=einstellungen,uebersicht-warnung: nur diese aufnehmen (Standard: alle).
const nur = process.env.ANSICHTEN?.split(',');
for (const [gname, g] of Object.entries(geraete)) {
  for (const a of ansichten) {
    if (nur && !nur.includes(a.name)) continue;
    const ctx = await browser.newContext({
      storageState: zustand,
      viewport: g.viewport,
      colorScheme: g.modus,
      isMobile: g.mobil,
      hasTouch: g.mobil,
      locale: 'de-DE',
      timezoneId: 'Europe/Berlin',
    });
    await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), g.dunkel);
    const p = await ctx.newPage();
    await p.goto(`${BASE}/verwaltung/versaende`);
    await p.locator('h1', { hasText: 'Versände' }).waitFor();
    await warte(500);

    let frei;
    const tor = new Promise((ok) => (frei = ok));
    const halten = async (r) => {
      await tor;
      if (!a.angepasst) return void (await r.continue().catch(() => {}));
      const antwort = await r.fetch();
      const inhalt = JSON.stringify(a.angepasst(await antwort.json()));
      await r.fulfill({ status: antwort.status(), headers: { ...antwort.headers(), 'content-length': String(Buffer.byteLength(inhalt)) }, body: inhalt });
    };
    await p.route(a.api, halten);
    if (a.ziel[0] === 'versand') {
      await p.locator(`main a[href$="/versaende/${versand.id}"]`).first().click();
      // Die Vorschau liegt unter dem Formular: erst hinscrollen, sonst sieht man den Platzhalter nicht.
      await p.locator('#vorschau-titel').waitFor();
    } else {
      const menue = p.getByRole('button', { name: 'Navigation öffnen' });
      if (await menue.isVisible()) await menue.click();
      await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: a.ziel[1], exact: true }).click();
      await warte(600); // Schublade am Handy ist zu, bevor die Bilder entstehen
    }
    const platzhalter = p.getByTestId('platzhalter').first();
    await platzhalter.waitFor();
    // Erst jetzt (der Platzhalter macht die Seite lang genug) so scrollen, dass die Vorschau oben steht.
    // Die Kopfzeile klebt oben, deshalb noch ein Stück zurück, damit die Überschrift „Vorschau“ zu sehen ist.
    const zurVorschau = () =>
      p.evaluate(() => {
        const titel = document.getElementById('vorschau-titel');
        titel?.scrollIntoView({ block: 'start' });
        for (let e = titel; e; e = e.parentElement) if (e.scrollTop > 0) return void (e.scrollTop -= 72);
      });
    if (a.name === 'vorschau') await zurVorschau();
    await p.mouse.move(g.viewport.width - 2, g.viewport.height - 2);
    await warte(150);

    const dir = join(TMP, `bilder-${a.name}-${gname}`);
    mkdirSync(dir, { recursive: true });
    const dateien = [];
    const anzahl = Math.round(DAUER * BILDER_PRO_SEKUNDE);
    for (let i = 0; i < anzahl; i++) {
      await p.evaluate((ms) => {
        for (const an of document.getAnimations()) if (an.animationName?.startsWith('platz-')) { an.pause(); an.currentTime = ms; }
      }, (i * 1000) / BILDER_PRO_SEKUNDE);
      const datei = join(dir, `b${String(i).padStart(3, '0')}.png`);
      await p.screenshot({ path: datei, animations: 'allow' });
      dateien.push(datei);
    }
    // Das Einblenden des Inhalts (`inhalt-ein`) halten wir beim Eintreffen an, damit es als Einzelbild zu sehen ist.
    await p.evaluate(() => {
      window.__ein = [];
      new MutationObserver(() => {
        for (const an of document.getAnimations())
          if (an.animationName === 'inhalt-ein' && !window.__ein.includes(an)) { an.pause(); an.currentTime = 0; window.__ein.push(an); }
      }).observe(document.body, { childList: true, subtree: true });
    });
    frei();
    // Erst abmelden, wenn der Inhalt da ist: Sonst scheitert das Beantworten einer angepassten Antwort.
    await p.getByTestId('platzhalter').first().waitFor({ state: 'detached' });
    await p.unroute(a.api, halten);
    if (a.name === 'vorschau') await p.frameLocator('iframe').getByRole('heading', { name: 'Einladung zum Sommerfest' }).waitFor();
    // Halb und ganz eingeblendet (nur, wenn es das Einblenden gibt: ältere Stände haben es nicht).
    const einBilder = [];
    if (await p.evaluate(() => window.__ein.length > 0)) {
      for (const ms of [0, 100]) {
        await p.evaluate((t) => window.__ein.forEach((an) => (an.currentTime = t)), ms);
        const d = join(dir, `ein${ms}.png`);
        await p.screenshot({ path: d, animations: 'allow' });
        einBilder.push(d);
      }
      await p.evaluate(() => window.__ein.forEach((an) => an.finish()));
    }
    await warte(500);
    if (a.name === 'vorschau') await zurVorschau();
    await warte(100);
    const fertig = join(dir, 'fertig.png');
    await p.screenshot({ path: fertig });
    await ctx.close();

    // FRAMES: die Einzelbilder zusätzlich behalten (für den Vergleich vorher/nachher, scripts/bewegtbilder-vergleich.mjs).
    if (process.env.FRAMES) cpSync(dir, join(process.env.FRAMES, `${a.name}-${gname}-${g.dunkel}`), { recursive: true });
    const ziel = join(OUT, `laden-${a.name}-${gname}-${g.dunkel}.webp`);
    execFileSync('img2webp', ['-loop', '0', '-lossless', '-d', String(Math.round(1000 / BILDER_PRO_SEKUNDE)), ...dateien, '-d', '100', ...einBilder, '-d', '1800', fertig, '-o', ziel]);
    console.log(`  ${ziel}`);
  }
}
await browser.close();
