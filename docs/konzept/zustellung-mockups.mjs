// Mockups for docs/konzept/zustellung.md (sketches, no product code), written to
// docs/bilder/zustellung-konzept/. Invented sample data only.
// Run (after one `scripts/konzept-pdf.sh …`, which installs Playwright): node docs/konzept/zustellung-mockups.mjs
import { fileURLToPath } from 'node:url';
import { app, btn, check, navItem, pageHead, render } from './mockup-lib.mjs';

const target = fileURLToPath(new URL('../bilder/zustellung-konzept/', import.meta.url));
// The page does not exist yet: add its menu entry below „Versände“.
const page = (content, phone, active = 'Zustellung') => {
  const html = app(active, content, phone);
  return html.replace(navItem('Versände', active), navItem('Versände', active) + navItem('Zustellung', active));
};
const head = pageHead('Zustellung', 'Was ist angekommen, und warum der Rest nicht?');
const send = '<div class="inp sel" style="margin-bottom:14px">Versand: „Dezember-Brief“, 17.12.</div>';
const reason = (title, count, todo, addresses) => `<div style="border-top:1px solid var(--line);padding:12px 0">
<b>${count} × ${title}</b><p style="margin:2px 0"><b>Was tun?</b> ${todo}</p><span class="m small">${addresses}</span></div>`;

const result = `${head}<div class="card" style="padding:12px 18px"><span class="m">Platz für die Domain-Prüfung je Mailserver</span></div>
<div class="card">${send}<p style="font-size:22px;margin:0"><b>196 von 200 ohne Fehlermeldung</b></p>
<p class="m">4 nicht angekommen · 0 unklar · 0 übersprungen · 0 noch offen</p>
<p class="m small">Rückläufer zuletzt gelesen vor 5 Minuten. Sie kommen meist in wenigen Minuten, manchmal erst nach Tagen.</p>
<h2 style="margin-top:16px">Warum nicht?</h2>
${reason('Postfach gibt es nicht', 2, 'Die Person meldet sich mit der richtigen Adresse auf der Website neu an. Von Hand ändern lässt sich die Adresse nicht.', 'anna@example.test, bernd@example.test')}
${reason('Postfach ist voll', 1, 'Nichts. Der nächste Newsletter versucht es wieder.', 'carla@example.test')}
${reason('Abgelehnt, Grund nicht erkannt', 1, 'Bei einzelnen Adressen nichts. Bei vielen die technische Betreuung informieren.', 'dora@example.test')}
</div>`;

const label = (text) => `<p class="m small" style="margin:14px 0 4px">${text}</p>`;
const states = `${head}
${label('Noch kein Versand')}<div class="card empty"><h2>Noch nichts verschickt</h2><p class="m">Nach dem ersten Versand steht hier, was angekommen ist.</p>${btn('Zu den Entwürfen')}</div>
${label('Abruf noch nicht eingerichtet')}<div class="card">${send}<p><b>200 an den Postausgang übergeben</b></p><p class="m">Ob sie angekommen sind, ist noch nicht zu sehen: Die Fehlermeldungen der Mailserver (Rückläufer) werden nicht abgeholt.</p>${btn('Abruf einrichten', 'p')}</div>
${label('Probe läuft')}<div class="card">${send}<p><b>200 an den Postausgang übergeben</b></p><p class="m">Abruf wird geprüft, das kann einige Minuten dauern.</p></div>
${label('Abruf gestört')}<div class="card">${send}<p><b>200 an den Postausgang übergeben</b></p><div class="alert"><b>Rückläufer konnten seit heute, 09:10 Uhr nicht abgeholt werden.</b><p style="margin:4px 0 10px">Die Zahlen können unvollständig sein. Bitte Anmeldung am Postfach prüfen.</p>${btn('Zum Mailserver')}</div></div>`;

const field = (name, value) => `<div class="field"><label>${name}</label><div class="inp">${value}</div></div>`;
const setup = `${pageHead('Mailserver', 'Praxis-Postfach')}<div class="card"><h2>Rückläufer abholen</h2>
<p class="m">Das Programm liest die Fehlermeldungen aus Ihrem Absender-Postfach. Es löscht und verändert nichts.</p>
${check('Rückläufer abholen')}
<div class="field" style="margin-top:12px"><label>Art des Abrufs</label><div class="inp sel">IMAP (empfohlen, liest auch den Spam-Ordner)</div><span class="m small">POP3 nur, falls Ihr Anbieter kein IMAP hat. POP3 sieht nur den Posteingang.</span></div>
${field('Server', 'imap.example.test')}${field('Port', '993')}${field('Verschlüsselung', 'SSL/TLS')}${field('Benutzer', 'newsletter@example.test')}${field('Passwort', 'wie beim Versand')}
<div class="row">${btn('Speichern', 'p')}${btn('Verbindung testen')}${btn('Probe-Rückläufer senden')}</div></div>`;

await render(target, [
  ['01-zustellung', 'Seite „Zustellung“ nach einem Versand (Entwurf)', (phone) => page(result, phone)],
  ['02-zustaende', 'Seite „Zustellung“: andere Zustände (Entwurf)', (phone) => page(states, phone)],
  ['03-abruf', 'Seite „Mailserver“: Abruf einrichten (Entwurf)', (phone) => page(setup, phone, 'Mailserver')],
]);
