# Konzept: Medien – Bilder und PDFs für Mails mit eigenem Link

Karte E2271F17 (HITL 20.12. 10:23). Stand 20.12.2026. **Von Lino am 20.12. um 12:59 angenommen; danach ergänzt nach der
Abnahme (Ersetzen, Beschreibung, Abgleich mit Konzept 6 und 12), ohne eine der sieben Entscheidungen zu ändern.** Bilder sind Skizzen
mit erfundenen Beispieldaten; Fotos sind durch Farbflächen angedeutet.

## Kurz

- **Neuer Menüpunkt „Medien“** unter „Versände“ (Bild M.1). Dort lädt man Bilder und PDFs hoch und bekommt je Medium einen
  **festen Link zum Kopieren** (Bild M.2).
- **Der Link läuft über die Kunden-Adresse**, die es schon gibt („Adresse in E-Mails“: eigene Subdomain oder Seite auf der
  Website über das SDK). Keine zweite Domain-Einstellung; die Domain-Karte aus Konzept 12 zeigt „Medien“ als Verwendung.
- **Im Entwurf** wählt der Bild-Baustein aus „Medien“ und legt fest: **über Link laden** (Standard) oder **in die Mail
  einbetten** (Bild M.4).
- **Statistik je Medium:** Abrufe gesamt und je Tag, zuletzt abgerufen, Speicher; oben der belegte Speicher des Kunden.
- **Speicher:** in der Datenbank wie die heutigen Fotos; **S3 später** als Schalter, ohne dass sich Links ändern.
- **Komprimierung beim Hochladen:** Fotos auf 1200 px Breite als JPEG, PNG mit Transparenz bleibt PNG (verkleinert),
  Exif-Daten (Ort, Gerät) fliegen raus; die Seite zeigt vorher/nachher (Bild M.3).
- **Ersetzen** behält den Link und ändert damit auch schon verschickte Mails; darum fragt es vorher nach und hebt die
  alte Fassung 30 Tage zum Zurückholen auf (Bild M.7).
- **Beschreibung** (Alternativtext) kann man beim Hochladen eintragen oder später; verlangt wird sie, bevor die Test-Mail
  eines Newsletters mit dem Bild rausgeht.
- **Alles auch per MCP** (Abschnitt „Server/MCP“).

## Fragen an dich

1. **Menüpunkt „Medien“** (nicht „CDN“) im Bereich Newsletter? Empfehlung: ja; „CDN“ versteht im Kundenkreis kaum jemand.
2. **Domain = die vorhandene „Adresse in E-Mails“** des Kunden, keine eigene Domain-Wahl je Medium? Empfehlung: ja. So gibt
   es nur einen Weg; wer eine eigene Subdomain oder das SDK nutzt, bekommt Medien automatisch darüber.
3. **Einbetten als Wahl am Bild**, Standard „über Link“? Empfehlung: ja. Eingebettet nur für kleine Bilder sinnvoll (Logo);
   die Spam-Einschätzung warnt ab 300 KB eingebetteter Bilder je Mail.
4. **PDFs dazu** (als Link in der Mail, nie als Anhang)? Empfehlung: ja; Flyer und Aushänge kommen oft vor.
5. **Speichergrenze je Kunde**, Standard 500 MB, änderbar unter „Kunden“? Empfehlung: ja. Medien liegen in der
   Datenbank und machen jede Sicherung größer.
6. **Abrufe zählen** (je Medium und Tag, ohne Bezug zu einer Person)? Empfehlung: ja. Das ist keine Öffnungsmessung
   (Konzept 9, Frage 2 bleibt): der Link ist für alle gleich, man sieht nicht, wer abgerufen hat.
7. **Fotos aus dem Chat** (`foto_uebernehmen`) landen ebenfalls in „Medien“ und werden nicht mehr nach 7 Tagen gelöscht,
   wenn unbenutzt? Empfehlung: ja, ein Ort für alles; Aufräumen nur von Hand oder per Speichergrenze-Hinweis.

## Was es heute gibt

