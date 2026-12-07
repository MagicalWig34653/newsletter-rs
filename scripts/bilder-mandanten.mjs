// Screenshots der Seiten für mehrere Kunden (hell/dunkel, Desktop/Handy) mit Testdaten.
// Aufruf nur über scripts/bilder-mandanten.sh (setzt BASE, MAILPIT_API, SMTP, OUT, VERWALTER_LINK).
import { chromium } from './node_modules/playwright/index.mjs';
import { mkdirSync } from 'node:fs';

const { BASE, MAILPIT_API: API, SMTP, OUT, VERWALTER_LINK } = process.env;
mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ args: ['--lang=de-DE'] });

// Chef richtet den Passkey ein; danach genügt dessen Sitzung (Cookie) für alle Bilder.
const erst = await browser.newContext({ locale: 'de-DE' });
const p = await erst.newPage();
const cdp = await erst.newCDPSession(p);
await cdp.send('WebAuthn.enable');
await cdp.send('WebAuthn.addVirtualAuthenticator', {
  options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
});
await p.goto(VERWALTER_LINK);
await p.getByLabel('Name für dieses Gerät').fill('Büro-PC');
await p.getByRole('button', { name: 'Passkey einrichten' }).click();
await p.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();

const rq = erst.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
async function post(pfad, data, kunde = 1) {
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE, 'X-Mandant': String(kunde) } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
}
await post('mandanten/1', { name: 'Beispielpraxis' });
const { id: verein } = await post('mandanten', { name: 'Beispielverein' });
await post('mandanten', { name: 'Musterwerkstatt' });
const [host, port] = SMTP.split(':');
await post('mailserver', {
  bezeichnung: 'Postausgang Verein', host, port: Number(port), tls: 'none', benutzer: '', passwort: null,
  absender_name: 'Beispielverein', absender_adresse: 'verein@example.test', antwort_an: '',
  pro_minute: 0, pro_stunde: 0, pro_tag: 0, standard: true,
}, verein);
await post('einstellungen', {
  akzentfarbe: '#2e7d32', ueberschrift: 'Neues vom Verein', einleitung: 'Termine und Berichte per E-Mail.',
  knopf: 'Dabei sein', thema: 'Neuigkeiten aus dem Verein', rueckmeldung_an: 'vorstand@example.test',
  pruefadressen: 'vorstand@example.test', website_schluessel: 'nur-ein-testschluessel-0123456789abcdef', turnstile_secret: 'nur-ein-test',
}, verein);
await post('benutzer', { name: 'Vera Vorstand', email: 'vera.vorstand@example.test', gruppen: ['Verwaltung'] }, verein);
for (const n of ['anna', 'bernd', 'carla']) {
  await rq.post(`${BASE}/api/anmelden`, { data: { email: `${n}.mitglied@example.test`, einwilligung: true, kunde: 'beispielverein' }, headers: { Origin: BASE } });
}
const zustand = await erst.storageState();

const GROESSEN = { '': { width: 1280, height: 900 }, '-handy': { width: 390, height: 844 } };
for (const [modus, colorScheme] of [['hell', 'light'], ['dunkel', 'dark']]) {
  for (const [endung, viewport] of Object.entries(GROESSEN)) {
    const ctx = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    await ctx.addInitScript((k) => sessionStorage.setItem('nl-kunde', k), String(verein));
    const s = await ctx.newPage();
    const bild = async (name) => {
      await s.waitForTimeout(250);
      await s.screenshot({ path: `${OUT}/${name}-${modus}${endung}.png`, fullPage: !name.startsWith('dialog') && name !== 'umschalter' });
    };
    const seite = async (pfad, warten) => {
      await s.goto(`${BASE}${pfad}`);
      await s.locator('main').getByText(warten).first().waitFor();
    };
    await seite('/verwaltung/kunden', 'Musterwerkstatt');
    await bild('kunden');
    await s.getByRole('button', { name: 'Neuer Kunde' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Beispielbäckerei');
    await bild('dialog-neuer-kunde');
    await s.keyboard.press('Escape');
    await seite('/verwaltung/einstellungen', 'Anmeldeseite ändern');
    await bild('einstellungen');
    await seite('/verwaltung/personen', 'Vera Vorstand');
    await bild('personen');
    await seite('/verwaltung', 'Auf einen Blick');
    if (endung) await s.getByRole('button', { name: 'Navigation öffnen' }).click();
    await bild('umschalter');
    await seite('/k/beispielverein/anmelden', 'Neues vom Verein');
    await bild('anmeldeseite');
    await ctx.close();
  }
}
await browser.close();
