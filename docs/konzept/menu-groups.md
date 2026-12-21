# Konzept: Menüeinträge gruppieren (Karte 9F055689)

Stand 21.12.2026. **Vorschlag, noch nichts gebaut.** Offen ist eine Frage an Lino: feste (A) oder einklappbare
Gruppen (B)?

## Ausgangslage

Das Menü hat 16 Einträge unter zwei Überschriften („Newsletter“ mit 10, „Verwaltung“ mit 6). Schon auf einem
Laptop (1280 × 800) passt es nicht: 716 px Menü in 609 px Platz, die letzten vier Einträge sieht man erst nach Scrollen.

## Gruppen (in beiden Varianten gleich)

| Gruppe | Einträge |
|---|---|
| (ohne Überschrift) | Übersicht |
| Adressen | Empfänger, Tags, Formulare, Import |
| E-Mails | Entwürfe, Versände, Vorlagen, Medien, Mails an Leser |
| Verwaltung | Personen & Rechte, Mailserver, Newsletter, Server, Protokoll, Einstellungen |

- Jede Gruppe hat mindestens drei Einträge, die zusammengehören. „Übersicht“ steht allein oben.
- Die Überschrift „Newsletter“ entfällt: Sie wiederholt nur den Namen oben links.
- Seiten, Adressen und Rechte bleiben unverändert. Jeder Eintrag steht weiterhin genau einmal im Menü.
- Wer wegen seiner Rechte in einer Gruppe nichts sieht, sieht auch die Überschrift nicht (wie heute). Bleiben nur
  ein oder zwei Einträge, steht die Überschrift trotzdem darüber.

## Varianten

**A: feste Gruppen.** Nur neue Überschriften, nichts zum Klicken. Alles ist immer da; am Laptop muss man weiter
scrollen (754 px in 609 px).

**B: einklappbare Gruppen.** Die Überschrift ist ein Knopf mit Pfeil.

- Beim ersten Besuch ist alles offen, nichts ist versteckt.
- Die Wahl merkt sich der Browser (wie bei der eingeklappten Seitenleiste).
- Wird eine Seite aus einer zugeklappten Gruppe geöffnet (Link, Lesezeichen), geht die Gruppe auf.
- Bedienbar mit Maus, Finger und Tastatur; am Handy sind die Überschriften so hoch wie die Einträge (40 px).
- Ist die Seitenleiste auf den Symbolstreifen eingeklappt, zeigt sie immer alle Symbole mit Trennstrichen.
- Mit „Adressen“ und „Verwaltung“ zugeklappt passt das Menü am Laptop ohne Scrollen (609 px in 609 px).

**Empfehlung: B.** Wer nur Mails schreibt, klappt den Rest zu; wer alles sehen will, merkt keinen Unterschied zu A.

## Bilder

Echte Oberfläche mit erfundenen Daten; das neue Menü ist darin ein Prototyp im Browser, kein Produktcode.

| | hell | dunkel |
|---|---|---|
| Rechner: Heute, A, B | ![](../bilder/menu-groups-concept/desktop-hell.webp) | ![](../bilder/menu-groups-concept/desktop-dunkel.webp) |
| Handy: Heute, A, B | ![](../bilder/menu-groups-concept/phone-hell.webp) | ![](../bilder/menu-groups-concept/phone-dunkel.webp) |
| Ganzes Fenster mit B | ![](../bilder/menu-groups-concept/window-hell.webp) | ![](../bilder/menu-groups-concept/window-dunkel.webp) |

Neu erzeugen: `npm run build` in `frontend/`, dann `docs/konzept/menu-groups-mockups.sh`. Das Skript klickt B vorher
durch (zuklappen, neu laden, Tastatur, Seite in zugeklappter Gruppe öffnen) und bricht bei Abweichungen ab.

## Bau nach der Antwort

`navigation.ts` (vier Gruppen, Reihenfolge) und `Shell.svelte` (Überschriften, bei B Knopf und Merken im Browser),
dazu ein Browser-Test. Keine Server- oder Datenbankänderung. Die Skripte, die Konzeptbilder mit eigenem Menü
zeichnen (`mockup-lib.mjs`), werden nicht nachgezogen: Sie zeigen den Stand ihres Konzepts.
