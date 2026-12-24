// Screenshots der Seiten für mehrere Kunden (hell/dunkel, Desktop/Handy) mit Testdaten.
// Aufruf nur über scripts/bilder-mandanten.sh (setzt BASE, MAILPIT_API, SMTP, OUT, VERWALTER_LINK).
import { chromium } from './node_modules/playwright/index.mjs';
import { link, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from './browser-hilfen.mjs';
import { mkdirSync } from 'node:fs';

const { BASE, MAILPIT_API: API, SMTP, OUT, VERWALTER_LINK } = process.env;
mkdirSync(OUT, { recursive: true });
const browser = await chromium.launch({ args: ['--lang=de-DE'] });
mailJa(browser);

// Chef richtet den Passkey ein; danach genügt dessen Sitzung (Cookie) für alle Bilder.
const erst = await browser.newContext({ locale: 'de-DE' });
const p = await erst.newPage();
await passkeyEinrichten(p, VERWALTER_LINK);

const api = await verwaltungsApi(erst, BASE);
const rq = api.rq;
const post = (pfad, data, kunde = 1) => api.post(pfad, data, { 'X-Mandant': String(kunde) });
await post('customers/1', { name: 'Beispielpraxis' });
const { id: verein } = await post('customers', { name: 'Beispielverein' });
await post('customers', { name: 'Musterwerkstatt' });
const [host, port] = SMTP.split(':');
// Another mail server, assigned to this newsletter only (card 9BF35111).
const { id: vereinServer } = await post('mail-servers', {
  bezeichnung: 'Postausgang Verein', host, port: Number(port), tls: 'none', benutzer: '', passwort: null,
  absender_name: 'Beispielverein', absender_adresse: 'verein@example.test', antwort_an: '',
  pro_minute: 0, pro_stunde: 0, pro_tag: 0, standard: false,
}, verein);
const vereinSender = (await api.get('senders')).senders.find((x) => x.mail_server.id === vereinServer).id;
await post('senders/assignment', { sender: vereinSender }, verein);
await post('settings', {
  akzentfarbe: '#2e7d32', ueberschrift: 'Neues vom Verein', einleitung: 'Termine und Berichte per E-Mail.',
  knopf: 'Dabei sein', thema: 'Neuigkeiten aus dem Verein', rueckmeldung_an: 'vorstand@example.test',
  pruefadressen: 'vorstand@example.test', website_schluessel: 'nur-ein-testschluessel-0123456789abcdef', turnstile_secret: 'nur-ein-test',
}, verein);
await post('users', { name: 'Vera Vorstand', email: 'vera.vorstand@example.test', roles: ['Verwaltung'] }, verein);
for (const n of ['anna', 'bernd', 'carla']) {
  await rq.post(`${BASE}/api/subscribe`, { data: { email: `${n}.mitglied@example.test`, einwilligung: true, kunde: 'beispielverein' }, headers: { Origin: BASE } });
}
await rq.post(`${BASE}/api/subscribe`, { data: { email: 'paula.patientin@example.test', einwilligung: true }, headers: { Origin: BASE } });
const zustand = await erst.storageState();

// Die eingeladene Person richtet ihren Passkey über den Link aus der Einladungs-Mail ein.
const { mail } = postfach(API);
const veraKontext = await browser.newContext({ locale: 'de-DE' });
const v = await veraKontext.newPage();
await passkeyEinrichten(v, link(await mail('vera.vorstand@example.test', 'Zugang'), '/admin/setup'));
const veraZustand = await veraKontext.storageState();

// Roter Rahmen um das Geprüfte, unten ein Satz dazu (nur im Bild, nicht in der App).
async function markiere(seite, ziel, satz) {
  await ziel.evaluate((e) => Object.assign(e.style, { outline: '3px solid #e11d48', outlineOffset: '2px' }));
  await seite.evaluate((s) => {
    const d = document.createElement('div');
    d.textContent = s;
    d.style.cssText = 'position:fixed;left:8px;right:8px;bottom:8px;z-index:999;padding:10px 12px;border-radius:8px;background:#e11d48;color:#fff;font:600 14px/1.35 sans-serif;text-align:center';
    document.body.append(d);
  }, satz);
}
const GROESSEN = { '': { width: 1280, height: 900 }, '-handy': { width: 390, height: 844 } };
for (const [modus, colorScheme] of [['hell', 'light'], ['dunkel', 'dark']]) {
  for (const [endung, viewport] of Object.entries(GROESSEN)) {
    const ctx = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    await ctx.addInitScript((k) => sessionStorage.setItem('nl-kunde', k), String(verein));
    const s = await ctx.newPage();
    const bild = async (name) => {
      await s.waitForTimeout(250);
      await s.screenshot({ path: `${OUT}/${name}-${modus}${endung}.png`, fullPage: !['dialog', 'umschalter', 'website', 'fehler'].some((a) => name.startsWith(a)) });
    };
    const seite = async (pfad, warten) => {
      await s.goto(`${BASE}${pfad}`);
      await s.locator('main').getByText(warten).filter({ visible: true }).first().waitFor();
    };
    await seite('/admin/newsletter', 'Musterwerkstatt');
    await bild('newsletter');
    await s.getByRole('button', { name: 'Neuer Newsletter' }).click();
    await s.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Beispielbäckerei');
    await bild('dialog-neuer-kunde');
    await s.keyboard.press('Escape');
    await s.getByRole('button', { name: 'Beispielverein bearbeiten' }).click();
    await s.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Beispielverein Nord');
    await bild('dialog-umbenennen');
    await s.keyboard.press('Escape');
    await s.getByRole('button', { name: 'Neuer Newsletter' }).click();
    await s.getByRole('dialog').getByLabel('Name', { exact: true }).fill('Beispielverein');
    await s.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
    await s.getByRole('dialog').getByRole('alert').waitFor();
    await bild('fehler-name-vergeben');
    await s.keyboard.press('Escape');
    await seite('/admin/recipients', 'anna.mitglied@example.test');
    await bild('empfaenger-zweiter-kunde');
    await seite('/admin/settings', 'Anmeldeseite ändern');
    await bild('einstellungen');
    await s.getByLabel('Akzentfarbe').fill('gruen');
    await s.getByRole('button', { name: 'Speichern' }).click();
    await s.locator('#farbe-fehler').waitFor();
    await s.getByRole('heading', { name: 'Anmeldeseite ändern' }).evaluate((e) => e.scrollIntoView());
    await s.evaluate(() => window.scrollBy(0, -80));
    await bild('fehler-farbe');
    await seite('/admin/settings', 'Anmeldeseite ändern');
    const anbindung = s.locator('section[aria-labelledby="website"]');
    await anbindung.evaluate((e) => e.scrollIntoView({ block: 'center' }));
    await markiere(s, anbindung, 'Website-Schlüssel und Turnstile gelten nur für Beispielverein.');
    await bild('website-anbindung');
    await seite('/admin/people', 'Vera Vorstand');
    await bild('personen');
    await s.getByRole('button', { name: 'Person anlegen' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Karl Kassenwart');
    await s.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('karl.kasse@example.test');
    await s.getByRole('dialog').getByLabel('Verwaltung').check();
    await bild('dialog-einladen');
    await s.keyboard.press('Escape');
    await seite('/admin', 'Auf einen Blick');
    if (endung) await s.getByRole('button', { name: 'Navigation öffnen' }).click();
    await markiere(s, s.getByRole('combobox', { name: 'Newsletter', exact: true }), 'Hier wechselt man den Newsletter.');
    await bild('umschalter');
    await seite('/c/beispielverein/subscribe', 'Neues vom Verein');
    await bild('anmeldeseite');
    await seite('/subscribe', 'Beispielpraxis');
    await bild('anmeldeseite-erster-kunde');
    await ctx.close();

    // Derselbe Chef beim ersten Kunden: andere Empfänger.
    const eins = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    const e = await eins.newPage();
    await e.goto(`${BASE}/admin/recipients`);
    await e.locator('main').getByText('paula.patientin@example.test').filter({ visible: true }).first().waitFor();
    await e.screenshot({ path: `${OUT}/empfaenger-erster-kunde-${modus}${endung}.png`, fullPage: true });
    await eins.close();

    // Die nur für den Verein eingeladene Person: kein Umschalter, kein Menüpunkt „Newsletter“.
    const vera = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: veraZustand });
    const w = await vera.newPage();
    await w.goto(`${BASE}/admin`);
    await w.locator('main').getByText('Auf einen Blick').waitFor();
    if (endung) await w.getByRole('button', { name: 'Navigation öffnen' }).click();
    await markiere(w, w.getByRole('navigation', { name: 'Hauptnavigation' }), 'Eingeladene Person: kein Umschalter, kein Menüpunkt „Newsletter“.');
    await w.waitForTimeout(250);
    await w.screenshot({ path: `${OUT}/verwalter-je-kunde-${modus}${endung}.png` });
    await vera.close();
  }
}

// Wechseln und Anlegen: eigene Sitzung ohne vorgewählten Kunden (beginnt beim ersten).
const NEUE = ['Beispielbäckerei', 'Beispielgarten', 'Beispielchor', 'Beispielladen'];
for (const [modus, colorScheme] of [['hell', 'light'], ['dunkel', 'dark']]) {
  for (const [endung, viewport] of Object.entries(GROESSEN)) {
    const ctx = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: zustand });
    const s = await ctx.newPage();
    const bild = async (name) => {
      await s.waitForTimeout(250);
      await s.screenshot({ path: `${OUT}/${name}-${modus}${endung}.png`, fullPage: name === 'kunde-angelegt' });
    };
    const wechseln = async (name) => {
      if (await s.getByRole('button', { name: 'Navigation öffnen' }).isVisible()) await s.getByRole('button', { name: 'Navigation öffnen' }).click();
      await s.getByRole('combobox', { name: 'Newsletter', exact: true }).selectOption({ label: name });
      await s.locator('main').getByText('Auf einen Blick').waitFor();
    };
    await s.goto(`${BASE}/admin/newsletter`);
    await wechseln('Beispielverein');
    await bild('nach-wechsel');
    await s.goto(`${BASE}/admin/newsletter`);
    const neu = NEUE.shift();
    await s.getByRole('button', { name: 'Neuer Newsletter' }).click();
    await s.getByRole('dialog').getByLabel('Name', { exact: true }).fill(neu);
    await s.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
    await s.getByText(`${neu} ist angelegt und versendet mit dem Standard-Absender.`).waitFor();
    await bild('kunde-angelegt');
    await wechseln(neu);
    await bild('kunde-neu-leer');
    await ctx.close();
  }
}
await browser.close();
