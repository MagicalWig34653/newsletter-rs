# Links in Mails nur über die Kunden-Domain (Konzept)

Stand 18.12.2026 · Karte 9BE7E000, schließt 088F4FEA ein · **Entwurf, noch nichts gebaut** · alle Namen und
Adressen sind Beispiele.

## 1. Ziel und Empfehlung

In keiner Mail an Leser steht die Adresse des Newsletter-Systems, auch nicht im Quelltext der Mail.

Je Kunde wird **eine Adresse in E-Mails** eingestellt, auf einem von zwei Wegen:

| | Weg A: Seite auf der Website | Weg B: eigene Unteradresse |
|---|---|---|
| Link in der Mail | `https://www.beispielpraxis.example.test/newsletter.php?aktion=bestaetigen&token=…` | `https://news.beispielpraxis.example.test/bestaetigen?token=…` |
| Seite im Aussehen | der Website | des Newsletter-Systems mit Farbe und Name des Kunden |
| Einrichten | Paket und Schlüsseldatei auf die Website legen | DNS-Eintrag und Eintrag im Reverse-Proxy |
| Passt, wenn | die Website PHP kann | die Website kein PHP kann oder nicht angefasst werden soll |

**Empfehlung:** beide bauen, Weg A zuerst; für den ersten Kunden Weg A. Was zu entscheiden ist, steht als
6 Fragen in Abschnitt 10.

![Vorher und nachher: die Adresse im Bestätigungslink](../bilder/kundendomain-konzept/01-mail-rechner.png)

![Was der Leser nach dem Klick sieht](../bilder/kundendomain-konzept/02-leser-rechner.png)

## 2. Heute

Alle Links entstehen aus `NEWSLETTER_PUBLIC_URL` (`src/links.rs`, `Mandant::basis`), weitere Kunden zusätzlich
mit `/k/<kennung>`. Betroffen:

| Mail an Leser | Links darin | Weg A (`?aktion=`) | Weg B (Pfad) |
|---|---|---|---|
| Anmeldung bestätigen (auch „Empfänger hinzufügen“ und Adressänderung) | Bestätigen | `bestaetigen` | `/bestaetigen` |
| Willkommen | Abmelden, `List-Unsubscribe` | `abmelden` | `/abmelden` |
| Angeforderter Abmelde-Link | Abmelden, `List-Unsubscribe` | `abmelden` | `/abmelden` |
| Newsletter und Test-Mail | Abmelden, `List-Unsubscribe`, Fotos | `abmelden`, `foto` | `/abmelden`, `/fotos/…` |
| Vormerkung | Bestätigen, Austragen | `vormerken-bestaetigen`, `vormerken-austragen` | `/vormerkung/…` |

Öffnungs- und Klick-Messung gibt es nicht und kommt nicht dazu. Die Bestätigungs- und Abmeldeseiten haben
heute nur die System-Adresse; die Links zu Datenschutz und Impressum gehören schon dem Kunden.

**Ersetzt** den Satz vom 17.12. „Die Ziele der Mail-Links bleiben im Newslettersystem“ und die Entscheidung vom
7.12. „Pfad statt eigener Adresse“.

## 3. Weg A: Seite auf der Website

- **SDK neu:** `Newsletter\Seite` liefert für die Anfrage Überschrift, Inhalt und Status; die Website setzt das
  in ihr eigenes Layout. Dazu eine fertige Beispiel-Datei `newsletter.php`. Die Anmeldung (`Client::anmelden`,
  `vormerken`) bleibt, wie sie ist.
- **Einrichten in drei Schritten,** so stehen sie in der Verwaltung: (1) „Paket herunterladen“ (`newsletter.php`,
  Ordner `newsletter-sdk`, kurze Anleitung; die System-Adresse ist darin schon eingetragen) und auf die Website
  laden. (2) Die Schlüsseldatei außerhalb des Web-Ordners ablegen und ihren Pfad in `newsletter.php`
  eintragen. (3) Adresse eintragen, „Prüfen und speichern“.
- **Woher der Schlüssel kommt (neu):** Gibt es noch keinen, erzeugt ihn „Schlüsseldatei erzeugen“ in Schritt 2,
  speichert ihn verschlüsselt und lädt ihn als `newsletter-schluessel.txt` herunter. Niemand muss ihn ausdenken
  oder abtippen. Anzeigen lässt er sich danach nicht mehr; ist die Datei weg, erzeugt man einen neuen, und der
  alte gilt sofort nicht mehr (mit Rückfrage). Die Datei ist bewusst nicht im Paket, damit der Schlüssel nicht
  im Web-Ordner landet. Liegt auf der Website schon einer (Anmeldung über die Website, heute von `setup.sh`
  erzeugt), bleibt er.
