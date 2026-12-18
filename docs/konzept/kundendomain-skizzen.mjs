// Mockups zu docs/konzept/kundendomain.md (Entwurf, kein Produktcode), nach docs/bilder/kundendomain-konzept/.
// Nur erfundene Beispielwerte. Aufruf: node docs/konzept/kundendomain-skizzen.mjs
import { fileURLToPath } from 'node:url';
import { app, kopf, zeichne } from './skizzen-rahmen.mjs';

const ziel = fileURLToPath(new URL('../bilder/kundendomain-konzept/', import.meta.url));

const SYSTEM = 'newsletter-system.example.test';
const WEBSITE = 'www.beispielpraxis.example.test';
const EIGENE = 'news.beispielpraxis.example.test';

const stil = `<style>
.u{font:13px/1.5 "SF Mono",Menlo,monospace;overflow-wrap:anywhere;border-radius:8px;padding:8px 10px;border:2px solid var(--line)}
.u.alt{border-color:var(--bad)}.u.neu{border-color:#15803d}.dunkel .u.neu{border-color:#6ee7a0}
.u b.h{color:var(--bad)}.u.neu b.h{color:#15803d}.dunkel .u.neu b.h{color:#6ee7a0}
.gut{color:#15803d}.dunkel .gut{color:#6ee7a0}.schlecht{color:var(--bad)}
.warn{border:1px solid #b45309;border-radius:12px;padding:14px 16px;margin-bottom:14px}.dunkel .warn{border-color:#fbbf24}
.ok-kasten{border:1px solid #15803d66;border-radius:12px;padding:14px 16px;margin-top:12px}
.wahl{display:flex;gap:12px;border:1px solid var(--line);border-radius:12px;padding:14px;margin-bottom:10px}
.wahl.an{border:2px solid var(--pri)}.punkt{width:18px;height:18px;border-radius:50%;border:2px solid var(--mut);flex:none;margin-top:2px}
.an>.punkt{border:6px solid var(--pri)}
ol{margin:0 0 12px;padding-left:20px}li{margin-bottom:6px}
.dns{display:grid;grid-template-columns:80px 1fr;gap:6px 12px;border:1px solid var(--line);border-radius:10px;padding:12px;margin-bottom:10px;font:13px/1.5 "SF Mono",Menlo,monospace;overflow-wrap:anywhere}
.handy .u,.handy .dns,.handy .adresse{font-size:11.5px}.handy .dns{grid-template-columns:44px 1fr}
.dns span{color:var(--mut);font-family:-apple-system,Arial}
.fenster{border:1px solid var(--line);border-radius:12px;overflow:hidden;margin-bottom:18px}
.adresse{background:var(--soft);padding:9px 12px;font:12.5px "SF Mono",Menlo,monospace;overflow-wrap:anywhere;border-bottom:1px solid var(--line)}
.web-kopf{display:flex;justify-content:space-between;padding:14px 18px;border-bottom:1px solid var(--line);font-size:13px}
.blau{color:#0054a3;font-weight:700}.dunkel .blau{color:#7fb8ef}
.btn.k{background:#0054a3;color:#fff;border-color:#0054a3}
.spalten{display:grid;grid-template-columns:1fr 1fr;gap:18px}.handy .spalten{display:block}
.blatt{max-width:760px;margin:0 auto;padding:22px}.handy .blatt{padding:14px}
</style>`;

const blatt = (h) => `${stil}<div class="blatt">${h}</div>`;
const seiteApp = (an, h, handy, leiste) => stil + app(an, h, handy, leiste);

const url = (art, host, rest) => `<div class="u ${art}">https://<wbr><b class="h">${host}</b><wbr>${rest}</div>`;
const mail = (titel, art, host, rest, hinweis) => `<div class="karte"><h2>${titel}</h2>
  <p class="klein m">Von: Beispielpraxis · Betreff: Bitte bestätigen Sie Ihre Newsletter-Anmeldung</p>
  <p>Guten Tag,<br>bitte bestätigen Sie Ihre Anmeldung über diesen Link:</p>${url(art, host, rest)}
  <p class="klein m" style="margin:8px 0 0">${hinweis}</p></div>`;

