// Screenshots of the address in mails (card 9BE7E000): settings card in all states, form dialog with its own address,
// reader page on the customer's own address. Light and dark, phone and desktop, to docs/bilder/kundendomain/.
import { chromium } from './node_modules/playwright/index.mjs';
import { darstellung, foto, passkeyEinrichten, verwaltungsApi } from './browser-hilfen.mjs';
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
async function shot(p, name, mode, device, marked) {
  await p.getByText('Wird geladen …').first().waitFor({ state: 'detached' }).catch(() => {});
  await p.waitForTimeout(200);
  if (marked) {
    const el = p.locator(marked).first();
    await el.scrollIntoViewIfNeeded();
    await el.evaluate((e) => { e.style.outline = '3px solid #e11d48'; e.style.outlineOffset = '4px'; });
    await el.evaluate((e, block) => e.scrollIntoView({ block }), device === 'handy' ? 'start' : 'center');
  }
  const file = join(OUT, `${name}-${mode}${device === 'handy' ? '-handy' : ''}.png`);
  await foto(p, file, { voll: false, handy: device === 'handy' });
  done.push(file);
}

for (const mode of ['hell', 'dunkel']) {
  for (const device of ['desktop', 'handy']) {
    // Fresh state per run: system address, no own hosts.
    sql("UPDATE mandanten SET link_mode = 'system', link_url = NULL; UPDATE optin_ways SET link_host = NULL; DELETE FROM customer_hosts");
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
    await shot(p, '02-einstellungen-fehler', mode, device, card);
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
    await shot(p, '09-einstellungen-website-fehler', mode, device, card);

    fresh();
    await p.goto(`${BASE}/verwaltung/formulare`);
    await p.getByRole('button', { name: '„Kursseite“ bearbeiten' }).click();
    await p.getByLabel('Adresse im Bestätigungslink').fill('anmeldung.beispielpraxis.example.test');
    await p.getByLabel('Adresse im Bestätigungslink').scrollIntoViewIfNeeded();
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
