// Concept images for docs/konzept/senders.md (card CE415332): the real admin UI from frontend/dist with a faked API,
// desktop and 390 px, light and dark, written to target/sender-concept/. Invented values under example.test only.
// Run after `npm run build` in frontend/ and scripts/dienste.sh's playwright_bereit: node docs/konzept/sender-mockups.mjs
import { chromium } from '../../scripts/node_modules/playwright/index.mjs';
import { mkdirSync, readFileSync, existsSync } from 'node:fs';
import { fileURLToPath } from 'node:url';
import { extname, join } from 'node:path';

const root = fileURLToPath(new URL('../../', import.meta.url));
const dist = join(root, 'frontend/dist');
const target = join(root, 'target/sender-concept/');
mkdirSync(target, { recursive: true });
const BASE = 'https://news.example.test';

const session = {
  benutzer: { id: 1, email: 'clara@praxis.example.test', name: 'Clara Chef', gesperrt: false, letzte_anmeldung: null, angelegt: '2026-12-01T08:00:00', eingerichtet: true, gruppen: ['Verwaltung'] },
  rechte: ['kontakte.lesen', 'versand.lesen', 'mailserver.verwalten', 'benutzer.verwalten', 'einstellungen.lesen', 'newsletter.verwalten', 'superadmin'],
  rechte_namen: [], all_contacts: true, csrf: 'x', superadmin: true, operator: true, paused: false,
  mandant: { id: 1, name: 'Beispielpraxis' },
  mandanten: [{ id: 1, name: 'Beispielpraxis' }, { id: 2, name: 'Beispielverein' }],
};

const servers = [{ id: 1, bezeichnung: 'Versand-Postfach', standard: true }, { id: 2, bezeichnung: 'Relay Beispiel-Host' }];
const sender = (o) => ({ reply_to: '', dkim_selector: null, standard: false, used_here: false, in_use: 0, assigned_to: [], ...o });
const senders = [
  sender({ id: 1, name: 'Beispielpraxis', address: 'newsletter@praxis.example.test', domain: 'praxis.example.test', mail_server: servers[0], dkim_mode: 'own', standard: true, used_here: true, status: { state: 'ready', missing: [], checked_at: '2026-12-21T14:02:00' } }),
  sender({ id: 2, name: 'Beispielverein', address: 'post@verein.example.test', domain: 'verein.example.test', mail_server: servers[1], dkim_mode: 'own', assigned_to: ['Beispielverein'], status: { state: 'incomplete', missing: ['DKIM', 'DMARC'], checked_at: '2026-12-21T14:05:00' } }),
  sender({ id: 3, name: 'Sommerfest-Team', address: 'fest@praxis.example.test', domain: 'praxis.example.test', mail_server: servers[0], dkim_mode: 'provider', dkim_selector: 'selector1', status: { state: 'unchecked', missing: [], checked_at: null } }),
];

const KEY = 'MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAwq3Jz0f8pZ7sXb1u6mQe4Rk9vT2yN0cL5hG8aW3dE1rF7tY9uI2oP4sA6dF8gH0jK2lZ4xC6vB8nM1qW3eR5tY7uI9oP1aS3dF5gH7jK9lZ1xC3vB5nM7qW9eR1tY3uI5oP7aS9dF1gH3jK5lZ7xC9vB1nM3qW5eR7tY9uI1oP3aS5dF7gH9jK1lZ3xC5vB7nM9qW1eR3tY5uI7oP9aS1dF3gH5jK7lZ9xC1vB3nM5qW7eR9tY1uI3oP5aS7dF9gH1jK3lZ5xC7vB9nM1qW3eR5tY7uI9oP1aS3dF5gH7jK9lZ1xC3vB5nM7qQIDAQAB';
const report = {
  domain: 'verein.example.test',
  status: senders[1].status,
  records: [
    { id: 'spf', title: 'SPF: wer für die Domain senden darf', status: 'ok', optional: false, message: 'Der Eintrag erlaubt den Mailserver „Relay Beispiel-Host“.', found: ['v=spf1 include:_spf.relay.example.test ~all'], entry: { type: 'TXT', name: 'verein.example.test', value: 'v=spf1 include:_spf.relay.example.test ~all', hint: null } },
    { id: 'dkim', title: 'DKIM: digitale Unterschrift', status: 'missing', optional: false, message: 'Unter nl2._domainkey.verein.example.test steht noch kein Schlüssel. Ohne ihn kommen Mails unsigniert an und landen öfter im Spam.', found: [], entry: { type: 'TXT', name: 'nl2._domainkey.verein.example.test', value: `v=DKIM1; k=rsa; p=${KEY}`, hint: 'Manche Anbieter teilen lange Werte selbst in mehrere Stücke; den Wert trotzdem ganz einfügen.' } },
    { id: 'dmarc', title: 'DMARC: Umgang mit ungeprüften Mails', status: 'missing', optional: false, message: 'Kein DMARC-Eintrag. Große Postfach-Anbieter verlangen ihn für Newsletter.', found: [], entry: { type: 'TXT', name: '_dmarc.verein.example.test', value: 'v=DMARC1; p=none; rua=mailto:post@verein.example.test', hint: 'Mit p=none ändert sich an der Zustellung nichts. An die Adresse nach rua= schicken Postfach-Anbieter Berichte.' } },
    { id: 'mx', title: 'MX: Empfang von Antworten', status: 'ok', optional: true, message: 'Die Domain kann Antworten empfangen.', found: ['10 mx.verein.example.test.'], entry: null },
  ],
};

