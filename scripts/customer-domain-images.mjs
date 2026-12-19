// Screenshots of the address in mails (card 9BE7E000): settings card in all states, form dialog with its own address,
// reader page on the customer's own address. Light and dark, phone and desktop, to docs/bilder/kundendomain/.
import { chromium } from './node_modules/playwright/index.mjs';
import { darstellung, foto, passkeyEinrichten, verwaltungsApi } from './browser-hilfen.mjs';
import assert from 'node:assert/strict';
import { execFileSync } from 'node:child_process';
import { mkdirSync } from 'node:fs';
import { join } from 'node:path';

const BASE = process.env.BASE;
const OUT = process.env.OUT;
const DB_CONTAINER = process.env.DB_CONTAINER;
const PORT = new URL(BASE).port;
const sql = (q) => execFileSync('docker', ['exec', DB_CONTAINER, 'mariadb', '-uroot', '-ptestpw', 'bilder', '-e', q]);
const fresh = () => sql('UPDATE sessions SET confirmed_at = UTC_TIMESTAMP(3)');
mkdirSync(OUT, { recursive: true });

const DEVICES = { desktop: { width: 1440, height: 900 }, handy: { width: 390, height: 844 } };
const browser = await chromium.launch({ args: ['--lang=de-DE', '--host-resolver-rules=MAP *.example.test 127.0.0.1'] });

const data = await browser.newContext();
const first = await data.newPage();
await passkeyEinrichten(first, process.env.VERWALTER_LINK);
const { post } = await verwaltungsApi(data, BASE, fresh);
await post('mandanten/1', { name: 'Beispielpraxis' });
await post('einstellungen', { akzentfarbe: '#0054a3', ueberschrift: 'Neues aus der Beispielpraxis' });
const tag = await post('tags', { name: 'Kurse' });
await post('ways', { name: 'Kursseite', tag_id: tag.id ?? tag.tag?.id });
const state = await data.storageState();

const done = [];
// "Here check:" line per image (what the person deciding should look at), shown above the page.
const HINTS = {
  '01': 'Hier prüfen: Die Karte „Adresse in E-Mails“ zeigt, welche Adresse die Links in Mails gerade nutzen.',
  '02': 'Hier prüfen: Die Fehlermeldung sagt in einfachen Worten, was noch fehlt (DNS-Eintrag).',
  '03': 'Hier prüfen: Die Anleitung nennt die Schritte für die eigene Unteradresse.',
  '04': 'Hier prüfen: Nach dem Speichern steht die neue Adresse unter „Gilt gerade“.',
  '05': 'Hier prüfen: Das Formular kann für den Bestätigungslink eine eigene Adresse haben.',
  '06': 'Hier prüfen: Die Formularliste zeigt je Formular, über welche Adresse bestätigt wird.',
  '07': 'Hier prüfen: Die Anmeldeseite läuft auf der Adresse des Kunden.',
  '08': 'Hier prüfen: Seite auf der eigenen Website (SDK) mit Schlüsseldatei; „Prüfen und speichern“ gilt nur für diese Karte.',
  '10': 'Hier prüfen: Beim neuen Formular steht die Adresse für Bestätigungen vorn, vorgewählt ist der Standard des Kunden.',
  '09': 'Hier prüfen: Bei falscher Seite oder falschem Schlüssel steht verständlich, was zu tun ist.',
};
async function decorate(p, name) {
  // Show an example domain instead of the local test address, then add the "Here check" line.
  await p.evaluate(({ port, hint }) => {
    const re = new RegExp(`(https?://)?localhost(:${port})?`, 'g');
    const w = document.createTreeWalker(document.body, NodeFilter.SHOW_TEXT);
    for (let n = w.nextNode(); n; n = w.nextNode()) n.textContent = n.textContent.replace(re, (m, scheme) => `${scheme ? 'https://' : ''}newsletter.example.test`);
    for (const i of document.querySelectorAll('input')) if (re.test(i.value)) i.value = i.value.replace(re, 'newsletter.example.test');
    document.getElementById('shot-hint')?.remove();
    const bar = document.createElement('div');
    bar.id = 'shot-hint';
    bar.textContent = hint;
    bar.style.cssText = 'position:fixed;bottom:0;left:0;right:0;z-index:99999;font:14px system-ui;padding:8px 12px;background:#0054a3;color:#fff;text-align:center';
    document.body.append(bar);
  }, { port: PORT, hint: HINTS[name.slice(0, 2)] ?? '' });
}
async function shot(p, name, mode, device, marked, block) {
  await p.getByText('Wird geladen …').first().waitFor({ state: 'detached' }).catch(() => {});
  await p.waitForTimeout(200);
  await decorate(p, name);
  if (marked) {
    const el = p.locator(marked).first();
    await el.scrollIntoViewIfNeeded();
    await el.evaluate((e) => { e.style.outline = '3px solid #e11d48'; e.style.outlineOffset = '4px'; });
    await el.evaluate((e, block) => e.scrollIntoView({ block }), block ?? (device === 'handy' && !marked.includes('alert') ? 'start' : 'center'));
  }
  const file = join(OUT, `${name}-${mode}${device === 'handy' ? '-handy' : ''}.png`);
  await foto(p, file, { voll: false, handy: device === 'handy' });
  done.push(file);
}

