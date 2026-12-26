# HIG-Prüfung der Verwaltung (Karte FF25E07D, 22.12.2026)

Geprüft: Verwaltungsseiten auf Handy (390 × 844), Tablet (820 × 1180) und Rechner (1440 × 900), hell und dunkel, leer,
voll, ladend und mit Fehler; lokal mit Mailpit und `example.test`. Bilder liegen an der Karte, nicht im Repo.

## Befunde nach Schwere

### Mittel, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| M1 | alle mit Ladefehler | Meldung „Das hat nicht geklappt.“ sagt nicht, was schiefging | „Das konnte nicht geladen werden.“ |
| M2 | Mein Konto | Bei Ladefehler zwei Kästen nur mit Überschrift | Kästen erscheinen dann nicht |
| M3 | alle außer Editor, Menü, Dialoge (Handy, Tablet) | Knöpfe, Felder, Reiter 28–40 px hoch, auch „Anderem Newsletter zuweisen“ (36 px) | mindestens 44 px bei Touch |
| M4 | Formulare (Handy) | „Einbau und Test“ ragt über den Knopf hinaus (durch die erste Fassung von M3 entstanden) | Knopf wird wieder so breit wie seine Beschriftung |
| M5 | Formulare (Tablet) | Vier Knöpfe drücken Name und Beschreibung in eine schmale Spalte, Namen brechen mitten im Wort | Knöpfe unter dem Text (bis 1279 px) |
| M6 | Tags (Tablet) | Zuweisen-Knopf dreizeilig, Zeilen etwa 130 px hoch | Karten statt Tabelle (bis 1023 px) |

### Klein, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| K1 | Empfänger | Ohne einen Empfänger steht „Keine Empfänger für diese Auswahl.“ | „Noch keine Empfänger.“ |
| K2 | Ein Empfänger (Handy) | Adresse bricht mitten in der Domain um | Umbruch vor dem @ |
| K3 | Entwürfe (Handy), Vorlagen (alle Größen) | Langer Betreff abgeschnitten | ganz sichtbar |
| K4 | Protokoll | Kürzel „S(“ für „Server (Befehlszeile)“ | nur Buchstaben |

### Sichtbare Umbauten, von Lino angenommen und am Handy (unter 640 px) umgesetzt (23./24.12.)
| Nr. | Seite | Befund | Umbau |
|---|---|---|---|
| U1 | Formulare, Tags | „Anderem Newsletter zuweisen“ steht auf jeder Zeile, auf dem Handy 3–4 Knöpfe je Eintrag; bei „Formulare“ sind es vier Knopfreihen je Karte | in „Bearbeiten“ verschieben |
| U2 | Personen & Rechte › Rollen (Handy) | alle Häkchen aller Rollen offen, sehr lange Seite | Rollen zugeklappt, je Rolle aufklappen |

U3 („Tags-Tabelle über die volle Breite“) ist zurückgezogen: Am Rechner (1440 px) ist die Tabelle 880 von etwa 1095 px
breit, nicht halb so breit; 880 px sind die gewollte, getestete Höchstbreite.

### Nur notiert: Editor (Karten 7A0B5C05, BDCDE5EA)
- Werkzeugleiste (Rückgängig, Wiederholen, Handy/Rechner, Ansichten) 32 px hoch, auf dem Handy auf drei Zeilen verteilt.
- Dieselbe Leiste in „Mails an Leser“ (Detailseite): durch die 44-px-Regel 44 px hoch, Rückgängig, Wiederholen, Handy und
  Rechner aber nur 32 px breit. Nicht geändert (Editor).
- „Neuer Entwurf“ (Handy, Tablet): Die Tag-Liste steht vor dem Editor und schiebt ihn bei vielen Tags weit nach unten.

### Nur notiert: Menü (Karte BB05585F, Stand 23.12.)
- Gegliedert in „Adressen“, „E-Mails“ und „Verwaltung“. Einträge 40 px hoch; auf dem Handy sind nicht alle ohne Scrollen
  zu sehen.

### Kleinigkeiten ohne Änderung
- Textlinks (Adresse der Anmeldeseite, „Passwort vergessen?“) sind als Fingerziel klein.
- Ein Empfänger, ein Versand, eine Person, ein Bild unter „Medien“: Bei einem Ladefehler fehlt die Seitenüberschrift.

### Nebenbefund: Sprünge beim Laden (nicht behoben, auch ohne diese Änderungen)
Handy 390 px mit vielen Testdaten: Auf „Empfänger“ rückt die erste Karte beim Eintreffen der Daten um 32 px, in der
Mail-Vorschau sind es 20 px (Grenze der Sprungprüfung: 6 px).

## Nachprüfung im neuen Aussehen (Karte 68614D67, 24.12.)
M1–M6, K1, K2, K4, U1 und U2 gelten unverändert (Browsertest „HIG findings“ in `e2e/layout.mjs`). K3 war bei den
Umschlägen unter „Entwürfe“ und „Versände“ zurückgekehrt (Betreff nach zwei Zeilen abgeschnitten): behoben, der Umschlag
wächst mit. Die nur notierten Punkte oben (Editor, Menü, Textlinks, Sprünge beim Laden) sind nicht Teil dieser Karte.

Aus der Abnahme nachgezogen: Leere Kästchen waren kaum zu sehen (1,43 : 1 hell, 2,42 : 1 dunkel), der Rand folgt jetzt
der Vorlage (80 % Grau, 1,5 px, mindestens 3 : 1). Der gesperrte Auswahlknopf in „Formular bearbeiten“ war auf 2 px
geschrumpft und behält jetzt seine 13 px.

## Nicht geprüft
Dialoge und Assistenten (Formular einrichten, Person anlegen, Einladung); die 44-px-Regel gilt für sie auch nicht.
Seiten für Leser, echte Geräte.

Nachgeprüft am 23.12. ohne neue Befunde: Detailseite von „Medien“, „Mails an Leser“ (Liste und Detail) und Vorlagen mit
Inhalt auf allen drei Größen, hell und dunkel, voll und mit Ladefehler; Vorlagen und Medien auch leer.
