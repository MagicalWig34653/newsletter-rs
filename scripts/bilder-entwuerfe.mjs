// Bilder zu „Entwürfe“ und „Versände“ (hell/dunkel, Rechner 1280×800 und Handy 390×844) mit Beispieldaten.
// Aufruf nur über scripts/bilder-entwuerfe.sh (setzt BASE, MAILPIT_API, OUT, VERWALTER_LINK, DB_CONTAINER).
// Mailpit lehnt Adressen unter alt.example.test ab (wie ein echter Mailserver): der Bericht zeigt Fehlschläge.
// Zwei Läufe über dieselbe Datenbank (BILDER_TEIL=1 und 2, siehe bilder-entwuerfe.sh): Teil 1 mit kleiner Stundengrenze,
// die den zweiten Versand mitten im Lauf hält („läuft“); Teil 2 ohne Grenzen, damit die Versände nach der Freigabe
// wirklich durchlaufen und jede Darstellung ihren eigenen, unterscheidbaren Newsletter bekommt.
import { chromium } from './node_modules/playwright/index.mjs';
import { mailJa } from './mail-ja.mjs';
import { execFileSync } from 'node:child_process';
import { mkdirSync, readFileSync } from 'node:fs';
import { join } from 'node:path';
import { fileURLToPath } from 'node:url';

const { BASE, MAILPIT_API: API, OUT, VERWALTER_LINK, DB_CONTAINER, STATE } = process.env;
const TEIL = process.env.BILDER_TEIL ?? '1';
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

/** `voll`: ganze Seite; sonst nur das, was ohne Scrollen im Fenster steht (so sieht es die Person). */
async function bild(p, name, modus, geraet, { voll = false, markiere = [] } = {}) {
  await p.getByText('Wird geladen …').first().waitFor({ state: 'detached' });
  await p.waitForTimeout(250);
  for (const q of markiere) await p.locator(q).first().waitFor({ timeout: 10_000 });
  await p.evaluate((sel) => { for (const q of sel) for (const e of document.querySelectorAll(q)) { e.style.outline = '3px solid #e11d48'; e.style.outlineOffset = '4px'; e.dataset.markiert = '1'; } }, markiere);
  await p.evaluate(() => document.activeElement instanceof HTMLElement && document.activeElement.blur());
  if (geraet !== 'handy') await p.mouse.move(RECHNER.width - 2, RECHNER.height - 2);
  const file = join(OUT, `${name}-${modus}-${geraet}.png`);
  if (voll) {
    const vp = p.viewportSize();
    const hoehe = await p.evaluate(() => document.documentElement.scrollHeight);
    if (hoehe > vp.height) await p.setViewportSize({ width: vp.width, height: hoehe });
    await p.waitForTimeout(150);
    await p.screenshot({ path: file, animations: 'disabled' });
    await p.setViewportSize(vp);
  } else await p.screenshot({ path: file, animations: 'disabled' });
  await p.evaluate(() => document.querySelectorAll('[data-markiert]').forEach((e) => { e.style.outline = ''; e.style.outlineOffset = ''; delete e.dataset.markiert; }));
  console.log('  ' + file);
}
const alle = async (f) => { for (const m of Object.keys(modi)) for (const g of Object.keys(geraete)) { const p = await kontext(m, g); await f(p, m, g); await p.context().close(); } };
const vorschauTab = async (p) => {
  const k = p.getByRole('group', { name: 'Ansicht' }).getByRole('button', { name: 'Vorschau', exact: true });
  if (await k.isVisible()) await k.click();
};
const schreibenTab = async (p, name = 'Schreiben') => {
  const k = p.getByRole('group', { name: 'Ansicht' }).getByRole('button', { name, exact: true });
  if (await k.isVisible()) await k.click();
};
const VOR = '[aria-labelledby=vorschau-titel]';
const UMSCHALTER = '[aria-label=Ansicht]';
const mailBereit = async (p) => {
  const iframe = p.getByRole('region', { name: 'Vorschau' }).locator('iframe');
  if (await iframe.count()) await iframe.contentFrame().locator('body').waitFor();
  else await p.getByRole('region', { name: 'Vorschau' }).locator('pre').waitFor();
};

