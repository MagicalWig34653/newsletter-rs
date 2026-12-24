# Formulare, Abweisungen, Statistik: Entwurf (24.12.2026)

Karten 3D2D4F65, 656D40E8, 52DE217A. **Noch nichts gebaut.** Die Bilder zeigen die echte Verwaltung mit erfundenen
Zahlen und vorübergehend eingesetzten Entwurfsteilen.

## Zu entscheiden

Jede Frage lässt sich einzeln beantworten. Der Vorschlag steht zuerst.

| Frage | Vorschlag und Folge | Andere Wahl und Folge |
|---|---|---|
| 1. Abweisungen aufschlüsseln? | **Ja.** Website, Formular und Schritt sind sichtbar. Dafür zählt das System auch je Formular; das ändert die Entscheidung vom 24.12. (Karte 77D0D146). | Nur je Website, nicht je Formular: weniger Umbau, aber „welches Formular?“ bleibt offen. |
| 2. HTML-Vorlage bauen? | **Ja**, eine je Newsletter, je Formular abweichend möglich. | Nein: Formulare bleiben fester Code, jede Änderung heißt neu einfügen. |
| 3. Wie kommt die Vorlage auf die Website? | **Ohne Prüfsumme:** nur einmal neu einfügen. Folge: Wer unser Newsletter-System übernimmt, kann Code auf der Kunden-Website ausführen. | Mit Prüfsumme: Fremder Code wird nicht ausgeführt, aber jede Änderung am Skript heißt für alle Kunden neu einfügen. |
| 4. Einfache Statistik bauen? | **Ja**, je Person einstellbar. | Nein: alle sehen weiter Diagramme und Tabellen. |
| 5. Was sehen neue Personen? | **Einfach**; bestehende bleiben bei „Ausführlich“. | Alle starten „Ausführlich“; „Einfach“ muss man einzeln einstellen. |

## 1. Abweisungen aufschlüsseln

- Unter „Schutz vor Bots“ ist jeder Grund antippbar. Es erscheinen Website, Formular, Schritt („Prüfung
  gestartet“ oder „Anmeldung abgeschickt“), Anzahl und der Tag des letzten Mals. Aufrufe ohne Adresse stehen als
  „ohne Adresse“.
- „Diese Website erlauben“ fragt nach und ist nur für Personen mit dem Recht sichtbar. **Rückweg:** Die Adresse steht
  danach unter „Formulare und Seiten“ und lässt sich dort wieder entfernen.
- Gespeichert werden nur Website-Name, Formular, Schritt, Grund, Tag und Anzahl. Keine Uhrzeit, keine IP-Adressen,
  keine Seitenadressen, keine E-Mail-Adressen. Je Tag höchstens 20 Website-Namen, der Rest steht unter „weitere“.
- Automatische Wiederholungen zählen einmal. Zahlen je Website und Formular gibt es erst ab dem Update.
- Die Zählung kommt zuerst in den Kern `torwache`, dann hierher; dieselben Angaben auch für den Assistenten.

![Überblick](../bilder/forms-design/1-blocked-reasons.webp)

![Aufschlüsselung](../bilder/forms-design/2-blocked-detail.webp)

![Sonderfälle](../bilder/forms-design/3-blocked-states.webp)

![Erlauben, ohne Recht, lange Namen](../bilder/forms-design/21-allow-long.webp)

![Laden und Fehler](../bilder/forms-design/12-loading-error.webp)

## 2. Eine HTML-Vorlage für alle Formulare

- Der Weg dorthin: Seite „Formulare“, Karte über der Liste, „Vorlage bearbeiten“.
- Eine Vorlage je Newsletter. Unterschiede stehen als Platzhalter darin: `{{heading}}`, `{{button_label}}`,
  `{{consent_text}}`, `{{privacy_url}}`.
- **Abweichung je Formular:** beim Formular „Eigene Vorlage“ wählen, dann „Eigene Vorlage bearbeiten“. Zurück geht es
  mit „Zurück zur Vorlage des Newsletters“, nach einer Rückfrage. **Das eigene HTML geht dabei nicht verloren:** Es
  bleibt gespeichert und ist wieder da, wenn man erneut „Eigene Vorlage“ wählt. „Frühere Fassung zurückholen“ gibt es
  auch im Editor der eigenen Vorlage.
- Je Formular wählbar: **im Newsletter-System** (empfohlen) oder **fest im Code der Website** (wie heute). In beiden
  Codes steht die Kennung des Formulars genau einmal.
- **Nur einmal neu einfügen:** Die Website bekommt zwei Zeilen. Aussehen, Texte, Schutz und die neue Zählung ändern
  sich danach ohne neues Einfügen.
- Ungespeichertes HTML geht beim Schließen nicht still verloren: Es wird nachgefragt.
- Vorlage lesen, ändern und zurückholen geht auch über den Assistenten, mit denselben Rechten, Prüfungen und
  Protokolleinträgen.
- Der Weg über die PHP-Bibliothek bleibt in diesem Entwurf unverändert.

### Schon eingebaute Formulare

- Beim Update ändert sich auf keiner Website etwas. Alte Codes laufen weiter.
- In der Liste steht je Formular „Alter Code auf der Website (läuft weiter)“ oder „Neuer Code eingebaut“. Als neu
  gilt ein Formular, sobald der neue Code einmal bei unserem System nachgefragt hat.
- Bis dahin wirken Vorlage und Texte dort nicht; das steht auch beim Bearbeiten des Formulars.
- In der Aufschlüsselung steht bei alten Codes „Formular nicht bekannt (alter Code)“, soweit es der Server nicht aus
  der Anmeldung erkennt.

