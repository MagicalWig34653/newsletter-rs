// Mockup for docs/konzept/send-as-domain.md (draft, no product code): the check dialog of a mail server whose sender
// address belongs to another domain, light and dark, desktop and phone, written to docs/bilder/send-as-concept/.
// Invented example values only. Run (after one `scripts/konzept-pdf.sh …`): node docs/konzept/send-as-mockups.mjs
// Committed are WebP copies of the pictures (cwebp -q 82); PNG and PDF are too large for the repo and go to the card.
import { fileURLToPath } from 'node:url';
import { app, btn, buttons, chip, dialog, footer, pageHead, render } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/send-as-concept/', import.meta.url));

const record = (title, state, style, text, entry = '') =>
  `<div class="card" style="padding:12px 14px;margin-bottom:10px"><div class="row" style="justify-content:space-between;gap:8px"><b>${title}</b>${chip(state, style)}</div><p class="small" style="margin:4px 0 0">${text}</p>${entry}</div>`;

const entry = (name, value) =>
  `<div style="margin-top:8px;background:var(--soft);border-radius:8px;padding:8px 10px" class="small"><b>Bei der Domain eintragen</b>
  <div style="display:grid;grid-template-columns:52px minmax(0,1fr);gap:4px 10px;margin-top:4px"><span class="m">Typ</span><span>TXT</span>
  <span class="m">Name</span><code style="word-break:break-all">${name}</code><span class="m">Wert</span><code style="word-break:break-all">${value}</code></div></div>`;

const behind = app('Mailserver', pageHead('Mailserver', 'Worüber Newsletter und Bestätigungs-Mails hinausgehen.'), false, 'Beispielverein');
const behindPhone = app('Mailserver', pageHead('Mailserver', 'Worüber Newsletter und Bestätigungs-Mails hinausgehen.'), true, 'Beispielverein');

const view = (phone) =>
  dialog(
    phone ? behindPhone : behind,
    `<h2>Verbindung testen: „Versand-Postfach“</h2>
    <p class="m small">Absender post@verein.example.test, verschickt über das Konto versand@absender.example.test.</p>
    <h2 style="font-size:15px;margin-top:14px">DNS-Einträge von verein.example.test</h2>` +
      record(
        'Eigene Unterschrift (DKIM)',
        'fehlt',
        'style="color:var(--bad)"',
        'Ohne diesen Eintrag weisen viele Postfächer die Mail ab, weil der Absender nicht zum Konto passt.',
        entry('nl1._domainkey.verein.example.test', 'v=DKIM1; k=rsa; p=MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKC…'),
      ) +
      record('DMARC: Umgang mit ungeprüften Mails', 'in Ordnung', 'style="color:#15803d"', 'DMARC-Eintrag vorhanden.') +
      `<p class="small m">SPF ist bei dieser Domain nicht nötig: Die Rückadresse bleibt beim Konto des Mailservers.</p>` +
      footer(buttons(btn('Einträge kopieren'), btn('Schließen'), btn('Jetzt prüfen', 'p'))),
  );

await render(target, [['fremde-domain', 'Fremde Absender-Domain: was einzutragen ist', view]]);
