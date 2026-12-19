// Browser-E2E: Anmeldung, Bestätigung, Abmeldung und ungültiger Link durch die echte Oberfläche.
// Aufruf über scripts/e2e.sh (setzt BASE, BASE_TEXTE, BASE_ABOS und MAILPIT_API).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';

const BASE = process.env.BASE;
// Zweite Instanz mit eigenen Texten aus der Konfiguration (NEWSLETTER_SIGNUP_* und NEWSLETTER_TOPIC).
const BASE_TEXTE = process.env.BASE_TEXTE;
// Dritte Instanz mit zwei öffentlichen Newslettern („Praxis-Neuigkeiten“, „Rezepte & Tipps“).
const BASE_ABOS = process.env.BASE_ABOS;
const API = process.env.MAILPIT_API;
const browser = await chromium.launch();
const fehler = [];

async function neueSeite() {
  const ctx = await browser.newContext({ locale: 'de-DE' });
  const p = await ctx.newPage();
  // Verstöße gegen die Inhaltsrichtlinie und Skriptfehler zählen als Fehlschlag.
  p.on('console', (m) => m.type() === 'error' && fehler.push(m.text()));
  p.on('pageerror', (e) => fehler.push(String(e)));
  return p;
}

const addr = (tag) => `browser-${tag}-${Date.now().toString(36)}@example.test`;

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
  assert.ok(m, `kein Link ${path} in:\n${text}`);
  return m[0];
}

const h1 = (p) => p.locator('h1');

const STANDARD = {
  base: BASE,
  ueberschrift: 'Newsletter',
  einleitung: 'Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein.',
  knopf: 'Anmelden',
  angemeldet: 'Ab jetzt erhalten Sie unseren Newsletter. Zur',
};
const VEREIN = {
  base: BASE_TEXTE,
  ueberschrift: 'Neues aus dem Verein',
  // Konfigurierte Texte erscheinen als Text, nicht als HTML.
  einleitung: 'Bleiben Sie auf dem Laufenden <b>jetzt</b>.',
  knopf: 'Eintragen',
  angemeldet: 'Ab jetzt erhalten Sie unseren Newsletter mit Neuigkeiten aus dem Verein.',
};

async function anmeldenUndBestaetigen(p, email, t = STANDARD) {
  await p.goto(`${t.base}/anmelden?quelle=browser`);
  // Am Rechner ist der Knopf so breit wie das E-Mail-Feld (wie schon am Handy).
  await p.getByRole('button', { name: t.knopf }).waitFor();
  const feld = await p.locator('input[type=email]').boundingBox();
  const absenden = await p.getByRole('button', { name: t.knopf }).boundingBox();
  assert.ok(p.viewportSize().width >= 1024, 'Prüfung braucht ein Rechnerfenster');
  assert.ok(Math.abs(absenden.width - feld.width) <= 1 && Math.abs(absenden.x - feld.x) <= 1, `Knopf ${JSON.stringify(absenden)} nicht so breit wie das Feld ${JSON.stringify(feld)}`);
  await p.getByRole('heading', { level: 1, name: t.ueberschrift, exact: true }).waitFor();
  assert.equal(await p.getByTestId('marke').innerText(), 'Beispielpraxis');
  assert.equal(await p.getByTestId('einleitung').innerText(), t.einleitung);
  assert.equal(await p.locator('form b').count(), 0, 'HTML aus der Konfiguration');
  // Ohne Eintrag unter „Einstellungen“ keine (leeren) Links zu Datenschutz und Impressum.
  assert.equal(await p.locator('main a').count(), 0, 'Link ohne Eintrag');
  assert.equal((await p.locator('button[type=submit]').innerText()).trim(), t.knopf);
  await p.fill('#email', email);
  await p.click('#einwilligung');
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  // Die Frist kommt vom Server (`frist_tage`), wie die in der Mail.
  await p.getByText('Der Link ist 7 Tage gültig.').waitFor();

  const l = link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen');
  await p.goto(l);
  await h1(p).filter({ hasText: 'Anmeldung bestätigen' }).waitFor();
  // Das Öffnen allein bestätigt nicht: der Link ist weiterhin gültig.
  const tok = new URL(l).searchParams.get('token');
  assert.equal((await fetch(`${t.base}/api/bestaetigen?token=${tok}`)).status, 200);
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Sie sind angemeldet' }).waitFor();
  assert.ok((await p.locator('main').innerText()).includes(t.angemeldet), 'Satz auf der Seite „Sie sind angemeldet“');
  assert.equal((await fetch(`${t.base}/api/bestaetigen?token=${tok}`)).status, 404, 'nach Bestätigung verbraucht');
}

