# Konzept: Erweiterte Filter in allen Listen

Karte F89CDC0F (HITL 20.12., Punkt 8). Stand 20.12.2026, **überarbeitet nach deiner Vorgabe von 10:32** („kein einfaches
Select für UND und ODER und dann mehr Selects für die Werte“). **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind
Skizzen mit erfundenen Beispieldaten.

## Kurz

- **Eine Filterleiste für alle Listen:** Suche, darunter jeder aktive Filter als Chip, der sich **wie ein Satz liest**
  („Tags: Patienteninfo und (Konzerte oder Vorstand), ohne Ehemalige ×“), dazu die Trefferzahl. Klick auf einen Chip
  öffnet genau diesen Filter (Bild 8.1).
- **Tags ohne UND/ODER-Auswahl:** Der Tag-Filter hat **drei Fächer** – „Muss alle haben“, „Muss mindestens einen haben“,
  „Darf keinen haben“. Man tippt Tags hinein (Vorschläge mit Anzahl). Darunter steht die Regel als Satz mit Klammern und
  die Zahl der Treffer, live (Bild 8.2). So entsteht „A und (B oder C), ohne D“, ohne dass man je ein UND oder ODER wählt.
- **Gespeicherte Ansichten:** „Ansicht: Alle Empfänger ▾“ über der Leiste; aktuelle Filter als Ansicht speichern, für
  sich oder für alle dieses Kunden (Bild 8.4). Der Link mit Filtern bleibt teilbar.
- **Dieselbe Tag-Regel beim Versand** (Entwurf, Spalte „Versand“ aus Konzept 6, „Ändern“ bei den Empfängern, Bild 8.5) – erweitert, was mit
  03B32A13 gebaut ist, und gilt für die Gruppen aus BD23868F.
- **Eine Filterregel im Server** für Liste, Herunterladen, „alle Treffer auswählen“, die Empfänger-Vorschau (Konzept 7),
  das Protokoll (Konzept 11) und den Assistenten.

## Fragen an dich

1. **Drei Fächer statt UND/ODER-Auswahl** für Tags (Bild 8.2)? Empfehlung: ja.
2. **Auch beim Versand** (Bild 8.5)? Das erweitert die Entscheidung zu 03B32A13 („keine gemischten Ausdrücke“): Mit den
   Fächern sind „A und (B oder C)“ und „ohne D“ möglich, bleiben aber lesbar, weil der Satz darunter steht. Empfehlung: ja.
   Für Abmeldungen gilt weiter: „Austragen“ entfernt die Tags aus den ersten beiden Fächern, für die sich die Person
   selbst eingetragen hat.
3. **Gespeicherte Ansichten** jetzt mit bauen (Bild 8.4), wählbar „nur für mich“ oder „für alle dieses Kunden“?
   Empfehlung: ja; vorher war „später“ empfohlen, deine Vorgabe nennt sie ausdrücklich.
4. **Filterleiste mit Chips einheitlich in allen Listen** (Empfänger, Entwürfe, Versände, Personen, Tags, Formulare,
   Protokoll)? Empfehlung: ja.

## Vorbilder (recherchiert)

| Vorbild | Was wir übernehmen | Was nicht |
|---|---|---|
| Linear (Filter-Chips) | Chip je Filter, Klick öffnet ihn; bei Labels „einer von / alle / keiner“ als Wortwahl statt Logik-Auswahl | Tastenkürzel-Bedienung als Hauptweg |
| Shopify-Verwaltung (Polaris „Filters“) | Leiste mit Suche und zusammenfassenden Chips, gespeicherte Ansichten über der Liste | Ansichten als Reiter (bei vielen Ansichten zu breit; wir nehmen eine Auswahl) |
| GitHub-Suche | Filter stehen in der Adresse, Links lassen sich teilen; Klammern im Klartext | Abfragesprache tippen (`label:A OR …`) – für Fachleute ok, nicht als einziger Weg |
| Gmail (Such-Chips) | Vorschläge beim Tippen mit Anzahl | – |
| Mailchimp-Segmente, Notion, Airtable | – | **Zeilen aus Auswahlfeldern** „Feld / Bedingung / Wert“ mit UND/ODER-Feld dazwischen: genau das, was du nicht willst (Bild 8.6) |

## Was es heute gibt (geprüft im Code)

| Liste | Heute | Neu |
|---|---|---|
| Empfänger | Suche, **ein** Status, **ein** Tag | mehrere Status, Tags in drei Fächern, Kontakt-Gruppe (BD23868F), Herkunft (Formular, Import, Verwaltung), eingetragen von–bis, zustellbar ja/nein, Ansichten |
| Entwurf (Empfängerkreis) | mehrere Tags, Schalter oder/und (03B32A13) | drei Fächer (Frage 2) |
| Entwürfe | keine | Suche im Betreff, Empfänger-Tag, geändert von (Konzept 5) |
| Versände | keine | Zustand (läuft, angehalten, fertig), Zeitraum, Suche, Tag |
| Tags, Formulare | keine | Suche, bei Formularen „mit/ohne Bestätigungs-Mail“ |
| Personen & Rechte | keine | Rolle, Zustand (aktiv, gesperrt, entfernt), Suche |
| Protokoll | keine | Person, Bereich, Zeitraum (Konzept 11) |

