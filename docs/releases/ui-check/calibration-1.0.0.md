# Eichlauf der Durchklick-Prüfung gegen 1.0.0 (Karte CDB61E53)

Geprüft wurde das veröffentlichte Image `1.0.0` mit erfundenen Daten im Workflow „UI check“
(Zweig `ui-check/image-1.0.0`): Chromium, Firefox und WebKit, hell und dunkel, 390, 768, 1024, 1440 und
1920 Pixel. Vergleich mit der Fehlerliste der Karte 13A8087A.

Lauf: GitHub-Actions-Lauf 51947739007 (26.12.2026): alle 15 Teile (Browser × Breite), 35 Seiten, 98 Dialoge,
9534 Klicks, 22821 Bilder, 204 Bewegungen mit 747 Zwischenbildern, 150 Mails; 497 Befunde. Von den Testdaten fehlte
nur die eigene Domain (ein Release-Image prüft sie im echten DNS); kein Ablauf ist ausgefallen.

12 von 14 Punkten eindeutig gefunden, 1 teilweise, 1 übersehen.

| Nr. | Fehler aus der Karte | Gefunden | Regel |
|---|---|---|---|
| 1 | Werkzeugleiste im Entwurf: weißes Rechteck | ja, alle drei Browser | `square-bar` |
| 2 | Auswahlleiste: weißes Rechteck | ja, alle drei Browser | `square-bar` |
| 3 | Kopf der Seitenleiste: Symbol versetzt | ja (bei kurzem Newsletternamen unter dem Mauszeiger) | `uneven-tile-inset` |
| 4 | Schmale Seitenleiste: Name gekürzt | ja | `truncated` |
| 5 | „Newsletter bearbeiten“: Adresse bricht mitten im Wort | ja | `mid-word-break` |
| 6 | Seitenwechsel: alte und neue Seite übereinander | ja, bei 390 und 768 px in allen drei Browsern: die neue Seite liegt halb durchsichtig über dem noch offenen Menü | `pages-overlap` |
| 7 | Einstellungen öffnen ruckelt, wirkt verzerrt | **teilweise**: Ruckler nur in WebKit und dort bei mehreren Bewegungen; Verzerrung nicht erkannt | `stutter`, `stretched-transition` |
| 8 | Kategorie wechseln startet einen Seitenwechsel | ja, alle drei Browser | `category-switches-page` |
| 9 | „Liste ansehen“ ohne Weg zurück | ja (Zurück-Taste des Browsers führt nicht zurück) | `back-broken` |
| 10 | Entwürfe ohne echte Vorschau | ja, alle drei Browser | `preview-missing` |
| 11 | Orange Tasten ohne weiße Schrift | ja | `orange-button-dark-text` |
| 12 | Bestandene Schritte nicht grün | ja, alle drei Browser | `passed-step-not-green` |
| 13 | Kritischer Hinweis nicht rot | ja, alle drei Browser | `critical-not-red` |
| 14 | Strich unter dem Logo in Systemmails | **nein** | `line-under-header` |

## Offen

- **7, verzerrt:** Die Regel `stretched-transition` hat nichts gemeldet.
- **14, Strich unter dem Logo:** Nach der Prüfung zur Karte 13A8087A stand der Strich in eigenem HTML, das in jener
  Installation gespeichert war; die ausgelieferten Mails hatten ihn nicht. Die Testdaten enthalten solches HTML
  nicht, die Prüfung sieht ihn deshalb nicht. Geprüft wird jede Art von Mail, die der Lauf verschickt.
- Der Lauf meldet bei 1.0.0 auch „zwei Seitentitel“ beim Öffnen eines Entwurfs. Das war die Überschrift der Mail im
  Editor (Fehlalarm, seitdem behoben).

## Gegenprobe: Quellstand mit den Fehlerbehebungen

Lauf 51956078614 (26.12.2026) auf dem Quellstand mit den Behebungen (PR 401 und 407), auf demselben Weg wie vor
einem Release: alle 15 Teile, alle Testdaten angelegt, kein Ablauf ausgefallen, 22884 Bilder, 150 Mails,
1872 Kontaktbögen, 195 Befunde.

Nicht mehr gemeldet werden die Punkte 2, 4, 5, 6, 8, 9, 10, 11 und 13.

Weiter gemeldet (gehören zur Karte 13A8087A und werden hier nicht behoben):

- Punkt 1: Werkzeugleiste im Editor der Mails an Leser, weiterhin ein eckiges Rechteck (`square-bar`).
- Punkt 3: Seitenleistenkopf mit zweizeiligem Namen, 6 px Abstand links und 14 px oben (`uneven-tile-inset`, zu
  beurteilen).
- Punkt 7: WebKit meldet beim Öffnen von Dialogen und Einstellungen noch kurze Ruckler (`stutter`, 103 bis 111 ms).
- Punkt 12: Im Entwurf ist der Haken „Test-Mail“ erledigt, aber nicht grün (`passed-step-not-green`).
- Außerhalb der Liste: „Personen“ ist bei 390 px seitlich verschiebbar (`sideways-scroll`); in „Schutz vor Bots“ und
  „Neuer Entwurf“ ersetzen einzelne Tasten die Ansicht ohne Rückweg (`no-way-back`, zu beurteilen); Skriptfehler,
  unter anderem „date value is not finite“ in „Medien“ (`script-error`).

