# Mailchimp-Import: Tags und weitere Spalten (Karte BCFD0D25)

Internes Konzept, 20.12.2026. Ein Weg: `src/import.rs`, genutzt von der Seite *Import*, `import_mailchimp` (MCP) und
`newsletter import mailchimp`.

## 1. Spaltenauswahl

Das Datenmodell kennt je Person: Adresse, Status, Herkunft, Einwilligungsnachweis (angemeldet/bestätigt mit Zeit und
IP), Abmeldezeit und Tags. Übernommen wird nur, was dort ein Ziel hat.

| Spalte | Entscheidung | Grund |
|---|---|---|
| `TAGS` | **übernehmen** → Tags des Kunden | Ziel vorhanden, ausdrücklich gewünscht |
| `OPTIN_TIME/IP`, `CONFIRM_TIME/IP`, `UNSUB_TIME`, `CLEAN_TIME` | wie bisher, neu: **leere Angaben ergänzen** | Einwilligungsnachweis |
| `First Name`, `Last Name` | nein – Vorschlag | es gibt kein Namensfeld und keine Anrede in den Mails |
| Sprache | nein | alle Texte sind deutsch, kein Feld |
| `NOTES` | nein – Vorschlag | kein Notizfeld; Freitext kann Sensibles enthalten (Praxis) |
| `MEMBER_RATING` | nein | Mailchimps eigene Kennzahl, hier ohne Bedeutung |
| `LAST_CHANGED` | nein | Änderungszeit in Mailchimp, kein Ziel, kein Nachweis |
| Interessengruppen, Zusatzfelder (Merge-Fields) | nein – Vorschlag | frei benannte Spalten, nicht sicher zu unterscheiden; Zusatzfelder gibt es nicht |
| `LATITUDE`, `LONGITUDE`, `CC`, `REGION`, `TIMEZONE`, `GMTOFF`, `DSTOFF` | nein | Geo-Daten, Datensparsamkeit |
| `LEID`, `EUID` | nein | interne Nummern von Mailchimp |

Der Probelauf nennt beides: die übernommenen Spalten mit Personenzahl und die nicht übernommenen Spalten beim Namen.

**Vorschläge (nicht Teil dieser Karte):** Vor- und Nachname erst zusammen mit einer Anrede in den Mails; ein
Notizfeld je Person; Interessengruppen als Tags mit ausdrücklicher Spaltenwahl im Probelauf.

## 2. Tags

- Zellinhalt wie von Mailchimp: `"Tag A","Tag B"` (auch ohne Anführungszeichen). Doppelte zählen einmal.
- Gleicher Name (ohne Groß-/Kleinschreibung) = vorhandener Tag des Kunden, sonst neu angelegt (Kennung aus dem
  Namen, Bestätigungs-Mail an wie bei jedem neuen Tag). Namen über 100 Zeichen oder mit Steuerzeichen: nicht
  übernommen, im Probelauf genannt.
- **Herkunft `import`** an der Zuordnung, **kein** Eintrag in `tag_anmeldungen`: Die Person hat sich den Tag hier
  nicht selbst eingetragen. Trägt sie sich selbst ein, wird daraus `formular`.
- **Ein Tag ist ein Empfängerfilter** (Karte 5D74036B, Lino 20.12.): Ein Versand an einen Tag erreicht alle mit
  diesem Tag, die den Newsletter abonniert haben, gleich welcher Herkunft. Ohne Abo (nur vorgemerkt) zählt wie
  bisher allein die eigene Eintragung für den Tag. Der Probelauf sagt das.
- **Fußzeile und Abmelden:** Wer die Mail nur über das Abo bekommt, sieht die normale Newsletter-Fußzeile mit
  „Abmelden“; der Tag wird nicht genannt. Wer sich selbst eingetragen hat, bekommt „Austragen“: Es entfernt alle Tags
  dieser Mail, über die sie die Person erreichen würde (bei Abonnenten auch importierte), das Abo bleibt.
- Keine Migration: Die Regel steht in der Empfängerauswahl, schon importierte Zuordnungen zählen sofort.
- Eine vorhandene Zuordnung bleibt unverändert (Herkunft, seit wann).
- **Nichts wieder einschalten:** Gibt es zu Person und Tag schon irgendeine Zeile in `tag_anmeldungen` (gültig, offen
  oder zurückgenommen, über Person oder Adresse), setzt der Import den Tag nicht. Sonst würde eine von Hand entfernte,
  aber noch gültige Eintragung wieder Tag-Mails auslösen, oder ein Austragen rückgängig gemacht.
- **Abgemeldete und dauerhaft Ausgeschlossene bekommen keine Tags** (Stand nach dem Import). Wie beim Zuordnen:
  „Wer den Newsletter abgemeldet hat, wird bei jedem Tag übersprungen“ (19.12.).
- **Rechte wie beim Zuordnen von Hand** (Tags gehören dem ganzen Kunden): Setzen braucht `kontakte.aendern`, Anlegen
  zusätzlich `newsletter.verwalten`, beides für alle Newsletter. Fehlt das Recht, werden die Adressen trotzdem
  importiert und der Probelauf nennt die nicht übernommenen Tags.
- **Folge:** Wer den Tag schon hat, wird beim „Tag setzen“ übersprungen (keine Bestätigungs-Mail aus der
  Verwaltung). Für Abonnenten ist sie auch nicht nötig: Der Versand erreicht sie über das Abo.
- **Anzeige** an der Person: „„…“ wurde aus Mailchimp übernommen.“; ohne Abo steht dabei, dass ein Versand an den
  Tag die Person nicht erreicht.

## 3. Erneuter Import

- Status und Einwilligung wie bisher: Inaktive werden nie aktiv, ein späteres Ja hier gewinnt.
- Ergänzt werden nur fehlende Tags und **leere** Nachweisfelder, und diese nur bei Personen mit Herkunft
  `mailchimp-import` (fremde Nachweise, etwa aus dem Anmeldeformular, werden nicht mit Mailchimp-Daten gemischt).
  Vorhandene Werte werden nie überschrieben. Die Abmeldezeit nur bei Personen, die hier inaktiv sind.
- Ein von Hand gesetzter oder importierter Tag (ohne jede Eintragung), den jemand entfernt hat und den der Export
  noch nennt, kommt beim nächsten Import wieder.
- Keine Mails.

## 4. Probelauf

Zusätzlich zu den bisherigen Zahlen: Tabelle **Tags** (Name, „neu“, Personen im Export, davon neu gesetzt), Liste
**Übernommene Angaben** (mit Personenzahl), **Nicht übernommene Spalten**, Zahl der **ergänzten Personen** (Tags oder
Nachweis neu, Status gleich). Text (MCP, Kommandozeile) und Oberfläche aus demselben Bericht.
