# Zweitprüfung des Vorschlags nach den Apple Human Interface Guidelines (Karte BB05585F)

Stand 25.12.2026. Geprüft ist das **Entwurfsbild** (`write-send-mock.html`), nichts Gebautes. Prüfliste: die 58
Punkte H1–H58 der Abnahme-Prüfliste. Prüfer war jeweils eine Stelle, die das geprüfte Bild nicht gezeichnet hat.

Ablauf: erste Prüfung des Bilds mit den Zuständen, Nachbesserung, Nachprüfung, zweite Nachbesserung. **Die zweite
Nachbesserung hat nur der Zeichner nachgemessen** (Werte unten), nicht noch einmal ein Prüfer. Dasselbe gilt für die Korrekturen nach der
Abnahme (in der Tabelle eigens genannt).

## Zustände

| Seite | leer | lädt | Fehler | ohne Rechte | Bild |
|---|---|---|---|---|---|
| Übersicht | ja | ja | ja | ja | `states-overview.webp` |
| Entwurf (auch nach Test-Mail) | ja | ja | nicht gespeichert, falscher Code | ohne Senderecht, nur ansehen | `states-draft.webp`, `states-phone.webp` |
| Entwürfe, Neuer Entwurf, Versände | ja | ja | ja | ja | `states-other.webp`, `states-other-2.webp` |
| Versand läuft, geplanter Versand, Versandbericht | „nicht gefunden“ | ja | ja | ja | `states-other.webp`, `states-other-2.webp` |

Größen 390, 820 und 1280 px, je hell und dunkel: `node docs/konzept/write-send-mockups.mjs <Ordner>`.

## Ergebnis je Punkt

| Ergebnis | Punkte |
|---|---|
| erfüllt (schon bei der ersten Prüfung) | H1, H10, H12, H13, H14, H16, H17, H20, H24, H27, H43, H44, H46, H51 |
| Verstoß, behoben | H2, H3, H4, H5, H7, H8, H9, H11, H18, H21, H49, H55 |
| Verstoß, bleibt (klein) | H30, H32 |
| Verstoß, nach der Abnahme behoben (nur selbst geprüft) | H6, H19, H23, H34, H45, H50, H52, H53 |
| nicht prüfbar (Menüs, Dialoge, Blätter, Diagramme, Fortschritt, volle Listen nicht gezeichnet) | H33, H36, H37, H38, H39, H40, H41, H42, H47, H48 |
| N/A (Standbild, Web ohne Startbild/Konto/Gerät, kein solches Element) | H15, H22, H25, H26, H28, H29, H31, H35, H54, H56, H57, H58 |

## Befunde und was daraus wurde

| Punkt | Befund | Stand |
|---|---|---|
| H3, H4 | Die feste Leiste am Handy verdeckte bis 237 px | behoben: nur noch ein Knopf, Abstand gleich Leistenhöhe; nachgemessen nichts verdeckt |
| H49 | Falscher Code: „Erneut senden“ und „Wann versenden?“ verschwanden | behoben, nachgeprüft |
| H50 | Test-Mail trotz ungespeicherter Änderung; Sperrgrund unvollständig | behoben, nachgeprüft |
| H9, H11 | Helle Fläche und dunkle Balken im Dunkeln; Hauptknopf „Überschrift und Text“ unsichtbar | behoben (Knopf: nur nachgemessen/angesehen) |
| H2, H5, H7, H8 | Querformat, Tablet gestreckt, Sendeknopf unter dem Rand, Scrollen im Scrollen | behoben; Sendeknopf bei 1280×800 jetzt bei 699 px (Fehler 743), bei 1100×800 bei 643 px |
| H18 | Waagerechtes Scrollen bei 200 % Zoom | behoben; bei 195 px ist jede Seite 195 px breit |
| H23 | Übersicht: „Weiterschreiben“ nur ein kleiner Link | behoben, nachgeprüft |
| H45, H55, H21 | Keine Empfänger ohne Weg; Bausteine am Touch nicht erkennbar; Menüknopf zu klein | behoben, nachgeprüft |
| H19 | Symbole waren Textzeichen (↺ ↻ ⋯ ☰) | behoben: gezeichnete Symbole |
| H6 | Inhalt klebte am Rechner links | behoben: Spalte mittig, höchstens 880 px |
| H23 | „Anhalten“ war der hervorgehobene Knopf | behoben: heller Knopf wie heute |
| H30, H34 | „⋯“ und „›“ brachen am Handy in eigene Zeilen | behoben |
| H45, H50 | Ohne Rechte verschwanden Inhalte; „Neuer Entwurf: leer“ war eine andere Seite | behoben |
| H30, H32 | Kopfzeile und Seitenleiste vereinfacht gezeichnet | bleiben beim Bau wie heute |
| H52 | „senden“, „versenden“, „verschickt“ gemischt | behoben: „senden“, Wörterliste im Konzept |
| H53 | „HTML“ und „Textfassung“ ohne Erklärung | behoben |

Tastatur, VoiceOver, Hover und Verhalten beim Tippen zeigt ein Standbild nicht; das wird am Gebauten geprüft.