Zwei Fehlalarme dieses Laufs sind danach behoben („zwei Seitentitel“ im Entwurf; Mails ohne eigene Dunkel-Farben
auf dunklem Grund). Die übrigen Kontrast-Meldungen sind nicht einzeln gesichtet; das gehört zur Freigabe.

## Grenzen

- Zwischenbilder eines Seitenwechsels sind nur in Chromium getreu; Firefox und WebKit fotografieren dabei nur
  den alten oder den neuen Stand. Gemessen wird die Bewegung in allen drei.
- Die Prüfung läuft unter Linux mit den Playwright-Browsern, nicht in Safari auf macOS oder iOS; Mails erscheinen in
  der Browser-Engine, nicht in einem Mailprogramm.
- Tasten in Dialogen und Menüs werden eine Ebene tief gedrückt. Langsames Netz und Serverfehler nur beim Laden
  einer Seite, wenig Rechte nur mit der Rolle „Theke“ und nur beim Laden.
- Gefilmt: Seitenwechsel, Entwurf öffnen, Menü und Dialog auf und zu, ab 1024 px auch das Zeigen mit der Maus
  (Taste, eingeklappte Seitenleiste mit Namensschild). Entschieden nicht gefilmt: Meldungen, die von selbst
  erscheinen (gibt es nicht), Aufklappen (ohne Bewegung; der offene Stand wird beim Durchklicken fotografiert) und
  Auswahllisten (zeichnet das Betriebssystem, sie sind auf keinem Seitenbild).
- Nicht durchgeklickt: Abmelden, Passkey-Schritte, Downloads, Dateiauswahl, fremde Links.

## Was der zweite Agent zusätzlich sah

Ein Agent, der nicht gebaut hat, hat bei einem früheren Lauf derselben Oberfläche Stichproben der Bilder ohne die
Fehlerliste angesehen (nicht jedes Bild):

- Empfängertabelle bei 1440 px rechts abgeschnitten (keine Regel).
- Tags breit: zwei Zeilenknöpfe untereinander statt nebeneinander (keine Regel).
- „Schutz vor Bots“: Zahlen unglücklich umbrochen (keine Regel).
- „Endgültig löschen“ ist nicht rot, „Entfernen“ bei Personen schon (keine Regel).
- Werkzeugleiste am Handy: „Fassung festhalten“ sitzt über der Leiste, Hinweistext klebt am Rand.

## Nachgebessert nach der Abnahme (26.12.2026)

**Dunkelbilder nach einem Klick** (vor allem WebKit, auch Firefox): helle Dialoge, helle Seiten und ausgegraute
Tasten waren ein Fehler der Prüfung, nicht der Verwaltung. Die Prüfung schaltet nach dem Klick auf dunkel und hat
dann zu früh fotografiert: Unter Linux erfährt die Verwaltung den Wechsel erst mit einem späteren Bild des Browsers,
und die Farbübergänge liefen noch (sie mit einem eigenen Stil abzuschalten weist die Verwaltung ab,
Content-Security-Policy). Jetzt wartet die Prüfung, bis die Verwaltung umgeschaltet hat, bringt die Übergänge zu Ende
und wird rot, wenn das Umschalten ausbleibt (Tests in `rules.test.mjs`). Die Kontrast-Meldungen der Läufe davor sind
für WebKit und Firefox dunkel nicht verwertbar.

**Kontaktbögen:** Jedes Bild steht in eigener Breite im Bogen.

**Übersehenes:**

| Fund | jetzt |
|---|---|
| Empfängertabelle bei 1440 px rechts abgeschnitten | Regel `cut-off-sideways` |
| „Endgültig löschen“ nicht rot | Regel `destructive-not-red` |
| Zeilenknöpfe untereinander statt nebeneinander | Regel `stacked-row-buttons` |
| Zahlen unglücklich umbrochen | Regel `wrapped-number` |
| Taste sitzt über der Werkzeugleiste, Text klebt am Rand | Regeln `outside-bar`, `text-at-edge` |
| Punkt 7 „wirkt verzerrt“ | bleibt beim Ansehen: eine Regel erkennt nur Größensprünge eines Übergangs (`stretched-transition`); was darüber hinaus verzerrt wirkt, zeigen die Bewegungsbögen |
| Punkt 14, Strich unter dem Logo | bleibt beim Ansehen der Mailbögen: der Strich stand in eigenem HTML einer Installation, das die erfundenen Daten nicht nachbilden; die Regel `line-under-header` ist da |

Die neuen Regeln sind an kleinen Testseiten mit und ohne Fehler geprüft, nicht neu gegen 1.0.0 geeicht.

**Voller Lauf mit dem nachgebesserten Prüfcode** (Lauf 51993236501, 26.12.2026): alle 15 Teile, alle Testdaten,
nichts ausgefallen, 23028 Bilder, 126 Befunde, keine Kontrast-Meldung mehr in der Dunkelansicht. Neu gemeldet werden
unter anderem die abgeschnittene Empfängertabelle und die nicht roten Löschen-Tasten. Danach wurde nur noch die
Aufteilung der Kontaktbögen geändert (Kurzlauf 52002155998).

Für die Freigabe sind es rund 4700 Kontaktbögen (nur gleiche Bögen entfallen). So viele anzusehen ist der größte
Aufwand vor einem Release und wurde noch nie vollständig gemacht.
