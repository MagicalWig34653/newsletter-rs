// Browser-E2E: Anmeldung, Bestätigung, Abmeldung und ungültiger Link durch die echte Oberfläche.
// Aufruf über scripts/e2e.sh (setzt BASE und MAILPIT_API).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';

const BASE = process.env.BASE;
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

async function anmeldenUndBestaetigen(p, email) {
  await p.goto(`${BASE}/anmelden?quelle=browser`);
  await assert.doesNotReject(h1(p).filter({ hasText: 'Newsletter Anmeldung' }).waitFor());
  assert.equal(await p.getByTestId('marke').innerText(), 'Beispielpraxis');
  await p.fill('#email', email);
  await p.click('#einwilligung');
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();

  const l = link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen');
  await p.goto(l);
  await h1(p).filter({ hasText: 'Anmeldung bestätigen' }).waitFor();
  // Das Öffnen allein bestätigt nicht: der Link ist weiterhin gültig.
  const tok = new URL(l).searchParams.get('token');
  assert.equal((await fetch(`${BASE}/api/bestaetigen?token=${tok}`)).status, 200);
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Sie sind angemeldet' }).waitFor();
  assert.equal((await fetch(`${BASE}/api/bestaetigen?token=${tok}`)).status, 404, 'nach Bestätigung verbraucht');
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
  await h1(p).filter({ hasText: 'Newsletter abbestellen' }).waitFor();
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
  await p.getByText('dann schicken wir Ihnen einen Link zum Abbestellen').waitFor();
  await p.goto(`${BASE}/abmelden?token=gibtsnicht`);
  await h1(p).filter({ hasText: 'Dieser Link ist nicht mehr gültig' }).waitFor();
  await p.getByText('dann schicken wir Ihnen einen neuen Link zum Abbestellen').waitFor();
  await p.fill('#email', 'keine-adresse');
  await p.$eval('form', (f) => (f.noValidate = true));
  await p.click('button[type=submit]');
  await p.locator('#fehler').filter({ hasText: 'name@example.org' }).waitFor();
  assert.equal(await p.getAttribute('#email', 'aria-invalid'), 'true');
  await p.fill('#email', email);
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Bitte prüfen Sie Ihr Postfach' }).waitFor();
  await p.goto(link(await mail(email, 'Newsletter abbestellen'), '/abmelden'));
  await h1(p).filter({ hasText: 'Newsletter abbestellen' }).waitFor();
  await p.click('button[type=submit]');
  await h1(p).filter({ hasText: 'Sie sind abgemeldet' }).waitFor();
  console.log('ok (e) neuer Abmelde-Link im Browser');
}

await browser.close();
// 404-Antworten der API meldet Chromium als Konsolenfehler ("Failed to load resource"); die sind erwartet.
const echteFehler = fehler.filter((f) => !f.includes('Failed to load resource'));
assert.deepEqual(echteFehler, [], 'Fehler in der Browser-Konsole');
console.log('Browser-E2E grün.');
