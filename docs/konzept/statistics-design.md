# Statistik: einfach oder ausführlich, Abweisungen aufschlüsseln (Entwurf B, 24.12.2026)

Karten 52DE217A und 3D2D4F65. **Noch nichts gebaut.** Die Bilder zeigen die echte Verwaltung im neuen Aussehen
„Laborglas“ (Stand des Zweigs zu 1.0.0) mit erfundenen Zahlen und vorübergehend eingesetzten Entwurfsteilen.
Aufgenommen auf einem Testrechner: Schrift ist Inter, auf Apple-Geräten erscheint die Systemschrift.

## Ihre Entscheidung

Jede Frage lässt sich einzeln beantworten. Der Vorschlag steht zuerst.

| Frage | Vorschlag und Folge | Andere Wahl und Folge |
|---|---|---|
| B1. Einfach/Ausführlich so bauen? | **Ja.** Derselbe Umschalter auf allen Statistik-Seiten; je Person „Einfach“ oder „Einfach und ausführlich“. | Nein oder Änderungen: bitte am Bild nennen. |
| B2. Was bekommen Personen beim Update und neu? | **Bestehende: „Einfach und ausführlich“** (sehen weiter alles), neue: „Einfach“. | Alle starten mit „Einfach und ausführlich“; „Einfach“ stellt man einzeln ein. |
| B3. Die Seite „Zustellung“ (Auswertung, Karte FBE7AD78) gibt es noch nicht. Umschalter jetzt im Versandbericht? | **Ja.** Die Seite „Zustellung“ bekommt ihn, wenn sie gebaut wird; im Bild ist sie nur angedeutet. | Erst mit der Seite „Zustellung“ zusammen bauen. |
| B4. Abweisungen nach Website, Formular und Schritt aufschlüsseln? | **Ja.** Dafür zählt das System auch je Formular; das ändert die Entscheidung zu Karte 77D0D146. | Nur je Website: weniger Umbau, „welches Formular?“ bleibt offen. |
| B5. Höchstens 20 Website-Namen je Tag, der Rest unter „weitere“? (Zahl nicht in der Karte) | **Ja.** Erfundene Namen können die Liste nicht fluten. | Andere Zahl nennen. |
| B6. Warnung für Personen mit nur „Einfach“: Die Websites stehen nur unter „Ausführlich“. | **Nur ein Satz:** der Person Bescheid geben, die die Formulare betreut. Wer beide Stufen hat, bekommt stattdessen „Websites ansehen“ (wechselt zu „Ausführlich“). | Auch in „Einfach“ eine kurze Liste der Websites: dann sieht die Person doch Einzelheiten. |
| B7. Reiter unter „Schutz vor Bots“ (Formulare, Empfindlichkeit, IP-Adressen) in „Einfach“ ausblenden? | **Ja.** Es sind Einstellungen mit Fachbegriffen. Folge: Wer nur „Einfach“ hat, ändert sie nicht in der Verwaltung. | Reiter bleiben sichtbar. |

## 1. Einfach oder ausführlich (52DE217A)

- Betrifft Übersicht, Versandbericht, Schutz vor Bots (später auch „Zustellung“). Der Umschalter steht am Rechner
  oben rechts neben der Überschrift, am Handy direkt unter der Überschrift. Der Versandbericht hat in beiden Stufen
  denselben Seitenkopf mit „Alle Versände“; die beiden Knöpfe stehen dafür am Rechner in der obersten Zeile.
- **Einfach:** wenige Zahlen in ganzen Sätzen, keine Fachwörter, keine Kacheln, Diagramme oder Reiter. **Ausführlich:** Verläufe, Gründe, Websites,
  Formulare.
- Je Person unter „Personen & Rechte“: „Einfach“ oder „Einfach und ausführlich“. Wer nur „Einfach“ hat, sieht keinen
  Umschalter.
- **Gilt auch auf dem Server und über MCP:** Wer nur „Einfach“ hat, bekommt die ausführlichen Zahlen auch dort nicht,
  weder in der Verwaltung noch über den Assistenten. Ein Assistent hat höchstens die Stufe der Person, für die er
  arbeitet.
- Wichtige Warnungen erscheinen auch in „Einfach“; „Sie müssen nichts tun“ steht nur, wenn keine Anmeldung verloren
  ging.
- Die Regeln zur Zählung bleiben: keine Öffnungs- oder Klickverfolgung.

![Alle Statistik-Seiten am Rechner](../bilder/statistics-design/29-switch-desktop.webp)

![Alle Statistik-Seiten am Handy](../bilder/statistics-design/30-switch-phone.webp)

![Dunkel und Tablet](../bilder/statistics-design/33-switch-dark-tablet.webp)

![Einstellung je Person](../bilder/statistics-design/9-statistics-setting.webp)

![Wer nur „Einfach“ hat](../bilder/statistics-design/31-simple-only.webp)

![Versandbericht einfach](../bilder/statistics-design/16-report-simple.webp)

![Versandbericht: leer, ladend, Fehler](../bilder/statistics-design/22-report-states.webp)

![Schutz vor Bots: in Ordnung, leer, ladend, Fehler](../bilder/statistics-design/23-bots-simple-states.webp)

![Leer, ladend, Fehler](../bilder/statistics-design/17-statistics-states.webp)

![Alle Geräte](../bilder/statistics-design/20-devices-statistics.webp)

## 2. Abweisungen aufschlüsseln (3D2D4F65)

- Unter „Schutz vor Bots“ (ausführlich) ist jeder Grund antippbar: Website, Formular, Schritt („Prüfung gestartet“
  oder „Anmeldung abgeschickt“), Anzahl, Tag des letzten Mals. Aufrufe ohne Adresse stehen als „ohne Adresse“.
- Automatische Wiederholungen zählen einmal.
- „Diese Website erlauben“ fragt nach und ist nur mit dem Recht sichtbar. Rückweg: Die Adresse steht danach unter
  „Formulare und Seiten“ und lässt sich dort wieder entfernen.
- Gespeichert werden nur Website-Name, Formular, Schritt, Grund, Tag und Anzahl. Keine IP-Adressen, keine vollen
  Seitenadressen, keine E-Mail-Adressen.
- Der Website-Name kommt von außen und lässt sich fälschen: Er wird als reiner Text gezeigt, in der Länge begrenzt.
  Die Ansicht behauptet nicht „Bot“ oder „Mensch“.
- Zahlen je Website und Formular gibt es erst ab dem Update. Bei alten Codes steht „Formular nicht bekannt (alter
  Code)“, soweit der Server es nicht aus der Anmeldung erkennt.
- Dieselben Angaben über MCP. Die Zählung kommt zuerst in den öffentlichen Kern `torwache`, dann hierher.

![Überblick](../bilder/statistics-design/1-blocked-reasons.webp)

![Aufschlüsselung](../bilder/statistics-design/2-blocked-detail.webp)

![Rückfrage, ohne Recht, noch leer](../bilder/statistics-design/3-blocked-states.webp)

![Erlauben und lange Namen](../bilder/statistics-design/21-allow-long.webp)

![Laden und Fehler](../bilder/statistics-design/12-loading-error.webp)

![Tablet](../bilder/statistics-design/11-tablet.webp)