![Weg zur Vorlage](../bilder/forms-design/13-forms-entry.webp)

![Vorlage](../bilder/forms-design/4-form-template.webp)

![Formular bearbeiten](../bilder/forms-design/5-form-settings.webp)

![Eigene Vorlage](../bilder/forms-design/14-own-template.webp)

![Eigene Vorlage aufgeben](../bilder/forms-design/24-remove-own-template.webp)

![Code für die Website](../bilder/forms-design/6-embed-code.webp)

![Fest im Code](../bilder/forms-design/15-fixed-code.webp)

![Zustände der Vorlage](../bilder/forms-design/18-template-states.webp)

![Tablet und Handy](../bilder/forms-design/19-devices-forms.webp)

### Sicherheit: HTML läuft auf fremden Websites

| Frage | Vorschlag |
|---|---|
| Kann jemand über die Vorlage Schadcode auf die Website bringen? | Nur erlaubte Bausteine (Texte, Aufbau, Felder, Klassen). Keine Skripte, keine `on…`-Angaben, keine `javascript:`-Links, keine eingebetteten Rahmen, kein `<style>`-Block. Geprüft auf dem Server, beim Speichern und beim Ausliefern. |
| Kann die Vorlage Teile der Website überdecken? | Stil-Angaben nur aus einer festen Liste (Farben, Schrift, Abstände, Rahmen, Breite, Anordnung). Kein `position`, `z-index`, `transform`, keine negativen Werte, kein `url()`. Das Formular bleibt in seinem Kasten. |
| Was ist mit den Werten je Formular? | Überschrift, Knopf- und Einwilligungstext werden immer als reiner Text eingesetzt, nie als HTML. Die Datenschutz-Adresse muss mit `https://` beginnen. Geprüft beim Speichern des Formulars und beim Ausliefern. |
| Wer darf die Vorlage ändern? | Nur wer den Newsletter verwalten darf, mit Passkey-Bestätigung, im Protokoll, frühere Fassung zurückholbar. |
| Was, wenn das Newsletter-System übernommen wird? | Das ist das größte Restrisiko: Das Ladeskript kommt von unserem Server und läuft auf der Kunden-Website. Siehe Frage 3. |
| Sperrt die Website fremde Skripte? | Dann muss die Adresse des Newsletter-Systems dort einmal freigegeben werden. |
| Was, wenn das System nicht erreichbar ist? | In dieser Zeit kann sich niemand anmelden; auch der Ersatz-Link führt auf dasselbe System. Die übrige Website läuft normal. |
| Kann die Einwilligung verloren gehen? | Speichern geht nur mit E-Mail-Feld, Häkchen, Einwilligungstext, Datenschutz-Link und Knopf. Als Nachweis zählt der Text, den der Server ausgeliefert hat. |
| Ist der Website-Name in der Aufschlüsselung verlässlich? | Nein, er lässt sich fälschen. Er wird als reiner Text gezeigt, und „erlauben“ fragt mit vollem Namen nach. |

Vor dem Bau kommt eine eigene Sicherheitsprüfung der Vorlage und des Ladeskripts.

## 3. Statistik einfach oder ausführlich

- Einstellung je Person unter „Personen & Rechte“, auch über den Assistenten. Sie ändert keine Rechte, nur die
  Darstellung.
- **Einfach:** die wichtigsten Zahlen in Sätzen, ohne Diagramme und Tabellen (Übersicht, Versandbericht, Schutz vor
  Bots). **Ausführlich:** wie heute.
- **Keine falsche Entwarnung:** Wurden Anmeldungen von nicht erlaubten Websites abgeschickt, steht bei „Schutz vor
  Bots“ „Bitte prüfen“ mit Anzahl und Weg zur Liste. „Sie müssen nichts tun“ steht nur, wenn das nicht so ist.
- In der dunklen Ansicht sind Links heller. Heute sind sie dort schwer lesbar (dunkelblau auf Schwarz, 2,65 : 1);
  beim Bau wird die Akzentfarbe im Dunkeln so weit aufgehellt, dass sie mindestens 4,5 : 1 erreicht.

![Übersicht](../bilder/forms-design/7-statistics-simple.webp)

![Versandbericht einfach](../bilder/forms-design/16-report-simple.webp)

![Schutz vor Bots einfach](../bilder/forms-design/8-statistics-simple-bots.webp)

![Versandbericht einfach: leer, ladend, Fehler](../bilder/forms-design/22-report-states.webp)

![Schutz vor Bots einfach: in Ordnung, leer, ladend, Fehler](../bilder/forms-design/23-bots-simple-states.webp)

![Einstellung je Person](../bilder/forms-design/9-statistics-setting.webp)

![Leer, ladend, Fehler](../bilder/forms-design/17-statistics-states.webp)

![Alle Geräte](../bilder/forms-design/20-devices-statistics.webp)

![Dunkel](../bilder/forms-design/10-dark-desktop.webp)

![Tablet](../bilder/forms-design/11-tablet.webp)

## Zustände

- **Laden:** Platzhalter in der Größe der späteren Einträge.
- **Fehler:** ein Satz, was nicht geklappt hat, und „Erneut versuchen“. Beim Speichern der Vorlage steht am Feld,
  was fehlt oder nicht erlaubt ist; gespeichert wird dann nichts.
- **Leer:** ein Satz, warum noch nichts da ist, und wo es weitergeht.
- **Ohne Recht:** Zahlen sichtbar, „Diese Website erlauben“ fehlt, ein Satz sagt, wer das darf.