| Teil | Heute | Wird |
|---|---|---|
| Ablage | Tabelle `fotos` in der Datenbank, nur JPEG, nur aus dem Chat über `foto_uebernehmen` (MCP) | Medien-Ablage für alle Wege, Bilder und PDF |
| Link | `/fotos/<zufall>.jpg` | `/media/<zufall>/<dateiname>`; alte `/fotos/…`-Links bleiben gültig |
| Kunden-Adresse | Foto-Links werden beim Versand auf die eigene Subdomain bzw. die Website-Seite (`?action=photo`, PHP-SDK) umgeschrieben | gleiche Umschreibung für alle Medien; SDK reicht alle Medien durch (`action=media`) |
| Verkleinern | 1200 px, JPEG Qualität 82, Exif entfernt | bleibt für Fotos; PNG/GIF/PDF eigene Regeln (unten) |
| Löschen | unbenutzte Fotos nach 7 Tagen | nur von Hand; verwendete Medien nur mit Rückfrage (Bild M.6) |
| Bildregel | Bilder nur per `https://`-Link, eingefügte Bilddaten (`data:`) abgelehnt | bleibt; „einbetten“ ist ein anderer, sicherer Weg (Anhang in der Mail), kein `data:` |
| Oberfläche | kein Hochladen in der Verwaltung | Menüpunkt „Medien“, Bild-Baustein im Entwurf (Konzept 6) |

**Abgleich mit Konzept 6 (Entwurf):** Der Bild-Baustein hat keinen eigenen Speicher. „Bild wählen“ öffnet die Medien-Auswahl;
„Hochladen“ darin ist derselbe Dialog wie auf der Seite „Medien“ (Bild M.3), das Bild landet in „Medien“. Konzept 6 ist
entsprechend angepasst (Bausteine zum Start, Abschnitt Server).
**Abgleich mit Konzept 12 (Domains & Website):** Die Adresse kommt von dort; „Medien“ zeigt sie nur an und verlinkt hin.
Die Domain-Karte nennt „Medien“ bei der Verwendung „Adresse in E-Mails“ mit (Konzept 12 angepasst). Das SDK bekommt
keine zweite Einrichtung, nur eine neue Aktion.

## So sieht es aus

![Bild M.1](../../target/concept-images/m-1-medien-desktop-hell.png)

*Bild M.1 · Neuer Menüpunkt „Medien“, Rechner hell. Hier prüfen: Reichen Vorschau, Größe, Verwendung und Abrufe auf der
Kachel, und ist der Speicherbalken oben verständlich?*

![Bild M.2](../../target/concept-images/m-2-detail-desktop-dunkel.png)

*Bild M.2 · Ein Medium, dunkel. Hier prüfen: Ist der Link zum Kopieren das Erste, was man findet? Ist der Hinweis zu den
Abrufen ehrlich genug?*

![Bild M.3](../../target/concept-images/m-3-hochladen-desktop-hell.png)

*Bild M.3 · Hochladen mehrerer Dateien mit vorher/nachher, Beschreibung je Bild und einem Fehler (iPhone-Format HEIC).
Hier prüfen: Sagt die Fehlermeldung, was zu tun ist, und ist klar, dass die Beschreibung später noch geht?*

![Bild M.4](../../target/concept-images/m-4-baustein-desktop-hell.png)

*Bild M.4 · Bild-Baustein im Entwurf (Konzept 6). Hier prüfen: Ist die Wahl „über Link laden / einbetten“ mit den zwei
Sätzen entscheidbar?*

Auf dem Handy stehen Kacheln zu zweit nebeneinander, Detail und Baustein untereinander (alle Ansichten für Handy und
Rechner, hell und dunkel, im letzten Abschnitt).

## Einbetten oder über Link

| | Über Link laden (Standard) | In die Mail einbetten |
|---|---|---|
| Mail-Größe | klein | jede Mail um die Bildgröße größer (bei 1.234 Empfängern und 184 KB rund 227 MB mehr Versand) |
| Anzeige | manche Programme fragen erst („Bilder laden?“) | meist sofort sichtbar; einige Programme listen das Bild zusätzlich als Anhang |
| Abrufzahlen | ja | nein |
| Nachträglich ersetzen | „Ersetzen“ ändert das Bild auch in schon verschickten Mails | nicht möglich |
| Spam-Einschätzung | neutral | ab 300 KB eingebetteter Bilder Warnung im Entwurf |