## So sieht es aus

![Bild 8.1](../../target/concept-images/8-1-filter-desktop-hell.png)

*Bild 8.1 · Empfänger mit zwei Filtern (angemeldet, Tag-Regel): 312 Treffer, jede Zeile erfüllt „Patienteninfo und
(Konzerte oder Vorstand)“. Hier prüfen: Liest sich der Tag-Chip wie ein Satz? Ist „Als Ansicht speichern“ zu finden?*

| 8.1 Rechner dunkel | 8.1 Handy hell | 8.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-1-filter-desktop-dunkel.png) | ![](../../target/concept-images/8-1-filter-phone-hell.png) | ![](../../target/concept-images/8-1-filter-phone-dunkel.png) |

Dieselben Zahlen gelten in allen Bildern: nur „angemeldet“ = 2.310, Tag „Patienteninfo“ allein = 1.234 (Konzepte 6 und
7), die Regel mit drei Fächern = 312.

![Bild 8.7](../../target/concept-images/8-7-filterart-desktop-hell.png)

*Bild 8.7 · Erster Schritt: „Filter“ öffnet die Liste der Filterarten, jede mit kurzer Erklärung; „Tags“ führt zu Bild 8.2.
Hier prüfen: Findet man so den Tag-Filter ohne Suchen?*

| 8.7 Rechner dunkel | 8.7 Handy hell | 8.7 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-7-filterart-desktop-dunkel.png) | ![](../../target/concept-images/8-7-filterart-phone-hell.png) | ![](../../target/concept-images/8-7-filterart-phone-dunkel.png) |

![Bild 8.2](../../target/concept-images/8-2-tags-desktop-hell.png)

*Bild 8.2 · Filter „Tags“ geöffnet, gerade wird „Ko…“ getippt. Die Liste dahinter zeigt noch 2.310 (nur „angemeldet“);
die Regel im Fenster ergäbe 312, übernommen wird sie mit „312 anzeigen“. Hier prüfen: Versteht man die drei Fächer ohne
Erklärung, und hilft der Satz mit Klammern darunter?*

| 8.2 Rechner dunkel | 8.2 Handy hell | 8.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-2-tags-desktop-dunkel.png) | ![](../../target/concept-images/8-2-tags-phone-hell.png) | ![](../../target/concept-images/8-2-tags-phone-dunkel.png) |

Auf dem Handy öffnet sich der Filter als Blatt von unten über die volle Breite (Bild 8.2 Handy, unten neben dem
Rechner-Bild).

![Bild 8.4](../../target/concept-images/8-4-ansichten-desktop-hell.png)

*Bild 8.4 · Ansichten: gespeicherte Filter wählen, die aktuellen speichern, und über „⋯“ an jeder Ansicht umbenennen,
sichtbar für mich/alle umstellen, mit den aktuellen Filtern überschreiben oder löschen. Hier prüfen: Reicht „nur für mich
/ für alle“, und findet man „⋯“?*

| 8.4 Rechner dunkel | 8.4 Handy hell | 8.4 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-4-ansichten-desktop-dunkel.png) | ![](../../target/concept-images/8-4-ansichten-phone-hell.png) | ![](../../target/concept-images/8-4-ansichten-phone-dunkel.png) |

Löschen fragt nach („Ansicht „…“ löschen? Die Filter selbst bleiben erhalten.“). Die Standard-Ansicht „Alle Empfänger“
lässt sich nicht löschen. Ändern und Löschen darf, wer die Ansicht angelegt hat, und wer `kunde.verwalten` hat.

![Bild 8.5](../../target/concept-images/8-5-entwurf-desktop-hell.png)

*Bild 8.5 · Dieselbe Entwurfsseite wie in Konzept 6 und 7: „Ändern“ bei den Empfängern klappt in der Spalte „Versand“
dieselben drei Fächer auf; Kopf und Fächer nennen dieselbe Zahl (312). Hier prüfen: Ist klar, dass die Zahl genau die
Empfänger dieses Newsletters ist?*

| 8.5 Rechner dunkel | 8.5 Handy hell | 8.5 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-5-entwurf-desktop-dunkel.png) | ![](../../target/concept-images/8-5-entwurf-phone-hell.png) | ![](../../target/concept-images/8-5-entwurf-phone-dunkel.png) |

## Verworfene Varianten

![Bild 8.6](../../target/concept-images/8-6-zeilen-desktop-hell.png)

*Bild 8.6 · Verworfen: Bedingungs-Zeilen mit Auswahlfeldern und UND/ODER dazwischen (wie Mailchimp-Segmente). Viele
Klicks, Klammern unsichtbar, schwer zu lesen. Hier prüfen: Einverstanden, dass es diese Form nicht gibt?*

