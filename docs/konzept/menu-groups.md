# Konzept: Menüeinträge gruppieren (Karte 9F055689)

Stand 22.12.2026. **Gebaut ist A (feste Gruppen)**, von Lino am 22.12. angenommen. B wurde nicht gebaut; die
Varianten und Bilder unten sind der Stand des Vorschlags.

## Ausgangslage

Das Menü hat 16 Einträge unter zwei Überschriften („Newsletter“ mit 10, „Verwaltung“ mit 6). Schon auf einem
Laptop (1280 × 800) passt es nicht: 716 px Menü in 609 px Platz, die letzten drei Einträge (Server, Protokoll, Einstellungen) sieht man erst nach Scrollen.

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
- Klappt man die Gruppe der gerade offenen Seite zu, bleibt ihre Überschrift hervorgehoben (wie sonst der offene
  Eintrag), damit man weiß, wo man ist. Die Seite selbst bleibt offen.
- Ist die Seitenleiste auf den Symbolstreifen eingeklappt, zeigt sie immer alle 16 Symbole mit Trennstrichen, auch
  wenn Gruppen zugeklappt sind. Klappt man die Leiste wieder auf, sind die Gruppen so zu wie vorher.
- Mit „Adressen“ und „Verwaltung“ zugeklappt passt das Menü am Laptop ohne Scrollen (609 px in 609 px).

**Nachteile von B:**

- Ein zugeklappter Eintrag kostet einen Klick mehr.
- Beim ersten Besuch ist alles offen und das Menü mit 760 px sogar etwas höher als bei A (754 px): Am Laptop muss
  man scrollen oder selbst zuklappen. Wer nie zuklappt, hat nur einen Knopf mehr pro Überschrift.
- Die Wahl gilt je Browser, nicht je Person: Auf einem zweiten Gerät ist wieder alles offen.

**Empfehlung: B.** Wer nur Mails schreibt, klappt den Rest zu; wer alles sehen will, merkt keinen Unterschied zu A.

## Bilder

Echte Oberfläche mit erfundenen Daten; das neue Menü ist darin ein Prototyp im Browser, kein Produktcode.

### Rechner

![Rechner hell: Heute und A](../bilder/menu-groups-concept/desktop-hell-1.webp)

![Rechner hell: B offen und B zugeklappt](../bilder/menu-groups-concept/desktop-hell-2.webp)

![Rechner dunkel: Heute und A](../bilder/menu-groups-concept/desktop-dunkel-1.webp)

![Rechner dunkel: B offen und B zugeklappt](../bilder/menu-groups-concept/desktop-dunkel-2.webp)

### Handy

![Handy hell: Heute und A](../bilder/menu-groups-concept/phone-hell-1.webp)

![Handy hell: B offen und B zugeklappt](../bilder/menu-groups-concept/phone-hell-2.webp)

![Handy dunkel: Heute und A](../bilder/menu-groups-concept/phone-dunkel-1.webp)

![Handy dunkel: B offen und B zugeklappt](../bilder/menu-groups-concept/phone-dunkel-2.webp)

### Ganzes Fenster mit B

![Fenster hell](../bilder/menu-groups-concept/window-hell.webp)

![Fenster dunkel](../bilder/menu-groups-concept/window-dunkel.webp)

### Symbolstreifen

![Streifen hell](../bilder/menu-groups-concept/strip-hell.webp)
![Streifen dunkel](../bilder/menu-groups-concept/strip-dunkel.webp)

### Gruppe der offenen Seite zugeklappt

![Rechner und Handy, hell und dunkel](../bilder/menu-groups-concept/current-group.webp)

Neu erzeugen: `npm run build` in `frontend/`, dann `docs/konzept/menu-groups-mockups.sh`. Das Skript klickt B vorher
durch (zuklappen, neu laden, Tastatur, Gruppe der offenen Seite, Symbolstreifen, Seite in zugeklappter Gruppe öffnen) und bricht bei Abweichungen ab.

## Umsetzung

`navigation.ts` (Gruppen und Reihenfolge) und `Shell.svelte` (Überschriften), Browser-Test in `e2e/layout.mjs` und
`e2e/access.mjs`. Keine Server- oder Datenbankänderung. Die Skripte, die Konzeptbilder mit eigenem Menü zeichnen
(`mockup-lib.mjs`), werden nicht nachgezogen: Sie zeigen den Stand ihres Konzepts.
