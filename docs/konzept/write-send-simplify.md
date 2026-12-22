# Newsletter schreiben, prüfen, versenden: weniger Auswahl (Karte BB05585F, erster Schritt)

Stand 22.12.2026. **Vorschlag, nichts gebaut.** Gemessen in der echten App (lokal, erfundene Daten unter
`example.test`, Mailpit), angemeldet mit vollen Rechten.
Gemessen auf Stand `ade4b850`; die danach gekommene KI-Hilfe im Mail-Editor (nur wenn eingerichtet) ist nicht
mitgezählt und gehört im Vorschlag an die Mail neben „+ Baustein“ oder ins „⋯“. Die Vorschlagsbilder sind Entwurfsbilder, kein Bau.

Bilder in `docs/bilder/write-send-concept/`: `draft-desktop`, `draft-phone`, `overview-desktop`, `today-lists`,
`proposal-dark`, `proposal-tablet` (`.webp`).

## Zählung

Bedienelemente im Seiteninhalt am Rechner (Knöpfe + Links + Felder), ohne das Menü links (rund 20 weitere Einträge).
„≈“: nicht als Bild entworfen, aus der Tabelle unten abgeleitet.

| Seite | heute | Vorschlag | Hauptknopf heute → Vorschlag |
|---|---|---|---|
| Übersicht | 11 (6+5+0) | 6 | keiner → „Neuen Newsletter schreiben“ |
| Entwürfe | 5 (1+2+2) | ≈ 4 | „Neuer Entwurf“ bleibt |
| Neuer Entwurf | 21 (18+1+2) | ≈ 6 | „Entwurf anlegen“ bleibt |
| Entwurf | 34 (28+2+4) | 13 | grauer Sendeknopf + „Test-Mail an mich“ → nur der nächste Schritt |
| Entwurf nach Test-Mail | 34 | 15 | „An 21 Personen senden“ |
| Versand läuft | 6 (5+1+0) | ≈ 4 | „Anhalten“ bleibt |
| Versände | 2 | 2 | keiner (Liste) |
| Versandbericht | 5 (4+1+0) | ≈ 3 | „Als neuen Entwurf übernehmen“ bleibt |

Klicks von der Übersicht bis verschickt: heute 5 (Menü „Entwürfe“, „Neuer Entwurf“, „Entwurf anlegen“,
„Test-Mail“, „Freigeben“), Vorschlag 4. Länge der Entwurfsseite am Handy heute 1985 px (gut zwei Bildschirme),
der Versand steht **über** der Mail. Vorschlag: erst die Mail, der nächste Schritt fest am unteren Rand.

## Je Seite

| Seite | bleibt sichtbar | einklappen | zusammenlegen | Text kürzen |
|---|---|---|---|---|
| Übersicht | angefangener Entwurf, letzter Versand, Zahl der Angemeldeten, „Noch offen“, Warnungen (nur wenn es welche gibt) | Diagramme, Zeitraum 30 Tage/12 Monate, Unbestätigt/Abgemeldet/Unzustellbar unter „Zahlen und Verlauf“ | „Letzter Versand“ und Diagramm „Letzte Versände“ | Untertitel weg, „Keine Hinweise“ weg |
| Entwürfe | „Neuer Entwurf“, Liste | Häkchen und „Alle auswählen“ hinter „Auswählen“ | „Aus Vorlage“ in „Neuer Entwurf“ | Untertitel auf einen Satz, Marke „Entwurf“ in jeder Zeile weg |
| Entwurf, Kopf | Betreff, „Gespeichert“, „⋯“ | Als Vorlage speichern, Anderem Newsletter zuweisen, Frühere Fassungen, Im Protokoll ansehen, Löschen ins „⋯“ | „Gespeichert“ ist nur noch Anzeige | Feldname „Betreff“ nur für Vorlesehilfen |
| Entwurf, Mail | Mail, Rückgängig, Wiederholen, „+ Baustein“ | acht Bausteine öffnen sich erst bei „+ Baustein“ (dort auch ziehbar); HTML, Handy/Rechner, Vollbild ins „⋯“ | Bausteinliste und „+ Baustein“ (heute zwei Wege) | Hinweis „Einen Baustein anklicken …“ weg |
| Entwurf, Versand | „An 21 Personen“, Absender, Spam-Ergebnis, Warnungen, nächster Schritt | Textfassung unter „Erweitert“, Spam-Erklärung hinter dem Ergebnis | „Liste ansehen“ und „Ändern“ | Server-Adresse weg; „Geht nur an …“ und „Danach geht …“ weg; „freigeben und versenden“ → „senden“ |
| Versände | Liste | – | – | Untertitel weg; nur ein Datum je Zeile |
| Versandbericht | Stand, „21 von 21 zugestellt“, Vorschau, Hauptknopf | Mailserver und „Anderem Newsletter zuweisen“ ins „⋯“; Offen/Übersprungen/Gescheitert nur wenn größer 0 | Zustand und Datum in eine Zeile | – |

Nichts wird entfernt. Ganz weg **könnte** (Vorschlag, nicht entschieden): „Im Protokoll ansehen“ am Entwurf, weil es
die Seite „Protokoll“ gibt.

Nicht in diesem Schritt: das Menü (offene Frage der Karte 9F055689) und die übrigen Seiten.

## Beim Durchgehen gefunden (nicht geändert)

- Handy, Entwurf: „Gespeichert“ schwebt über „Frühere Fassungen“ und „Vollbild“.
- Eine falsche Adresse in der Verwaltung („Seite nicht gefunden“) bietet als Knopf „Eigene Rechte ansehen“ an.

## Ungeprüft

Zustände leer, Laden, Fehler und ohne Rechte des Vorschlags (nicht entworfen); strenge HIG-Prüfung durch eine
zweite Stelle. Der heutige Stand ist auch am Tablet (820 px) aufgenommen: Der Versand steht dort ebenfalls über der
Mail.