// (a) Anmeldung und Bestätigung
{
  const p = await neueSeite();
  await anmeldenUndBestaetigen(p, addr('a'));
  console.log('ok (a) Anmeldung und Bestätigung im Browser');
}

// Fehlermeldung bei ungültiger Eingabe
{
  const p = await neueSeite();
  await p.goto(`${BASE}/anmelden`);
  await p.fill('#email', 'keine-adresse');
  await p.click('#einwilligung');
  await p.$eval('form', (f) => (f.noValidate = true));
  await p.click('button[type=submit]');
  await p.locator('#fehler').filter({ hasText: 'Bitte geben Sie eine gültige E-Mail-Adresse ein' }).waitFor();
  assert.equal(await p.getAttribute('#email', 'aria-invalid'), 'true');
  console.log('ok Fehlermeldung bei ungültiger Adresse');
}

// (c) Abmeldung über die Seite
{
  const p = await neueSeite();
  const email = addr('c');
  await anmeldenUndBestaetigen(p, email);
  const l = link(await mail(email, 'Willkommen'), '/abmelden');
  await p.goto(l);
  await h1(p).filter({ hasText: 'Vom Newsletter abmelden' }).waitFor();
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
  console.log('ok (c) Abmeldung im Browser');
}

// (d) Ungültiger Link
{
  const p = await neueSeite();
  await p.goto(`${BASE}/bestaetigen?token=gibtsnicht`);
  await h1(p).filter({ hasText: 'Dieser Link ist nicht mehr gültig' }).waitFor();
  await p.getByText('Haben Sie Ihre Anmeldung bereits bestätigt?').waitFor();
  await p.goto(`${BASE}/abmelden?token=gibtsnicht`);
  await h1(p).filter({ hasText: 'Dieser Link ist nicht mehr gültig' }).waitFor();
  await p.goto(`${BASE}/gibtsnicht`);
  await h1(p).filter({ hasText: 'Seite nicht gefunden' }).waitFor();
  console.log('ok (d) ungültiger Link und unbekannte Seite im Browser');
}

// (e) Neuer Abmelde-Link über die Seite eines ungültigen Links, auch ohne Token erreichbar
{
  const p = await neueSeite();
  const email = addr('e');
  await anmeldenUndBestaetigen(p, email);
  await p.goto(`${BASE}/abmelden`);
  await p.getByText('dann schicken wir Ihnen einen Abmelde-Link').waitFor();
  await p.goto(`${BASE}/abmelden?token=gibtsnicht`);
  await h1(p).filter({ hasText: 'Dieser Link ist nicht mehr gültig' }).waitFor();
  await p.getByText('dann schicken wir Ihnen einen neuen Abmelde-Link').waitFor();
  await p.fill('#email', 'keine-adresse');
  await p.$eval('form', (f) => (f.noValidate = true));
  await p.click('button[type=submit]');
  await p.locator('#fehler').filter({ hasText: 'name@example.org' }).waitFor();
  assert.equal(await p.getAttribute('#email', 'aria-invalid'), 'true');
  await p.fill('#email', email);
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await p.goto(link(await mail(email, 'Vom Newsletter abmelden'), '/abmelden'));
  await h1(p).filter({ hasText: 'Vom Newsletter abmelden' }).waitFor();
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
  console.log('ok (e) neuer Abmelde-Link im Browser');
}

// (f) Konfigurierte Texte auf der Seite und in der Willkommens-Mail
{
  const p = await neueSeite();
  const email = addr('f');
  await anmeldenUndBestaetigen(p, email, VEREIN);
  const w = await mail(email, 'Willkommen');
  assert.ok(w.includes('unseren Newsletter mit Neuigkeiten aus dem Verein.'), w);
  console.log('ok (f) konfigurierte Texte im Browser und in der Willkommens-Mail');
}

