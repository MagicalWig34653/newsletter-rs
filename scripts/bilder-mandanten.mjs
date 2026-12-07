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
await rq.post(`${BASE}/api/anmelden`, { data: { email: 'paula.patientin@example.test', einwilligung: true }, headers: { Origin: BASE } });
const zustand = await erst.storageState();

// Die eingeladene Person richtet ihren Passkey über den Link aus der Einladungs-Mail ein.
async function einladungslink(an) {
  for (let i = 0; i < 60; i++) {
    const { messages } = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:${an}`)}`)).json();
    for (const m of messages) {
      const { Text } = await (await fetch(`${API}/api/v1/message/${m.ID}`)).json();
      const treffer = Text.match(/https?:\/\/\S+\/verwaltung\/einrichten\S+/);
      if (treffer) return treffer[0];
    }
    await new Promise((r) => setTimeout(r, 500));
  }
  throw new Error(`keine Einladung an ${an}`);
}
const veraKontext = await browser.newContext({ locale: 'de-DE' });
const v = await veraKontext.newPage();
const vcdp = await veraKontext.newCDPSession(v);
await vcdp.send('WebAuthn.enable');
await vcdp.send('WebAuthn.addVirtualAuthenticator', {
  options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
});
await v.goto(await einladungslink('vera.vorstand@example.test'));
await v.getByLabel('Name für dieses Gerät').fill('Veras Laptop');
await v.getByRole('button', { name: 'Passkey einrichten' }).click();
await v.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
const veraZustand = await veraKontext.storageState();

const GROESSEN = { '': { width: 1280, height: 900 }, '-handy': { width: 390, height: 844 } };
for (const [modus, colorScheme] of [['hell', 'light'], ['dunkel', 'dark']]) {
  for (const [endung, viewport] of Object.entries(GROESSEN)) {
    const ctx = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    await ctx.addInitScript((k) => sessionStorage.setItem('nl-kunde', k), String(verein));
    const s = await ctx.newPage();
    const bild = async (name) => {
      await s.waitForTimeout(250);
      await s.screenshot({ path: `${OUT}/${name}-${modus}${endung}.png`, fullPage: !name.startsWith('dialog') && !name.startsWith('umschalter') && name !== 'verwalter-je-kunde' });
    };
    const seite = async (pfad, warten) => {
      await s.goto(`${BASE}${pfad}`);
      await s.locator('main').getByText(warten).filter({ visible: true }).first().waitFor();
    };
    await seite('/verwaltung/kunden', 'Musterwerkstatt');
    await bild('kunden');
    await s.getByRole('button', { name: 'Neuer Kunde' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Beispielbäckerei');
    await bild('dialog-neuer-kunde');
    await s.keyboard.press('Escape');
    await s.getByRole('button', { name: 'Beispielverein umbenennen' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Beispielverein Nord');
    await bild('dialog-umbenennen');
    await s.keyboard.press('Escape');
    await seite('/verwaltung/empfaenger', 'anna.mitglied@example.test');
    await bild('empfaenger-zweiter-kunde');
    await seite('/verwaltung/einstellungen', 'Anmeldeseite ändern');
    await bild('einstellungen');
    await seite('/verwaltung/personen', 'Vera Vorstand');
    await bild('personen');
    await s.getByRole('button', { name: 'Benutzer einladen' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Karl Kassenwart');
    await s.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('karl.kasse@example.test');
    await s.getByRole('dialog').getByLabel('Verwaltung').check();
    await bild('dialog-einladen');
    await s.keyboard.press('Escape');
    await seite('/verwaltung', 'Auf einen Blick');
    if (endung) await s.getByRole('button', { name: 'Navigation öffnen' }).click();
    await bild('umschalter');
    await seite('/k/beispielverein/anmelden', 'Neues vom Verein');
    await bild('anmeldeseite');
    await seite('/anmelden', 'Beispielpraxis');
    await bild('anmeldeseite-erster-kunde');
    await ctx.close();

    // Derselbe Chef beim ersten Kunden: andere Empfänger.
    const eins = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    const e = await eins.newPage();
    await e.goto(`${BASE}/verwaltung/empfaenger`);
    await e.locator('main').getByText('paula.patientin@example.test').filter({ visible: true }).first().waitFor();
    await e.screenshot({ path: `${OUT}/empfaenger-erster-kunde-${modus}${endung}.png`, fullPage: true });
    await eins.close();

    // Die nur für den Verein eingeladene Person: kein Umschalter, kein Menüpunkt „Kunden“.
    const vera = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: veraZustand });
    const w = await vera.newPage();
    await w.goto(`${BASE}/verwaltung`);
    await w.locator('main').getByText('Auf einen Blick').waitFor();
    if (endung) await w.getByRole('button', { name: 'Navigation öffnen' }).click();
    await w.waitForTimeout(250);
    await w.screenshot({ path: `${OUT}/verwalter-je-kunde-${modus}${endung}.png` });
    await vera.close();
  }
}
await browser.close();
