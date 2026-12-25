# Newsletter schreiben, prüfen, versenden: weniger Auswahl (Karte BB05585F, erster Schritt)

Stand 25.12.2026. **Vorschlag, nichts gebaut.** Heutiger Stand gemessen in der echten App auf `main` `a9f7e94a`
(erfundene Daten unter `example.test`, Mailpit, volle Rechte, Lauf in GitHub Actions). Die Vorschlagsbilder zeigen
ein Entwurfsbild (`write-send-mock.html`, neu rendern mit `write-send-mockups.mjs`), keinen Bau.

Bilder in `docs/bilder/write-send-concept/`: `overview`, `draft`, `draft-phone`, `drafts-new`, `sending`,
`dark-tablet`, `states-overview`, `states-draft`, `states-phone` (`.webp`). Zweitprüfung nach den Apple-Richtlinien:
`write-send-hig-review.md`.

## Zählung

Bedienelemente im Seiteninhalt am Rechner (Knöpfe + Links + Felder), ohne das Menü links.

| Seite | heute | Vorschlag | Hauptknopf heute → Vorschlag |
|---|---|---|---|
| Übersicht | 11 (6+5+0) | 6 | keiner → „Weiterschreiben“, ohne angefangenen Entwurf „Neuen Newsletter schreiben“ |
| Entwürfe | 5 (1+2+2) | 3 | „Neuer Entwurf“ bleibt |
| Neuer Entwurf | 22 (19+1+2) | 7 | „Entwurf anlegen“ → erst „Überschrift und Text“ |
| Entwurf | 37 (31+2+4) | 13 | grauer Sendeknopf + „Test-Mail an mich“ → nur der nächste Schritt |
| Entwurf nach Test-Mail | 39 (31+2+6) | 18 | „An 21 Personen senden“ |
| Versand läuft | 6 (5+1+0) | 4 | „Anhalten“ bleibt |
| Versände | 2 | 2 | keiner (Liste) |
| Versandbericht | 5 (4+1+0) | 3 | „Als neuen Entwurf übernehmen“ bleibt |

Klicks von der Übersicht bis verschickt: heute 5 (Menü „Entwürfe“, „Neuer Entwurf“, „Entwurf anlegen“,
„Test-Mail“, „Freigeben“), Vorschlag 4. Die Entwurfsseite ist am Handy heute 2179 px lang (nach der Test-Mail
2339 px), der Versand steht **über** der Mail.

### Abweichungen zur Zählung vom 22.12.

| Was | 22.12. | heute | Grund |
|---|---|---|---|
| Neuer Entwurf | 21 | 22 | „KI-Hilfe“ (ohne Schlüssel gesperrt, trotzdem sichtbar) |
| Entwurf | 34 | 37 | „KI-Hilfe“, „Text ändern“, „Mehr darunter“; „Gespeichert“ heißt „Fassung festhalten“ |
| Entwurf nach Test-Mail | 34 | 39 | wie oben, dazu „Wann versenden?“ (zwei Felder) |
| Entwurf am Handy, Länge | 1985 px | 2179 px | dieselben neuen Elemente |

Alle anderen Seiten sind unverändert. 1.0.0 (PR 362, neues Aussehen der ganzen Verwaltung) ist noch ein
Entwurf und **nicht** mitgemessen; er ändert unter anderem Entwurfs- und Versandseiten. Nach seiner Zusammenführung
muss vor dem Bau neu gemessen und das Aussehen angeglichen werden.

## Je Seite

