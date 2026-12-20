# Konzept: Protokoll für alle Aktionen – wer hat was gemacht

Karte 283D47EF (HITL 20.12., Punkt 11). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind
Skizzen mit erfundenen Beispieldaten.

Dein Wortlaut: „was durch wen gemacht“.

## Kurz

- **Eigener Menüpunkt „Protokoll“** unter Verwaltung statt Reiter in „Personen & Rechte“, weil es jetzt alle Bereiche
  betrifft. Der Reiter entfällt (eine Stelle).
- **Filter nach Person, Bereich, einzelnem Objekt und Zeitraum**, Einträge nach Tagen gruppiert, „Mehr laden“ statt fester
  200 Zeilen.
- **Jede ändernde Aktion schreibt eine Zeile**, belegt durch einen Test über alle ändernden Wege (Verwaltung, Assistent,
  Befehlszeile).
- **Am Objekt** (Entwurf, Empfänger, Person, Tag, Formular, Mailserver) steht „Zuletzt geändert von … · Verlauf ansehen“;
  der Link öffnet das Protokoll mit Filter. Keine zweite Liste.

## Fragen an dich

1. **Eigener Menüpunkt „Protokoll“** (Bild 11.1)? Empfehlung: ja.
2. **Anmeldungen mitschreiben** (erfolgreich und gescheitert, mit Gerät, ohne IP im Klartext)? Empfehlung: ja, gescheiterte
   Anmeldungen sind ein wichtiger Hinweis auf Angriffe.
3. **Wie lange aufbewahren?** Empfehlung: 2 Jahre, danach löscht der nächtliche Lauf. (Heute: unbegrenzt.)
4. **Herunterladen als CSV**? Empfehlung: ja, mit demselben Recht wie das Ansehen.

## Was es heute gibt (geprüft im Code)

- Tabelle `audit_log` (Kunde, Zeit, Person, Weg `web`/`mcp`/`cli`, Aktion, Objektart, Objekt-Nr., Details ohne Adressen),
  rund 40 Stellen schreiben hinein: Benutzer, Gruppen, Passkeys, Empfänger, Tags, Formulare, Kontakt-Gruppen, Mailserver,
  Kunden, Konto, Entwürfe und Versände, Import, Zuweisen (f-231e3c13).
- Anzeige: Reiter „Protokoll“ in „Personen & Rechte“, nur die letzten 200, **kein Filter**. Für viele Aktionen (Tags,
  Formulare, Mailserver, Kunden, Kontakt-Gruppen, Konto) fehlt der deutsche Text; dort steht „Sonstige Änderung“.
- Kein MCP-Werkzeug zum Lesen.
- Lücken (ohne Zeile), z. B.: Anmeldung in der Verwaltung, Adresse in E-Mails des Kunden, Website-Schlüssel erzeugen oder
  entfernen. Die vollständige Liste liefert der neue Test (unten).

## So sieht es aus

![Bild 11.1](../../target/concept-images/11-1-protokoll-desktop-hell.png)

*Bild 11.1 · Protokoll mit drei Filtern. Hier prüfen: Ist zu erkennen, wer, wann, was und woran, auch beim Assistenten
(„über den Assistenten“)?*

| 11.1 Rechner dunkel | 11.1 Handy hell | 11.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/11-1-protokoll-desktop-dunkel.png) | ![](../../target/concept-images/11-1-protokoll-phone-hell.png) | ![](../../target/concept-images/11-1-protokoll-phone-dunkel.png) |

![Bild 11.2](../../target/concept-images/11-2-verlauf-desktop-hell.png)

*Bild 11.2 · Wohin „Verlauf ansehen“ führt: dasselbe Protokoll, gefiltert auf diesen Entwurf, mit „‹ Zurück zum
Entwurf“. Hier prüfen: Ist das die Seite, die du nach einem Klick am Entwurf erwartest?*

