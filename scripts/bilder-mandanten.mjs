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
  pruefadressen: 'vorstand@example.test', einwilligung_version: '2027-01', versuche: '6', website_schluessel: 'nur-ein-testschluessel-0123456789abcdef', turnstile_secret: 'nur-ein-test',
}, verein);
await post('benutzer', { name: 'Vera Vorstand', email: 'vera.vorstand@example.test', gruppen: ['Verwaltung'] }, verein);
for (const n of ['anna', 'bernd', 'carla']) {
  await rq.post(`${BASE}/api/anmelden`, { data: { email: `${n}.mitglied@example.test`, einwilligung: true, kunde: 'beispielverein' }, headers: { Origin: BASE } });
}
await rq.post(`${BASE}/api/anmelden`, { data: { email: 'paula.patientin@example.test', einwilligung: true }, headers: { Origin: BASE } });
const zustand = await erst.storageState();
// Eine Gruppe, die Einstellungen nur ansehen darf, und eine ganz ohne dieses Recht.
await post('gruppen', { name: 'Nur ansehen', beschreibung: 'Sieht die Einstellungen', rechte: ['einstellungen.lesen'] }, verein);
await post('gruppen', { name: 'Ohne Einstellungen', beschreibung: 'Nur Berichte', rechte: ['versand.lesen'] }, verein);
await post('benutzer', { name: 'Nina Nurlesen', email: 'nina.nurlesen@example.test', gruppen: ['Nur ansehen'] }, verein);
await post('benutzer', { name: 'Olli Ohne', email: 'olli.ohne@example.test', gruppen: ['Ohne Einstellungen'] }, verein);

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
async function einrichten(an) {
  const kontext = await browser.newContext({ locale: 'de-DE' });
  const v = await kontext.newPage();
  const vcdp = await kontext.newCDPSession(v);
  await vcdp.send('WebAuthn.enable');
  await vcdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
  await v.goto(await einladungslink(an));
  await v.getByLabel('Name für dieses Gerät').fill('Laptop');
  await v.getByRole('button', { name: 'Passkey einrichten' }).click();
  await v.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  const stand = await kontext.storageState();
  await kontext.close();
  return stand;
}
const veraZustand = await einrichten('vera.vorstand@example.test');
const ninaZustand = await einrichten('nina.nurlesen@example.test');
const olliZustand = await einrichten('olli.ohne@example.test');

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