for (const mode of ['hell', 'dunkel']) {
  for (const device of ['desktop', 'handy']) {
    // Fresh state per run: system address, no own hosts.
    sql("UPDATE mandanten SET link_mode = 'system', link_url = NULL; UPDATE optin_ways SET link_host = NULL, link_page = NULL; DELETE FROM optin_ways WHERE name = 'Newsletter-Seite'; DELETE FROM customer_hosts");
    fresh();
    const p = await darstellung(browser, mode, device, DEVICES[device], state);
    const ctx = p.context();
    const card = 'section[aria-labelledby="link-address"]';
    await p.goto(`${BASE}/verwaltung/einstellungen`);
    await shot(p, '01-einstellungen-system', mode, device, card);
    await p.getByLabel('Eigene Unteradresse (DNS)').check();
    await p.locator('#link-host').fill('news.beispielpraxis');
    await p.getByRole('button', { name: 'Prüfen und speichern' }).click();
    await p.locator(`${card} [role="alert"]`).waitFor();
    await shot(p, '02-einstellungen-fehler', mode, device, `${card} [role="alert"]`);
    await p.locator('#link-host').fill('news.beispielpraxis.example.test');
    await shot(p, '03-einstellungen-dns-eingabe', mode, device, card);
    fresh();
    await p.getByRole('button', { name: 'Prüfen und speichern' }).click();
    await p.getByText('Geprüft und gespeichert.').waitFor();
    await shot(p, '04-einstellungen-gespeichert', mode, device, card);

    // Way A: page on the website, before a key exists, and with a wrong address.
    await p.getByLabel('Seite auf Ihrer Website (SDK)').check();
    await shot(p, '08-einstellungen-website', mode, device, card);
    await p.locator('#link-page').fill('https://www.beispielpraxis.example.test/newsletter');
    fresh();
    await p.getByRole('button', { name: 'Prüfen und speichern' }).click();
    await p.locator(`${card} [role="alert"]`).waitFor();
    await shot(p, '09-einstellungen-website-fehler', mode, device, `${card} [role="alert"]`);

    fresh();
    await p.goto(`${BASE}/verwaltung/formulare`);
    // New form: the first choice is the customer's default; the way of the form is chosen right there.
    await p.getByRole('button', { name: 'Neues Formular' }).click();
    const dlg = p.getByRole('dialog');
    await dlg.getByLabel('Name', { exact: true }).fill('Newsletter-Seite');
    const choice = dlg.getByLabel('Adresse für Bestätigungen');
    await choice.waitFor();
    assert.match(await choice.locator('option:checked').innerText(), /^Standard des Kunden \(news\.beispielpraxis\.example\.test, eigene Domain\)$/);
    assert.deepEqual(await choice.locator('option').allInnerTexts().then((t) => t.slice(1)), ['Eigene Domain (DNS)', 'Über Ihre Website (SDK)']);
    await choice.scrollIntoViewIfNeeded();
    await shot(p, '10-formular-neu-adresswahl', mode, device, '#form-address', 'center');
    // Same choice when creating: the form is created and gets its own address in one go.
    await choice.selectOption('subdomain');
    await dlg.getByLabel('Eigene Adresse').fill('neu.beispielpraxis.example.test');
    fresh();
    await dlg.getByRole('button', { name: 'Anlegen' }).click();
    await dlg.getByText('Code für „Newsletter-Seite“').waitFor();
    await dlg.getByRole('button', { name: 'Close' }).click().catch(() => p.keyboard.press('Escape'));
    await dlg.waitFor({ state: 'detached' });
    await p.getByRole('listitem').filter({ hasText: 'Newsletter-Seite' }).getByText('Bestätigung über neu.beispielpraxis.example.test').waitFor();

    await p.getByRole('button', { name: '„Kursseite“ bearbeiten' }).click();
    await p.getByLabel('Adresse für Bestätigungen').selectOption('subdomain');
    await p.getByLabel('Eigene Adresse').fill('anmeldung.beispielpraxis.example.test');
    await p.getByLabel('Eigene Adresse').scrollIntoViewIfNeeded();
    await p.evaluate(() => { const e = document.querySelector('#form-link-host').closest('div'); e.style.outline = '3px solid #e11d48'; e.style.outlineOffset = '4px'; });
    await shot(p, '05-formular-eigene-adresse', mode, device);
    await p.getByRole('dialog').getByRole('button', { name: 'Speichern' }).click();
    await p.getByRole('dialog').waitFor({ state: 'detached' });
    await shot(p, '06-formular-liste', mode, device, 'span:has-text("Bestätigung über")');

    // Reader view on the customer's own address.
    const reader = await ctx.newPage();
    await reader.goto(`http://news.beispielpraxis.example.test:${PORT}/anmelden`);
    await reader.getByRole('button').first().waitFor();
    // Screenshots have no address bar: show the address the reader sees above the page.
    await reader.evaluate((url) => {
      const bar = document.createElement('div');
      bar.textContent = `Adresse im Browser: ${url}`;
      bar.style.cssText = 'font:14px system-ui;padding:8px 12px;background:#e11d48;color:#fff;text-align:center';
      document.body.prepend(bar);
    }, 'https://news.beispielpraxis.example.test/anmelden');
    await shot(reader, '07-leser-anmeldung-eigene-adresse', mode, device);
    await ctx.close();
  }
}
await browser.close();
console.log(done.join('\n'));
