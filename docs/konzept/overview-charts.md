# Konzept: Diagramme in der Übersicht

Karte 94A74FE8 (HITL 20.12., Punkt 9). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Zusammen gedacht
mit Konzept 10 (Kacheln/Widgets, Karte 6333E12A): Jedes Diagramm ist dort eine Kachel. Bilder sind Skizzen mit
erfundenen Beispieldaten.

## Kurz

- **Drei Diagramme zum Start**, alle aus Daten, die das System schon hat:
  1. **Angemeldete Empfänger** über die Zeit (Linie).
  2. **Neue Anmeldungen und Abmeldungen je Monat** (Säulen, zwei Farben).
  3. **Letzte Versände: zugestellt und gescheitert** (Balken je Versand).
- **Zeitraum** oben: 30 Tage | 12 Monate (in der Großansicht auch „Alles“).
- Klick auf ein Diagramm öffnet die **Großansicht** mit genauen Zahlen beim Zeigen und einer Tabelle zum Abschreiben.
- Keine Öffnungs- oder Klickraten: Das System zählt bewusst nicht, wer eine Mail öffnet.

## Fragen an dich

1. **Diese drei Diagramme** zum Start? Empfehlung: ja. Weitere (z. B. Herkunft der Anmeldungen nach Formular) als Kachel
   später.
2. **Öffnungen und Klicks** bleiben ungezählt? Empfehlung: ja (Datenschutz, keine Zählpixel). Wenn du sie willst, wird das
   ein eigenes Konzept mit Einwilligungsfrage.

## Was es heute gibt

Übersicht mit vier Zahlen (angemeldet, unbestätigt, abgemeldet, unzustellbar), letztem Versand mit Zustellquote und
Abmeldequote, „heute versendet“, Warnungen und „Noch offen“. Kein Verlauf über die Zeit.

Daten dafür sind da: Eintragungs-, Bestätigungs- und Abmeldezeit je Adresse, Sendungen je Versand mit Zustand,
Rückläufer.

## So sieht es aus

![Bild 9.1](../../target/concept-images/9-1-uebersicht-desktop-hell.png)

*Bild 9.1 · Übersicht mit den drei Diagrammen als Kacheln (Rechner 1280 × 800). Hier prüfen: Sind die Diagramme ohne
Erklärung lesbar?*

![Bild 9.2](../../target/concept-images/9-2-detail-desktop-hell.png)

*Bild 9.2 · Großansicht „Angemeldete Empfänger“ mit genauer Zahl beim Zeigen auf einen Monat.*

Dunkel und auf dem Handy siehe Anhang (Bilder 9.1 „dunkel“ und „Handy“): die Farben sind für dunkel eigens gewählt und auf
Farbsehschwäche geprüft, jede Reihe hat zusätzlich eine Beschriftung.

## Zustände

| Zustand | Verhalten |
|---|---|
| Neuer Kunde ohne Daten | Kachel bleibt, statt leerer Achsen ein Satz mit nächstem Schritt (Bild 9.3) |
| Wenige Daten (z. B. 2 Monate) | Diagramm zeigt nur die vorhandenen Monate, keine erfundenen Nullen davor |
| Laden | Platzhalter in Form der Kacheln und Diagramme (Bild 9.4) |
| Fehler | in der betroffenen Kachel: „Die Zahlen konnten nicht geladen werden“ mit „Erneut versuchen“; andere Kacheln bleiben |
| Ohne Recht | Versand-Diagramm nur mit `versand.lesen`, sonst gar nicht (kein leerer Platz) |

![Bild 9.3](../../target/concept-images/9-3-neu-desktop-hell.png)

*Bild 9.3 · Neuer Kunde ohne Daten.*

![Bild 9.4](../../target/concept-images/9-4-laden-desktop-dunkel.png)

*Bild 9.4 · Laden mit Platzhaltern, dunkel.*

## Technik

- **Ein Endpunkt** `GET /verwaltung/api/overview/series?range=30d|12m|all` liefert die Reihen; gerechnet in SQL je Tag bzw.
  Monat aus `contacts` und Sendungen, kein neuer Zähler, keine neue Tabelle. Angemeldet am Stichtag = eingetragen und
  bestätigt bis dahin, nicht abgemeldet bis dahin.
- Diagramme als schlichtes SVG in eigenen Svelte-Bausteinen, ohne neue Bibliothek (heute ist keine Diagramm-Bibliothek
  eingebunden). Jede Grafik hat einen Text für Bildschirmleser und die Tabelle.
- MCP: `overview` liefert Zahlen und Reihen (heute kann der Assistent die Übersicht nicht lesen).
- Rechte: wie die Übersicht (`kontakte.lesen`); die Versand-Kachel braucht `versand.lesen`.
- Tests: Rust-Test der Reihen mit festen Daten (Stichtage, Abmeldung, Umzug zu anderem Kunden); E2E im Browser: Diagramm,
  Großansicht und Tabelle zeigen dieselben Zahlen wie die API.
