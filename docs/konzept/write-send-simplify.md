# Newsletter schreiben, prüfen, versenden: weniger Auswahl (Karte BB05585F, erster Schritt)

Stand 25.12.2026. **Vorschlag, nichts gebaut.** Heutiger Stand gemessen in der echten App auf `main` `a9f7e94a`
(erfundene Daten unter `example.test`, Mailpit, volle Rechte, Lauf in GitHub Actions). Die Vorschlagsbilder zeigen
ein Entwurfsbild (`write-send-mock.html`, neu rendern mit `write-send-mockups.mjs`), keinen Bau.

Bilder am Ende (Ordner `docs/bilder/write-send-concept/`). Zweitprüfung nach den Apple-Richtlinien:
`write-send-hig-review.md`.

## Zählung

Bedienelemente im Seiteninhalt am Rechner (Knöpfe + Links + Felder), ohne das Menü links.

| Seite | heute | Vorschlag | Hauptknopf heute → Vorschlag |
|---|---|---|---|
| Übersicht | 11 (6+5+0) | 6 | keiner → „Weiterschreiben“, ohne angefangenen Entwurf „Neuen Newsletter schreiben“ |
| Entwürfe | 5 (1+2+2) | 3 | „Neuer Entwurf“ → „Neuen Newsletter schreiben“ |
| Neuer Entwurf | 22 (19+1+2) | 7 | „Entwurf anlegen“ → erst „Überschrift und Text“ |
| Entwurf | 37 (31+2+4) | 13 | grauer Sendeknopf + „Test-Mail an mich“ → nur der nächste Schritt |
| Entwurf nach Test-Mail | 39 (31+2+6) | 18 | „An 21 Personen senden“ |
| Versand läuft | 6 (5+1+0) | 4 | keiner; „Anhalten“ bleibt wie heute ein heller Nebenknopf |
| Geplanter Versand („Zur Wunschzeit“) | 5 (4+1+0) | 5 | keiner; „Zeit ändern“ und „Planung abbrechen“ bleiben Nebenknöpfe |
| Versände | 2 | 2 | keiner (Liste) |
| Versandbericht | 5 (4+1+0) | 3 | „Als neuen Entwurf übernehmen“ bleibt |

Klicks von der Übersicht bis verschickt: heute 5 (Menü „Entwürfe“, „Neuer Entwurf“, „Entwurf anlegen“,
„Test-Mail“, „Freigeben“), Vorschlag 4. Die Entwurfsseite ist am Handy heute 2179 px lang (nach der Test-Mail
2339 px), der Versand steht **über** der Mail. Im Vorschlag sind es 1162 px und 1403 px.

Weitere Stände des Vorschlags: „Zur Wunschzeit“ gewählt 20 (dazu Tag und Uhrzeit), Dialog „Zeit ändern“ 7 (heute
ebenso 7), Dialog „Planung abbrechen“ 3 (heute ebenso 3). Der geplante Versand ist am selben Tag auf `main` gemessen
und bleibt fast wie heute: Er ist schon einfach.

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
| Entwürfe | „Neuen Newsletter schreiben“, Liste | Häkchen und „Alle auswählen“ hinter „Auswählen“ | „Aus Vorlage“ in „Neuer Entwurf“ | Untertitel auf einen Satz, Marke „Entwurf“ je Zeile weg |
| Neuer Entwurf | Betreff, drei Anfänge („Überschrift und Text“, „Aus Vorlage“, „Fertige Mail einfügen“), Empfänger, „Entwurf anlegen“ | Bausteine, Textfassung, KI-Hilfe wie im Entwurf | „Aus Vorlage“ kommt hierher | „HTML einfügen“ → „Fertige Mail einfügen“ mit Erklärzeile |
| Entwurf, Kopf | Betreff, „Gespeichert“, „⋯“ | Fassung festhalten (auch ⌘S), Als Vorlage speichern, Anderem Newsletter zuweisen, Frühere Fassungen, Protokoll, Löschen ins „⋯“ | – | Feldname „Betreff“ nur für Vorlesehilfen |
| Entwurf, Mail | Mail samt Fußzeilen-Hinweis, Rückgängig, Wiederholen, „+ Baustein“ | acht Bausteine öffnen sich bei „+ Baustein“; „Baustein hier einfügen“ (zwischen zwei Bausteinen) erscheint beim Überfahren, am Handy beim Antippen eines Bausteins als „Darunter einfügen“; „Vorschau“, HTML, „Text ändern“, „In Bausteine umwandeln“, Handy/Rechner, Vollbild, KI-Hilfe ins „⋯“ | Bausteinliste und „+ Baustein“ | Hinweis „Einen Baustein anklicken …“ weg, dafür gestrichelte Rahmen um die Bausteine |
| Entwurf, Baustein bearbeiten | – | Die Einstellungen öffnen sich beim Antippen an der Stelle der Versandspalte, am Handy als Blatt | – | – |
| Entwurf, Versand | „An 21 Personen“, Absender, Spam-Ergebnis, Warnungen, Test-Mail-Adresse, Code, „Wann versenden?“, nächster Schritt | Textfassung (heißt „Fassung ohne Gestaltung“) und Mailserver unter „Erweitert“, Spam-Erklärung hinter dem Ergebnis, Empfängerliste und Tags hinter „Ändern“ | „Liste ansehen“ und „Ändern“; am Handy und Tablet rückt der Versand-Block nach der Test-Mail über die Mail | Server-Adresse weg; „freigeben und versenden“ → „senden“ |
| Versand läuft | Stand, „12 von 21“, „Anhalten“ | Vorschau (samt Umschaltern HTML/Text und Handy/Rechner), Mailserver, Einzelzahlen | – | – |
| Geplanter Versand | Termin, Zahl der Personen, „Zeit ändern“, „Planung abbrechen“, Hinweis zum Ändern | Vorschau, Mailserver ins „⋯“ | – | „versenden“ → „senden“ |
| Versände | Liste | – | – | Untertitel weg; ein Datum je Zeile |
| Versandbericht | Stand, „21 von 21 zugestellt“, Vorschau, Hauptknopf | Mailserver, „Anderem Newsletter zuweisen“ und der Umschalter HTML/Text der Vorschau ins „⋯“; Offen/Übersprungen/Gescheitert nur wenn größer 0 | Zustand und Datum in eine Zeile | – |

