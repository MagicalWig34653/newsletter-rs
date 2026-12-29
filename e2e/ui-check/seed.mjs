// Invented data for the click-through: long names and addresses, several entries everywhere, one mail with pasted
// HTML, one newsletter with an own domain. Everything goes through the admin API, so it works against a release image.
import { link, postfach, verwaltungsApi } from '../../scripts/browser-hilfen.mjs';

export const ADMIN = 'chef@example.test';
export const LOW_RIGHTS = 'mia.muster@example.test';
export const MARKER = 'Tannenzweig';
export const OWN_DOMAIN = 'newsletter.beispielpraxis-am-stadtpark.example.test';

export async function seed({ context, base, mailApi, smtpHost, smtpPort }) {
  const { post, get } = await verwaltungsApi(context, base);
  const { mail } = postfach(mailApi);
  const done = [];
  const missed = [];
  // One step that an older or newer release does not know must not stop the run; the report names it.
  const step = async (name, run) => {
    try { await run(); done.push(name); } catch (e) { missed.push(`${name}: ${String(e.message ?? e).split('\n')[0]}`); }
  };
  const ids = {};

  await step('newsletter name', () => post('customers/1', { name: 'Beispielpraxis Sonnenschein' }));
  await step('mail servers', async () => {
    const server = (bezeichnung, standard) => ({ bezeichnung, host: smtpHost, port: smtpPort, tls: 'none', absender_name: 'Beispielpraxis am Stadtpark', absender_adresse: 'post@example.test', standard });
    await post('mail-servers', server('Praxis-Postfach', true));
    await post('mail-servers', server('Aktionen und Veranstaltungen', false));
  });
  const tags = [];
  // System mails and reader pages carry the logo; without one a defect around it cannot show.
  await step('logo', async () => {
    const page = await context.newPage();
    await page.setViewportSize({ width: 320, height: 128 });
    await page.setContent('<body style="margin:0;height:128px;display:flex;align-items:center;justify-content:center;background:#0054a3;color:#fff;font:bold 44px Arial">Beispiel</body>');
    await post('media', { filename: 'logo-beispiel.png', data: (await page.screenshot()).toString('base64'), alt_text: 'Logo Beispielpraxis' });
    await page.setViewportSize({ width: 1440, height: 900 });
    await page.goto(`${base}/admin/settings`);
    await page.getByRole('navigation', { name: 'Kategorien' }).getByRole('link', { name: /^Branding/ }).click({ timeout: 8000 });
    await page.locator('#logo-image').getByRole('button', { name: 'Bild wählen' }).click({ timeout: 8000 });
    await page.getByTestId('media-picker').getByRole('button', { name: /logo-beispiel/ }).click({ timeout: 8000 });
    await page.getByRole('button', { name: 'Speichern', exact: true }).first().click({ timeout: 8000 });
    await page.getByText('Gespeichert.').waitFor({ timeout: 8000 });
    await page.close();
  });
  await step('tags', async () => {
    for (const name of ['Kartenverkauf', 'Sommerfest', 'Rückenkurs am Dienstagabend', 'Ernährung', 'Laufgruppe', 'Vorträge']) tags.push((await post('tags', { name })).id);
  });
  const recipients = ['maximiliane-theodora.von-langenfeld-ostermann@beispielverein-am-stadtpark.example.test',
    ...Array.from({ length: 30 }, (_, i) => `person${String(i + 1).padStart(2, '0')}.beispiel@example.test`)];
  await step('recipients', async () => { for (const email of recipients) await post('recipients', { email }); });
  await step('one confirmed reader', async () => {
    const reader = await context.browser().newContext({ locale: 'de-DE' });
    const page = await reader.newPage();
    await page.goto(link(await mail(recipients[1], 'Bitte bestätigen Sie'), '/confirm'));
    await page.click('button[type=submit]');
    await page.locator('h1').filter({ hasText: 'Sie sind angemeldet' }).waitFor();
    await reader.close();
  });
  await step('forms', async () => {
    for (const [name, tag] of [['Website', tags[0]], ['Anmeldung zum Sommerfest mit Kinderprogramm', tags[1]]]) {
      await post('ways', { name, tag_id: tag, integration: 'php', confirmation_mail: false });
    }
    // A form with HTML code, so the template of the forms and its dialogs are part of the click-through.
    await post('ways', { name: 'Startseite', tag_id: tags[0], integration: 'domain', confirmation_mail: true });
  });
  const body = Array.from({ length: 6 }, (_, i) => `Absatz ${i + 1}: Neues aus der Beispielpraxis, mit Terminen und Hinweisen.`).join('\n\n');
  const html = `<div style="background:#8a2f38;color:#fff;padding:32px;text-align:center"><h1>Weihnachtsfeier ${MARKER}</h1></div><p style="padding:0 24px">Liebe Familien, die Lichter funkeln.</p>`;
  const test = async (id, subject) => {
    await post(`campaigns/${id}/test`);
    return (await mail(ADMIN, subject)).match(/\b(\d{6})\b/)[1];
  };
  await step('sent campaigns', async () => {
    for (const betreff of ['Frühlingsfest im April', 'Neue Kurse ab Mai']) {
      const { id } = await post('campaigns', { betreff, text: body });
      await post(`campaigns/${id}/release`, { code: await test(id, betreff) });
      ids.campaign = id;
    }
  });
  await step('drafts', async () => {
    await post('campaigns', { betreff: 'Winterpause', text: body });
    ids.htmlDraft = (await post('campaigns', { betreff: 'Einladung zur Weihnachtsfeier der Gruppe Sonnenschein', text: body, html })).id;
    await test(ids.htmlDraft, 'Einladung zur Weihnachtsfeier');
  });
  await step('second newsletter, people, roles', async () => {
    await post('customers', { name: 'Beispielwerkstatt Süd' });
    // A one-line name: the sidebar head is lower then, and its insets differ.
    await post('customers', { name: 'Yoga' });
    await post('roles', { name: 'Theke', description: 'Pflegt die Empfängerliste', rights: ['kontakte.lesen'] });
    for (const [name, email] of [['Mia Muster', LOW_RIGHTS], ['Maximiliane Theodora von Langenfeld-Ostermann', 'maximiliane@example.test']]) {
      await post('users', { name, email, roles: ['Theke'] });
    }
  });
  await step('own domain of the first newsletter', () => post('link-address', { mode: 'subdomain', host: OWN_DOMAIN }, { 'X-Mandant': '1' }));
  await step('record ids', async () => {
    ids.recipient = (await get('recipients')).zeilen?.[0]?.id ?? 1;
    ids.person = (await get('users')).benutzer?.[0]?.id ?? 1;
  });
  return { ids, done, missed };
}
