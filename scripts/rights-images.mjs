// Browser test and screenshots of the rights limits, as seen by someone who manages people but may not do everything.
import assert from 'node:assert/strict';
import { chromium } from './node_modules/playwright/index.mjs';
import { darstellung, foto, link, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from './browser-hilfen.mjs';

const { BASE, MAILPIT_API, OUT, CHEF_LINK } = process.env;
const { mail } = postfach(MAILPIT_API);
const browser = await chromium.launch();
mailJa(browser);

const owner = await (await browser.newContext({ locale: 'de-DE' })).newPage();
await passkeyEinrichten(owner, CHEF_LINK);
const admin = await verwaltungsApi(owner.context(), BASE);
// A customer name as people would read it, instead of the default of a fresh installation.
await admin.post('customers/1', { name: 'Beispielpraxis' });
await admin.post('roles', {
  name: 'Büroleitung',
  description: 'Team verwalten und Empfänger pflegen',
  rights: ['benutzer.verwalten', 'gruppen.verwalten', 'kontakte.lesen', 'kontakte.anlegen', 'kontakte.aendern', 'kontakte.abmelden', 'newsletter.bearbeiten'],
});
for (const [name, email, group] of [
  ['Lena Leitung', 'lena@example.test', 'Büroleitung'],
  ['Paul Pflege', 'paul@example.test', 'Adresspflege'],
  ['Vera Verwaltung', 'vera@example.test', 'Verwaltung'],
]) await admin.post('users', { email, name, roles: [group] });

const leadContext = await browser.newContext({ locale: 'de-DE' });
const lead = await leadContext.newPage();
await passkeyEinrichten(lead, link(await mail('lena@example.test', 'Zugang'), '/admin/setup'));
const state = await leadContext.storageState();
const paul = (await admin.get('users')).benutzer.find((b) => b.email === 'paul@example.test').id;

for (const modus of ['hell', 'dunkel']) {
  for (const geraet of ['rechner', 'handy']) {
    const handy = geraet === 'handy';
    const p = await darstellung(browser, modus, geraet, handy ? { width: 390, height: 844 } : { width: 1280, height: 860 }, state);
    const shot = (name, caption, voll = true) => foto(p, `${OUT}/${name}-${modus}-${geraet}.png`, { voll, handy, caption });

    const dialog = p.getByRole('dialog');
    const lockedReason = 'Nicht änderbar, weil Sie das selbst nicht dürfen';
    // Locked and free boxes must differ by shape, not only by the colour of the text.
    const checkLocked = async (scope) => {
      const boxStyle = (name) => scope.getByRole('checkbox', { name }).evaluate((el) => getComputedStyle(el).borderStyle);
      await scope.getByText(lockedReason).first().waitFor();
      assert.equal(await scope.getByRole('checkbox', { name: /^Verwaltung/ }).isDisabled(), true);
      assert.equal(await boxStyle(/^Verwaltung/), 'dashed');
      assert.notEqual(await boxStyle(/^Büroleitung/), 'dashed');
    };

    await p.goto(`${BASE}/admin/people`);
    const paulsLink = p.locator('main').getByRole('link', { name: 'Paul Pflege', exact: true });
    await paulsLink.waitFor();
    await shot('people', 'Hier prüfen: Keine Knöpfe auf den Karten, die ganze Karte öffnet die Person.');

    // Who may do more than oneself: the page says so and offers no change to the access.
    await p.locator('main').getByRole('link', { name: 'Vera Verwaltung', exact: true }).click();
    await p.getByText('Diese Person darf mehr als Sie.', { exact: false }).waitFor();
    assert.equal(await p.getByRole('button', { name: 'Sperren', exact: true }).isDisabled(), true);
    assert.equal(await p.getByRole('button', { name: 'Name ändern' }).count(), 0);
    await shot('exceeds', 'Hier prüfen: Oben steht, warum man an Vera nichts am Zugang ändern kann.');
    await p.getByRole('link', { name: 'Alle Personen' }).click();

    await p.getByRole('button', { name: 'Person anlegen' }).click();
    await checkLocked(dialog);
    await shot('invite', 'Hier prüfen: Jede gesperrte Rolle nennt ihren Grund und hat ein gestricheltes Kästchen.', false);
    await dialog.getByRole('button', { name: 'Abbrechen' }).click();

    // Everything about a person happens on their page.
    await paulsLink.click();
    await checkLocked(p.getByRole('listitem', { name: 'Beispielpraxis', exact: true }));
    await shot('change-roles', 'Hier prüfen: Auf der Seite der Person nennt jede gesperrte Rolle den Grund.');

    await p.getByRole('button', { name: 'Sperren', exact: true }).click();
    await dialog.getByText('Zuordnung und Rollen bleiben gespeichert', { exact: false }).waitFor();
    await shot('lock-question', 'Hier prüfen: „Sperren“ ist eine Pause, die Zuordnung bleibt.', false);
    await dialog.getByRole('button', { name: 'Abbrechen' }).click();

    await p.getByRole('button', { name: 'Bei Beispielpraxis entfernen' }).click();
    await dialog.waitFor();
    await shot('remove-question', 'Hier prüfen: Entfernen fragt nach und sagt, was passiert.', false);
    await dialog.getByRole('button', { name: 'Entfernen' }).click();
    await p.getByText('Paul Pflege ist entfernt').waitFor();
    assert.equal(await p.getByRole('button', { name: 'Bei Beispielpraxis entfernen' }).count(), 0);
    await shot('removed-page', 'Hier prüfen: Die Seite sagt, dass Paul entfernt ist, und bietet „Entsperren“ an.');
    await p.getByRole('link', { name: 'Alle Personen' }).click();
    const card = p.getByRole('listitem').filter({ hasText: 'paul@example.test' });
    await card.getByText('entfernt', { exact: true }).waitFor();
    // The page fades in while it slides: measure once it stands.
    await p.locator('#inhalt').evaluate((el) => Promise.all(el.getAnimations({ subtree: true }).map((a) => a.finished)));
    assert.equal(await card.getByText('noch nicht eingerichtet').count(), 0, 'no open invitation for a removed person');
    // Text on the card of a removed person stays readable (WCAG 1.4.3), including any fading of the card.
    const contrast = (locator) =>
      locator.evaluate((el) => {
        const g = Object.assign(document.createElement('canvas'), { width: 1, height: 1 }).getContext('2d', { willReadFrequently: true });
        const paint = (color) => ((g.fillStyle = color), g.fillRect(0, 0, 1, 1));
        const lum = () => [...g.getImageData(0, 0, 1, 1).data].slice(0, 3)
          .map((c) => (c / 255 <= 0.04045 ? c / 255 / 12.92 : ((c / 255 + 0.055) / 1.055) ** 2.4))
          .reduce((sum, c, i) => sum + c * [0.2126, 0.7152, 0.0722][i], 0);
        const chain = [];
        for (let n = el; n; n = n.parentElement) chain.unshift(getComputedStyle(n));
        paint('white');
        let opacity = 1;
        for (const style of chain) {
          opacity *= Number(style.opacity);
          paint(style.backgroundColor);
        }
        const back = lum();
        g.globalAlpha = opacity;
        paint(chain.at(-1).color);
        const [hi, lo] = [lum(), back].sort((a, b) => b - a);
        return (hi + 0.05) / (lo + 0.05);
      });
    for (const [what, locator] of [
      ['badge', card.getByText('entfernt', { exact: true })],
      ['address', card.getByText('paul@example.test')],
      ['dates', card.getByText('Letzte Anmeldung')],
      ['groups label', card.getByText('Nach dem Entsperren wieder:')],
    ]) {
      const ratio = await contrast(locator);
      assert.ok(ratio >= 4.5, `${what} (${modus}, ${geraet}): contrast ${ratio.toFixed(2)} is below 4.5`);
    }
    await shot('removed', 'Hier prüfen: Die Karte von „Paul Pflege“ ist gut lesbar und steht als „entfernt“ da.');

    await p.getByRole('button', { name: 'Person anlegen' }).click();
    await dialog.getByLabel('Name').fill('Paul Pflege');
    await dialog.getByLabel('E-Mail-Adresse').fill('paul@example.test');
    await dialog.getByRole('button', { name: 'Anlegen und einladen' }).click();
    await dialog.getByText('Paul Pflege wurde entfernt').waitFor();
    await shot('reinvite', 'Hier prüfen: Neu einladen nennt den Zustand und den Weg zurück („Entsperren“).', false);
    await dialog.getByRole('button', { name: 'Abbrechen' }).click();

    await p.goto(`${BASE}/admin/people/roles`);
    await p.getByRole('heading', { name: 'Verwaltung', level: 3 }).waitFor();
    const admins = p.getByRole('region', { name: 'Verwaltung' });
    // Roles are closed on the phone (card FF25E07D).
    if (handy) await admins.getByRole('button', { name: 'Verwaltung', expanded: false }).click();
    await admins.getByText('Ändern kann die Rolle nur, wer mindestens so viel darf.', { exact: false }).waitFor();
    assert.equal(await admins.getByRole('button', { name: 'Rechte speichern' }).count(), 0, 'nothing to save here');
    await shot('roles', 'Hier prüfen: Gesperrte Kästchen sind gestrichelt; bei „Verwaltung“ steht der Grund.');

    const api = await verwaltungsApi(p.context(), BASE);
    await api.post(`users/${paul}/unblock`);
    await p.context().close();
  }
}
await browser.close();
