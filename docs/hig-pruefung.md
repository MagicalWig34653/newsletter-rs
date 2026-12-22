# HIG-Prüfung der Verwaltung (Karte FF25E07D, 22.12.2026)

Geprüft: Verwaltungsseiten auf Handy (390 × 844), Tablet (820 × 1180) und Rechner (1440 × 900), hell und dunkel, leer,
voll, ladend und mit Fehler; lokal mit Mailpit und `example.test`. Bilder liegen an der Karte, nicht im Repo.

## Befunde nach Schwere

### Mittel, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| M1 | alle mit Ladefehler | Meldung „Das hat nicht geklappt.“ sagt nicht, was schiefging | „Das konnte nicht geladen werden.“ |
| M2 | Mein Konto | Bei Ladefehler zwei Kästen nur mit Überschrift | Kästen erscheinen dann nicht |
| M3 | alle (Handy, Tablet) | Knöpfe, Felder, Reiter 32–40 px hoch | mindestens 44 px bei Touch |

### Klein, behoben
| Nr. | Seite | Befund | Behebung |
|---|---|---|---|
| K1 | Empfänger | Ohne einen Empfänger steht „Keine Empfänger für diese Auswahl.“ | „Noch keine Empfänger.“ |
| K2 | Ein Empfänger (Handy) | Adresse bricht mitten in der Domain um | Umbruch vor dem @ |
| K3 | Entwürfe (Handy) | Langer Betreff abgeschnitten | ganz sichtbar |
| K4 | Protokoll | Kürzel „S(“ für „Server (Befehlszeile)“ | nur Buchstaben |

### Sichtbare Umbauten, offen (eine Prüfanfrage)
| Nr. | Seite | Befund | Vorschlag |
|---|---|---|---|
| U1 | Formulare, Tags | „Anderem Newsletter zuweisen“ steht auf jeder Zeile, auf dem Handy 3–4 Knöpfe je Eintrag | in „Bearbeiten“ verschieben |
| U2 | Personen & Rechte › Rollen (Handy) | alle Häkchen aller Rollen offen, sehr lange Seite | Rollen zugeklappt, je Rolle aufklappen |
| U3 | Tags (Rechner) | Tabelle nur halb so breit wie die Seite, Knopf „Neuer Tag“ weit daneben | Tabelle über die volle Breite |

### Nur notiert: Editor (Karten 7A0B5C05, BDCDE5EA)
- Werkzeugleiste (Rückgängig, Wiederholen, Handy/Rechner, Ansichten) 32 px hoch, auf dem Handy auf drei Zeilen verteilt.
- „Neuer Entwurf“ (Handy, Tablet): Die Tag-Liste steht vor dem Editor und schiebt ihn bei vielen Tags weit nach unten.

### Nur notiert: Menü (Karte BB05585F)
- Einträge 40 px hoch; bis zu 18 Einträge, auf dem Handy nur mit Scrollen erreichbar.
- „Newsletter“ steht als Produktname, Gruppenüberschrift und Menüpunkt da.

### Kleinigkeiten ohne Änderung
- Textlinks (Adresse der Anmeldeseite, „Passwort vergessen?“) sind als Fingerziel klein.

### Nebenbefund: Sprünge beim Laden (nicht behoben, auch ohne diese Änderungen)
Handy 390 px mit vielen Testdaten: Auf „Empfänger“ rückt die erste Karte beim Eintreffen der Daten um 32 px, in der
Mail-Vorschau sind es 20 px (Grenze der Sprungprüfung: 6 px).

## Nicht geprüft
Dialoge und Assistenten (Formular einrichten, Person anlegen, Einladung), Detailseiten von Medien und „Mails an Leser“,
Vorlagen mit Inhalt, Seiten für Leser, echte Geräte.
