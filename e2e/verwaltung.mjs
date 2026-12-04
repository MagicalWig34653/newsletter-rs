// Browser-E2E der Verwalter-Oberfläche gegen das echte Programm, MariaDB und Mailpit.
// Aufruf über scripts/e2e.sh (setzt BASE, MAILPIT_API und VERWALTER_LINK aus `newsletter benutzer anlegen`).
// Nur Adressen unter example.test. Kein Test öffnet mailto:, tel: oder sms: (die Seiten enthalten keine).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';
import { fileURLToPath } from 'node:url';

const BASE = process.env.BASE;
const API = process.env.MAILPIT_API;
const VERWALTER_LINK = process.env.VERWALTER_LINK;
const FIXTURES = fileURLToPath(new URL('../tests/fixtures/mailchimp/', import.meta.url));
assert.ok(BASE && API && VERWALTER_LINK, 'BASE, MAILPIT_API und VERWALTER_LINK fehlen');

const browser = await chromium.launch();
const fehler = [];
const CHEF = 'chef@example.test';
const PW = 'ein-langes-test-passwort';
const tag = Date.now().toString(36);

async function neueSeite(opt = {}) {
  const ctx = await browser.newContext({ locale: 'de-DE', ...opt });
  const p = await ctx.newPage();
  // Verstöße gegen die Inhaltsrichtlinie und Skriptfehler zählen als Fehlschlag.
  p.on('console', (m) => m.type() === 'error' && !/status of 4\d\d/.test(m.text()) && fehler.push(m.text()));
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

async function mail(to, subject) {
  const q = encodeURIComponent(`to:"${to}"`);
  for (let i = 0; i < 150; i++) {
    const sr = await (await fetch(`${API}/api/v1/search?query=${q}`)).json();
    const m = sr.messages?.find((x) => x.Subject.includes(subject));
    if (m) return (await (await fetch(`${API}/api/v1/message/${m.ID}`)).json()).Text;
    await new Promise((r) => setTimeout(r, 100));
  }
  throw new Error(`Mail „${subject}“ an ${to} nicht gefunden`);
}

function link(text, path) {
  const m = text.match(new RegExp(`https?://\\S+${path}\\?token=[A-Za-z0-9_%-]+`));
  assert.ok(m, `kein Link ${path} in:\n${text}`);
  return m[0];
}

const h1 = (p, text) => p.locator('h1').filter({ hasText: text }).first().waitFor();

/** Keine Links, die Telefon, SMS oder Mailprogramm öffnen würden. */
async function ohneKontaktLinks(p) {
  const n = await p.locator('a[href^="mailto:"], a[href^="tel:"], a[href^="sms:"]').count();
  assert.equal(n, 0, `mailto/tel/sms-Link auf ${p.url()}`);
}

async function nav(p, name) {
  const knopf = p.getByRole('button', { name: 'Navigation öffnen' });
  if (await knopf.isVisible()) await knopf.click();
  await p.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name, exact: true }).click();
}

async function passwortSetzen(p, l, pw) {
  await p.goto(l);
  await p.getByRole('heading', { name: 'Neues Passwort' }).waitFor();
  await p.getByLabel('Neues Passwort').fill('kurz');
  await p.getByText('Bitte mindestens 12 Zeichen verwenden.').waitFor();
  await p.getByLabel('Neues Passwort').fill(pw);
  await p.getByLabel('Passwort wiederholen').fill(pw);
  await p.getByRole('button', { name: 'Passwort festlegen' }).click();
  await p.getByRole('heading', { name: 'Passwort festgelegt' }).waitFor();
}

async function anmelden(p, email, pw) {
  await p.goto(`${BASE}/verwaltung`);
  await p.getByRole('heading', { name: 'Anmelden' }).waitFor();
  await p.getByLabel('E-Mail-Adresse').fill(email);
  await p.getByLabel('Passwort').fill(pw);
  await p.getByRole('button', { name: 'Anmelden', exact: true }).click();
}

// ---------------------------------------------------------------- Erster Verwalter über den Link vom Server
const p = await neueSeite();
await passwortSetzen(p, VERWALTER_LINK, PW);
// Der Link gilt nur einmal.
await p.goto(VERWALTER_LINK);
await p.getByText('Der Link wurde schon verwendet oder ist ungültig.').waitFor();