// (g) Drosselung beim Anfordern eines neuen Abmelde-Links (eigene Instanz, eigener Zähler)
{
  for (let i = 0; i < 5; i++) {
    await fetch(`${BASE_TEXTE}/api/abmeldelink`, {
      method: 'POST',
      headers: { 'Content-Type': 'application/json' },
      body: JSON.stringify({ email: addr('viel') }),
    });
  }
  const p = await neueSeite();
  await p.goto(`${BASE_TEXTE}/abmelden`);
  await p.fill('#email', addr('g'));
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Einen Moment bitte' }).waitFor();
  await p.getByText('Von Ihrem Internetanschluss kamen gerade sehr viele Anfragen.').waitFor();
  assert.equal(await p.getByText('Anmeldungen').count(), 0, 'Anmeldetext auf der Abmeldeseite');
  await p.getByRole('link', { name: 'Zurück zum Formular' }).click();
  await p.getByText('dann schicken wir Ihnen einen Abmelde-Link').waitFor();
  console.log('ok (g) Drosselung beim neuen Abmelde-Link');
}

// (h) „E-Mail“ wird auf schmalen Bildschirmen nie am Bindestrich getrennt.
{
  // Prüft bei Breiten von 300 bis 440 Pixeln, dass jedes „E-Mail…“-Wort auf einer Zeile steht.
  async function ungetrennt(p, seite) {
    for (let w = 300; w <= 440; w += 2) {
      await p.setViewportSize({ width: w, height: 844 });
      const getrennt = await p.evaluate(() => {
        const funde = [];
        const tw = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
        for (let n = tw.nextNode(); n; n = tw.nextNode()) {
          for (const m of n.data.matchAll(/E-Mail(-[A-Za-zÄÖÜäöüß]+)?/g)) {
            const r = document.createRange();
            r.setStart(n, m.index);
            r.setEnd(n, m.index + m[0].length);
            const zeilen = new Set([...r.getClientRects()].map((x) => Math.round(x.top)));
            if (zeilen.size > 1) funde.push(n.data.slice(Math.max(0, m.index - 20), m.index + 20));
          }
        }
        return funde;
      });
      assert.deepEqual(getrennt, [], `${seite} bei ${w} px: „E-Mail“ getrennt`);
    }
  }
  const p = await neueSeite();
  await p.goto(`${BASE}/anmelden`);
  await h1(p).filter({ hasText: 'Newsletter' }).waitFor();
  await ungetrennt(p, 'Anmeldung');
  // Absenden über die zweite Instanz: die Anmeldegrenze der ersten ist durch die Tests oben fast erreicht.
  await p.goto(`${BASE_TEXTE}/anmelden`);
  await h1(p).filter({ hasText: 'Neues aus dem Verein' }).waitFor();
  await p.fill('#email', 'keine-adresse');
  await p.click('#einwilligung');
  await p.$eval('form', (f) => (f.noValidate = true));
  await p.click('button[type=submit]');
  await p.locator('#fehler').waitFor();
  await ungetrennt(p, 'Fehlermeldung');
  await p.fill('#email', addr('h'));
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await ungetrennt(p, 'Danke');
  await p.goto(`${BASE}/bestaetigen?token=gibtsnicht`);
  await h1(p).filter({ hasText: 'Dieser Link ist nicht mehr gültig' }).waitFor();
  await ungetrennt(p, 'Link ungültig');
  await p.goto(`${BASE}/abmelden`);
  await h1(p).filter({ hasText: 'Vom Newsletter abmelden' }).waitFor();
  await ungetrennt(p, 'Abmelde-Link anfordern');
  await p.fill('#email', addr('h2'));
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await ungetrennt(p, 'Abmelde-Link angefordert');
  console.log('ok (h) „E-Mail“ wird auf schmalen Bildschirmen nicht getrennt');
}