Technisch heißt „einbetten“: das Bild wird als Teil der Mail mitgeschickt (`multipart/related`, `cid:`-Verweis), nicht als
`data:`-Text. Die heutige Bildregel bleibt also unverändert.

## Komprimierung

| Art | Regel |
|---|---|
| Foto (JPEG, WebP, PNG ohne Transparenz) | auf 1200 px Breite, JPEG Qualität 82, Exif entfernt (wie heute) |
| PNG mit Transparenz (Logo) | bleibt PNG, auf 1200 px Breite, verlustfrei verkleinert |
| GIF (Animation) | bleibt GIF bis 1 MB; größer: das Programm nimmt automatisch nur das erste Bild und sagt das an der Datei; wer die Animation will, lädt eine kleinere Datei hoch |
| WebP | wird zu JPEG/PNG (Outlook zeigt kein WebP) |
| HEIC | abgelehnt mit Anleitung (Bild M.3) |
| PDF | unverändert, höchstens 15 MB |

„Ersetzen“ behält den Link und rechnet die neue Datei genauso um.

## Ersetzen (Bild M.7)

- Der Link bleibt gleich. Steckt das Medium **über Link** in einer schon verschickten Mail, zeigt diese ab dem nächsten
  Öffnen die neue Datei (manche Mail-Programme erst nach einem Tag, wegen `Cache-Control: max-age` 1 Tag). **Eingebettete**
  Bilder in verschickten Mails bleiben, wie sie sind.
- **Rückfrage**, sobald das Medium in einer verschickten Mail steckt; sie nennt die Mails (Bild M.7). Steckt es nur in
  Entwürfen, gibt es keine Rückfrage, aber den Hinweis, dass deren Test-Mail neu geschickt werden muss.
- **Rückweg:** Die bisherige Fassung bleibt 30 Tage erhalten (zählt zum Speicher) und lässt sich unter „Datei“ →
  „Frühere Fassung zurückholen“ wiederherstellen; danach löscht sie der nächtliche Lauf. Es gibt immer höchstens eine
  frühere Fassung.
- Wer die verschickte Mail unverändert lassen will, lädt die neue Datei als eigenes Medium hoch (kein zweiter Knopf
  dafür; der Satz in der Rückfrage sagt es).

![Bild M.7](../../target/concept-images/m-7-ersetzen-desktop-hell.png)

*Bild M.7 · Ersetzen eines Bildes, das in einer verschickten Mail steckt. Hier prüfen: Versteht man vor dem Klick, dass
sich die verschickte Mail mit ändert, und wie man zurückkommt?*

## Beschreibung (Alternativtext)

- **Beim Hochladen** steht je Bild ein Feld „Beschreibung“ (Bild M.3); man kann es leer lassen.
- **Ohne Beschreibung** lässt sich das Medium hochladen, ansehen und sein Link kopieren; Kachel und Detail zeigen
  „Beschreibung fehlt“. Im Entwurf verlangt der Bild-Baustein sie: Die Test-Mail geht erst raus, wenn jedes Bild eine
  Beschreibung hat; die Meldung führt direkt zum Feld.
- **Fotos aus dem Chat und per MCP:** `media_upload` nimmt `alt_text` an; fehlt er, gilt dasselbe, und die Antwort
  sagt dem Assistenten, dass er eine Beschreibung nachtragen soll (`media_update`). `check_draft` nennt Bilder ohne
  Beschreibung.
- PDFs brauchen keine Beschreibung; als Linktext dient der Text im Baustein.

## Zustände