- **Der Schlüssel allein genügt** für diese Seiten. Heute speichert die Verwaltung ihn nur zusammen mit dem
  Turnstile-Geheimnis; diese Kopplung entfällt. Turnstile braucht weiter nur das Anmeldeformular (ohne Geheimnis
  nimmt der Server keine Anmeldung über die Website an). Der Abschnitt „Anmeldung über die eigene Website“
  bleibt, zum Eintragen eines eigenen Schlüssels.
- **Ablauf:** Öffnen zeigt nur die Seite mit Knopf (Mail-Prüfprogramme rufen Links vorab auf), erst der Knopf
  bestätigt oder meldet ab. Die Ein-Klick-Abmeldung der Mail-Programme (POST ohne Knopf) nimmt dieselbe Seite
  an, ohne Weiterleitung und ohne Formular-Schutz der Website davor.
- **Backend neu:** `POST /api/website/link`, signiert wie die Anmeldung (HMAC mit dem Website-Schlüssel, ±5
  Minuten), mit Aktion, Token, Leser-IP und „nur prüfen“ oder „ausführen“. Es benutzt dieselben Funktionen wie
  die heutigen Seiten (Nachweis, Willkommens-Mail). Ein Token eines anderen Kunden gilt als ungültig.
- **Fotos:** `newsletter.php?aktion=foto&bild=…` holt das Foto beim Newsletter-System, legt es in einem Ordner ab
  und liefert es aus.
- **Datenschutz:** Die Seite sendet `Referrer-Policy: no-referrer` und wird nicht zwischengespeichert. Auf ihr
  sollte keine Besucher-Statistik laufen (der Token steht in der Adresse).
- **Grenze:** Ist die Website nicht erreichbar, gehen Bestätigen und Abmelden so lange nicht. Zieht die Website
  um, muss die Seite unter derselben Adresse bleiben, sonst sind die Links alter Mails tot.

| Weg A eingerichtet | Prüfung fehlgeschlagen (Weg A) |
|---|---|
| ![](../bilder/kundendomain-konzept/04-einstellung-website-rechner.png) | ![](../bilder/kundendomain-konzept/11-pruefung-fehler-website-rechner.png) |

| Schlüsseldatei erzeugt | Fehlerfälle auf der Website |
|---|---|
| ![](../bilder/kundendomain-konzept/12-schluessel-erzeugt-rechner.png) | ![](../bilder/kundendomain-konzept/10-link-fehler-rechner.png) |

## 4. Weg B: eigene Unteradresse

1. Der Kunde legt `news.…` als CNAME (oder A/AAAA) auf den Server an.
2. Im Reverse-Proxy: Host-Regel für diese Adresse auf den Newsletter, Zertifikat per HTTP-01 oder DNS-01. **Das
   Newsletter-System stellt keine Zertifikate aus.** Der Proxy muss den ursprünglichen Host weiterreichen
   (`Host`, oder `X-Forwarded-Host`; letzterer zählt nur von vertrauenswürdigen Proxys, `src/proxy.rs`).
3. In der Verwaltung eintragen und „Prüfen und speichern“.

Die App ordnet den Host dem Kunden zu:

| Aufgerufener Host | Antwort |
|---|---|
| Adresse eines Kunden | nur dessen öffentliche Seiten (Anmelden, Bestätigen, Abmelden, Vormerkung, Fotos) ohne `/k/…`; `/` führt zur Anmeldung. Verwaltung, `/mcp`, OAuth und Website-Schnittstelle: 404 |
| Adresse des Systems | wie heute (alte Links bleiben gültig) |
| unbekannt | sobald mindestens eine Kunden-Adresse eingetragen ist: 404 ohne Namen und Links. Die Prüfadressen `/health`, `/ready` bleiben offen |

Die Ursprungsprüfung der öffentlichen Schnittstelle vergleicht dann mit der aufgerufenen Kunden-Adresse. Ein
Token zählt nur auf der Adresse seines Kunden oder auf der System-Adresse.

## 5. Einstellen, prüfen, was ohne Einrichtung passiert