const gruss = '\n\nFreundliche Grüße\nIhre Beispielpraxis';
async function testCode(id, betreff) {
  const alt = await bekannte(CHEF, betreff);
  await post(`versaende/${id}/test`);
  return (await mail(CHEF, betreff, alt)).match(/\b(\d{6})\b/)[1];
}
async function bisStatus(id, ok, sek = 90) {
  for (let i = 0; i < sek * 5; i++) {
    const d = await get(`versaende/${id}`);
    if (ok(d)) return d;
    await warte(200);
  }
  throw new Error(`Versand ${id} erreicht den Zustand nicht`);
}
if (TEIL === '1') {
// 1) Leere Listen (noch nichts angelegt).
await alle(async (p, m, g) => {
  await geh(p, '/drafts', 'Entwürfe');
  await p.getByText('Noch keine Entwürfe.').waitFor();
  await bild(p, 'entwuerfe-leer', m, g, { voll: true });
  await geh(p, '/campaigns', 'Versände');
  await p.getByText('Noch nichts verschickt.').waitFor();
  await bild(p, 'versaende-leer', m, g, { voll: true });
});

// 2) Beispieldaten: Leser, zwei nicht erreichbare Adressen, ein fertiger, ein laufender, ein angehaltener Versand, zwei Entwürfe.
const leser = ['anna.beispiel', 'bernd.muster', 'carla.test', 'dirk.probe', 'erika.demo'];
for (const [i, n] of leser.entries()) {
  const email = `${n}@example.test`;
  await rq.post(`${BASE}/api/anmelden`, { data: { email, einwilligung: true, quelle: 'website' }, headers: { 'X-Forwarded-For': `198.51.100.${i + 10}`, Origin: BASE } });
  const l = new URL(link(await mail(email, 'Bitte bestätigen Sie'), '/bestaetigen'));
  await rq.post(`${BASE}/api/bestaetigen`, { data: { token: l.searchParams.get('token') }, headers: { 'X-Forwarded-For': `198.51.100.${i + 10}`, Origin: BASE } });
}
const zeilen = readFileSync(join(FIXTURES, 'angemeldet.csv'), 'utf8').split(/\r?\n/);
await post('import', {
  dateien: [{ art: 'angemeldet', name: 'angemeldet-alt.csv', inhalt: [zeilen[0], ...['carla.alt', 'dirk.alt'].map((a) => zeilen[1].replace('import-anna@example.test', `${a}@alt.example.test`))].join('\n') + '\n' }],
  zeitzone: 'Europe/Berlin',
  ausfuehren: true,
});
const v1 = await post('versaende', { betreff: 'Neuigkeiten im Dezember', text: `Guten Tag,\n\ndie Praxis ist vom 24. bis 26. Dezember geschlossen.${gruss}` });
await post(`versaende/${v1.id}/freigeben`, { code: await testCode(v1.id, 'Neuigkeiten im Dezember') });
const b1 = await bisStatus(v1.id, (d) => d.versand.status === 'done', 120);
if (b1.bericht.failed.length === 0) throw new Error('Versand 1 ohne Fehlschlag: Mailpit lehnt alt.example.test nicht ab?');
const v3 = await post('versaende', { betreff: 'Grippeimpfung ab sofort', text: `Guten Tag,\n\nab sofort impfen wir gegen Grippe, ohne Termin.${gruss}` });
await post(`versaende/${v3.id}/freigeben`, { code: await testCode(v3.id, 'Grippeimpfung ab sofort') });
await bisStatus(v3.id, (d) => d.bericht.sent > 0);
await warte(3000);
if ((await get(`versaende/${v3.id}`)).bericht.pending === 0) throw new Error('Versand 2 ist schon fertig; Stundengrenze greift nicht');
const v4 = await post('versaende', { betreff: 'Urlaub im Februar', text: `Guten Tag,\n\nvom 9. bis 13. Februar ist die Praxis geschlossen.${gruss}` });
await post(`versaende/${v4.id}/freigeben`, { code: await testCode(v4.id, 'Urlaub im Februar') });
await post(`versaende/${v4.id}/anhalten`);
const v2 = await post('versaende', { betreff: 'Sprechzeiten ab Januar', text: `Guten Tag,\n\nab dem 5. Januar gelten neue Sprechzeiten:\nMontag bis Freitag 8 bis 12 Uhr,\nDienstag und Donnerstag zusätzlich 15 bis 18 Uhr.${gruss}` });
const html = '<!doctype html><html lang="de"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width"><style>body{margin:0;font-family:Arial,Helvetica,sans-serif;color:#1f2933}.k{max-width:600px;margin:0 auto;padding:24px}h1{color:#0054a3;font-size:24px}a.b{display:inline-block;background:#0054a3;color:#fff;padding:10px 18px;border-radius:6px;text-decoration:none}</style></head><body><div class="k"><h1>Einladung zum Sommerfest</h1><p>Am 12. Juli feiern wir unser Sommerfest im Garten der Beispielpraxis. Es gibt Kaffee, Kuchen und Musik.</p><p><a class="b" href="https://example.test/sommerfest">Zum Programm</a></p><p>Wir freuen uns auf Sie!</p></div></body></html>';
const vSommer = await post('versaende', { betreff: 'Einladung zum Sommerfest', text: `Guten Tag,\n\nam 12. Juli feiern wir unser Sommerfest im Garten der Beispielpraxis. Wir freuen uns auf Sie!${gruss}`, html });

// 3) Listen mit Inhalt.
await alle(async (p, m, g) => {
  await geh(p, '/drafts', 'Entwürfe');
  await p.getByRole('link', { name: /Sprechzeiten ab Januar/ }).waitFor();
  await bild(p, 'entwuerfe-liste', m, g, { voll: true });
  await geh(p, '/campaigns', 'Versände');
  await p.getByRole('link', { name: /Urlaub im Februar/ }).waitFor();
  await bild(p, 'versaende-liste', m, g, { voll: true });
});

// 4) Entwurf: Vorschau neben dem Text (Rechner) bzw. hinter dem Umschalter (Handy).
await alle(async (p, m, g) => {
  await geh(p, '/drafts/neu', 'Neuer Entwurf');
  await bild(p, 'entwurf-neu', m, g, { markiere: g === 'handy' ? [UMSCHALTER] : [VOR] });
  if (g === 'handy') { await vorschauTab(p); await bild(p, 'entwurf-neu-vorschau', m, g, { markiere: [VOR] }); }
  await geh(p, `/drafts/${vSommer.id}`, 'Einladung zum Sommerfest');
  await mailBereit(p).catch(() => {});
  await bild(p, 'entwurf-schreiben', m, g, { markiere: g === 'handy' ? [UMSCHALTER] : [VOR] });
  if (g === 'handy') {
    await vorschauTab(p);
    await mailBereit(p);
    await p.getByRole('region', { name: 'Vorschau' }).locator('iframe').contentFrame().getByRole('heading', { name: 'Einladung zum Sommerfest' }).waitFor();
    await bild(p, 'entwurf-vorschau', m, g, { markiere: [VOR] });
  } else {
    await p.getByRole('region', { name: 'Vorschau' }).locator('iframe').contentFrame().getByRole('heading', { name: 'Einladung zum Sommerfest' }).waitFor();
    await bild(p, 'entwurf-vorschau', m, g, { markiere: [VOR] });
    // Nach unten gescrollt, bei „Test und Freigabe“: die Vorschau bleibt rechts im Bild.
    await p.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
    await p.waitForTimeout(300);
    await bild(p, 'entwurf-gescrollt', m, g, { markiere: [VOR, '[aria-labelledby=freigabe]'] });
  }
});

// 5) Bericht eines Versands (fertig, mit Fehlschlägen): Rechner nebeneinander, Handy mit Umschalter.
await alle(async (p, m, g) => {
  await geh(p, `/campaigns/${v1.id}`, 'Neuigkeiten im Dezember');
  await bild(p, 'versand-bericht', m, g, { markiere: g === 'handy' ? [UMSCHALTER] : [VOR] });
  if (g === 'handy') { await vorschauTab(p); await mailBereit(p); await bild(p, 'versand-bericht-vorschau', m, g, { markiere: [VOR] }); }
  await geh(p, `/campaigns/${v3.id}`, 'Grippeimpfung ab sofort');
  await bild(p, 'versand-laeuft', m, g, { markiere: ['[aria-labelledby=fortschritt]'] });
});
}