| Zustand | Verhalten |
|---|---|
| Noch keine Medien | Satz mit nächstem Schritt und „Hochladen“ (Bild M.5) |
| Laden | Kacheln als Platzhalter in Form des Inhalts |
| Hochladen läuft | Fortschritt je Datei; die Seite bleibt bedienbar. Dateien mit Fehler stehen oben; bei vielen Dateien scrollt die Liste im Dialog, Hinweis und „Fertig“ bleiben unten sichtbar (Bild M.3) |
| Datei geht nicht (Format, zu groß) | Meldung an der Datei mit dem Weg, wie es geht (Bild M.3); andere Dateien laden weiter |
| Speicher fast voll (über 90 %) | gelber Hinweis am Speicherbalken; voll: Hochladen gesperrt mit Satz, was man löschen kann |
| Löschen eines verwendeten Mediums | Rückfrage mit den betroffenen Newslettern (Bild M.6) |
| Ersetzen eines verschickten Mediums | Rückfrage mit den betroffenen Mails, frühere Fassung 30 Tage (Bild M.7) |
| Beschreibung fehlt | Kachel und Detail zeigen „Beschreibung fehlt“; Test-Mail mit dem Bild erst danach |
| Keine eigene Adresse eingerichtet | Link läuft über die System-Adresse; Hinweis mit Link zu „Domains & Website“ |
| Ohne Recht „Versand bearbeiten“ | Medien ansehen und Link kopieren; kein Hochladen, Ersetzen, Löschen |
| Abrufe noch nie | „keine Abrufe“ statt 0-Diagramm |

![Bild M.5](../../target/concept-images/m-5-leer-desktop-hell.png)

*Bild M.5 · Noch keine Medien. Hier prüfen: Ist der nächste Schritt klar, und versteht man, dass Fotos aus dem Chat
auch hier landen?*

![Bild M.6](../../target/concept-images/m-6-loeschen-desktop-hell.png)

*Bild M.6 · Löschen eines Bildes, das in einem verschickten Newsletter steckt. Hier prüfen: Sind die Folgen für die
verschickte Mail und den Entwurf klar genug, um „Behalten“ oder „Trotzdem löschen“ zu wählen?*

## Verworfene Varianten

- **Eigene Domain-Wahl je Medium:** zweiter Weg neben „Adresse in E-Mails“, läuft auseinander. Verworfen.
- **Bild-Upload nur im Baustein, ohne Menüpunkt:** dann fehlt der Überblick über Speicher, Abrufe und Verwendung, und
  Links für Website oder Social Media gäbe es nicht. Verworfen.
- **Fremder CDN-Dienst:** Kosten, Auftragsverarbeitung und eine weitere Adresse in Mails. Die eigene Adresse mit
  Zwischenspeicher-Kopfzeilen (`Cache-Control: public, max-age` 1 Tag, damit „Ersetzen“ spätestens am Folgetag überall
  ankommt) reicht.

## Server/MCP

- Tabelle `media` (ersetzt `fotos`, Daten werden übernommen): `customer_id`, `token`, `filename`, `kind`, `mime`, `bytes`,
  `width`, `height`, `original_bytes`, `alt_text`, `storage` (`db`|`s3`), `data` (bei `db`), `created_by`, `created_at`.
  Tabelle `media_fetches` (`media_id`, `day`, `count`) und `last_fetched_at` am Medium; gezählt wird beim Ausliefern, über
  `/media/…` wie über das SDK.
- Speicherschicht mit zwei Umsetzungen (Datenbank jetzt, S3 später per Einstellung, Umzug im Hintergrund, Links bleiben).
- Endpunkte der Verwaltung: Liste, Hochladen (mehrteilig), Ersetzen, Beschreibung ändern, Löschen (mit Verwendungsprüfung),
  Statistik. Öffentlich: `GET /media/<token>/<dateiname>`; alter Pfad `/fotos/<token>.jpg` bleibt.
- Versand: Medien-Links auf die Kunden-Adresse umschreiben (wie heute für Fotos); eingebettete Bilder als
  `multipart/related` mit `cid:`.
- PHP-SDK: neue Aktion `media` neben `photo` (gleiches Durchreichen, beliebiger Inhaltstyp).
- Protokoll (Konzept 11): `media.upload`, `media.replace`, `media.delete`, `media.alt_text`.
- Frühere Fassung: Spalte `previous_data` (bzw. Objekt in S3) mit `replaced_at`; der nächtliche Lauf löscht sie nach 30 Tagen.
- **MCP:** `media_list` (mit Abrufen, Verwendung, belegtem Speicher und Speichergrenze des Kunden), `media_get`, `media_upload` (von einer erlaubten Download-Adresse wie
  heute `foto_uebernehmen`; das alte Werkzeug bleibt als Alias), `media_update` (Beschreibung), `media_replace` (verweigert ohne `confirm`, wenn das
  Medium in einer verschickten Mail steckt; die Antwort nennt die Mails), `media_restore_previous` (frühere Fassung
  zurückholen, solange vorhanden), `media_delete` (verweigert ohne `confirm` bei verwendeten Medien). `entwurf_speichern` bzw. die Baustein-Werkzeuge aus
  Konzept 6 nehmen ein Medium mit `embed: true|false`.
