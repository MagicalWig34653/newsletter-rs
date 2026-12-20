# Konzept: Erweiterte Filter in allen Listen

Karte F89CDC0F (HITL 20.12., Punkt 8). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind
Skizzen mit erfundenen Beispieldaten.

## Kurz

- **Eine Filterleiste für alle Listen:** Suche plus Filter als Chips („Status: angemeldet ×“), „+ Filter“ fügt einen hinzu,
  „Filter zurücksetzen“ leert alles. Die Filter stehen in der Adresse der Seite (Lesezeichen, Link weitergeben).
- **Tags wie beim Versand:** mehrere Tags mit **oder** / **und**, neu dazu **ohne** („keiner dieser Tags“). Dieselben Wörter
  wie im Entwurf (Karte 03B32A13), keine gemischten Ausdrücke.
- **Eine Filterregel im Server** für Liste, Herunterladen, „alle Treffer auswählen“ (Tag setzen, Zuweisen), die
  Empfänger-Vorschau des Entwurfs (Konzept 7) und den Assistenten. Nichts doppelt.

## Fragen an dich

1. **Filterleiste mit Chips einheitlich in allen Listen** (Bild 8.1)? Empfehlung: ja.
2. **„ohne“ dazunehmen** (Adressen, die keinen der Tags haben), auch beim Versand? Empfehlung: ja; beim Versand heißt das
   „an alle mit Tag A, aber nicht an die mit Tag B“ und kann nur weniger Empfänger ergeben, nie mehr.
3. **Gespeicherte Filter** („Ansicht speichern“)? Empfehlung: erst später; der Link mit Filtern reicht zum Start.

## Was es heute gibt (geprüft im Code)

| Liste | Heute | Neu |
|---|---|---|
| Empfänger | Suche, **ein** Status, **ein** Tag | mehrere Status, Tags oder/und/ohne, Kontakt-Gruppe (BD23868F), Herkunft (Formular, Import, Verwaltung), eingetragen von–bis, zustellbar ja/nein |
| Entwurf (Empfängerkreis) | mehrere Tags oder/und (03B32A13) | „ohne“ (Frage 2), sonst gleich |
| Entwürfe | keine | Suche im Betreff, Empfänger-Tag, geändert von (Konzept 5) |
| Versände | keine | Zustand (läuft, angehalten, fertig), Zeitraum, Suche, Tag |
| Tags, Formulare | keine | Suche, bei Formularen „mit/ohne Bestätigungs-Mail“ |
| Personen & Rechte | keine | Rolle, Zustand (aktiv, gesperrt, entfernt), Suche |
| Protokoll | keine | Person, Bereich, Zeitraum (Konzept 11) |

Teile davon sind schon in Arbeit (BD23868F Gruppen, 03B32A13 Versand an Tags, f-188a8095). Dieses Konzept setzt dort an und
ersetzt die einzelnen Auswahlfelder der Empfängerliste durch die gemeinsame Leiste.

## So sieht es aus

![Bild 8.1](../../target/concept-images/8-1-filter-desktop-hell.png)

*Bild 8.1 · Empfänger mit drei Filtern. Hier prüfen: Liest sich die Chip-Zeile wie ein Satz, und ist „zurücksetzen“ zu
finden?*

![Bild 8.2](../../target/concept-images/8-2-tags-desktop-hell.png)

*Bild 8.2 · Filter „Tags“ geöffnet: Häkchen mit Anzahl, darunter oder / und / ohne. Hier prüfen: Wortwahl „Wer passt?“
wie im Entwurf.*

Auf dem Handy brechen die Chips um; „+ Filter“ öffnet dasselbe Fenster über die volle Breite (Bild 8.2 „Handy“ im Anhang).

## Verworfene Variante und Zustände

![Bild 8.0](../../target/concept-images/8-0-seitenleiste-desktop-hell.png)

*Bild 8.0 · Verworfen: feste Filterspalte links. Nimmt auf dem Rechner der Liste Platz weg und passt auf dem Handy nicht;
die aktiven Filter sieht man nicht auf einen Blick.*

| Zustand | Verhalten |
|---|---|
| Kein Treffer | sagt, welcher Filter es verhindert, und bietet den nächsten Schritt (Bild 8.3) |
| Laden | Liste als Platzhalter, die Chips bleiben stehen (kein Springen) |
| Fehler | „Die Empfänger konnten nicht geladen werden“ mit „Erneut versuchen“; Filter bleiben erhalten |
| Gelöschter Tag in einem alten Link | Chip „Gelöschter Tag“, Liste lädt ohne ihn (heute: Filter springt still auf „alle“) |
| Ohne Recht | Filter nach Gruppen und Herkunft nur mit `kontakte.lesen` für alle Newsletter, sonst nicht angeboten |

![Bild 8.3](../../target/concept-images/8-3-keine-treffer-desktop-hell.png)

*Bild 8.3 · Kein Treffer mit Erklärung und Ausweg.*

## Server und Assistent

- Ein `ContactFilter` (Rust) mit `statuses`, `tags`, `tag_match` (`any`, `all`, `none`), `groups`, `sources`,
  `signed_up_from/to`, `deliverable`, `search`; heute `filter_sql` in `verwaltung.rs`, das erweitert wird. Alle
  Empfänger-Wege nutzen nur diese Funktion; die Liste im Entwurf rechnet mit derselben Regel wie die Freigabe.
- Neues MCP-Werkzeug `contacts` (zählen und seitenweise lesen mit denselben Filtern, Recht `kontakte.lesen`); bisher kann
  der Assistent die Empfängerliste nicht lesen. Die Filter der anderen Listen kommen in die jeweiligen Werkzeuge
  (`newsletter_liste`, `people`, `audit_log`).
- Tests: Rust-Test der Filterregel mit Gegenprobe je Feld; E2E: Filter setzen, Liste und Herunterladen liefern dieselben
  Adressen; Link mit Filtern lädt dieselbe Ansicht.

## Baureihenfolge

1. Empfänger: gemeinsame Leiste, Tags oder/und/ohne, Gruppen, Herkunft, Zeitraum; MCP `contacts`.
2. Versände und Entwürfe (mit Konzept 5).
3. Personen, Tags, Formulare; Protokoll kommt mit Konzept 11.