if (TEIL === '2') {
// 6) Nach der Freigabe: die Person landet bei den Versänden und sieht den Fortschritt (je Darstellung ein eigener Entwurf).
const betreffe = ['Praxis am 2. Januar geschlossen', 'Neue Telefonnummer ab Februar', 'Erinnerung: Vorsorgetermin vereinbaren', 'Dank für ein gutes Jahr'];
let nr = 0;
for (const m of Object.keys(modi)) {
  for (const g of Object.keys(geraete)) {
    const betreff = betreffe[nr++];
    const v = await post('versaende', { betreff, text: `Guten Tag,\n\n${betreff}. Alles Weitere erfahren Sie bei uns in der Praxis.${gruss}` });
    const p = await kontext(m, g);
    await geh(p, `/drafts/${v.id}`, betreff);
    const alt = await bekannte(CHEF, betreff);
    await p.getByRole('button', { name: 'Test-Mail an mich' }).click();
    await p.getByText(`Test-Mail an ${CHEF} verschickt.`).waitFor();
    const code = (await mail(CHEF, betreff, alt)).match(/\b(\d{6})\b/)[1];
    await bild(p, 'entwurf-getestet', m, g, { markiere: ['[aria-labelledby=freigabe]'] });
    await p.getByLabel('Code aus der Test-Mail').fill(code);
    await p.getByRole('button', { name: /freigeben und versenden/i }).click();
    await p.getByText(/Freigegeben\. .* Mails werden nach und nach verschickt\./).waitFor();
    await p.waitForURL(new RegExp(`/verwaltung/campaigns/${v.id}$`));
    await bild(p, 'versand-freigegeben', m, g, { markiere: ['[aria-labelledby=fortschritt]'] });
    // Der Entwurf ist aus „Entwürfe“ verschwunden und steht unter „Versände“.
    await geh(p, '/campaigns', 'Versände');
    await p.getByRole("link", { name: new RegExp(betreff) }).first().waitFor();
    await bild(p, 'versaende-nach-freigabe', m, g, { voll: true });
    await p.context().close();
  }
}
}
await browser.close();
console.log('Bilder fertig.');
