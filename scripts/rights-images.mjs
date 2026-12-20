// Screenshots of the rights limits as seen by someone who manages people but may not do everything.
import { chromium } from './node_modules/playwright/index.mjs';
import { darstellung, foto, link, mailJa, passkeyEinrichten, postfach, verwaltungsApi } from './browser-hilfen.mjs';

const { BASE, MAILPIT_API, OUT, CHEF_LINK } = process.env;
const { mail } = postfach(MAILPIT_API);
const browser = await chromium.launch();
mailJa(browser);

const owner = await (await browser.newContext({ locale: 'de-DE' })).newPage();
await passkeyEinrichten(owner, CHEF_LINK);
const admin = await verwaltungsApi(owner.context(), BASE);
await admin.post('gruppen', {
  name: 'Büroleitung',
  beschreibung: 'Team verwalten und Empfänger pflegen',
  rechte: ['benutzer.verwalten', 'gruppen.verwalten', 'kontakte.lesen', 'kontakte.anlegen', 'kontakte.aendern', 'kontakte.abmelden', 'newsletter.bearbeiten'],
});
for (const [name, email, group] of [
  ['Lena Leitung', 'lena@example.test', 'Büroleitung'],
  ['Paul Pflege', 'paul@example.test', 'Adresspflege'],
  ['Vera Verwaltung', 'vera@example.test', 'Verwaltung'],
]) await admin.post('benutzer', { email, name, gruppen: [group] });

const leadContext = await browser.newContext({ locale: 'de-DE' });
const lead = await leadContext.newPage();
await passkeyEinrichten(lead, link(await mail('lena@example.test', 'Zugang'), '/verwaltung/einrichten'));
const state = await leadContext.storageState();
const paul = (await admin.get('benutzer')).benutzer.find((b) => b.email === 'paul@example.test').id;

for (const modus of ['hell', 'dunkel']) {
  for (const geraet of ['rechner', 'handy']) {
    const handy = geraet === 'handy';
    const p = await darstellung(browser, modus, geraet, handy ? { width: 390, height: 844 } : { width: 1280, height: 860 }, state);
    const shot = (name, caption, voll = true) => foto(p, `${OUT}/${name}-${modus}-${geraet}.png`, { voll, handy, caption });

    await p.goto(`${BASE}/verwaltung/personen`);
    await p.getByRole('button', { name: 'Paul Pflege entfernen' }).waitFor();
    await shot('people', 'Hier prüfen: Bei „Vera Verwaltung“, die mehr darf, sind die Knöpfe grau; bei „Paul Pflege“ gibt es „Entfernen“.');

    await p.getByRole('button', { name: 'Benutzer einladen' }).click();
    await p.getByRole('dialog').getByText('Ausgegraute Gruppen').waitFor();
    await shot('invite', 'Hier prüfen: Die Gruppe „Verwaltung“ ist grau und lässt sich nicht vergeben.', false);
    await p.getByRole('dialog').getByRole('button', { name: 'Abbrechen' }).click();

    await p.getByRole('button', { name: 'Paul Pflege entfernen' }).click();
    await p.getByRole('dialog').waitFor();
    await shot('remove-question', 'Hier prüfen: Entfernen fragt nach und sagt, was passiert.', false);
    await p.getByRole('dialog').getByRole('button', { name: 'Entfernen' }).click();
    await p.getByText('Paul Pflege hat keinen Zugang mehr').waitFor();
    await p.getByRole('button', { name: 'Paul Pflege entsperren' }).waitFor();
    await shot('removed', 'Hier prüfen: Die Meldung bestätigt das Entfernen; „Paul Pflege“ ist gesperrt.');

    await p.goto(`${BASE}/verwaltung/personen/gruppen`);
    await p.getByRole('heading', { name: 'Verwaltung', level: 3 }).waitFor();
    await shot('groups', 'Hier prüfen: Die Gruppe „Verwaltung“ lässt sich nur ansehen; der Grund steht dabei.');

    const api = await verwaltungsApi(p.context(), BASE);
    await api.post(`benutzer/${paul}/entsperren`);
    await p.context().close();
  }
}
await browser.close();