const fenster = (adresse, innen) => `<div class="fenster"><div class="adresse">🔒 ${adresse.replace('/', '<wbr>/')}</div>${innen}</div>`;
const website = (h) => `<div class="web-kopf"><b class="blau">Beispielpraxis</b><span class="m">Leistungen · Team · Kontakt</span></div>
  <div style="padding:22px 18px">${h}</div><div class="web-kopf m" style="border-bottom:0;border-top:1px solid var(--line)"><span>Datenschutz · Impressum</span></div>`;
const newsletterSeite = (h) => `<div style="padding:22px 18px;background:var(--side)"><div class="karte" style="max-width:420px;margin:0 auto"><p class="blau">Beispielpraxis</p>${h}</div>
  <p class="m klein" style="text-align:center;margin:0">Datenschutz · Impressum</p></div>`;
const knopf = '<h2>Anmeldung bestätigen</h2><p>Bitte bestätigen Sie mit einem Klick, dass Sie unseren Newsletter per E-Mail erhalten möchten.</p><span class="btn k">Anmeldung bestätigen</span>';

const einstKopf = () => kopf('Einstellungen', 'Anmeldeseite und Versand. Zugangsdaten erscheinen hier nie.');
const wahl = (an, titel, text) => `<div class="wahl ${an ? 'an' : ''}"><span class="punkt"></span><div><b>${titel}</b><div class="m klein">${text}</div></div></div>`;
const wahlen = (an) => wahl(an === 'a', 'Seite auf Ihrer Website', 'Der Link öffnet eine Seite Ihrer Website. Braucht die PHP-Bibliothek dort.')
  + wahl(an === 'b', 'Eigene Unteradresse', 'Zum Beispiel news.ihre-domain.de. Braucht einen DNS-Eintrag und einen Eintrag im Reverse-Proxy.');
const karte = (h) => `<div class="karte" style="max-width:720px"><h2>Adresse in E-Mails</h2>
  <p class="m">Unter dieser Adresse bestätigen Leser ihre Anmeldung und melden sich ab.</p>${h}</div>`;
const status = `<div class="warn"><b>Noch keine eigene Adresse.</b><br><span class="klein">Links in E-Mails zeigen zurzeit auf ${SYSTEM}.</span></div>`;
const dnsSchritte = `<ol><li>DNS-Eintrag beim Anbieter der Domain anlegen:
  <div class="dns"><span>Art</span>CNAME<span>Name</span>news.beispielpraxis.example.test<span>Ziel</span>${SYSTEM}</div></li>
  <li>Im Reverse-Proxy: diese Adresse an den Newsletter weiterleiten und das Zertifikat ausstellen lassen.</li>
  <li>Hier „Prüfen und speichern“.</li></ol>`;
// Stand des Website-Schlüssels in Schritt 2: 'da' (hinterlegt), 'fehlt' oder 'neu' (gerade erzeugt).
const STAND = {
  da: '<span class="gut">✓ Der Schlüssel ist hier hinterlegt.</span> Liegt er schon auf der Website, ist nichts zu tun.<br><a>Neuen Schlüssel erzeugen</a> <span class="m klein">Der bisherige gilt dann sofort nicht mehr.</span>',
  fehlt: '<b class="schlecht">✗ Es gibt noch keinen Schlüssel.</b> Der Knopf erzeugt ihn, speichert ihn hier und lädt ihn als Datei herunter.<br><span class="btn" style="margin-top:6px">Schlüsseldatei erzeugen</span>',
  neu: '<span class="gut">✓ newsletter-schluessel.txt ist heruntergeladen.</span> Diese Datei gibt es nur dieses eine Mal.',
};
const seitenSchritte = (stand = 'da') => `<ol><li><b>Paket für die Website herunterladen</b> und dort hochladen: die Datei newsletter.php und der Ordner newsletter-sdk.<br><span class="btn" style="margin-top:6px">Paket herunterladen</span></li>
  <li>Die Schlüsseldatei auf den Website-Server legen, außerhalb des Web-Ordners, und ihren Pfad oben in newsletter.php eintragen.<br>${STAND[stand]}</li>
  <li>Adresse der Seite eintragen, dann „Prüfen und speichern“.</li></ol>`;