Unverändert, nur nicht gezeichnet: Speicherkonflikt („Neu laden“, „Meine Fassung behalten“), Fortsetzen eines
angehaltenen Versands, Warnung „kein Mailserver“, Sperre der Test-Mail bei abgelehntem „Text ändern“, Dialoge
(Löschen, Zuweisen), die geöffneten Menüs und „Zahlen und Verlauf“, Menü und Kopfleiste. Die beiden Dialoge zum geplanten Versand sind gezeichnet. Die übrigen Punkte werden beim Bau an
der echten Oberfläche geprüft.

Nichts wird entfernt. Ganz weg **könnte** (Vorschlag, nicht entschieden): „Im Protokoll ansehen“ am Entwurf, weil es
die Seite „Protokoll“ gibt.

Nicht in diesem Schritt: das Menü und die übrigen Seiten.

## Wörter

| heute | Vorschlag |
|---|---|
| versenden, verschickt, freigeben und versenden | senden, gesendet (die Seiten heißen weiter „Versände“) |
| zugestellt | bleibt: es meint das Ankommen, nicht das Absenden |
| Neuer Entwurf | Neuen Newsletter schreiben (überall gleich) |
| HTML einfügen | Fertige Mail einfügen, mit „aus einem anderen Programm, als HTML“ |
| Textfassung | Fassung ohne Gestaltung |
| Jetzt / Am … um … Uhr | Sofort / Zur Wunschzeit |

## Zustände des Vorschlags

| Zustand | Übersicht | Entwurf |
|---|---|---|
| leer | erklärt den ersten Schritt; „Formular anlegen“, „Liste importieren“ | „Test-Mail“ gesperrt mit Grund; keine Empfänger: Wege zu welchen |
| lädt | Platzhalter in Inhaltsform, „Neuen Newsletter schreiben“ schon bedienbar | Platzhalter in Inhaltsform |
| Fehler | Meldung mit „Erneut versuchen“ | nicht gespeichert: Test-Mail gesperrt; falscher Code: Meldung am Feld |
| ohne Rechte | kein Schreib-Knopf, sagt welches Recht fehlt | „Versand freigeben“ fehlt: nur Test-Mail; „Versand bearbeiten“ fehlt: nur ansehen |

Ohne Rechte bleibt überall sichtbar, was man ansehen darf: die Entwurfsliste, der Stand eines laufenden und eines
geplanten Versands. Es fehlen nur die Knöpfe, mit einem Satz zum Recht. Ohne Empfänger sieht „Neuer Entwurf“ wie
sonst aus und sagt das unten mit dem Weg zum Import.

## Beim Durchgehen gefunden (nicht geändert)