| 11.2 Rechner dunkel | 11.2 Handy hell | 11.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/11-2-verlauf-desktop-dunkel.png) | ![](../../target/concept-images/11-2-verlauf-phone-hell.png) | ![](../../target/concept-images/11-2-verlauf-phone-dunkel.png) |

Am Entwurf steht dazu im Kopf unter dem Titel „Zuletzt geändert von Mia Muster · Verlauf ansehen“. Dieselbe Zeile gibt es
an Empfängern, Personen, Tags, Formularen und Mailservern; alle führen in diese eine Liste.

- **Wer:** Name der Person; beim Assistenten „Mia Muster über den Assistenten“ (der Assistent handelt immer für eine
  Person), sonst „Server (Befehlszeile)“ oder „System“ (z. B. nächtliche Sicherung).
- **Was:** ein deutscher Satz je Aktion, mit Zahl wo sinnvoll („Versand angehalten nach 412 von 2.310 Mails“).
- **Woran:** Name des Objekts als Link; bei Empfängern nur die Nummer und „Empfänger ansehen“ (keine Adressen im Protokoll).
- **Bereiche im Filter:** Empfänger, Tags und Gruppen, Formulare, Entwürfe und Versände, Mailserver, Domains & Website,
  Personen & Rollen, Einstellungen, Anmeldungen, Kunden (nur wer alle Kunden verwaltet; dort zusätzlich Filter „Kunde“).

## Verworfene Variante und Zustände

Verworfen: den Reiter „Protokoll“ in „Personen & Rechte“ behalten und nur Filter ergänzen. Das Protokoll betrifft dann
Entwürfe, Mailserver und Formulare; unter „Personen“ sucht es niemand.

| Zustand | Verhalten |
|---|---|
| Keine Einträge für den Filter | Satz mit Person und Zeitraum, Knopf für einen längeren Zeitraum (Bild 11.3) |
| Laden | Zeilen als Platzhalter, Filter stehen sofort |
| Fehler | Meldung mit „Erneut versuchen“, Filter bleiben |
| Objekt inzwischen gelöscht | Name aus der Zeile („Entwurf „…“, gelöscht“), kein toter Link |
| Ohne Recht | Menüpunkt fehlt; „Verlauf ansehen“ am Objekt erscheint nur mit Recht |

![Bild 11.3](../../target/concept-images/11-3-leer-desktop-hell.png)

*Bild 11.3 · Keine Einträge für diesen Filter. Hier prüfen: Ist der Knopf für einen längeren Zeitraum der richtige Ausweg?*

| 11.3 Rechner dunkel | 11.3 Handy hell | 11.3 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/11-3-leer-desktop-dunkel.png) | ![](../../target/concept-images/11-3-leer-phone-hell.png) | ![](../../target/concept-images/11-3-leer-phone-dunkel.png) |

## Server und Assistent

- Bestehende Tabelle bleibt; dazu ein Index auf (Kunde, Zeit) und (Kunde, Person). Keine zweite Tabelle.
- **Ein Katalog der Aktionen** (Rust `audit::Action`) mit Bereich und deutschem Satz; die Oberfläche zeigt nur, was der
  Server schickt. So gibt es kein „Sonstige Änderung“ mehr.
- **Regeltest:** Jede ändernde Route der Verwaltung und jedes ändernde MCP-Werkzeug muss in einem Test genau eine
  Protokollzeile erzeugen; ein neuer Weg ohne Zeile lässt den Test scheitern.
- MCP `audit_log` (lesen mit denselben Filtern). Recht: wie heute `benutzer.verwalten`.
- E2E: Aktion in der Verwaltung und im Assistenten ausführen → Zeile mit Person, Weg und Objekt erscheint; Filter nach Person
  und Zeitraum liefert genau diese Zeilen.

## Baureihenfolge

1. Menüpunkt, Filter, „Mehr laden“, Katalog mit allen vorhandenen Aktionen; MCP `audit_log`.
2. Lücken schließen mit dem Regeltest; Anmeldungen (Frage 2).
3. „Verlauf ansehen“ an den Objektseiten; Aufbewahrung (Frage 3) und CSV (Frage 4).