const seitenFeld = `<div class="feld"><label>Adresse der Seite auf Ihrer Website</label><div class="inp" style="word-break:break-all">https://${WEBSITE}/newsletter.php</div></div>`;
// Abschnitt, den es heute schon gibt (Einstellungen.svelte); sein „Speichern“ steht am Ende des Formulars.
const websiteAbschnitt = (schluessel = true) => `<div class="karte" style="max-width:720px;margin-top:14px"><h2>Anmeldung über die eigene Website</h2>
  <p class="m">Nur nötig, wenn die Website die PHP-Bibliothek benutzt. Beide Werte werden verschlüsselt gespeichert und nie wieder angezeigt.</p>
  <div class="feld"><label>Website-Schlüssel</label><div class="inp m">${schluessel ? 'hinterlegt – leer = unverändert' : '&nbsp;'}</div>
  <div class="m klein">Mindestens 32 Zeichen, derselbe Wert wie auf dem Server der Website. Noch keiner da? Oben bei „Seite auf Ihrer Website“ erzeugen.</div></div>
  <div class="feld" style="margin:0"><label>Turnstile-Geheimnis</label><div class="inp m">${schluessel ? 'hinterlegt – leer = unverändert' : '&nbsp;'}</div>
  <div class="m klein">Geheimer Schlüssel des Turnstile-Widgets. Nur für das Anmeldeformular nötig.</div></div></div>`;