// Einstellungen je Kunde in allen Zuständen (Karte 322ED949); oben im Bild steht, was zu prüfen ist.
async function einstellungenBilder(modus, colorScheme, endung, viewport) {
  const oeffne = async (stand, vorher) => {
    const ctx = await browser.newContext({ locale: 'de-DE', colorScheme, viewport, storageState: stand });
    await ctx.addInitScript((k) => sessionStorage.setItem('nl-kunde', k), String(verein));
    const s = await ctx.newPage();
    if (vorher) await vorher(s);
    await s.goto(`${BASE}/verwaltung/einstellungen`);
    return { ctx, s };
  };
  const bild = async (s, name, satz, ganz = true) => {
    await s.evaluate(([t, ganz]) => {
      const d = document.createElement('div');
      d.textContent = `Hier prüfen: ${t}`;
      d.style.cssText = 'margin:0;padding:10px 14px;background:#e11d48;color:#fff;font:600 14px/1.35 sans-serif';
      if (ganz) {
        d.style.cssText += ';position:relative;z-index:2147483647';
        document.body.prepend(d);
        for (const e of document.querySelectorAll('body *'))
          if (e !== d && getComputedStyle(e).position === 'fixed' && e.getBoundingClientRect().bottom > 0 && e.getBoundingClientRect().top < d.offsetHeight)
            e.style.top = `${d.offsetHeight}px`;
      } else {
        d.style.cssText += ';position:fixed;left:0;right:0;bottom:0;z-index:2147483647';
        // Ein offener Dialog liegt in der obersten Ebene; die Unterschrift muss mit hinein.
        (document.querySelector('dialog[open]') ?? document.body).append(d);
      }
    }, [satz, ganz]);
    await s.waitForTimeout(250);
    await s.screenshot({ path: `${OUT}/${name}-${modus}${endung}.png`, fullPage: ganz });
  };
  const bereit = (s) => s.getByText('Ein leeres Feld nimmt die Vorgabe').waitFor();
  const zeige = async (s, ziel) => {
    await ziel.evaluate((e) => e.scrollIntoView({ block: 'center' }));
    await ziel.evaluate((e) => Object.assign(e.style, { outline: '3px solid #e11d48', outlineOffset: '2px' }));
  };

  let { ctx, s } = await oeffne(zustand);
  await bereit(s);
  await bild(s, 'einstellungen', 'Einstellungen eines Kunden: Anmeldeseite, Versand, Assistent, Website. Alles früher auf dem Server.');
  await s.reload();
  await bereit(s);
  await s.getByRole('button', { name: 'Speichern' }).click();
  const ok = s.getByText('Gespeichert.', { exact: true });
  await ok.waitFor();
  await zeige(s, ok);
  await bild(s, 'einstellungen-gespeichert', 'Nach „Speichern“ steht die Bestätigung über dem Knopf.', false);
  await s.reload();
  await bereit(s);
  await s.getByLabel('Zustellversuche je Mail').fill('99');
  await s.getByRole('button', { name: 'Speichern' }).click();
  await s.getByText('Zustellversuche: eine ganze Zahl von 1 bis 20.').first().waitFor();
  await zeige(s, s.getByLabel('Zustellversuche je Mail'));
  await bild(s, 'einstellungen-fehler', 'Falsche Zahl: die Meldung steht am Feld, nichts geht verloren.', false);
  await ctx.close();

  ({ ctx, s } = await oeffne(zustand, (p) => p.route('**/verwaltung/api/einstellungen', () => {})));
  await s.getByRole('heading', { name: 'Einstellungen', exact: true }).waitFor();
  await s.waitForTimeout(600);
  await bild(s, 'einstellungen-laden', 'Während die Seite lädt.', false);
  await ctx.close();
  ({ ctx, s } = await oeffne(zustand, (p) => p.route('**/verwaltung/api/einstellungen', (r) => r.abort())));
  await s.locator('main').getByRole('alert').first().waitFor();
  await bild(s, 'einstellungen-ladefehler', 'Server nicht erreichbar: verständliche Meldung statt leerer Seite.', false);
  await ctx.close();

  ({ ctx, s } = await oeffne(veraZustand));
  await bereit(s);
  await bild(s, 'einstellungen-verwalter', 'Verwalterin eines Kunden: ohne Versandtakt und Foto-Quellen (nur Superadmins).');
  await ctx.close();
  ({ ctx, s } = await oeffne(ninaZustand));
  await s.locator('main').getByText('Zustellversuche je Mail').waitFor();
  await bild(s, 'einstellungen-nur-ansehen', 'Nur ansehen: alle Werte lesbar, keine Eingabefelder, kein Knopf.');
  await ctx.close();
  ({ ctx, s } = await oeffne(olliZustand));
  await s.locator('main h1').waitFor();
  await s.waitForTimeout(600);
  if (endung) await s.getByRole('button', { name: 'Navigation öffnen' }).click();
  await bild(s, 'einstellungen-ohne-recht', 'Ohne das Recht: kein Menüpunkt „Einstellungen“.', false);
  await ctx.close();
}
for (const [modus, colorScheme] of [['hell', 'light'], ['dunkel', 'dark']]) {
  for (const [endung, viewport] of Object.entries(GROESSEN)) {
    await einstellungenBilder(modus, colorScheme, endung, viewport);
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
    await s.getByRole('button', { name: 'Neuer Kunde' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill('Beispielverein');
    await s.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
    await s.getByRole('dialog').getByRole('alert').waitFor();
    await bild('fehler-name-vergeben');
    await s.keyboard.press('Escape');
    await seite('/verwaltung/empfaenger', 'anna.mitglied@example.test');
    await bild('empfaenger-zweiter-kunde');
    await seite('/verwaltung/einstellungen', 'Ein leeres Feld nimmt die Vorgabe');
    await s.getByLabel('Akzentfarbe').fill('gruen');
    await s.getByRole('button', { name: 'Speichern' }).click();
    await s.locator('#farbe-fehler').waitFor();
    await s.getByRole('heading', { name: 'Anmeldeseite', exact: true }).evaluate((e) => e.scrollIntoView());
    await s.evaluate(() => window.scrollBy(0, -80));
    await bild('fehler-farbe');
    await seite('/verwaltung/einstellungen', 'Ein leeres Feld nimmt die Vorgabe');
    const anbindung = s.locator('section[aria-labelledby="website"]');
    await anbindung.evaluate((e) => e.scrollIntoView({ block: 'center' }));
    await markiere(s, anbindung, 'Website-Schlüssel und Turnstile gelten nur für Beispielverein.');
    await bild('website-anbindung');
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
    await markiere(s, s.getByRole('combobox', { name: 'Kunde' }), 'Hier wechselt man den Kunden.');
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
    await markiere(w, w.getByRole('navigation', { name: 'Hauptnavigation' }), 'Eingeladene Person: kein Umschalter, kein Menüpunkt „Kunden“.');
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
      await s.getByRole('button', { name: `Zu ${name} wechseln` }).click();
      await s.locator('main').getByText('Auf einen Blick').waitFor();
    };
    await s.goto(`${BASE}/verwaltung/kunden`);
    await wechseln('Beispielverein');
    await bild('nach-wechsel');
    await s.goto(`${BASE}/verwaltung/kunden`);
    const neu = NEUE.shift();
    await s.getByRole('button', { name: 'Neuer Kunde' }).click();
    await s.getByRole('dialog').getByLabel('Name').fill(neu);
    await s.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
    await s.getByText(`${neu} ist angelegt.`).waitFor();
    await bild('kunde-angelegt');
    await wechseln(neu);
    await bild('kunde-neu-leer');
    await ctx.close();
  }
}
await browser.close();