{
  // F6 (Audit 03.12.): Eine fremde Webseite lässt den Browser ihrer Besucher ohne Vorabfrage (no-cors,
  // text/plain) an die API senden. Das darf weder einen Kontakt anlegen noch eine Mail auslösen.
  const email = addr('fremd');
  // Im Einsatz liegen fremde Seite und Newsletter beide im Internet. Hier liegt die API auf 127.0.0.1;
  // damit Chromium den Abruf nicht schon als Zugriff ins lokale Netz sperrt, ist diese Sperre aus.
  const fremd = await chromium.launch({ args: ['--disable-features=LocalNetworkAccessChecks'] });
  const ctx = await fremd.newContext({ locale: 'de-DE' });
  const p = await ctx.newPage();
  await p.route('http://fremd.example.test/**', (r) =>
    r.fulfill({ contentType: 'text/html', body: '<!doctype html><title>Fremde Seite</title><p>Hallo</p>' }),
  );
  await p.goto('http://fremd.example.test/');
  const status = await p.evaluate(
    async ([base, email]) => {
      const opts = (body) => ({ method: 'POST', mode: 'no-cors', body: JSON.stringify(body) });
      await fetch(`${base}/api/anmelden`, opts({ email, einwilligung: true }));
      await fetch(`${base}/api/abmeldelink`, opts({ email }));
      return 'gesendet';
    },
    [BASE, email],
  );
  assert.equal(status, 'gesendet');
  await new Promise((r) => setTimeout(r, 1500));
  const sr = await (await fetch(`${API}/api/v1/search?query=${encodeURIComponent(`to:"${email}"`)}`)).json();
  assert.equal(sr.messages_count, 0, 'Mail nach Anfrage einer fremden Seite');
  await fremd.close();
  console.log('ok (i) Anfragen fremder Webseiten lösen nichts aus');
}

// (j) Mehrere Newsletter: Auswahlseite, eigene Bestätigung je Newsletter, Abmeldung je Abo und von allen
{
  const p = await neueSeite();
  const email = addr('j');
  await p.goto(`${BASE_ABOS}/anmelden`);
  const praxis = p.getByRole('checkbox', { name: /Praxis-Neuigkeiten/ });
  const rezepte = p.getByRole('checkbox', { name: /Rezepte & Tipps/ });
  await rezepte.waitFor();
  assert.equal(await p.getByRole('checkbox').count(), 2);
  assert.equal(await praxis.getAttribute('aria-checked'), 'false', 'nichts vorab angekreuzt');
  await p.fill('#email', email);
  await p.click('button[type=submit]');
  await p.locator('#fehler').filter({ hasText: 'mindestens einen Newsletter' }).waitFor();
  await praxis.click();
  await rezepte.click();
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await p.getByText('je gewähltem Newsletter eine eigene').waitFor();

  let abmelden;
  for (const name of ['Praxis-Neuigkeiten', 'Rezepte & Tipps']) {
    await p.goto(link(await mail(email, `Bitte bestätigen Sie Ihre Anmeldung: ${name}`), '/bestaetigen'));
    await p.getByText(`„${name}“`).waitFor();
    await p.click('button[type=submit]');
    await h1(p).filter({ hasText: 'Sie sind angemeldet' }).waitFor();
    await p.getByText(`„${name}“`).waitFor();
    abmelden = link(await mail(email, `Willkommen: ${name}`), '/abmelden');
  }

  await p.goto(abmelden);
  await p.getByText('„Rezepte & Tipps“').waitFor();
  await p.getByRole('button', { name: 'Abmelden', exact: true }).click();
  await h1(p).filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
  await p.getByText('Sie erhalten noch:').waitFor();
  await p.getByRole('listitem').filter({ hasText: 'Praxis-Neuigkeiten' }).waitFor();
  await p.getByRole('button', { name: 'Auch von allen anderen Newslettern abmelden' }).click();
  await p.getByText('Sie erhalten von uns keine Newsletter mehr.').waitFor();
  assert.equal(await p.getByRole('button', { name: /allen anderen/ }).count(), 0);

  // Die Seite eines Newsletters: seine Texte, er ist angekreuzt, weitere lassen sich aufklappen.
  await p.goto(`${BASE_ABOS}/anmelden/rezepte`);
  await h1(p).filter({ hasText: 'Rezepte aus der Küche' }).waitFor();
  assert.equal(await rezepte.getAttribute('aria-checked'), 'true');
  assert.equal(await praxis.isVisible(), false);
  await p.getByRole('button', { name: 'Weitere Newsletter anzeigen' }).click();
  await praxis.waitFor();
  console.log('ok (j) Auswahlseite, Bestätigung und Abmeldung je Newsletter');
}

await browser.close();
// 404-Antworten der API meldet Chromium als Konsolenfehler ("Failed to load resource"); die sind erwartet.
const echteFehler = fehler.filter((f) => !f.includes('Failed to load resource'));
assert.deepEqual(echteFehler, [], 'Fehler in der Browser-Konsole');
console.log('Browser-E2E grün.');