const ansichten = [
  ['01-mail', 'Die Bestätigungs-Mail: welche Adresse im Link steht', () => blatt(
    mail('Heute', 'alt', SYSTEM, '/bestaetigen?token=k3Xa…', 'Die Adresse des Newsletter-Systems steht in der Mail.')
    + mail('Weg A: Seite auf der Website', 'neu', WEBSITE, '/newsletter.php?aktion=bestaetigen&amp;token=k3Xa…', 'Nur die Website ist sichtbar.')
    + mail('Weg B: eigene Unteradresse', 'neu', EIGENE, '/bestaetigen?token=k3Xa…', 'Nur die Kunden-Domain ist sichtbar.')), true],
  ['02-leser', 'Was der Leser nach dem Klick sieht', () => blatt(`<div class="spalten">
    <div><h2>Weg A: Seite der Website</h2>${fenster(`${WEBSITE}/newsletter.php?aktion=bestaetigen…`, website(knopf))}</div>
    <div><h2>Weg B: eigene Unteradresse</h2>${fenster(`${EIGENE}/bestaetigen…`, newsletterSeite(knopf))}</div></div>`), true],
  ['03-einstellung-leer', 'Einstellungen: noch nichts eingerichtet', (h) => seiteApp('Einstellungen', einstKopf() + karte(status + wahlen('')), h)],
  ['04-einstellung-website', 'Weg A: Seite auf der Website, geprüft', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('a')
    + seitenSchritte() + seitenFeld + `<span class="btn p">Prüfen und speichern</span>
    <div class="ok-kasten"><b class="gut">✓ Seite gefunden, Schlüssel passt. Gespeichert.</b><br><span class="klein">Neue Mails verwenden diese Adresse.</span></div>`) + websiteAbschnitt(), h)],
  ['05-einstellung-dns', 'Weg B: eigene Unteradresse, geprüft', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('b')
    + `<div class="feld"><label>Unteradresse</label><div class="inp">${EIGENE}</div></div>` + dnsSchritte
    + `<span class="btn p">Prüfen und speichern</span>
    <div class="ok-kasten"><b class="gut">✓ Die Adresse kommt beim Newsletter an. Gespeichert.</b><br><span class="klein">Neue Mails verwenden diese Adresse.</span></div>`), h)],
  ['06-pruefung-fehler', 'Prüfung fehlgeschlagen: nichts ändert sich', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('b')
    + `<div class="feld"><label>Unteradresse</label><div class="inp" style="border-color:var(--bad)">${EIGENE}</div></div>` + dnsSchritte
    + `<span class="btn p">Prüfen und speichern</span>
    <div class="hinweis" style="margin-top:12px"><p><b class="schlecht">Unter dieser Adresse antwortet nicht der Newsletter.</b></p>
    <p class="klein">Bitte die Werte oben beim DNS-Anbieter und im Reverse-Proxy vergleichen. Ein neuer DNS-Eintrag braucht manchmal einige Stunden.</p>
    <p class="klein" style="margin:0">Bis dahin ändert sich nichts.</p></div>`), h)],
  ['07-pruefung-laeuft', 'Prüfung läuft', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('a')
    + seitenSchritte() + seitenFeld + `<span class="btn" style="opacity:.6">Wird geprüft …</span>
    <div style="margin-top:14px"><div class="sk" style="width:60%"></div><div class="sk" style="width:35%;margin-top:10px"></div></div>`) + websiteAbschnitt(), h)],
  ['11-pruefung-fehler-website', 'Weg A: Prüfung fehlgeschlagen, Schlüssel fehlt', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('a')
    + seitenSchritte('fehlt') + seitenFeld + `<span class="btn p">Prüfen und speichern</span>
    <div class="hinweis" style="margin-top:12px"><p><b class="schlecht">Es gibt noch keinen Website-Schlüssel.</b></p>
    <p class="klein">Bitte in Schritt 2 „Schlüsseldatei erzeugen“, die Datei auf den Website-Server legen und noch einmal prüfen.</p>
    <p class="klein" style="margin:0">Bis dahin ändert sich nichts.</p></div>`) + websiteAbschnitt(false), h)],
  ['12-schluessel-erzeugt', 'Weg A: Schlüsseldatei erzeugt', (h) => seiteApp('Einstellungen', einstKopf() + karte(wahlen('a')
    + seitenSchritte('neu') + seitenFeld + `<span class="btn p">Prüfen und speichern</span>`) + websiteAbschnitt(), h)],
  ['08-ohne-recht', 'Ansehen ohne Änderungsrecht', (h) => seiteApp('Einstellungen', einstKopf() + karte(
    `<p><b>Seite auf Ihrer Website</b></p><p class="u">https://${WEBSITE}/newsletter.php</p><p class="m klein" style="margin:0">Sie dürfen die Adresse ansehen, aber nicht ändern.</p>`), h, { verwaltung: ['Einstellungen'], person: 'Rolf Redaktion' })],
  ['09-uebersicht', 'Übersicht: solange keine Adresse eingerichtet ist', (h) => seiteApp('Übersicht', kopf('Übersicht', 'Zahlen und Warnungen auf einen Blick.')
    + `<p class="m">Fall 1, bestehender Kunde: Mails gehen weiter, mit Warnung.</p>
    <div class="warn"><b>Links in E-Mails zeigen auf ${SYSTEM}.</b><br><span class="klein">Richten Sie eine eigene Adresse ein.</span><br><span class="btn" style="margin-top:8px">Adresse einrichten</span></div>
    <p class="m" style="margin-top:22px">Fall 2, neuer Kunde: ohne eigene Adresse geht keine Mail an Leser.</p>
    <div class="hinweis"><b class="schlecht">Der Versand wartet: Es ist noch keine eigene Adresse eingerichtet.</b><br><span class="klein">Auch Anmeldungen werden so lange nicht angenommen.</span><br><span class="btn" style="margin-top:8px">Adresse einrichten</span></div>`, h)],
  ['10-link-fehler', 'Leser-Seiten bei Fehlern (Weg A)', () => blatt(`<div class="spalten">
    <div><h2>Link ungültig oder abgelaufen</h2>${fenster(`${WEBSITE}/newsletter.php?aktion=bestaetigen…`, website('<h2>Dieser Link ist nicht mehr gültig.</h2><p class="m">Bitte melden Sie sich noch einmal an.</p><span class="btn k">Zur Anmeldung</span>'))}</div>
    <div><h2>Newsletter-System nicht erreichbar</h2>${fenster(`${WEBSITE}/newsletter.php?aktion=abmelden…`, website('<h2>Das hat gerade nicht geklappt.</h2><p class="m">Bitte versuchen Sie es in ein paar Minuten noch einmal.</p><span class="btn k">Noch einmal versuchen</span>'))}</div></div>`), true],
];

await zeichne(ansichten, ziel);