// Falsches Passwort: neutrale Meldung.
await anmelden(p, CHEF, 'falsches-passwort-123');
await p.getByText('Adresse oder Passwort stimmen nicht.').waitFor();
await p.getByLabel('Passwort').fill(PW);
await p.getByRole('button', { name: 'Anmelden', exact: true }).click();
await h1(p, 'Übersicht');
await p.getByText('Auf einen Blick').waitFor();
assert.equal(await p.locator('html').getAttribute('lang'), 'de');
await ohneKontaktLinks(p);
// Sitzungs-Cookie ist HttpOnly und SameSite=Strict.
const keks = (await p.context().cookies()).find((c) => c.name === 'nl_verwaltung');
assert.ok(keks?.httpOnly && keks.sameSite === 'Strict', JSON.stringify(keks));

// ---------------------------------------------------------------- Empfänger
await nav(p, 'Empfänger');
await h1(p, 'Empfänger');
const anna = `verw-anna-${tag}@example.test`;
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill('keine-adresse');
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByRole('dialog').getByRole('alert').waitFor();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(anna);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${anna} ist eingetragen und bekommt eine Bestätigungs-Mail.`).waitFor();
// Nie direkt aktiv: unbestätigt, bis die Person selbst bestätigt.
await p.getByLabel('Suche').fill(anna);
await p.locator('tr', { hasText: anna }).getByText('unbestätigt').waitFor();
const bestaetigung = link(await mail(anna, 'Bitte bestätigen Sie'), '/bestaetigen');
const leser = await neueSeite();
await leser.goto(bestaetigung);
await leser.click('button[type=submit]');
await h1(leser, 'Sie sind angemeldet');
await leser.context().close();
await p.reload();
await h1(p, 'Empfänger');
await p.getByLabel('Suche').fill(anna);
await p.locator('tr', { hasText: anna }).getByText('angemeldet', { exact: true }).waitFor();
// Filter „Abgemeldet“ zeigt sie nicht (Suche bleibt auf ihre Adresse beschränkt; die DB ist mit browser.mjs geteilt).
await p.getByLabel('Status').selectOption('abgemeldet');
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
await p.getByLabel('Status').selectOption('alle');
await p.locator('table').getByRole('link', { name: anna }).click();
await h1(p, anna);
await p.getByText('Anmeldung bestätigt').waitFor();
await p.getByText(/Von Chef hinzugefügt/).waitFor();
await ohneKontaktLinks(p);

// Zweite Adresse anlegen und abmelden.
const bert = `verw-bert-${tag}@example.test`;
await nav(p, 'Empfänger');
await p.getByRole('button', { name: 'Empfänger hinzufügen' }).click();
await p.getByRole('dialog').getByLabel('E-Mail-Adresse').fill(bert);
await p.getByRole('dialog').getByRole('button', { name: 'Hinzufügen' }).click();
await p.getByText(`${bert} ist eingetragen`).waitFor();
await p.getByLabel('Suche').fill(bert);
await p.locator('table').getByRole('link', { name: bert }).click();
await p.getByRole('button', { name: 'Empfänger abmelden' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Empfänger abmelden' }).click();
await p.getByText('Abgemeldet. Die Adresse bekommt keine Newsletter mehr.').waitFor();
await p.getByText('abgemeldet', { exact: true }).first().waitFor();

// Export als CSV.
await nav(p, 'Empfänger');
const [download] = await Promise.all([p.waitForEvent('download'), p.getByRole('link', { name: 'Export (CSV)' }).click()]);
const csv = await (await download.createReadStream()).toArray();
const csvText = Buffer.concat(csv).toString('utf8');
assert.ok(csvText.startsWith('email;status;'), csvText.slice(0, 80));
assert.ok(csvText.includes(anna));

// ---------------------------------------------------------------- Import mit Probelauf
await nav(p, 'Import');
await h1(p, 'Import');
await p.getByLabel('Angemeldete (subscribed)').setInputFiles(`${FIXTURES}angemeldet.csv`);
await p.getByLabel('Abgemeldete (unsubscribed)').setInputFiles(`${FIXTURES}abgemeldet.csv`);
await p.getByLabel('Bereinigte (cleaned)').setInputFiles(`${FIXTURES}bereinigt.csv`);
assert.ok(await p.getByRole('button', { name: 'Import ausführen' }).isDisabled(), 'erst nach Probelauf');
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
const neu = Number((await p.getByTestId('import-neu').innerText()).replace(/\D/g, ''));
assert.ok(neu > 0, 'Probelauf zählt neue Adressen');
assert.ok(!(await p.locator('main').innerText()).includes('import-anna@example.test'), 'Adressen nur gekürzt');
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill('import-');
await p.getByText('Keine Empfänger für diese Auswahl.').waitFor();
await nav(p, 'Import');
await p.getByLabel('Angemeldete (subscribed)').setInputFiles(`${FIXTURES}angemeldet.csv`);
await p.getByRole('button', { name: 'Probelauf' }).click();
await p.getByText('Probelauf: Es wurde nichts gespeichert.').waitFor();
await p.getByRole('button', { name: 'Import ausführen' }).click();
await p.getByText('Import ausgeführt und gespeichert.').waitFor();
await nav(p, 'Empfänger');
await p.getByLabel('Suche').fill('import-');
await p.locator('table').getByText('import-anna@example.test').waitFor();

// ---------------------------------------------------------------- Versand: Entwurf, Test-Mail, Freigabe mit Code
await nav(p, 'Versände');
await h1(p, 'Versände');
await p.getByRole('link', { name: 'Neuer Entwurf' }).click();
await h1(p, 'Neuer Entwurf');
const betreff = `Neuigkeiten ${tag}`;
await p.getByLabel('Betreff').fill(betreff);
await p.getByLabel('Text', { exact: true }).fill('Guten Tag,\n\nhier sind die Neuigkeiten aus der Beispielpraxis.');
await p.getByRole('button', { name: 'Entwurf anlegen' }).click();
await h1(p, betreff);
assert.ok(await p.getByRole('button', { name: 'Freigeben und versenden' }).isDisabled(), 'ohne Test keine Freigabe');
await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
await p.getByText(`Test-Mail an ${CHEF} verschickt.`).waitFor();
const test = await mail(CHEF, betreff);
const code = test.match(/\b(\d{6})\b/)?.[1];
assert.ok(code, `kein Code in der Test-Mail:\n${test}`);
await p.getByLabel('Code aus der Test-Mail').fill('000000' === code ? '111111' : '000000');
await p.getByRole('button', { name: 'Freigeben und versenden' }).click();
await p.getByRole('alert').waitFor();
await p.getByLabel('Code aus der Test-Mail').fill(code);
await p.getByRole('button', { name: 'Freigeben und versenden' }).click();
await p.getByText(/Freigegeben\. \d+ Mails werden nach und nach verschickt\./).waitFor();
await p.getByRole('heading', { name: 'Fortschritt' }).waitFor();
// Die bestätigte Leserin bekommt den Newsletter (Mailpit), die abgemeldete nicht.
await mail(anna, betreff);
await p.getByRole('button', { name: /Anhalten|Fortsetzen/ }).or(p.getByText('fertig verschickt')).first().waitFor();
await ohneKontaktLinks(p);

// ---------------------------------------------------------------- Benutzer einladen, Rechte, Sperren
await nav(p, 'Personen & Rechte');
await h1(p, 'Personen & Rechte');
await p.getByText('Du', { exact: true }).waitFor();
const pflege = `verw-pflege-${tag}@example.test`;
await p.getByRole('button', { name: 'Benutzer einladen' }).click();
const dlg = p.getByRole('dialog');
await dlg.getByLabel('Name').fill('Paula Pflege');
await dlg.getByLabel('E-Mail-Adresse').fill(pflege);
await dlg.getByRole('button', { name: 'Einladen' }).click();
await p.getByText('Paula Pflege ist angelegt').waitFor();
await p.getByText('Einladung offen').waitFor();
const einladung = await mail(pflege, 'Zugang');
assert.ok(einladung.includes('60 Minuten'), einladung);
const pp = await neueSeite();
await passwortSetzen(pp, link(einladung, '/verwaltung/passwort'), 'paulas-langes-passwort');
await anmelden(pp, pflege, 'paulas-langes-passwort');
await h1(pp, 'Übersicht');
// Adresspflege: keine Versände in der Leiste, Direktaufruf zeigt „Nicht freigegeben“.
const leiste = pp.getByRole('navigation', { name: 'Hauptnavigation' });
assert.equal(await leiste.getByRole('link', { name: 'Versände' }).count(), 0);
assert.equal(await leiste.getByRole('link', { name: 'Personen & Rechte' }).count(), 0);
await pp.goto(`${BASE}/verwaltung/versaende`);
await h1(pp, 'Nicht freigegeben');

// Der letzte Verwalter kann sich nicht selbst sperren.
await p.getByRole('button', { name: 'Chef sperren' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Sperren' }).click();
await p.getByText(/niemanden mehr/).waitFor();
// Paula sperren: Sie ist sofort abgemeldet.
await p.getByRole('button', { name: 'Paula Pflege sperren' }).click();
await p.getByRole('dialog').getByRole('button', { name: 'Sperren' }).click();
await p.getByText('Paula Pflege ist gesperrt und sofort abgemeldet.').waitFor();
await pp.goto(`${BASE}/verwaltung/empfaenger`);
await pp.getByRole('heading', { name: 'Anmelden' }).waitFor();
await pp.context().close();

// Gruppen und Protokoll.
await p.getByRole('link', { name: 'Gruppen und Rechte' }).click();
await p.getByRole('heading', { name: 'Adresspflege', level: 3 }).waitFor();
await p.getByRole('link', { name: 'Protokoll' }).click();
await p.getByText('Benutzer gesperrt').first().waitFor();
await p.getByText('Versand freigegeben').first().waitFor();

// Einstellungen ohne Zugangsdaten.
await nav(p, 'Einstellungen');
await h1(p, 'Einstellungen');
await p.getByText('Beispielpraxis').first().waitFor();
assert.ok(!/smtp|passwort|password|mysql/i.test(await p.locator('main').innerText()), 'keine Zugangsdaten');

// ---------------------------------------------------------------- Darstellung, Handy, Tastatur
await p.getByRole('button', { name: 'Darstellung ändern' }).click();
await p.getByRole('button', { name: 'Dunkel' }).click();
assert.ok(await p.locator('html').evaluate((e) => e.classList.contains('dark')));
await p.keyboard.press('Escape');
await p.reload();
assert.ok(await p.locator('html').evaluate((e) => e.classList.contains('dark')), 'Wahl bleibt nach Neuladen');

const handy = await neueSeite({ viewport: { width: 390, height: 844 }, hasTouch: true, isMobile: true });
await anmelden(handy, CHEF, PW);
await h1(handy, 'Übersicht');
const oeffnen = handy.getByRole('button', { name: 'Navigation öffnen' });
await oeffnen.click();
await handy.getByRole('navigation', { name: 'Hauptnavigation' }).getByRole('link', { name: 'Empfänger' }).waitFor();
await handy.keyboard.press('Escape');
await handy.getByRole('button', { name: 'Navigation öffnen' }).waitFor();
await nav(handy, 'Empfänger');
await h1(handy, 'Empfänger');
assert.equal(await handy.evaluate(() => document.documentElement.scrollWidth <= window.innerWidth + 1), true, 'kein waagrechtes Scrollen');

// Sprunglink „Zum Inhalt“ ist der erste Tab-Halt.
const tasten = await neueSeite();
await anmelden(tasten, CHEF, PW);
await h1(tasten, 'Übersicht');
await tasten.keyboard.press('Tab');
assert.equal(await tasten.evaluate(() => document.activeElement?.textContent?.trim()), 'Zum Inhalt');

// Abmelden.
await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
await p.getByText('Sie sind abgemeldet.').waitFor();

await browser.close();
assert.deepEqual(fehler, [], `Fehler in der Konsole:\n${fehler.join('\n')}`);
console.log('Verwaltung im Browser: grün.');
