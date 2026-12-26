# Eichlauf der Durchklick-Prüfung gegen 1.0.0 (Karte CDB61E53)

Geprüft wurde das veröffentlichte Image `1.0.0` mit erfundenen Daten im Workflow „UI check“
(Zweig `ui-check/image-1.0.0`): Chromium, Firefox und WebKit, hell und dunkel, 390, 768, 1024, 1440 und
1920 Pixel. Vergleich mit der Fehlerliste der Karte 13A8087A.

Lauf: GitHub-Actions-Lauf 51933361402 (26.12.2026): 35 Seiten, 98 Dialoge, 4822 Klicks, 9515 Bilder, 75 Bewegungen mit 285 Zwischenbildern, 15 Mails; 519 Befunde.

11 von 14 Punkten eindeutig gefunden, 1 teilweise, 2 übersehen.

| Nr. | Fehler aus der Karte | Gefunden | Regel |
|---|---|---|---|
| 1 | Werkzeugleiste im Entwurf: weißes Rechteck | ja, alle drei Browser | `square-bar` |
| 2 | Auswahlleiste: weißes Rechteck | ja, alle drei Browser | `square-bar` |
| 3 | Kopf der Seitenleiste: Symbol versetzt | ja, alle drei Browser (bei kurzem Newsletternamen unter dem Mauszeiger) | `uneven-tile-inset` |
| 4 | Schmale Seitenleiste: Name gekürzt | ja | `truncated` |
| 5 | „Newsletter bearbeiten“: Adresse bricht mitten im Wort | ja | `mid-word-break` |
| 6 | Seitenwechsel: alte und neue Seite übereinander | **nein** | `pages-overlap` |
| 7 | Einstellungen öffnen ruckelt, wirkt verzerrt | **teilweise**: Ruckler nur in WebKit und dort bei allen Bewegungen; Verzerrung nicht erkannt | `stutter`, `stretched-transition` |
| 8 | Kategorie wechseln startet einen Seitenwechsel | ja, alle drei Browser | `category-switches-page` |
| 9 | „Liste ansehen“ ohne Weg zurück | ja (Zurück-Taste des Browsers führt nicht zurück) | `back-broken` |
| 10 | Entwürfe ohne echte Vorschau | ja, alle drei Browser | `preview-missing` |
| 11 | Orange Tasten ohne weiße Schrift | ja | `orange-button-dark-text` |
| 12 | Bestandene Schritte nicht grün | ja, alle drei Browser | `passed-step-not-green` |
| 13 | Kritischer Hinweis nicht rot | ja, alle drei Browser | `critical-not-red` |
| 14 | Strich unter dem Logo in Systemmails | **nein** | `line-under-header` |

## Übersehen

- **6, Seiten übereinander:** 1.0.0 zeichnet die alte Seite beim Wechsel laut Stylesheet gar nicht
  (`display: none`), und in den Playwright-Browsern lag auch in keinem Zwischenbild etwas übereinander. Nicht
  nachgestellt; die Regel `pages-overlap` greift, sobald beide Seiten sichtbar sind.
- **7, verzerrt:** Die Regel `stretched-transition` hat nichts gemeldet.
- **14, Strich unter dem Logo:** Die Testmail mit Logo zeigt in allen drei Browsern keinen Strich. Vermutlich
  entsteht er erst in einem Mailprogramm; das kann ein Browser-Lauf nicht sehen.

Punkte 6, 7 und 14 gehören deshalb vor jedem Release zum Durchklicken von Hand auf echtem Gerät und Mailprogramm.

## Gegenprobe: main mit den Fehlerbehebungen

Lauf 51935643200 (26.12.2026, kurze Runde bei 390 und 1440 Pixel) auf main nach PR 401: Die oben gefundenen Punkte
sind dort weg, bis auf diese Meldungen, die zur Karte 13A8087A gehören und hier nicht behoben werden:

- Werkzeugleiste im Editor der Mails an Leser: weiterhin ein eckiges graues Rechteck (`square-bar`).
- Seitenleistenkopf mit zweizeiligem Namen: 6 px Abstand links, 14 px oben (`uneven-tile-inset`, zu beurteilen).
- WebKit wirft Skriptfehler, unter anderem „date value is not finite in DateTimeFormat format()“ (`script-error`).

Ein Fehlalarm aus diesem Lauf (Häkchen der Mehrfachauswahl als „bestandener Schritt“) ist behoben.

## Grenzen

- Zwischenbilder eines Seitenwechsels sind nur in Chromium getreu; Firefox und WebKit fotografieren dabei nur
  den alten oder den neuen Stand. Gemessen wird die Bewegung in allen drei.
- Die Prüfung läuft unter Linux mit den Playwright-Browsern, nicht in Safari auf macOS oder iOS.
- Nicht durchgeklickt: Abmelden, Passkey-Schritte, Downloads, Dateiauswahl, fremde Links.

## Was der zweite Agent zusätzlich sah

Ein Agent, der nicht gebaut hat, hat Stichproben der Bilder ohne die Fehlerliste angesehen (Lauf davor,
gleiche Oberfläche):

- Empfängertabelle bei 1440 px rechts abgeschnitten (keine Regel).
- Tags breit: zwei Zeilenknöpfe untereinander statt nebeneinander (keine Regel).
- „Schutz vor Bots“: Zahlen unglücklich umbrochen (keine Regel).
- „Endgültig löschen“ ist nicht rot, „Entfernen“ bei Personen schon (keine Regel).
- Werkzeugleiste am Handy: „Fassung festhalten“ sitzt über der Leiste, Hinweistext klebt am Rand.

Fehlalarme nach dieser Sichtung: „Link abgelaufen“ als kritischer Hinweis (behoben); lange Adressen in Mails
und DNS-Werte unter `mid-word-break` (bleiben gemeldet, bei Freigabe als `false_alarm` mit Grund eintragen).