Die Karte „Adresse in E-Mails“ steht unter **Einstellungen** (je Kunde, Recht `kunde.verwalten`, mit erneuter
Passkey-Bestätigung). Die Seite „Kunden“ zeigt die Adresse mit an.

- **Prüfen:** Ein Knopf, „Prüfen und speichern“. Der Server ruft die eingetragene Adresse selbst auf (nur `https`, keine Weiterleitung, keine
  internen Netze; dieselbe Zielprüfung wie beim Mailserver). Weg A: Die Seite beantwortet eine Zufallszahl mit
  einer Signatur, das zeigt, dass Seite und Schlüssel passen. Weg B: Die App erkennt ihre eigene Antwort. Schlägt
  die Prüfung fehl, sagt die Meldung, woran es liegt und was zu tun ist (bei Weg A: Schlüssel fehlt → in Schritt 2
  erzeugen; Seite nicht gefunden → Upload und Adresse ansehen; Schlüssel passt nicht → Pfad in `newsletter.php`
  ansehen oder neue Schlüsseldatei erzeugen), und die Schritte (bei Weg B mit den DNS-Werten) bleiben zum Vergleichen stehen.
- **Erst nach bestandener Prüfung** verwenden neue Mails die Adresse. Nie fällt sie still auf die
  System-Adresse zurück: Geht später etwas kaputt, bleibt die Einstellung stehen und die Übersicht warnt.
- **Kann der Server die eigene Adresse nicht erreichen** (bei manchen Netzen), darf nur ein Superadmin sie nach
  Rückfrage trotzdem übernehmen.
- **Noch nichts eingerichtet:** Bestehende Kunden verschicken nach dem Update wie bisher, mit Warnung (sonst
  stünde der Versand). Für neue Kunden geht ohne Adresse keine Mail an Leser raus: Versände warten (wie heute
  beim gesperrten Mailserver), Anmeldungen werden nicht angenommen. Sobald ein bestehender Kunde eingerichtet
  ist, gilt für ihn dasselbe. (Frage 2)

**Was das für den ersten Kunden heißt:** Er ist Bestandskunde. Nach dem Update steht in seinen Mails **weiter die
System-Adresse**, bis die Seite auf seiner Website liegt und „Prüfen und speichern“ bestanden ist. Erst dann ist
das Ziel für ihn erreicht. Der Einbau folgt direkt nach Stufe 1 (eigene Karte, Abschnitt 9).

| Noch nichts eingerichtet | Prüfung fehlgeschlagen (Weg B) |
|---|---|
| ![](../bilder/kundendomain-konzept/03-einstellung-leer-rechner.png) | ![](../bilder/kundendomain-konzept/06-pruefung-fehler-rechner.png) |

| Prüfung läuft | Ansehen ohne Änderungsrecht |
|---|---|
| ![](../bilder/kundendomain-konzept/07-pruefung-laeuft-rechner.png) | ![](../bilder/kundendomain-konzept/08-ohne-recht-rechner.png) |

| Warnung in der Übersicht | Weg B eingerichtet |
|---|---|
| ![](../bilder/kundendomain-konzept/09-uebersicht-rechner.png) | ![](../bilder/kundendomain-konzept/05-einstellung-dns-rechner.png) |

| Am Handy: noch nichts eingerichtet | Am Handy: Weg A |
|---|---|
| ![](../bilder/kundendomain-konzept/03-einstellung-leer-handy.png) | ![](../bilder/kundendomain-konzept/04-einstellung-website-handy.png) |

| Am Handy: Weg B | Am Handy: Weg A, Schlüssel fehlt |
|---|---|
| ![](../bilder/kundendomain-konzept/05-einstellung-dns-handy.png) | ![](../bilder/kundendomain-konzept/11-pruefung-fehler-website-handy.png) |

**Assistent (MCP):** `kunden` nennt Weg, Adresse und Stand; neu `adresse_pruefen`. Ändern nur in der Verwaltung,
weil es dort eine Passkey-Bestätigung braucht (wie bei Website-Schlüssel und Mailserver).

## 6. Wo die System-Adresse sonst durchsickern könnte

