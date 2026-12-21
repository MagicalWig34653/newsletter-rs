# Konzept: Übersicht aus frei anordenbaren Kacheln (Widgets)

Karte 6333E12A (HITL 20.12., Punkt 10). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Zusammen gedacht
mit Konzept 9 (Diagramme, Karte 94A74FE8). Bilder sind Skizzen mit erfundenen Beispieldaten.

## Kurz

- Die Übersicht besteht aus **Kacheln** in einem Raster mit vier Spalten (Handy: zwei bzw. eine).
- Knopf **„Anpassen“**: Kacheln ziehen (mit Tastatur: „nach vorn/nach hinten“), Größe **S / M / L** (1, 2 oder 4 Spalten),
  entfernen mit ×, **„Kachel hinzufügen“** aus einem Katalog, „Auf Standard zurücksetzen“.
- **Warnungen bleiben immer oben**, zusammengefasst in **einer Zeile** („2 Hinweise: 1 DNS-Eintrag fehlt · 9 Adressen
  unzustellbar · Ansehen“), und lassen sich nicht ausblenden (sonst übersieht man z. B. einen fehlenden Mailserver).
  „Ansehen“ klappt die Liste auf.
- **Überblick ohne Scrollen:** Der Standard passt am Rechner (1280 × 800) ganz auf den Bildschirm (Bild 9.1). Weil die
  Warnungen nur eine Zeile brauchen, bleibt das auch so, wenn welche da sind. Wer mehr Kacheln hinzufügt, als passen,
  sieht beim Anpassen den Satz „Passt nicht mehr ohne Scrollen auf den Bildschirm“ und kann Kacheln verkleinern.
- Gespeichert **je Person und Kunde** auf dem Server, also auf allen Geräten gleich.

## Fragen an dich

1. **Je Person** speichern (jede Person ordnet für sich)? Empfehlung: ja. Ein Standard für alle gilt, bis jemand anpasst.
2. **Warnungen fest oben**, nicht entfernbar? Empfehlung: ja.
3. **Katalog zum Start** wie unten? Empfehlung: ja; weitere Kacheln kommen mit späteren Funktionen dazu.

## Katalog zum Start

| Kachel | Größe | Quelle |
|---|---|---|
| Zahlen: angemeldet, unbestätigt, abgemeldet, unzustellbar (je eine Kachel) | S | heute schon da |
| Letzter Versand mit Zustell- und Abmeldequote | M | heute schon da |
| Laufender Versand mit Fortschritt und „Anhalten“ | S | Stopp-Funktion (257A678E) |
| Entwürfe in Arbeit (Zahl, „bereit zur Freigabe“) | S | Konzept 5 |
| Angemeldete Empfänger, Anmeldungen/Abmeldungen, letzte Versände | M/L | Konzept 9 |
| Neueste Einträge im Protokoll | M | Konzept 11 |
| Stand der Domains (DNS vollständig?) | S | Konzept 12 |
| Heute versendet / Grenzen des Mailservers | S | heute schon da (Zeile unter den Zahlen) |

Jede Kachel erscheint nur, wenn die Person das Recht dazu hat; ohne Recht bleibt kein leerer Platz.

## So sieht es aus

![Bild 10.1](../../target/concept-images/10-1-anpassen-desktop-hell.png)

*Bild 10.1 · „Anpassen“: jede Kachel, auch jede Zahl, hat oben eine eigene Leiste mit Griff, Größe und ×, über dem Titel
statt darauf. Auf dem Handy ersetzen ↑ ↓ den Griff (Ziehen ist dort fummelig). Hier prüfen: Ist klar, wie man verschiebt,
die Größe ändert und zurücksetzt?*

| 10.1 Rechner dunkel | 10.1 Handy hell | 10.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/10-1-anpassen-desktop-dunkel.png) | ![](../../target/concept-images/10-1-anpassen-phone-hell.png) | ![](../../target/concept-images/10-1-anpassen-phone-dunkel.png) |

Die normale Ansicht ist Bild 9.1 (Konzept 9).

![Bild 10.2](../../target/concept-images/10-2-katalog-desktop-hell.png)

*Bild 10.2 · „Kachel hinzufügen“: der Katalog von oben, vorhandene Kacheln sind markiert. Hier prüfen: Sind die Namen ohne
Erklärung verständlich?*

| 10.2 Rechner dunkel | 10.2 Handy hell | 10.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/10-2-katalog-desktop-dunkel.png) | ![](../../target/concept-images/10-2-katalog-phone-hell.png) | ![](../../target/concept-images/10-2-katalog-phone-dunkel.png) |

## Verworfene Variante und Zustände

Verworfen: freies Raster mit beliebigen Pixelgrößen wie in Grafana. Für eine Übersicht mit gut zehn Kacheln zu fummelig,
auf dem Handy nicht bedienbar. S/M/L in einem festen Raster reicht.

| Zustand | Verhalten |
|---|---|
| Alle Kacheln entfernt | Satz „Ihre Übersicht ist leer“ mit „Kachel hinzufügen“ und „Auf Standard zurücksetzen“; Warnungen stehen trotzdem oben |
| Speichern der Anordnung scheitert | Hinweis „Anordnung nicht gespeichert“, „Erneut versuchen“; die Ansicht bleibt wie gezogen |
| Kachel ohne Recht (nach Rechteänderung) | fällt still weg, kommt mit dem Recht an derselben Stelle zurück |
| Handy | eine bzw. zwei Spalten, Reihenfolge wie am Rechner; „Anpassen“ mit Knöpfen ↑ ↓ statt Ziehen (Bild 10.1 Handy) |

## Technik

- Tabelle `overview_layouts` (Person, Kunde, JSON mit Kachel-Kennung, Größe, Reihenfolge), Migration nur hinzufügend.
  Unbekannte Kennungen werden übersprungen, neue Kacheln landen nicht ungefragt in einer angepassten Übersicht.
- Jede Kachel ist eine Svelte-Komponente mit Kennung und Recht; die Übersicht liest nur das Layout und die vorhandenen
  Endpunkte (`uebersicht`, `overview/series`). Keine zweite Zahlenquelle.
- MCP: `overview` (Konzept 9) liest Zahlen; `overview_layout` liest und setzt die eigene Anordnung (Kennung, Größe,
  Reihenfolge), damit der Assistent z. B. „zeig mir die Versände oben“ umsetzen kann.
- Tests: E2E anpassen → neu laden → gleiche Anordnung; ohne `versand.lesen` keine Versand-Kacheln; Zurücksetzen.

## Baureihenfolge

Mit Konzept 9 zusammen: erst die Kacheln mit festem Standard (die heutigen Inhalte plus Diagramme), dann „Anpassen“.
