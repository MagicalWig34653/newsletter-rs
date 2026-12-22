// Browser-E2E: Anmeldung, Bestätigung, Abmeldung und ungültiger Link durch die echte Oberfläche.
// Aufruf über scripts/e2e.sh (setzt BASE, BASE_TEXTE, BASE_ABOS und MAILPIT_API).
import { chromium } from '../scripts/node_modules/playwright/index.mjs';
import assert from 'node:assert/strict';

const BASE = process.env.BASE;
// Zweite Instanz mit eigenen Texten aus der Konfiguration (`e2e-seed --heading/--intro/--button/--topic`).
const BASE_TEXTE = process.env.BASE_TEXTE;
// Dritte Instanz mit zwei öffentlichen Newslettern („Praxis-Neuigkeiten“, „Rezepte & Tipps“).
const BASE_ABOS = process.env.BASE_ABOS;
const API = process.env.MAILPIT_API;
const browser = await chromium.launch();
const fehler = [];
if (process.argv.includes('--filters')) {
  const { passkeyEinrichten } = await import('../scripts/browser-hilfen.mjs');
  const page = await browser.newPage({ locale: 'de-DE', viewport: { width: 1280, height: 850 } });
  page.setDefaultTimeout(6000);
  await passkeyEinrichten(page, process.env.VERWALTER_LINK);
  const button = (name) => page.getByRole('button', { name, exact: true });
  await button('Weiter zur Verwaltung').click();
  await page.getByRole('heading', { name: 'Übersicht' }).first().waitFor();
  await page.goto(BASE + '/verwaltung/empfaenger');
  const capture = async (state, fullPage = false) => {
    if (!process.env.FILTER_IMAGES) return;
    for (const width of [1280, 390])
      for (const colorScheme of ['light', 'dark']) {
        await page.setViewportSize({ width, height: width === 390 ? 844 : 850 });
        await page.emulateMedia({ colorScheme, reducedMotion: 'reduce' });
        await page.evaluate(() => document.fonts.ready);
        assert.ok(await page.evaluate(() => document.documentElement.scrollWidth <= innerWidth));
        await page.screenshot({
          path: process.env.FILTER_IMAGES + '/' + state + '-' + width + '-' + colorScheme + '.png',
          animations: 'disabled',
          fullPage,
        });
      }
    await page.setViewportSize({ width: 1280, height: 850 });
  };
  await button('Filter').click();
  assert.equal(await button('Gruppe').count(), 0);
  await button('Herkunft').waitFor();
  // "Unzustellbar" lives in one place only: under Status.
  assert.equal(await button('Zustellbarkeit').count(), 0);
  await capture('kinds');
  await button('Tags').click();
  const dialogTop = () => page.getByRole('dialog').evaluate((el) => Math.round(el.getBoundingClientRect().top));
  await page.getByLabel('Muss alle haben', { exact: true }).waitFor();
  await page.waitForTimeout(400);
  const topBefore = await dialogTop();
  const pick = async (label, name, id) => {
    await page.getByLabel(label, { exact: true }).fill(name.slice(0, 3));
    // Opening the suggestion list must not move the window.
    assert.ok(Math.abs((await dialogTop()) - topBefore) <= 1, 'dialog moved while the list was open');
    await button(name + ' hinzufügen').click();
    // The person keeps working in the bucket they picked from.
    assert.equal(await page.evaluate(() => document.activeElement?.id), id);
  };
  await pick('Muss alle haben', 'Patienteninfo', 'tags_all');
  await pick('Muss mindestens einen haben', 'Konzerte', 'tags_any');
  await pick('Muss mindestens einen haben', 'Vorstand', 'tags_any');
  await pick('Darf keinen haben', 'Ehemalige', 'tags_none');
  const sentence = 'Patienteninfo und (Konzerte oder Vorstand), ohne Ehemalige';
  await page.getByRole('dialog').getByText(sentence, { exact: false }).waitFor();
  await button('2 Treffer anzeigen').waitFor();
  await capture('tags');
  await button('2 Treffer anzeigen').click();
  await page.waitForURL(/tags_none=/);
  await page.reload();
  await page.getByText(sentence, { exact: false }).first().waitFor();
  const rows = page.locator('tbody tr');
  await rows.first().waitFor();
  assert.deepEqual(await rows.locator('a').allTextContents(), ['ben@example.test', 'anna@example.test']);
  // The chip reads like the rule itself.
  await button('Tags: ' + sentence).waitFor();
  await capture('results');
  await page.getByLabel('Suche', { exact: true }).fill('clara');
  await page.getByText('Keine Empfänger für diese Auswahl.').waitFor();
  // The empty state names which restriction removes everyone and offers the next smaller step.
  await page.getByText('Ohne die Suche „clara“ wären es 2 Empfänger.').waitFor();
  await page.getByText('Ohne den Filter „Tags“ wäre es 1 Empfänger.').waitFor();
  await capture('empty');
  await button('Filter „Tags“ entfernen').click();
  await page.getByText('1 Empfänger', { exact: true }).waitFor();
  assert.deepEqual(await page.locator('tbody tr a').allTextContents(), ['clara@example.test']);
  await page.goBack();
  await page.goBack();
  await rows.nth(1).waitFor();
  let release;
  const gate = new Promise((resolve) => (release = resolve));
  await page.route('**/api/empfaenger?*', async (route) => {
    await gate;
    await route.fulfill({ status: 500, json: {} });
  });
  await page.reload();
  await button('Filter').waitFor();
  await page.locator('[data-slot=skeleton]:visible').first().waitFor();
  await capture('loading');
  release();
  await button('Erneut versuchen').waitFor();
  await capture('error');
  await page.unrouteAll();
  await button('Erneut versuchen').click();
  await rows.nth(1).waitFor();
  await page.evaluate(async () => {
    const api = '/verwaltung/api/';
    const { csrf } = await (await fetch(api + 'sitzung')).json();
    const post = async (path, body) => {
      const result = await fetch(api + path, {
        method: 'POST',
        headers: { 'Content-Type': 'application/json', 'X-CSRF-Token': csrf },
        body: JSON.stringify(body),
      });
      if (!result.ok) throw new Error('Failed to prepare group');
      return result.json();
    };
    const { id } = await post('contact-groups', { name: 'Chor' });
    const { empfaenger } = await (await fetch(api + 'empfaenger?search=anna')).json();
    await post('contact-groups/' + id + '/members', { contacts: [empfaenger[0].id], active: true });
  });
  await page.reload();
  await button('Filter').click();
  await button('Gruppe').click();
  await page.getByLabel('Chor (1)').check();
  await button('1 Treffer anzeigen').click();
  await page.waitForURL(/groups=/);
  await page.getByText('1 Empfänger', { exact: true }).waitFor();
  assert.deepEqual(await rows.locator('a').allTextContents(), ['anna@example.test']);
  await button('Filter').click();
  await button('Zeitraum').click();
  await page.getByLabel('Von', { exact: true }).fill('2026-03-30');
  await page.getByLabel('Bis', { exact: true }).fill('2026-03-29');
  await page.getByRole('alert').filter({ hasText: 'Das Enddatum liegt vor dem Anfangsdatum.' }).waitFor();
  await button('Abbrechen').click();
  // „Keine Treffer“ names the real cause, never offers a step that ends at zero again and keeps the bucket
  // „mindestens einen“ apart from the required tags.
  const tagId = await page.evaluate(async () => {
    const tags = await (await fetch('/verwaltung/api/tags')).json();
    return Object.fromEntries(tags.map((tag) => [tag.name, String(tag.id)]));
  });
  const concert = tagId.Konzerte;
  const board = tagId.Vorstand;
  const box = page.getByTestId('no-hits');
  const actions = async () => (await box.getByRole('button').allTextContents()).map((text) => text.trim());
  // Exactly one step carries the main action; the others are quieter.
  const main = async () => {
    const buttons = box.getByTestId('main-action');
    assert.equal(await buttons.count(), 1);
    return (await buttons.textContent()).trim();
  };
  const resetAll = 'Alle Filter zurücksetzen';
  const open = async (query) => {
    await page.goto(BASE + '/verwaltung/empfaenger?' + query);
    await box.waitFor();
    // The next steps appear once their numbers are known.
    await box.getByRole('button').first().waitFor();
  };
  const relax = 'Ein passender Tag reicht';
  // Each scenario reports on its own, so one run shows everything that is still wrong.
  const failures = [];
  const scenario = async (name, run) => {
    try {
      await run();
    } catch (error) {
      failures.push(name + ': ' + String(error.message).split('\n').slice(0, 3).join(' '));
    }
  };
  // 1. Tags contradict each other (nobody has both): one smaller step with its number, and one way out.
  await scenario('tags contradict each other', async () => {
    await open(`tags_all=${concert},${board}`);
    await box.getByText('Wenn ein passender Tag reicht, wären es 4 Empfänger.').waitFor();
    await box.getByText('Ohne den Filter „Tags“ wären es 5 Empfänger.').waitFor();
    // The cause is named, in the words of the concept.
    await box.getByText('Niemand hat „Konzerte“ und „Vorstand“ zugleich.').waitFor();
    assert.deepEqual(await actions(), [relax, 'Filter „Tags“ entfernen']);
    assert.equal(await main(), relax);
    await capture('nohit-tag-contradiction', true);
    await button(relax).click();
    await page.getByText('4 Empfänger', { exact: true }).waitFor();
    assert.ok(/tags_any=/.test(page.url()) && !/tags_all=/.test(page.url()), page.url());
  });
  // 2. The status is the cause: it says so and the tag step is offered with its own number.
  await scenario('status is the cause', async () => {
    await open(`tags_all=${tagId.Patienteninfo},${concert}&statuses=pending`);
    await box.getByText('Ohne den Filter „Status“ wären es 2 Empfänger.').waitFor();
    await box.getByText('Wenn ein passender Tag reicht, wäre es 1 Empfänger.').waitFor();
    // Both filters are named as the cause. Removing the tags would end at the same one recipient as relaxing them,
    // so only one of the two is offered; the step with the most recipients is the main action.
    await box.getByText('Die Filter „Tags“ und „Status“ passen nicht zusammen.').waitFor();
    assert.deepEqual(await actions(), ['Filter „Status“ entfernen', relax, resetAll]);
    assert.equal(await main(), 'Filter „Status“ entfernen');
    await capture('nohit-tags-and-status', true);
    await button(relax).click();
    await page.getByText('1 Empfänger', { exact: true }).waitFor();
    assert.deepEqual(await page.locator('tbody tr a').allTextContents(), ['emil@example.test']);
  });
  // 3. Relaxing the tags would still end at zero: the step is not offered.
  await scenario('relaxing would end at zero', async () => {
    await open(`tags_all=${concert},${board}&statuses=pending`);
    await box.getByText('Ohne den Filter „Tags“ wäre es 1 Empfänger.').waitFor();
    await box.getByText('Niemand hat „Konzerte“ und „Vorstand“ zugleich.').waitFor();
    // No search is active, so the reset does not talk about one.
    assert.deepEqual(await actions(), ['Filter „Tags“ entfernen', resetAll]);
    assert.equal(await main(), 'Filter „Tags“ entfernen');
    assert.equal(await box.getByText(/Kein Empfänger hat alle gewählten Tags/).count(), 0);
  });
  // 4. An existing bucket „mindestens einen“ is never merged with the required tags.
  await scenario('bucket any stays apart', async () => {
    await open(`tags_all=${concert},${board}&tags_any=${tagId.Patienteninfo},${tagId.Ehemalige}`);
    await box.getByText('Ohne den Filter „Tags“ wären es 5 Empfänger.').waitFor();
    await box.getByText('Niemand hat „Konzerte“ und „Vorstand“ zugleich.').waitFor();
    assert.deepEqual(await actions(), ['Filter „Tags“ entfernen']);
    await capture('nohit-bucket-any', true);
  });
  // 5. One filter, one main action: no second button with the same effect.
  await scenario('one filter one action', async () => {
    await open('statuses=cleaned');
    await box.getByText('Ohne den Filter „Status“ wären es 5 Empfänger.').waitFor();
    assert.deepEqual(await actions(), ['Filter „Status“ entfernen']);
    assert.equal(await main(), 'Filter „Status“ entfernen');
    // One restriction is obvious: no extra sentence about the cause.
    assert.equal(await box.getByText(/passen nicht zusammen|schließt alle aus/).count(), 0);
    await open('search=zzz');
    await box.getByText('Ohne die Suche „zzz“ wären es 5 Empfänger.').waitFor();
    assert.deepEqual(await actions(), ['Suche entfernen']);
    // Two things are active and no single step helps: only then a reset makes sense.
    await open('statuses=cleaned&search=zzz');
    await box.getByText('Weder der Filter „Status“ noch die Suche „zzz“ findet für sich einen Empfänger.').waitFor();
    assert.deepEqual(await actions(), ['Suche und Filter zurücksetzen']);
    assert.equal(await main(), 'Suche und Filter zurücksetzen');
  });
  // 5b. One filter alone empties an otherwise matching selection: it is named as the cause.
  await scenario('one filter excludes the rest', async () => {
    await open('statuses=cleaned&tags_all=' + tagId.Patienteninfo);
    await box.getByText('Der Filter „Status“ schließt alle aus, die die übrigen Filter durchlassen.').waitFor();
    assert.equal(await main(), 'Filter „Status“ entfernen');
  });
  // 6. An old link with „zustellbar“ reads as a sentence.
  await scenario('old link chip', async () => {
    await page.goto(BASE + '/verwaltung/empfaenger?deliverable=false');
    // The chip (a plain label, it can only be removed) and the sentence under the bar read the same.
    await page.getByText('Zustellbarkeit: unzustellbar', { exact: true }).nth(1).waitFor();
    await page.goto(BASE + '/verwaltung/empfaenger?deliverable=true');
    await page.getByText('Zustellbarkeit: zustellbar', { exact: true }).nth(1).waitFor();
  });
  // Escape closes an open suggestion list first; the dialog and the picked tags stay. A second Escape closes the dialog.
  await scenario('escape', async () => {
    await page.goto(BASE + '/verwaltung/empfaenger');
    await button('Filter').click();
    await button('Tags').click();
    await page.getByLabel('Muss alle haben', { exact: true }).fill('Pat');
    await button('Patienteninfo hinzufügen').click();
    await page.getByLabel('Muss alle haben', { exact: true }).fill('Kon');
    await button('Konzerte hinzufügen').waitFor();
    await page.keyboard.press('Escape');
    await button('Konzerte hinzufügen').waitFor({ state: 'hidden' });
    await button('Patienteninfo entfernen').waitFor();
    await page.keyboard.press('Escape');
    await page.getByRole('dialog').waitFor({ state: 'hidden' });
  });
  assert.deepEqual(failures, []);
  await page.route('**/api/sitzung', async (route) => {
    const response = await route.fetch();
    await route.fulfill({ response, json: { ...(await response.json()), all_contacts: false } });
  });
  await page.goto(BASE + '/verwaltung/empfaenger');
  await button('Filter').click();
  await button('Tags').waitFor();
  assert.equal(await button('Gruppe').count(), 0);
  assert.equal(await button('Herkunft').count(), 0);
  await browser.close();
  process.exit(0);
}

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
  // No sentence about a welcome mail: it can be switched off ("Mails an Leser").
  angemeldet: 'Schön, dass Sie dabei sind! Ab jetzt erhalten Sie unseren Newsletter.',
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
  // The page "Bitte bestätigen" comes from the server ("Mails an Leser"), with the same validity as the mail.
  await p.getByText('Der Link gilt 7 Tage.').waitFor();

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
  await p.getByText('Sie sind jetzt auch von allen anderen Newslettern abgemeldet.').waitFor();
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