- E2E: Hochladen in der Verwaltung, Link liefert das verkleinerte Bild über die Kunden-Subdomain, Test-Mail in Mailpit mit
  einem eingebetteten und einem verlinkten Bild, Abruf erhöht den Zähler, Löschen eines verwendeten Mediums fragt nach, Ersetzen eines verschickten
  Mediums fragt nach und lässt sich zurückholen, Test-Mail mit Bild ohne Beschreibung wird abgelehnt.

## Baureihenfolge

1. Medien-Ablage mit Menüpunkt, Hochladen, Link, Beschreibung, Ersetzen mit Rückweg, Löschen; `fotos` zieht um (nach Konzept 6 A/B, damit der
   Bild-Baustein gleich darauf zugreift).
2. Abrufe und Speicher-Anzeige, Speichergrenze.
3. Einbetten am Bild-Baustein (mit Konzept 6 C) und Spam-Hinweis.
4. PDF.
5. S3 als Option, wenn eine Installation es braucht.

## Alle Ansichten: Rechner und Handy, hell und dunkel

*Hier prüfen: Bleibt am Handy (zwei Kacheln nebeneinander, Detail und Dialoge untereinander) alles erreichbar, und ist
im Dunkelmodus jede Schrift gut lesbar?*

| Ansicht | Rechner hell | Rechner dunkel | Handy hell | Handy dunkel |
|---|---|---|---|---|
| **M.1** Übersicht | ![](../../target/concept-images/m-1-medien-desktop-hell.png) | ![](../../target/concept-images/m-1-medien-desktop-dunkel.png) | ![](../../target/concept-images/m-1-medien-phone-hell.png) | ![](../../target/concept-images/m-1-medien-phone-dunkel.png) |
| **M.2** Ein Medium | ![](../../target/concept-images/m-2-detail-desktop-hell.png) | ![](../../target/concept-images/m-2-detail-desktop-dunkel.png) | ![](../../target/concept-images/m-2-detail-phone-hell.png) | ![](../../target/concept-images/m-2-detail-phone-dunkel.png) |
| **M.3** Hochladen | ![](../../target/concept-images/m-3-hochladen-desktop-hell.png) | ![](../../target/concept-images/m-3-hochladen-desktop-dunkel.png) | ![](../../target/concept-images/m-3-hochladen-phone-hell.png) | ![](../../target/concept-images/m-3-hochladen-phone-dunkel.png) |
| **M.4** Bild-Baustein | ![](../../target/concept-images/m-4-baustein-desktop-hell.png) | ![](../../target/concept-images/m-4-baustein-desktop-dunkel.png) | ![](../../target/concept-images/m-4-baustein-phone-hell.png) | ![](../../target/concept-images/m-4-baustein-phone-dunkel.png) |
| **M.5** Noch keine Medien | ![](../../target/concept-images/m-5-leer-desktop-hell.png) | ![](../../target/concept-images/m-5-leer-desktop-dunkel.png) | ![](../../target/concept-images/m-5-leer-phone-hell.png) | ![](../../target/concept-images/m-5-leer-phone-dunkel.png) |
| **M.6** Löschen | ![](../../target/concept-images/m-6-loeschen-desktop-hell.png) | ![](../../target/concept-images/m-6-loeschen-desktop-dunkel.png) | ![](../../target/concept-images/m-6-loeschen-phone-hell.png) | ![](../../target/concept-images/m-6-loeschen-phone-dunkel.png) |
| **M.7** Ersetzen | ![](../../target/concept-images/m-7-ersetzen-desktop-hell.png) | ![](../../target/concept-images/m-7-ersetzen-desktop-dunkel.png) | ![](../../target/concept-images/m-7-ersetzen-phone-hell.png) | ![](../../target/concept-images/m-7-ersetzen-phone-dunkel.png) |

<style>img { max-height: 112mm; } td img { max-height: 62mm; } table:last-of-type th:first-child, table:last-of-type td:first-child { width: 16%; }</style>
