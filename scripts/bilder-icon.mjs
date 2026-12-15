// Bilder zum Newsletter-Icon oben links (Seitenleiste am Rechner, Kopfleiste und Schublade am Handy; hell und dunkel).
// Aufruf nur über scripts/bilder-icon.sh (setzt BASE, MAILPIT_API, OUT, VERWALTER_LINK, DB_CONTAINER).
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const { BASE, MAILPIT_API: API, OUT, VERWALTER_LINK, DB_CONTAINER } = process.env;
const STATE = undefined;
const TEIL = '1';
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
mkdirSync(OUT, { recursive: true });
const sql = (befehl) => execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', '-ptestpw', 'bilder', '-e', befehl]);
const bestaetigungFrisch = () => sql('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
const CHEF = 'chef@example.test';
const warte = (ms) => new Promise((r) => setTimeout(r, ms));
const browser = await chromium.launch({ args: ['--lang=de-DE'] });
mailJa(browser);

async function mail(to, subject, nach = new Set()) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 200; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = (sr.messages ?? []).find((x) => x.Subject.includes(subject) && !nach.has(x.ID));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await warte(100);
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}
const bekannte = async (to, subject) => {
  const sr = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)).json();
  return new Set((sr.messages ?? []).filter((x) => x.Subject.includes(subject)).map((x) => x.ID));
};
const link = (text, path) => text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`))[0];

async function authenticator(p) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  const { authenticatorId } = await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
  return async () => (await cdp.send('WebAuthn.getCredentials', { authenticatorId })).credentials;
}

// Teil 1: Verwalter richtet seinen Passkey ein und die Sitzung wird gemerkt; Teil 2 meldet sich damit wieder an.
let daten;
if (TEIL === '1') {
  daten = await browser.newContext();
  const ersteSeite = await daten.newPage();
  await authenticator(ersteSeite);
  await ersteSeite.goto(VERWALTER_LINK);
  await ersteSeite.getByRole('button', { name: 'Passkey einrichten' }).click();
  await ersteSeite.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  await ersteSeite.close();
} else daten = await browser.newContext({ storageState: STATE });
const rq = daten.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
const post = async (pfad, data = {}) => {
  bestaetigungFrisch();
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE, 'X-Mail-Bestaetigt': 'ja' } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};
const get = async (pfad) => (await rq.get(`${BASE}/verwaltung/api/${pfad}`)).json();
if (TEIL === '1') await post('mandanten/1', { name: 'Beispielpraxis' });
const zustand = await daten.storageState({ path: STATE });

// ---------------------------------------------------------------- Bilder
const RECHNER = { width: 1280, height: 800 };
const HANDY = { width: 390, height: 844 };
const geraete = { rechner: RECHNER, handy: HANDY };
const modi = { hell: 'light', dunkel: 'dark' };
const h1 = (p, t) => p.locator('h1').filter({ hasText: t }).first().waitFor();
const geh = async (p, pfad, titel) => {
  await p.goto(`${BASE}/verwaltung${pfad}`);
  await h1(p, titel);
};

async function kontext(modus, geraet) {
  const ctx = await browser.newContext({
    colorScheme: modi[modus],
    viewport: geraete[geraet],
    deviceScaleFactor: geraet === 'handy' ? 2 : 1,
    isMobile: geraet === 'handy',
    hasTouch: geraet === 'handy',
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    storageState: zustand,
  });
  await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), modus);
  return ctx.newPage();
}


for (const m of Object.keys(modi)) {
  for (const g of Object.keys(geraete)) {
    const p = await kontext(m, g);
    await geh(p, '/', 'Übersicht');
    await p.waitForTimeout(400);
    await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
    const datei = (n) => join(OUT, `${n}-${m}-${g}.png`);
    if (g === 'rechner') {
      await p.screenshot({ path: datei('icon-oben-links'), animations: 'disabled' });
    } else {
      await p.screenshot({ path: datei('icon-kopfleiste'), animations: 'disabled' });
      await p.getByRole('button', { name: 'Navigation öffnen' }).click();
      await p.waitForTimeout(400);
      await p.screenshot({ path: datei('icon-schublade'), animations: 'disabled' });
    }
    await p.context().close();
  }
}
await browser.close();
console.log('Bilder fertig.');