| Seite | bleibt sichtbar | einklappen | zusammenlegen | Text kürzen |
|---|---|---|---|---|
| Übersicht | angefangener Entwurf, letzter Versand samt Zustand, Zahl der Angemeldeten, „Noch offen“, Warnungen (nur wenn es welche gibt) | Diagramme, Zeitraum, Zustell- und Abmeldequote, „Heute versendet“, Unbestätigt/Abgemeldet/Unzustellbar unter „Zahlen und Verlauf“ | „Letzter Versand“ und Diagramm „Letzte Versände“ | Untertitel weg, „Keine Hinweise“ weg |
| Entwürfe | „Neuer Entwurf“, Liste | Häkchen und „Alle auswählen“ hinter „Auswählen“ | „Aus Vorlage“ in „Neuer Entwurf“ | Untertitel auf einen Satz, Marke „Entwurf“ je Zeile weg |
| Neuer Entwurf | Betreff, Auswahl womit man beginnt, Empfänger, „Entwurf anlegen“ | Bausteine, Textfassung, HTML, KI-Hilfe wie im Entwurf | „Aus Vorlage“ kommt hierher | – |
| Entwurf, Kopf | Betreff, „Gespeichert“, „⋯“ | Fassung festhalten (auch ⌘S), Als Vorlage speichern, Anderem Newsletter zuweisen, Frühere Fassungen, Protokoll, Löschen ins „⋯“ | – | Feldname „Betreff“ nur für Vorlesehilfen |
| Entwurf, Mail | Mail samt Fußzeilen-Hinweis, Rückgängig, Wiederholen, „+ Baustein“ | acht Bausteine öffnen sich bei „+ Baustein“; „Vorschau“, HTML, „Text ändern“, „In Bausteine umwandeln“, Handy/Rechner, Vollbild, KI-Hilfe ins „⋯“ | Bausteinliste und „+ Baustein“ | Hinweis „Einen Baustein anklicken …“ weg, am Handy gestrichelte Rahmen |
| Entwurf, Baustein bearbeiten | – | Die Einstellungen öffnen sich beim Antippen an der Stelle der Versandspalte, am Handy als Blatt | – | – |
| Entwurf, Versand | „An 21 Personen“, Absender, Spam-Ergebnis, Warnungen, Test-Mail-Adresse, Code, „Wann versenden?“, nächster Schritt | Textfassung und Mailserver unter „Erweitert“, Spam-Erklärung hinter dem Ergebnis, Empfängerliste und Tags hinter „Ändern“ | „Liste ansehen“ und „Ändern“ | Server-Adresse weg; „freigeben und versenden“ → „senden“ |
| Versand läuft | Stand, „12 von 21“, „Anhalten“ | Vorschau, Mailserver, Einzelzahlen | – | – |
| Versände | Liste | – | – | Untertitel weg; ein Datum je Zeile |
| Versandbericht | Stand, „21 von 21 zugestellt“, Vorschau, Hauptknopf | Mailserver und „Anderem Newsletter zuweisen“ ins „⋯“; Offen/Übersprungen/Gescheitert nur wenn größer 0 | Zustand und Datum in eine Zeile | – |

Unverändert, nur nicht gezeichnet: Speicherkonflikt („Neu laden“, „Meine Fassung behalten“), Fortsetzen eines
angehaltenen Versands, Warnung „kein Mailserver“, Sperre der Test-Mail bei abgelehntem „Text ändern“, Dialoge
(Löschen, Zuweisen), die geöffneten Menüs und „Zahlen und Verlauf“, Menü und Kopfleiste. Sie werden beim Bau an
der echten Oberfläche geprüft.

Nichts wird entfernt. Ganz weg **könnte** (Vorschlag, nicht entschieden): „Im Protokoll ansehen“ am Entwurf, weil es
die Seite „Protokoll“ gibt.

Nicht in diesem Schritt: das Menü und die übrigen Seiten.

## Zustände des Vorschlags

| Zustand | Übersicht | Entwurf |
|---|---|---|
| leer | erklärt den ersten Schritt; „Formular anlegen“, „Liste importieren“ | „Test-Mail“ gesperrt mit Grund; keine Empfänger: Wege zu welchen |
| lädt | Platzhalter in Inhaltsform, „Neuen Newsletter schreiben“ schon bedienbar | Platzhalter in Inhaltsform |
| Fehler | Meldung mit „Erneut versuchen“ | nicht gespeichert: Test-Mail gesperrt; falscher Code: Meldung am Feld |
| ohne Rechte | kein Schreib-Knopf, sagt welches Recht fehlt | „Versand freigeben“ fehlt: nur Test-Mail; „Versand bearbeiten“ fehlt: nur ansehen |

## Beim Durchgehen gefunden (nicht geändert)

- Handy, Entwurf (heute): „Fassung festhalten“ schwebt über den Reitern, der „KI-Hilfe“ und nach der Test-Mail über
  dem Sendeknopf.
- Eine falsche Adresse in der Verwaltung („Seite nicht gefunden“) bietet als Knopf „Eigene Rechte ansehen“ an.

## Fragen an Lino

1. Übersicht: Soll ein angefangener Newsletter mit „Weiterschreiben“ vorn stehen, die Diagramme eingeklappt?
2. Entwurf: So umbauen (erst die Mail, nur der nächste Schritt, der Rest im „⋯“ und unter „Erweitert“)?
3. Entwürfe, Neuer Entwurf und die Versand-Seiten im selben Zug mit umbauen?
