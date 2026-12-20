# Konzept: Medien – Bilder und PDFs für Mails mit eigenem Link

Karte E2271F17 (HITL 20.12. 10:23). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind Skizzen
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
„Hochladen“ darin ist derselbe Dialog wie auf der Seite „Medien“ (Bild M.3), das Bild landet in „Medien“.
**Abgleich mit Konzept 12 (Domains & Website):** Die Adresse kommt von dort; „Medien“ zeigt sie nur an und verlinkt hin.
Das SDK bekommt keine zweite Einrichtung, nur eine neue Aktion.

## So sieht es aus

![Bild M.1](../../target/concept-images/m-1-medien-desktop-hell.png)

*Bild M.1 · Neuer Menüpunkt „Medien“, Rechner hell. Hier prüfen: Reichen Vorschau, Größe, Verwendung und Abrufe auf der
Kachel, und ist der Speicherbalken oben verständlich?*

![Bild M.2](../../target/concept-images/m-2-detail-desktop-dunkel.png)

*Bild M.2 · Ein Medium, dunkel. Hier prüfen: Ist der Link zum Kopieren das Erste, was man findet? Ist der Hinweis zu den
Abrufen ehrlich genug?*

![Bild M.3](../../target/concept-images/m-3-hochladen-desktop-hell.png)

*Bild M.3 · Hochladen mehrerer Dateien mit vorher/nachher und einem Fehler (iPhone-Format HEIC). Hier prüfen: Sagt die
Fehlermeldung, was zu tun ist?*

![Bild M.4](../../target/concept-images/m-4-baustein-desktop-hell.png)

*Bild M.4 · Bild-Baustein im Entwurf (Konzept 6). Hier prüfen: Ist die Wahl „über Link laden / einbetten“ mit den zwei
Sätzen entscheidbar?*

Auf dem Handy stehen Kacheln zu zweit nebeneinander, Detail und Baustein untereinander (je „Handy“ im Anhang).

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
| GIF (Animation) | bleibt GIF bis 1 MB; größer: Hinweis „nur das erste Bild wird verwendet“ oder kleiner hochladen |
| WebP | wird zu JPEG/PNG (Outlook zeigt kein WebP) |
| HEIC | abgelehnt mit Anleitung (Bild M.3) |
| PDF | unverändert, höchstens 15 MB |

„Ersetzen“ behält den Link und rechnet die neue Datei genauso um.

## Zustände

| Zustand | Verhalten |
|---|---|
| Noch keine Medien | Satz mit nächstem Schritt und „Hochladen“ (Bild M.5) |
| Laden | Kacheln als Platzhalter in Form des Inhalts |
| Hochladen läuft | Fortschritt je Datei; die Seite bleibt bedienbar |
| Datei geht nicht (Format, zu groß) | Meldung an der Datei mit dem Weg, wie es geht (Bild M.3); andere Dateien laden weiter |
| Speicher fast voll (über 90 %) | gelber Hinweis am Speicherbalken; voll: Hochladen gesperrt mit Satz, was man löschen kann |
| Löschen eines verwendeten Mediums | Rückfrage mit den betroffenen Newslettern (Bild M.6) |
| Keine eigene Adresse eingerichtet | Link läuft über die System-Adresse; Hinweis mit Link zu „Domains & Website“ |
| Ohne Recht „Versand bearbeiten“ | Medien ansehen und Link kopieren; kein Hochladen, Ersetzen, Löschen |
| Abrufe noch nie | „keine Abrufe“ statt 0-Diagramm |

![Bild M.5](../../target/concept-images/m-5-leer-desktop-hell.png)

*Bild M.5 · Noch keine Medien.*

![Bild M.6](../../target/concept-images/m-6-loeschen-desktop-hell.png)

*Bild M.6 · Löschen eines Bildes, das in einem verschickten Newsletter steckt.*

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
- **MCP:** `media_list` (mit Abrufen und Verwendung), `media_get`, `media_upload` (von einer erlaubten Download-Adresse wie
  heute `foto_uebernehmen`; das alte Werkzeug bleibt als Alias), `media_update` (Beschreibung), `media_replace`,
  `media_delete` (verweigert ohne `confirm` bei verwendeten Medien). `entwurf_speichern` bzw. die Baustein-Werkzeuge aus
  Konzept 6 nehmen ein Medium mit `embed: true|false`.
- E2E: Hochladen in der Verwaltung, Link liefert das verkleinerte Bild über die Kunden-Subdomain, Test-Mail in Mailpit mit
  einem eingebetteten und einem verlinkten Bild, Abruf erhöht den Zähler, Löschen eines verwendeten Mediums fragt nach.

## Baureihenfolge

1. Medien-Ablage mit Menüpunkt, Hochladen, Link, Beschreibung, Löschen; `fotos` zieht um (nach Konzept 6 A/B, damit der
   Bild-Baustein gleich darauf zugreift).
2. Abrufe und Speicher-Anzeige, Speichergrenze.
3. Einbetten am Bild-Baustein (mit Konzept 6 C) und Spam-Hinweis.
4. PDF.
5. S3 als Option, wenn eine Installation es braucht.