| Stelle | Heute | Danach |
|---|---|---|
| `List-Unsubscribe` | System-Adresse | Kunden-Adresse |
| Fotos im Newsletter | System-Adresse | beim Versand auf die Kunden-Adresse umgeschrieben |
| `Message-ID` | setzt der Mailserver | unverändert |
| `Return-Path`, `From` | Absender des Mailservers | unverändert; Warnung, wenn der Absender auf der System-Domain liegt |
| `Received` | setzt der Mailserver; kann die IP des Servers nennen, nicht die System-Adresse | unverändert |
| „Zur Anmeldung“ nach Ein-Klick-Abmeldung | zeigt immer auf den ersten Kunden (Fehler) | eigener Kunde, mit behoben |
| Fehlerseiten auf der Kunden-Adresse | – | nur Kunden-Name, kein Verweis aufs System |
| Mails an Verwalter (Einladung, Anmelde-Link) | System-Adresse | **bleiben**: Die Passkeys hängen an dieser Adresse (Frage 4) |

Ein Test prüft je Mail-Art, dass die System-Adresse nirgends im Quelltext der Mail steht.

## 7. Alte Links, Wechsel, Rückweg

- Verschickte Mails behalten ihre Links; `…/k/<kennung>/…` auf der System-Adresse bleibt gültig.
- Wird eine Unteradresse gewechselt, gilt die alte weiter für denselben Kunden, bis jemand sie entfernt. Kein
  anderer Kunde kann sie bekommen. Bei Weg A muss die alte Seite auf der Website stehen bleiben.
- Die Datenbank bekommt nur neue Spalten. Ein Rückweg aufs vorige Abbild: Links auf Unteradressen funktionieren
  weiter (Aussehen ggf. vom ersten Kunden), die Website-Seiten aus Weg A erst wieder nach dem nächsten Update.

## 8. Umgang mit Karte 088F4FEA

- Teil 2 (eigene Domain je Kunde) ist Weg B.
- Teil 1 (den Pfad `/k/<kennung>` ändern) wird nicht gebraucht, sobald A oder B eingerichtet ist, weil der Pfad
  dann nicht mehr in den Links steht. Empfehlung: streichen (Frage 5).

## 9. Umsetzung nach deinem Ja

| Stufe | Inhalt | Schätzung (Agentenzeit mit Tests, Bildern, Abnahme) |
|---|---|---|
| 1 | Einstellung je Kunde, eine Stelle für alle Links, Weg A mit SDK-Seite, Paket und Schlüsseldatei, Fotos, Prüfung, Warnung/Sperre | 3–4 Stunden |
| direkt danach | **Einbau auf der Website des ersten Kunden** (Karte 86B745C3 im Projekt dieser Website) | etwa 1 Stunde, Hochladen durch dich |
| 2 | Weg B mit Host-Zuordnung, Prüfung, Proxy-Anleitung, MCP | 2–3 Stunden |

Der Einbau liegt außerhalb dieses Repos. Reihenfolge: Update einspielen, Seite hochladen, „Prüfen und speichern“;
dazwischen gilt für den ersten Kunden noch die System-Adresse. Weg B braucht statt der Seite DNS und Proxy.

Tests zuerst rot; E2E gegen MariaDB und Mailpit mit PHP-Seite und zwei Kunden mit eigenen Adressen: Link aus
der Mail bestätigt, Ein-Klick-Abmeldung, fremdes Token abgelehnt, unbekannter Host 404, alter Link gültig.

<div style="break-before: page"></div>

## 10. Fragen

1. **Welchen Weg bekommt der erste Kunde?** Empfehlung: A, die Seite auf der Website.
2. **Was gilt, solange nichts eingerichtet ist?** Das trifft den ersten Kunden sofort.
   - **a (Empfehlung):** Bestehende Kunden verschicken mit Warnung weiter, neue erst nach der Einrichtung. Beim
     ersten Kunden steht bis zum Einbau auf seiner Website **weiter die System-Adresse** in den Mails.
   - **b:** Für alle sofort sperren. Nie mehr die System-Adresse, aber ab dem Update gehen an seine Leser keine
     Mails raus und Anmeldungen werden nicht angenommen, bis die Seite eingebaut ist.
3. **Sollen auch Fotos in Newslettern über die Kunden-Adresse laufen?** Empfehlung: ja.
4. **Dürfen Mails an Verwalter die System-Adresse behalten?** Empfehlung: ja, sonst gehen die Passkeys nicht.
5. **Den änderbaren Pfad `/k/…` streichen?** Empfehlung: ja.
6. **Reicht eine Adresse je Kunde?** Empfehlung: ja; eine je Newsletter kann später dazukommen.