| 8.6 Rechner dunkel | 8.6 Handy hell | 8.6 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-6-zeilen-desktop-dunkel.png) | ![](../../target/concept-images/8-6-zeilen-phone-hell.png) | ![](../../target/concept-images/8-6-zeilen-phone-dunkel.png) |

![Bild 8.0](../../target/concept-images/8-0-seitenleiste-desktop-hell.png)

*Bild 8.0 · Verworfen: feste Filterspalte links. Nimmt der Liste Platz weg, passt nicht aufs Handy, aktive Filter sieht man
nicht auf einen Blick. Hier prüfen: Einverstanden, dass es diese Spalte nicht gibt?*

| 8.0 Rechner dunkel | 8.0 Handy hell | 8.0 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-0-seitenleiste-desktop-dunkel.png) | ![](../../target/concept-images/8-0-seitenleiste-phone-hell.png) | ![](../../target/concept-images/8-0-seitenleiste-phone-dunkel.png) |

- **Nur eine Abfragezeile zum Tippen** („tag:A und (tag:B oder tag:C)“): für Fachleute schnell, für alle anderen eine
  Hürde. Kann später als zusätzliche Eingabe in die Suche kommen, die beim Tippen zu Chips wird.

## Zustände

| Zustand | Verhalten |
|---|---|
| Kein Treffer | sagt, welcher Filter es verhindert, und bietet den nächsten Schritt (Bild 8.3) |
| Tag in zwei Fächern | geht nicht: Ziehen in ein anderes Fach verschiebt ihn |
| Leeres Fach | wird im Satz weggelassen; alle Fächer leer = kein Tag-Filter |
| Laden | Liste als Platzhalter, Chips bleiben stehen (kein Springen); Zahl im Fenster zeigt „…“ |
| Fehler | „Die Empfänger konnten nicht geladen werden“ mit „Erneut versuchen“; Filter bleiben erhalten |
| Gelöschter Tag in Link oder Ansicht | Chip „Gelöschter Tag“ mit Hinweis, Liste lädt ohne ihn; beim Versand wird nicht gespeichert, bis er entfernt ist |
| Ansicht eines anderen geändert | nur wer sie angelegt hat (oder `kunde.verwalten`) speichert darüber; sonst „Als neue Ansicht speichern“ |
| Ohne Recht | Filter nach Gruppen und Herkunft nur mit `kontakte.lesen` für alle Newsletter, sonst nicht angeboten |

![Bild 8.3](../../target/concept-images/8-3-keine-treffer-desktop-hell.png)

*Bild 8.3 · Kein Treffer mit Erklärung und Ausweg. Hier prüfen: Hilft „Einer von beiden reicht“ als nächster Schritt?*

| 8.3 Rechner dunkel | 8.3 Handy hell | 8.3 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/8-3-keine-treffer-desktop-dunkel.png) | ![](../../target/concept-images/8-3-keine-treffer-phone-hell.png) | ![](../../target/concept-images/8-3-keine-treffer-phone-dunkel.png) |

## Server und Assistent

- Ein `ContactFilter` (Rust) mit `statuses`, `tags_all`, `tags_any`, `tags_none`, `groups`, `sources`,
  `signed_up_from/to`, `deliverable`, `search`; heute `filter_sql` in `verwaltung.rs`, das erweitert wird. Alle
  Empfänger-Wege nutzen nur diese Funktion; die Liste im Entwurf rechnet mit derselben Regel wie die Freigabe.
- Versand: `campaign_tags` bekommt eine Spalte `bucket` (`all`, `any`, `none`); der bisherige Schalter `tag_match`
  `any`/`all` wird beim Lesen in die Fächer übersetzt (nur hinzufügende Migration, alte Entwürfe bleiben gültig).
- Ansichten: Tabelle `saved_views` (`customer_id`, `list`, `name`, `filter` als JSON, `owner_id`, `shared`).
- Der Satz entsteht an einer Stelle (Server), damit Oberfläche, Protokoll und Assistent dasselbe sagen.
- MCP: `contacts` (zählen und seitenweise lesen mit denselben Filtern, Recht `kontakte.lesen`), `saved_views_list`,
  `saved_view_create`, `saved_view_update` (Name, Filter, sichtbar für alle) und `saved_view_delete` (mit denselben
  Rechten wie in der Oberfläche); die Versand-Werkzeuge nehmen `tags_all`/`tags_any`/`tags_none`. Antworten enthalten den Satz.
- Tests: Rust-Test der Filterregel mit Gegenprobe je Fach und Kombination; E2E: Fächer füllen, Liste, Herunterladen und
  Entwurfszahl liefern dieselben Adressen; Link und Ansicht laden dieselbe Liste.

## Baureihenfolge

1. Empfänger: Leiste, drei Fächer, Gruppen, Herkunft, Zeitraum; MCP `contacts`.
2. Entwurf: drei Fächer beim Versand (nach deinem Ja zu Frage 2).
3. Ansichten.
4. Versände und Entwürfe (mit Konzept 5), dann Personen, Tags, Formulare; Protokoll mit Konzept 11.