let empty = false;
const api = (path, method) => {
  if (path === 'sitzung') return session;
  if (path === 'senders' && empty) return { senders: [], mail_servers: [], assignment: null, operator: true };
  if (path === 'senders') return { senders, mail_servers: servers, assignment: null, operator: true };
  if (path === 'senders/2' && method === 'GET') return senders[1];
  if (path === 'senders/2/check') return report;
  return null;
};

const browser = await chromium.launch();
const shots = [
  ['liste', '/senders', null],
  ['anlegen', '/senders', async (page) => { await page.getByRole('button', { name: 'Absender anlegen' }).click(); await page.locator('#sender-name').fill('Beispielverein'); await page.locator('#sender-address').fill('post@verein.example.test'); await page.locator('#sender-server').selectOption('2'); }],
  ['dns', '/senders/2', null],
  ['anbieter', '/senders', async (page) => { await page.getByRole('button', { name: 'Absender anlegen' }).first().click(); await page.locator('#sender-name').waitFor(); await page.locator('#sender-name').fill('Sommerfest-Team'); await page.locator('#sender-address').fill('fest@praxis.example.test'); await page.getByRole('radio', { name: /Mail-Anbieter/ }).check(); await page.locator('#sender-selector').fill('selector1'); await page.locator('#sender-selector').focus(); }],
  ['leer', '/senders', null],
];
for (const [name, path, act] of shots) {
  empty = name === 'leer';
  for (const [device, width, height] of [['desktop', 1280, 900], ['phone', 390, 844]]) {
    for (const scheme of ['light', 'dark']) {
      const page = await browser.newPage({ viewport: { width, height }, deviceScaleFactor: 2, colorScheme: scheme });
      await page.route(`${BASE}/**`, async (route) => {
        const url = new URL(route.request().url());
        if (url.pathname.startsWith('/verwaltung/api/')) {
          const data = api(url.pathname.slice('/verwaltung/api/'.length), route.request().method());
          if (data === null) console.log('unfaked', route.request().method(), url.pathname);
          return route.fulfill({ status: data === null ? 404 : 200, contentType: 'application/json', body: JSON.stringify(data ?? { fehler: 'nicht da' }) });
        }
        let file = join(dist, url.pathname.replace(/^\/verwaltung(?=\/)/, ''));
        if (!existsSync(file) || !extname(file)) file = join(dist, 'verwaltung.html');
        const types = { '.js': 'text/javascript', '.css': 'text/css', '.html': 'text/html', '.svg': 'image/svg+xml', '.png': 'image/png', '.woff2': 'font/woff2' };
        return route.fulfill({ status: 200, contentType: types[extname(file)] ?? 'application/octet-stream', body: readFileSync(file) });
      });
      await page.goto(`${BASE}/verwaltung${path}`);
      await page.waitForLoadState('networkidle');
      if (act) await act(page);
      await page.waitForTimeout(400);
      const dialog = await page.$('[role="dialog"]');
      await page.screenshot({ path: `${target}${name}-${device}-${scheme === 'light' ? 'hell' : 'dunkel'}.png`, fullPage: !dialog });
      await page.close();
    }
  }
}
await browser.close();
console.log('written to', target);
