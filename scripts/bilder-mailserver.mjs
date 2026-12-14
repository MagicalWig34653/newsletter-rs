// Screenshots der Mailserver-Seite (hell/dunkel, 1280 und 390 Pixel). Aufruf nur über scripts/bilder-mailserver.sh
// (setzt BASE, MAILPIT_API, SMTP_ADDR, OUT, VERWALTER_LINK). Das Programm startet ohne Mailserver.
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const { BASE, MAILPIT_API: API, SMTP_ADDR, OUT, VERWALTER_LINK, PHASE } = process.env;
mkdirSync(OUT, { recursive: true });
const geraete = { desktop: { width: 1280, height: 800 }, handy: { width: 390, height: 844 } };
const modi = { hell: 'light', dunkel: 'dark' };
const CHEF = 'chef@example.test';
const PAULA = 'paula.pflege@example.test';
const browser = await chromium.launch({ args: ['--lang=de-DE'] });
mailJa(browser);
const warte = (ms) => new Promise((r) => setTimeout(r, ms));

async function mail(to, subject) {
  for (let i = 0; i < 200; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${to}"`)}`)).json();
    const m = (sr.messages ?? []).find((x) => x.Subject.includes(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await warte(100);
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

async function authenticator(p) {
  const cdp = await p.context().newCDPSession(p);
  await cdp.send('WebAuthn.enable');
  await cdp.send('WebAuthn.addVirtualAuthenticator', {
    options: { protocol: 'ctap2', transport: 'internal', hasResidentKey: true, hasUserVerification: true, isUserVerified: true, automaticPresenceSimulation: true },
  });
}

/** Passkey über einen Einrichtungslink anlegen; liefert den angemeldeten Zustand. */
async function einrichten(url) {
  const ctx = await browser.newContext();
  const s = await ctx.newPage();
  await authenticator(s);
  await s.goto(url);
  // Wer ein Passwort nehmen darf, wählt zuerst den Weg.
  await s.getByRole('button', { name: /^Passkey/ }).first().waitFor();
  if (await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).count()) await s.getByRole('button', { name: /^Passkey\s*Ihr/ }).click();
  await s.getByRole('button', { name: 'Passkey einrichten' }).click();
  await s.getByRole('heading', { name: 'Passkey eingerichtet' }).waitFor();
  return ctx;
}

const chef = await einrichten(VERWALTER_LINK);
const zustand = await chef.storageState();
const rq = chef.request;
const { csrf } = await (await rq.get(`${BASE}/verwaltung/api/sitzung`)).json();
const post = async (pfad, data = {}) => {
  const a = await rq.post(`${BASE}/verwaltung/api/${pfad}`, { data, headers: { 'X-CSRF-Token': csrf, Origin: BASE, 'X-Mail-Bestaetigt': 'ja' } });
  if (!a.ok()) throw new Error(`${pfad}: ${a.status()} ${await a.text()}`);
  return a.json();
};

async function kontext(modus, geraet, angemeldet) {
  const ctx = await browser.newContext({
    colorScheme: modi[modus],
    viewport: geraete[geraet],
    deviceScaleFactor: geraet === 'handy' ? 2 : 1,
    isMobile: geraet === 'handy',
    hasTouch: geraet === 'handy',
    locale: 'de-DE',
    timezoneId: 'Europe/Berlin',
    storageState: angemeldet,
  });
  await ctx.addInitScript((m) => localStorage.setItem('nl-darstellung', m), modus);
  return ctx.newPage();
}

/** Bild der ganzen Seite (voll) oder nur des Fensters (Dialoge). */
async function bild(p, name, modus, geraet, voll = true) {
  await p.getByText('Wird geladen …').waitFor({ state: 'detached' });
  await p.waitForTimeout(200);
  await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  if (geraet !== 'handy') { const v = p.viewportSize(); await p.mouse.move(v.width - 2, v.height - 2); }
  const file = join(OUT, `mailserver-${name}-${modus}${geraet === 'handy' ? '-handy' : ''}.png`);
  if (voll) {
    await p.evaluate(() => window.scrollTo(0, 0));
    const vp = p.viewportSize();
    const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
    if (hoehe > vp.height) await p.setViewportSize({ width: vp.width, height: hoehe });
    await p.waitForTimeout(150);
    await p.screenshot({ path: file, animations: 'disabled' });
    await p.setViewportSize(vp);
  } else {
    await p.screenshot({ path: file, animations: 'disabled' });
  }
  console.log('  ' + file);
}

const h1 = (p, t) => p.locator('h1').filter({ hasText: t }).first().waitFor();
const geh = async (p, pfad, titel) => {
  await p.goto(`${BASE}/verwaltung${pfad}`);
  await h1(p, titel);
};
const alle = Object.keys(modi).flatMap((modus) => Object.keys(geraete).map((geraet) => [modus, geraet]));

// Zweite Phase (nach Neustart mit einem anderen Schlüssel): gespeicherte Passwörter lassen sich nicht mehr lesen.
if (PHASE === 'unlesbar') {
  for (const [modus, geraet] of alle) {
    const p = await kontext(modus, geraet, zustand);
    await geh(p, '/mailserver', 'Mailserver');
    await p.getByText('Altes Postfach').first().waitFor();
    // Hinweis und Zeile „Anmeldung“ sagen dasselbe, auch im Dialog.
    const karte = p.locator('li').filter({ hasText: 'Altes Postfach' }).first();
    await karte.getByText('Passwort nicht lesbar').waitFor();
    if (await karte.getByText('Passwort gespeichert').count()) throw new Error('Karte widerspricht dem Hinweis: „Passwort gespeichert“');
    await bild(p, 'passwort-unlesbar', modus, geraet);
    await p.getByRole('button', { name: 'Altes Postfach bearbeiten' }).click();
    await p.getByRole('dialog').waitFor();
    await p.locator('[data-slot="dialog-content"]').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await p.getByText('Das gespeicherte Passwort lässt sich nicht lesen. Bitte geben Sie es neu ein.').last().waitFor();
    if (await p.getByRole('dialog').getByText('Leer lassen, um es zu behalten.').count()) throw new Error('Dialog widerspricht dem Hinweis');
    await bild(p, 'passwort-unlesbar-bearbeiten', modus, geraet, false);
    await p.context().close();
  }
  await browser.close();
  process.exit(0);
}

// Dritte Phase (Dienst ohne Freigabe für Mailserver im eigenen Netz): Ablehnung eines internen Ziels, dazu ein
// Newsletter, der auf die Freigabe wartet (Versandseite und Übersicht). Der Newsletter ist schon freigegeben
// (scripts/bilder-mailserver.sh, Umgebungsvariable VERSAND).
if (PHASE === 'gesperrt') {
  for (const [modus, geraet] of alle) {
    const p = await kontext(modus, geraet, zustand);
    await geh(p, '/mailserver', 'Mailserver');
    await p.getByRole('button', { name: 'Mailserver anlegen' }).click();
    await p.getByRole('dialog').waitFor();
    await p.locator('#ms-bezeichnung').fill('Relay im Haus');
    await p.locator('#ms-host').fill('10.0.0.25');
    await p.locator('#ms-port').fill('25');
    await p.getByLabel('Verschlüsselung').selectOption('none');
    await p.locator('#ms-absender-name').fill('Praxis am Beispielweg');
    await p.locator('#ms-absender-adresse').fill('relay@example.test');
    await p.getByRole('dialog').getByRole('button', { name: 'Anlegen' }).click();
    await p.getByRole('dialog').getByRole('alert').filter({ hasText: 'privaten Netz' }).waitFor();
    await p.getByRole('dialog').getByRole('alert').filter({ hasText: '„Server“' }).waitFor();
    await p.locator('[data-slot="dialog-content"]').evaluate((el) => { el.scrollTop = el.scrollHeight; });
    await bild(p, 'ziel-abgelehnt', modus, geraet, false);
    await p.keyboard.press('Escape');
    await p.getByRole('dialog').waitFor({ state: 'detached' });

    await geh(p, `/versaende/${process.env.VERSAND}`, 'Einladung zum Sommerfest');
    await p.getByText('Der Versand wartet. Der Mailserver').first().waitFor();
    await bild(p, 'versand-wartet', modus, geraet);
    await geh(p, '', 'Übersicht');
    await p.getByText(/Der Versand „Einladung zum Sommerfest“ wartet\. /).first().waitFor();
    await bild(p, 'uebersicht-wartet', modus, geraet);
    // Test-Mail eines Entwurfs bei gesperrtem Ziel: Grund und Weg, kein Versprechen, dass etwas weiterläuft.
    await geh(p, `/versaende/${process.env.ENTWURF}`, 'Entwurf zur Test-Mail');
    await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
    await p.getByText('Die Test-Mail ist nicht rausgegangen.').first().waitFor();
    const fehlertext = await p.getByText('Die Test-Mail ist nicht rausgegangen.').first().innerText();
    for (const nicht of ['Versand wartet', 'von selbst', 'In ein paar Minuten']) {
      if (fehlertext.includes(nicht)) throw new Error(`Test-Mail-Text verspricht Warten: ${fehlertext}`);
    }
    await bild(p, 'test-mail-gesperrt', modus, geraet);
    await p.context().close();
  }

  // Freigabe durch den Betreiber: Der Versand läuft weiter, die Sendungen sind aber noch offen (sie gehen erst
  // nach der kurzen Weckfrist von 3 Sekunden hinaus). Die Warnung „wartet“ darf dann nicht mehr stehen. Beide Seiten
  // sind vorher geladen, damit die Bilder innerhalb dieser Frist entstehen.
  const versandSeite = await kontext('hell', 'desktop', zustand);
  const uebersichtSeite = await kontext('dunkel', 'handy', zustand);
  const serverSeite = await kontext('hell', 'desktop', zustand);
  await geh(versandSeite, `/versaende/${process.env.VERSAND}`, 'Einladung zum Sommerfest');
  await versandSeite.getByText('Der Versand wartet.').first().waitFor();
  await geh(uebersichtSeite, '', 'Übersicht');
  await uebersichtSeite.getByText(/ wartet\. /).first().waitFor();
  await geh(serverSeite, '/server', 'Server');
  await serverSeite.getByLabel('Mailserver mit privater Adresse erlauben').check();
  serverSeite.once('dialog', (dlg) => void dlg.accept());
  await serverSeite.getByRole('button', { name: 'Speichern' }).click();
  await serverSeite.getByText('Gespeichert. Die Änderung gilt sofort').waitFor();
  const offen = async (p) => Number(await p.locator('dt', { hasText: 'Offen' }).locator('xpath=following-sibling::dd[1]').innerText());
  await versandSeite.reload();
  await versandSeite.getByText('Fortschritt').first().waitFor();
  if (await versandSeite.getByText('Der Versand wartet.').count()) throw new Error('Versandseite meldet nach der Freigabe noch ein Warten');
  if ((await offen(versandSeite)) < 1) throw new Error('Keine offenen Sendungen mehr: Bild zu spät');
  await bild(versandSeite, 'versand-laeuft', 'hell', 'desktop');
  await uebersichtSeite.reload();
  await uebersichtSeite.getByText('Auf einen Blick').waitFor();
  if (await uebersichtSeite.getByText(/ wartet\. /).count()) throw new Error('Übersicht meldet nach der Freigabe noch ein Warten');
  await bild(uebersichtSeite, 'uebersicht-laeuft', 'dunkel', 'handy');
  await versandSeite.context().close();
  await uebersichtSeite.context().close();
  await serverSeite.context().close();
  await browser.close();
  process.exit(0);
}

// 1) Noch kein Mailserver.
for (const [modus, geraet] of alle) {
  const p = await kontext(modus, geraet, zustand);
  await geh(p, '/mailserver', 'Mailserver');
  await p.getByText('Noch kein Mailserver eingerichtet').waitFor();
  await bild(p, 'leer', modus, geraet);
  await p.context().close();
}

// 2) Zwei Mailserver: das Praxis-Postfach (Mailpit, Standard) und ein altes Postfach, das nicht antwortet.
const [host, port] = [SMTP_ADDR.replace(/:\d+$/, ''), Number(SMTP_ADDR.replace(/^.*:/, ''))];
const eingabe = (e) => ({ tls: 'none', benutzer: '', passwort: null, antwort_an: '', pro_minute: 10, pro_stunde: 60, pro_tag: 500, standard: false, ...e });
await post('mailserver', eingabe({ bezeichnung: 'Praxis-Postfach', host, port, absender_name: 'Praxis am Beispielweg', absender_adresse: 'newsletter@example.test', antwort_an: 'empfang@example.test', standard: true }));
await post('mailserver', eingabe({
  bezeichnung: 'Altes Postfach', host: 'smtp.example.test', port: 587, tls: 'required', benutzer: 'alt@example.test', passwort: 'nur-ein-beispiel',
  absender_name: 'Förderverein Beispielweg', absender_adresse: 'verein@example.test', pro_minute: 5, pro_stunde: 30, pro_tag: 200,
}));
// Paula (Adresspflege) hat das Recht nicht.
await post('benutzer', { name: 'Paula Pflege', email: PAULA, gruppen: ['Adresspflege'] });
const einladung = (await mail(PAULA, 'Zugang')).match(/https?:\/\/\S+\/verwaltung\/einrichten\?token=[A-Za-z0-9_%-]+/)[0];
const zustandPaula = await (await einrichten(einladung)).storageState();
// Drei bestätigte Empfänger, damit der Newsletter nicht „an 0“ geht.
const link = (text) => text.match(/https?:\/\/\S+\/bestaetigen\?token=[A-Za-z0-9_%-]+/)[0];
for (const [i, email] of ['anna.beispiel@example.test', 'bernd.beispiel@example.test', 'carla.beispiel@example.test'].entries()) {
  const kopf = { 'X-Forwarded-For': `198.51.100.${i + 10}`, Origin: BASE };
  await rq.post(`${BASE}/api/anmelden`, { data: { email, einwilligung: true, quelle: 'website' }, headers: kopf });
  const token = new URL(link(await mail(email, 'Bitte bestätigen Sie'))).searchParams.get('token');
  const b = await rq.post(`${BASE}/api/bestaetigen`, { data: { token }, headers: kopf });
  if (!b.ok()) throw new Error(`bestätigen ${email}: ${b.status()}`);
}
const entwurf = await post('versaende', { betreff: 'Neues aus dem Förderverein', text: 'Guten Tag,\n\nder Förderverein lädt zum Sommerfest ein.' });

for (const [modus, geraet] of alle) {
  const p = await kontext(modus, geraet, zustand);
  await geh(p, '/mailserver', 'Mailserver');
  await p.getByText('Praxis-Postfach').first().waitFor();
  await bild(p, 'liste', modus, geraet);
  await p.getByRole('button', { name: 'Altes Postfach bearbeiten' }).click();
  await p.getByRole('dialog').waitFor();
  await bild(p, 'bearbeiten', modus, geraet, false);
  // Untere Hälfte: Passwort gespeichert, Grenzen, Standard-Kästchen und die Knopfleiste.
  await p.locator('[data-slot="dialog-content"]').evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await p.getByText('Leer lassen, um es zu behalten.').waitFor();
  await bild(p, 'bearbeiten-unten', modus, geraet, false);
  await p.keyboard.press('Escape');
  await p.getByRole('dialog').waitFor({ state: 'detached' });
  await p.getByRole('button', { name: 'Test-Mail über Praxis-Postfach an mich schicken' }).click();
  await p.getByText('Die Test-Mail über „Praxis-Postfach“ ist an').waitFor();
  await bild(p, 'test-erfolg', modus, geraet);
  await p.getByRole('button', { name: 'Test-Mail über Altes Postfach an mich schicken' }).click();
  await p.getByText('Test-Mail über „Altes Postfach“ hat nicht geklappt').waitFor({ timeout: 60_000 });
  await bild(p, 'test-fehler', modus, geraet);
  await p.getByRole('button', { name: 'Altes Postfach löschen' }).click();
  await p.getByRole('dialog').waitFor();
  await bild(p, 'loeschen-rueckfrage', modus, geraet, false);
  await p.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click();
  await p.getByRole('dialog').waitFor({ state: 'detached' });
  await p.getByRole('button', { name: 'Altes Postfach zum Standard machen' }).click();
  await p.getByText('„Altes Postfach“ ist jetzt der Standard.').waitFor();
  await bild(p, 'standard-gewechselt', modus, geraet);
  await p.getByRole('button', { name: 'Praxis-Postfach zum Standard machen' }).click();
  await p.getByText('„Praxis-Postfach“ ist jetzt der Standard.').waitFor();

  // Ziel geändert (hier: anderer Benutzer): das gespeicherte Passwort gilt nur für das alte Ziel. Die Maske sagt
  // „bitte neu eingeben“ (nicht „Leer lassen“, kein „gespeichert“ im Feld), Speichern ohne Passwort bleibt aus.
  await p.getByRole('button', { name: 'Altes Postfach bearbeiten' }).click();
  await p.getByRole('dialog').waitFor();
  await p.getByLabel('Benutzername').fill('alt-neu@example.test');
  const kasten = p.locator('[data-slot="dialog-content"]');
  await kasten.evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await p.getByText('Das gespeicherte Passwort gilt nur für das bisherige Ziel; bitte geben Sie es neu ein.').waitFor();
  if (await p.getByRole('dialog').getByText('Leer lassen, um es zu behalten.').count()) throw new Error('„Leer lassen“ trotz geändertem Ziel');
  await bild(p, 'ziel-geaendert', modus, geraet, false);
  await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
  await p.getByRole('dialog').getByRole('alert').filter({ hasText: 'Bitte geben Sie das Passwort neu ein' }).waitFor();
  await kasten.evaluate((el) => { el.scrollTop = el.scrollHeight; });
  await bild(p, 'ziel-fehler', modus, geraet, false);
  // Mit neuem Passwort geht es durch; die Karte nennt Benutzer und „Passwort gespeichert“.
  await p.getByLabel('Passwort', { exact: true }).fill('nur-ein-anderes-beispiel');
  await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
  await p.getByRole('dialog').waitFor({ state: 'detached' });
  await p.getByText('„Altes Postfach“ ist gespeichert.').waitFor();
  await p.getByText('alt-neu@example.test, Passwort gespeichert').waitFor();
  await bild(p, 'ziel-erfolg', modus, geraet);
  // Zurück auf den alten Stand für die nächsten Bilder.
  await p.getByRole('button', { name: 'Altes Postfach bearbeiten' }).click();
  await p.getByRole('dialog').waitFor();
  await p.getByLabel('Benutzername').fill('alt@example.test');
  await p.getByLabel('Passwort', { exact: true }).fill('nur-ein-beispiel');
  await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
  await p.getByRole('dialog').waitFor({ state: 'detached' });
  await p.getByText('alt@example.test, Passwort gespeichert').waitFor();

  await geh(p, `/versaende/${entwurf.id}`, 'Neues aus dem Förderverein');
  await p.getByLabel('Versenden über').waitFor();
  await p.getByLabel('Versenden über').scrollIntoViewIfNeeded();
  await bild(p, 'newsletter-wahl', modus, geraet, false);
  await p.context().close();

  const pp = await kontext(modus, geraet, zustandPaula);
  await geh(pp, '/mailserver', 'Nicht freigegeben');
  await bild(pp, 'ohne-recht', modus, geraet);
  await pp.context().close();
}

// Ein dritter Mailserver mit Benutzername, aber noch ohne Passwort.
await post('mailserver', eingabe({
  bezeichnung: 'Neues Postfach', host: 'smtp.example.test', port: 587, tls: 'required', benutzer: 'neu@example.test',
  absender_name: 'Praxis am Beispielweg', absender_adresse: 'neu@example.test',
}));
for (const [modus, geraet] of alle) {
  const p = await kontext(modus, geraet, zustand);
  await geh(p, '/mailserver', 'Mailserver');
  await p.getByText('Passwort fehlt – bitte über „Bearbeiten“ eintragen.').waitFor();
  await bild(p, 'passwort-fehlt', modus, geraet);
  await p.context().close();
}

// Der Betreiber (Superadmin) gibt Mailserver im eigenen Netz auf der Seite „Server“ frei.
for (const [modus, geraet] of alle) {
  const p = await kontext(modus, geraet, zustand);
  await geh(p, '/server', 'Server');
  const schalter = p.getByLabel('Mailserver mit privater Adresse erlauben');
  await schalter.waitFor();
  if (await schalter.isChecked()) throw new Error('Schalter schon an');
  await schalter.scrollIntoViewIfNeeded();
  await bild(p, 'server-schalter-aus', modus, geraet);
  await schalter.check();
  p.once('dialog', (dlg) => void dlg.accept());
  await p.getByRole('button', { name: 'Speichern' }).click();
  await p.getByText('Gespeichert. Die Änderung gilt sofort').waitFor();
  await bild(p, 'server-schalter-an', modus, geraet);
  await schalter.uncheck();
  p.once('dialog', (dlg) => void dlg.accept());
  await p.getByRole('button', { name: 'Speichern' }).click();
  await p.getByText('Gespeichert. Die Änderung gilt sofort').waitFor();
  await p.context().close();
}

await browser.close();
