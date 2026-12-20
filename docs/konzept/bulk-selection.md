# Konzept: Mehrfachauswahl in längeren Listen (Karte D90498F0)

Stand 20.12.2026, Basis `origin/main` 4408515. **Nur Entwurf, nichts davon ist gebaut.**

Lino 20.12.: „In jeder Ansicht wo man typischerweise mehr als 5 Einträge hat (z.B. Entwürfe oder Adressen), bitte eine
Mehrfachauswahl einbauen lassen“

## 1. Kurz

- **Adressen (Empfänger) haben sie schon.** „Tag entfernen“ und Gruppen für mehrere Adressen sind bereits zugesagt
  (Karte BD23868F) und noch nicht gebaut.
- **Neu nur bei den Entwürfen:** „Löschen“ und „Anderem Kunden zuweisen“. Entwürfe lassen sich heute auch einzeln nicht
  löschen; das kommt mit.
- **Alle anderen Listen: keine Mehrfachauswahl.** Sie sind meist kurz, man kann dort nur lesen, oder es gibt schon
  einen Knopf für alle. Das weicht bei Versänden und Protokoll von „mehr als 5“ ab (Frage 2).

## 2. Bestand: alle Listen

„Typisch mehr als 5“ ist eine Einschätzung für eine Praxis, keine Messung an echten Daten.

| Liste (Ort) | Mehr als 5? | Auswahl heute | Vorschlag |
|---|---|---|---|
| Empfänger (Adressen) | ja | **ja**: Tag setzen, Anderem Kunden zuweisen | bleibt; zugesagt: Tag entfernen, Gruppen |
| Entwürfe | ja | nein | **neu** |
| Versände | ja, nach einigen Monaten | nein | keine (Frage 2) |
| Tags | meist nein | nein | keine (Frage 3) |
| Formulare | nein | nein | keine |
| Benutzer (Personen & Rechte) | meist nein | nein | keine (Frage 3) |
| Gruppen und Rechte | nein | Haken je Recht | keine |
| Protokoll | ja | nein | keine, nur lesen (Frage 2) |
| Mailserver | nein | Haken „für Kunden“ im Dialog | keine |
| Kunden | nein | nein | keine |
| Kunden einer Person | nein | nein | keine |
| Angemeldete Geräte (Mein Konto) | möglich | Knopf „Überall außer hier abmelden“ | reicht |
| Passkeys, gemerkte Geräte (Mein Konto) | nein | nein | keine |
| An einer Adresse: Tags, Vormerkungen, Verlauf | teils (Verlauf) | nein | keine |
| Empfängerkreis beim Entwurf (Tags) | nein | **ja**, Haken | bleibt |
| Import-Bericht, gescheiterte Adressen im Versandbericht, Hinweise auf der Übersicht | möglich | nein | keine, nur lesen |
| Nicht angenommene Bestätigungs-Mails (über den Empfängern) | möglich | Knopf „alle erneut senden“ | reicht |

„Vorlagen“ und eine Liste von Domains gibt es nicht (je Kunde eine Adresse in E-Mails). Gruppen für Adressen und
mehrere Newsletter haben noch keine eigene Seite (Karten BD23868F, 326E3BDA).

## 3. So bedient man sie

Genau wie heute bei den Empfängern, mit **einem gemeinsamen Baustein** statt einer zweiten Lösung (bewusst auch kein
zusätzlicher „Auswählen“-Modus, damit sich beide Listen gleich verhalten):

- Haken links an jeder Zeile, darüber „Alle auswählen“.
- Ab einem Haken erscheint die Leiste: „3 ausgewählt“, „Auswahl aufheben“, die Aktionen.
- **Am Handy** dasselbe: Haken links an der Karte, große Tippfläche, Leiste oben.
- Ohne das Recht dazu gibt es weder Haken noch Knöpfe.
- **„Alle auf allen Seiten“:** nur bei den Empfängern, dort schon da („Alle 214 Treffer dieses Filters auswählen“).
  „Anderem Kunden zuweisen“ geht dort weiterhin nur mit einzeln angehakten Adressen. Entwürfe haben keine Seiten,
  „Alle auswählen“ nimmt alle angezeigten.
- **Nebenbei gefunden:** Beim Scrollen rutscht die Leiste heute hinter die Kopfzeile. Das wird mit behoben.

## 4. Sammelaktionen

| Liste | Aktion | Sicherheitsabfrage | Einzelaktion dazu | Assistent (MCP) |
|---|---|---|---|---|
| Entwürfe | Löschen | „3 Entwürfe löschen?“ mit den Betreffzeilen | **neu**, auch im geöffneten Entwurf | **neu**: `draft_delete` (mehrere Nummern, erst mit Bestätigung) |
| Entwürfe | Anderem Kunden zuweisen (nur Superadmins) | vorhandener Dialog mit Vorschau | vorhanden | `customer_assign` (vorhanden) |
| Empfänger | Tag setzen | vorhanden, nennt Anzahl und Mails | vorhanden | `tag_setzen` |
| Empfänger | Anderem Kunden zuweisen | vorhandener Dialog mit Vorschau | vorhanden | `customer_assign` |
| Empfänger | Tag entfernen (zugesagt) | nennt die Anzahl | vorhanden | `tag_setzen` |
| Empfänger | In Gruppe, aus Gruppe (zugesagt) | nennt die Anzahl | neu mit BD23868F | `group_members` |

- **Nie als Sammelaktion:** Test-Mail und Freigeben. Dabei gehen Mails raus, das bleibt je Newsletter einzeln.
- **Löschen ist endgültig**, ohne Papierkorb. Verschickte Newsletter sind nie betroffen. Wurde ein Entwurf inzwischen
  freigegeben, bleibt er stehen und die Meldung nennt ihn.
- **Danach** steht oben „3 Entwürfe gelöscht“. Klappt es nicht (z. B. keine Verbindung), bleiben Entwürfe und Haken
  stehen und die Meldung sagt das.
- **Ein Weg:** Einzeln und mehrfach, Oberfläche und Assistent laufen über dieselbe Stelle im Programm.
- **Rechte:** Löschen darf, wer den Entwurf bearbeiten darf. Keine neuen Rechte.

## 5. Umfang, wenn Lino Ja sagt

Ein Bau-Auftrag: gemeinsamer Baustein aus der Empfängerliste (samt Fehler mit der Kopfzeile), Entwurf löschen
(Oberfläche und Assistent), Auswahl bei den Entwürfen. Jeweils Test zuerst rot und E2E gegen MariaDB und Mailpit.

## 6. Fragen an Lino

1. **Entwürfe mit Mehrfachauswahl, Löschen endgültig nach Rückfrage?** Empfehlung: ja.
2. **Versände und Protokoll ohne Mehrfachauswahl, obwohl dort mehr als 5 stehen?** Empfehlung: ja, ohne. Beides ist
   Nachweis zum Nachlesen; Anhalten und Fortsetzen bleiben je Versand einzeln. Die übrigen reinen Lese-Listen
   (Berichte, Hinweise) bleiben ebenfalls ohne.
3. **Tags und Benutzer ohne Mehrfachauswahl?** Empfehlung: ja, ohne. Es sind meist höchstens fünf.
