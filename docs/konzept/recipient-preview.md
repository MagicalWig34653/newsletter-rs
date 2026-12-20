# Konzept: Entwurf – Vorschau, welche Adressen ihn bekommen

Karte BAC7B20B (HITL 20.12., Punkt 7). Stand 20.12.2026. **Nur Konzept, gebaut wird nach deinem Ja.** Bilder sind
Skizzen mit erfundenen Beispieldaten.

## Kurz

- Am Entwurf steht in der rechten Spalte **„Versand“** (dieselbe Spalte wie in Konzept 6, kein eigener Kasten) groß
  **„1.234 Personen“** mit „Liste ansehen“, darunter **„Nicht dabei: 47“**. Ein Klick klappt die Gründe auf
  (abgemeldet, unzustellbar, Tag nur von Hand gesetzt, unbestätigt).
- „Liste ansehen“ öffnet die **Empfängerliste mit dem Filter „bekommt Entwurf …“** (Konzept 8). Dort umschaltbar
  „bekommt ihn“ / „nicht dabei“. Keine zweite Liste, Suche und Herunterladen gibt es schon.
- Die Liste kommt aus **derselben Regel wie die Freigabe**: Was hier steht, bekommt die Mail.

## Fragen an dich

1. **Liste als Filter der Empfängerseite** statt eigenem Fenster im Entwurf (Bild 7.2)? Empfehlung: ja, eine Liste für
   alles. Ein „Zurück zum Entwurf“ steht oben.
2. **„Nicht dabei“ mit Gründen** zeigen? Empfehlung: ja; so sieht man vor dem Versand, warum jemand fehlt.

## Was es heute gibt

- Entwurf: Text „Geht an N Personen mit Tag …“ und Zahl im Knopf „An N Empfänger freigeben“; die Zahl der „nur von Hand
  gesetzten“ wird genannt (03B32A13).
- Server: `GET versaende/tags?ids=…&match=…` zählt, die Freigabe berechnet die Empfänger erneut. Keine Liste.
- Assistent: `check_draft` und `bericht` nennen keine Empfängerzahl vor der Freigabe.

## So sieht es aus

![Bild 7.1](../../target/concept-images/7-1-zahl-desktop-hell.png)

*Bild 7.1 · Dieselbe Entwurfsseite wie in Konzept 6; in der Spalte „Versand“ sind die Empfänger aufgeklappt. Hier
prüfen: Sind Zahl, „Liste ansehen“ und die Gründe für „nicht dabei“ verständlich?*

| 7.1 Rechner dunkel | 7.1 Handy hell | 7.1 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/7-1-zahl-desktop-dunkel.png) | ![](../../target/concept-images/7-1-zahl-phone-hell.png) | ![](../../target/concept-images/7-1-zahl-phone-dunkel.png) |

Zugeklappt (Bild 6.1) zeigt die Spalte nur Zahl, Regel und „Nicht dabei: 47 warum?“. „Ändern“ öffnet in derselben Spalte
die Tag-Regel (Konzept 8, Bild 8.5). Auf dem Handy steht „Versand“ über den Bausteinen.

![Bild 7.2](../../target/concept-images/7-2-liste-desktop-hell.png)

*Bild 7.2 · Empfängerliste mit dem Filter „bekommt Entwurf“ und Umschalter „bekommt ihn / nicht dabei“. Hier prüfen:
Findet man über „Zurück zum Entwurf“ wieder an die Stelle, von der man kam?*

| 7.2 Rechner dunkel | 7.2 Handy hell | 7.2 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/7-2-liste-desktop-dunkel.png) | ![](../../target/concept-images/7-2-liste-phone-hell.png) | ![](../../target/concept-images/7-2-liste-phone-dunkel.png) |

## Verworfene Variante und Zustände

![Bild 7.3](../../target/concept-images/7-3-fenster-desktop-hell.png)

*Bild 7.3 · Verworfen: eigenes Fenster mit Liste im Entwurf. Das wäre eine zweite Empfängerliste ohne Suche, Filter und
Herunterladen, die man später doppelt pflegt. Hier prüfen: Einverstanden, dass es dieses Fenster nicht gibt?*

| 7.3 Rechner dunkel | 7.3 Handy hell | 7.3 Handy dunkel |
|---|---|---|
| ![](../../target/concept-images/7-3-fenster-desktop-dunkel.png) | ![](../../target/concept-images/7-3-fenster-phone-hell.png) | ![](../../target/concept-images/7-3-fenster-phone-dunkel.png) |

| Zustand | Verhalten |
|---|---|
| Niemand passt | „0 Personen“, Freigabe gesperrt mit Grund (wie heute), Link „Warum?“ zu „nicht dabei“ |
| Empfängerkreis ungespeichert geändert | Zahl gilt für die Auswahl, „Liste ansehen“ speichert vorher automatisch (Konzept 6) |
| Zählen klappt nicht | „Die Empfänger konnten nicht gezählt werden“ mit „Erneut zählen“ (vorhanden) |
| Ohne `kontakte.lesen` | nur Zahl und Gründe, kein Link zur Liste, Satz wer die Liste sehen darf |

## Server und Assistent

- **Eine Funktion** `campaign_audience(campaign, draft_state)` liefert Empfänger und Ausgeschlossene mit Grund; die Freigabe
  nutzt dieselbe Funktion (heute getrennte Zählung und Auswahl). Ungespeicherte Änderungen am Empfängerkreis zählen sofort
  (wie heute die Zahl).
- Filter `campaign=<Nr>` und `campaign_part=included|excluded` in der Empfängerliste und im CSV; Recht `kontakte.lesen`
  zusätzlich zu `versand.lesen`. Ohne `kontakte.lesen` bleibt nur die Zahl.
- MCP: `check_draft` nennt Zahl und Gründe; `contacts` (Konzept 8) mit `campaign` liefert die Liste.
- E2E gegen Mailpit: Liste vor der Freigabe = Empfänger der verschickten Mails; ein abgemeldeter Kontakt steht unter
  „nicht dabei“ mit Grund.

## Abhängigkeit

Braucht die gemeinsame Filterleiste aus Konzept 8 (Stufe 1). Ohne sie ginge nur ein eigenes Fenster, das wir später doppelt
hätten.
