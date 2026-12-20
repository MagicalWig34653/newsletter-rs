# Konzept: Entwürfe als Liste oder Kacheln mit Mini-Vorschau

Karte 65CE00C4 (HITL 20.12., Punkt 5). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind
Skizzen mit erfundenen Beispieldaten.

## Kurz

- Umschalter **Liste | Kacheln** oben rechts auf „Entwürfe“; die Wahl merkt sich der Browser.
- **Kachel:** verkleinerte echte Mail (oberer Teil), Betreff, Empfänger mit Zahl, Stand („Test-Mail verschickt“ / „noch
  nicht getestet“), „Geändert: Person, Zeit“ (aus dem Protokoll, Konzept 11).
- **Liste:** dieselben Angaben in Spalten mit kleinem Vorschaubild.
- Filter und Suche aus Konzept 8 gelten für beide Ansichten.

## Fragen an dich

1. **Wahl im Browser merken** oder je Person auf dem Server (gilt dann auf allen Geräten)? Empfehlung: Browser; es ist
   eine reine Ansichtssache.
2. **Kacheln auch für „Versände“?** Empfehlung: erst Entwürfe, Versände bei Bedarf mit demselben Baustein.

## Was es heute gibt

Eine schlichte Liste: Betreff, „Angelegt am“, Etikett „Entwurf“. Keine Vorschau, keine Empfänger, kein Stand, nicht
änderbar sortiert.

## So sieht es aus

![Bild 5.1](../../target/concept-images/5-1-kacheln-desktop-hell.png)

*Bild 5.1 · Kacheln mit Mini-Vorschau; jede Kachel zeigt ihre eigene Mail (Bild, Text, Knopf), ein langer Betreff
bricht nach zwei Zeilen mit „…“ ab. Hier prüfen: Erkennt man die Mails an der Vorschau wieder, und reichen die vier
Angaben?*

| 5.1 Rechner dunkel | 5.1 Handy hell | 5.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/5-1-kacheln-desktop-dunkel.png) | ![](../../target/concept-images/5-1-kacheln-phone-hell.png) | ![](../../target/concept-images/5-1-kacheln-phone-dunkel.png) |

Über den Kacheln steht dieselbe Filterleiste wie in allen Listen (Konzept 8): Suche im Betreff, „Stand“ (getestet, noch
nicht getestet), „Geändert von“.

![Bild 5.2](../../target/concept-images/5-2-liste-desktop-hell.png)

*Bild 5.2 · Liste mit kleinem Vorschaubild. Hier prüfen: Reicht das kleine Bild, oder soll die Liste ohne Bild sein?*

| 5.2 Rechner dunkel | 5.2 Handy hell | 5.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/5-2-liste-desktop-dunkel.png) | ![](../../target/concept-images/5-2-liste-phone-hell.png) | ![](../../target/concept-images/5-2-liste-phone-dunkel.png) |

Auf dem Handy stehen die Kacheln untereinander (Bild 5.1 Handy, unten neben dem Rechner-Bild). Die Wahl Liste/Kacheln
merkt sich die Verwaltung je Person.

## Verworfene Variante

Verworfen: nur Kacheln, ohne Liste. Bei vielen Entwürfen findet man in einer Liste schneller den richtigen, und sie
lässt sich nach Spalten sortieren. Ebenfalls verworfen: echte Bilder der Mail beim Speichern erzeugen. Das bräuchte einen
Browser auf dem Server und Speicher je Fassung; die verkleinerte Vorschau unten kommt ohne beides aus.

## Zustände

| Zustand | Verhalten |
|---|---|
| Noch keine Entwürfe | Satz mit nächstem Schritt, Hinweis auf „Versände“ (Bild 5.3; wie heute) |
| Laden | Kacheln bzw. Zeilen als Platzhalter in Form des Inhalts |
| Vorschau lädt nicht | Kachel zeigt den Betreff groß statt der Mail, Rest bleibt nutzbar |
| Sehr langer Betreff | zwei Zeilen, dann „…“; voller Betreff beim Zeigen und für Bildschirmleser |
| Ohne Recht „Versand bearbeiten“ | kein „Neuer Entwurf“, Kacheln öffnen die Ansicht zum Lesen |

![Bild 5.3](../../target/concept-images/5-3-leer-desktop-hell.png)

*Bild 5.3 · Noch keine Entwürfe. Hier prüfen: Ist der nächste Schritt klar?*

| 5.3 Rechner dunkel | 5.3 Handy hell | 5.3 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/5-3-leer-desktop-dunkel.png) | ![](../../target/concept-images/5-3-leer-phone-hell.png) | ![](../../target/concept-images/5-3-leer-phone-dunkel.png) |

## Technik

- **Vorschau ohne Bilddienst:** Die Kachel lädt die vorhandene geschützte Vorschau (`/verwaltung/vorschau/…`, ohne Skripte)
  verkleinert in einem Rahmen, erst wenn die Kachel ins Bild kommt; höchstens 24 je Seite, dann „Mehr laden“.
  Kein zweites Bild je Entwurf, keine Kosten beim Speichern.
- Die Liste vom Server bekommt `tags`, `recipients`, `tested`, `changed_at`, `changed_by` (heute nur Nr., Betreff, Status,
  Datum). Sortierung: zuletzt geändert zuerst.
- MCP: `newsletter_liste` liefert dieselben Felder.
- E2E: Umschalten, Kachel öffnet den Entwurf, Vorschau zeigt den Betreff der Mail, Wahl bleibt nach Neuladen.