- Handy, Entwurf (heute): „Fassung festhalten“ schwebt über den Reitern, der „KI-Hilfe“ und nach der Test-Mail über
  dem Sendeknopf.
- Eine falsche Adresse in der Verwaltung („Seite nicht gefunden“) bietet als Knopf „Eigene Rechte ansehen“ an.

## Fragen an Lino

1. Übersicht: Soll ein angefangener Newsletter mit „Weiterschreiben“ vorn stehen, die Diagramme eingeklappt?
2. Entwurf: So umbauen (erst die Mail, nur der nächste Schritt, der Rest im „⋯“ und unter „Erweitert“)?
3. Entwürfe, Neuer Entwurf und die Versand-Seiten im selben Zug mit umbauen?

## Bilder

### Übersicht

![Übersicht](../bilder/write-send-concept/overview.webp)

### Entwurf am Rechner

![Entwurf am Rechner](../bilder/write-send-concept/draft.webp)

### Schreiben und Senden am Handy

![Schreiben und Senden am Handy](../bilder/write-send-concept/draft-phone.webp)

### Entwürfe und Neuer Entwurf

![Entwürfe und Neuer Entwurf](../bilder/write-send-concept/drafts-new.webp)

### Versand läuft, Versände, Bericht

![Versand läuft, Versände, Bericht](../bilder/write-send-concept/sending.webp)

### Geplanter Versand

![Geplanter Versand](../bilder/write-send-concept/planned.webp)

### Dunkel und Tablet

![Dunkel und Tablet](../bilder/write-send-concept/dark-tablet.webp)

### Zustände: Übersicht

![Zustände: Übersicht](../bilder/write-send-concept/states-overview.webp)

### Zustände: Entwurf

![Zustände: Entwurf](../bilder/write-send-concept/states-draft.webp)

### Zustände: Entwurf am Handy

![Zustände: Entwurf am Handy](../bilder/write-send-concept/states-phone.webp)

### Zustände: übrige Seiten

![Zustände: übrige Seiten](../bilder/write-send-concept/states-other.webp)

![Zustände: übrige Seiten, Teil 2](../bilder/write-send-concept/states-other-2.webp)

## Zählung des gebauten Stands (30.12.2026)

Gezählt am 30.12.2026 in der echten App mit erfundenen Daten: sichtbare Knöpfe, Links und Felder im Seiteninhalt am Rechner (1280×800), ohne das Menü links (scripts/write-send-images.mjs). „–“: damals nicht gezählt; diese Seiten waren nicht Teil des Vorschlags und wurden nicht umgebaut.

| Seite | heute (25.12.) | Vorschlag | gebaut | hervorgehobener Knopf |
|---|---|---|---|---|
| Übersicht (mit Entwurf) | 11 | 6 | 9 | Weiterschreiben |
| Übersicht (leer) | – | – | 8 | Neuen Newsletter schreiben |
| Entwürfe | 5 | 3 | 3 | Neuen Newsletter schreiben |
| Neuer Newsletter | 22 | 7 | 10 | Überschrift und Text |
| Entwurf | 37 | 13 | 13 | Test-Mail an mich |
| Entwurf nach Test-Mail | 39 | 18 | 18 | An 21 Personen senden (nach Eingabe des Codes) |
| Versand läuft | 6 | 4 | 7 | keiner |
| Geplanter Versand | 5 | 5 | 7 | keiner |
| Versände | 2 | 2 | 3 | keiner |
| Versandbericht | 5 | 3 | 7 | Als neuen Entwurf übernehmen |
| Empfänger (Zeilen einmal) | – | – | 9 | Empfänger hinzufügen |
| Tags | – | – | 1 | Neuer Tag |
| Formulare | – | – | 2 | Neues Formular |
| Import | – | – | 4 | keiner vor der Dateiwahl |
| Vorlagen (leer) | – | – | 1 | keiner |
| Medien (leer) | – | – | 2 | Hochladen |
| Mails an Leser | – | – | 9 | keiner |
| Absender | – | – | 5 | Absender anlegen |
| Personen & Rechte | – | – | 4 | Person anlegen |
| Mailserver | – | – | 7 | Mailserver anlegen |
| Domains & Website | – | – | 13 | zwei: Domain hinzufügen, Übernehmen |
| Newsletter | – | – | 4 | Neuer Newsletter |
| Server | – | – | 6 | keiner |
| Protokoll | – | – | 37 | keiner (Liste mit Filtern) |
| Schutz vor Bots | – | – | 8 | keiner |
| Einstellungen | – | – | 23 | Speichern |
