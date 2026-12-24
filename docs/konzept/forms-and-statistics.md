# Formulare, Abweisungen, Statistik: Entwurf (24.12.2026)

Karten 3D2D4F65, 656D40E8, 52DE217A. **Noch nichts gebaut.** Die Bilder zeigen die echte Verwaltung mit erfundenen
Zahlen und vorübergehend eingesetzten Entwurfsteilen. Bilder: `docs/bilder/forms-design/`.

## 1. Abweisungen aufschlüsseln

- Unter „Schutz vor Bots“ ist jeder Grund antippbar. Es erscheinen Website, Formular, Schritt („Prüfung
  gestartet“ oder „Anmeldung abgeschickt“), Anzahl und letztes Mal. Aufrufe ohne Adresse stehen als „ohne Adresse“.
- „Diese Website erlauben“ fragt nach und ist nur für Personen mit dem Recht sichtbar.
- Gespeichert werden nur Website-Name, Formular, Grund und Tageszahl. Keine IP-Adressen, keine Seitenadressen, keine
  E-Mail-Adressen. Je Tag höchstens 20 Website-Namen, der Rest steht unter „weitere“.
- Automatische Wiederholungen zählen einmal. Zahlen je Website und Formular gibt es erst ab dem Update.
- Die Zählung kommt zuerst in den Kern `torwache`, dann hierher; dieselben Angaben auch für den Assistenten.
- Ändert die Entscheidung vom 24.12. (Karte 77D0D146), dass je Formular nichts gezählt wird: Dafür braucht jedes
  Formular eine eigene Kennung in der Prüfung.

![Überblick](../bilder/forms-design/1-blocked-reasons.webp)

![Aufschlüsselung](../bilder/forms-design/2-blocked-detail.webp)

![Sonderfälle](../bilder/forms-design/3-blocked-states.webp)

![Laden und Fehler](../bilder/forms-design/12-loading-error.webp)

## 2. Eine HTML-Vorlage für alle Formulare

- Eine Vorlage je Newsletter, je Formular auf Wunsch eine eigene. Unterschiede stehen als Platzhalter darin:
  `{{heading}}`, `{{button_label}}`, `{{consent_text}}`, `{{privacy_url}}`.
- Je Formular wählbar: **im Newsletter-System** (empfohlen) oder **fest im Code der Website** (wie heute).
- **Nur einmal neu einfügen:** Die Website bekommt zwei Zeilen, die Kennung des Formulars steht darin genau einmal.
  Aussehen, Texte, Schutz und die neue Zählung ändern sich danach ohne neues Einfügen.
- Alte, schon eingebaute Codes funktionieren weiter. In der Aufschlüsselung steht bei ihnen „Formular nicht
  bekannt (alter Code)“, soweit es der Server nicht aus der Anmeldung erkennt.
- Wer „fest im Code“ wählt, muss nach jeder Änderung neu einfügen. Dort steht die Kennung künftig auch nur einmal.
- Der Weg über die PHP-Bibliothek bleibt in diesem Entwurf unverändert.

![Vorlage](../bilder/forms-design/4-form-template.webp)

![Formular bearbeiten](../bilder/forms-design/5-form-settings.webp)

![Code für die Website](../bilder/forms-design/6-embed-code.webp)

### Sicherheit: HTML läuft auf fremden Websites

| Frage | Vorschlag |
|---|---|
| Kann jemand über die Vorlage Schadcode auf die Website bringen? | Nur erlaubte Bausteine (Texte, Aufbau, Felder, Klassen, Stil-Angaben). Keine Skripte, keine `on…`-Angaben, keine `javascript:`-Links, keine eingebetteten Rahmen, kein `<style>`-Block, kein Nachladen über `url()`. Geprüft wird beim Speichern auf dem Server. |
| Wer darf die Vorlage ändern? | Nur wer den Newsletter verwalten darf, mit Passkey-Bestätigung, im Protokoll, frühere Fassung zurückholbar. |
| Was, wenn das Newsletter-System übernommen wird? | Das ist das größte Restrisiko: Das Ladeskript kommt von unserem Server und läuft auf der Kunden-Website. Beim heute eingefügten festen Code ist das nur für das Skript der Prüfung so. Eine feste Prüfsumme würde schützen, verlangt aber bei jeder Skript-Änderung neues Einfügen. Vorschlag: ohne Prüfsumme, Skript klein halten. |
| Sperrt die Website fremde Skripte? | Dann muss die Adresse des Newsletter-Systems dort einmal freigegeben werden. |
| Was, wenn das System nicht erreichbar ist? | An der Stelle bleibt der Link „Zum Newsletter anmelden“. |
| Kann die Einwilligung verloren gehen? | Speichern geht nur mit E-Mail-Feld, Häkchen, Einwilligungstext, Datenschutz-Link und Knopf. Als Nachweis zählt der Text, den der Server ausgeliefert hat. |
| Ist der Website-Name in der Aufschlüsselung verlässlich? | Nein, er lässt sich fälschen. Er wird als reiner Text gezeigt, und „erlauben“ fragt mit vollem Namen nach. |

Vor dem Bau kommt eine eigene Sicherheitsprüfung der Vorlage und des Ladeskripts.

## 3. Statistik einfach oder ausführlich

- Einstellung je Person unter „Personen & Rechte“. Sie ändert keine Rechte, nur die Darstellung.
- **Einfach:** die wichtigsten Zahlen in Sätzen, ohne Diagramme und Tabellen (Übersicht, Schutz vor Bots; der
  Versandbericht folgt demselben Muster, noch ohne Bild). **Ausführlich:** wie heute.
- Vorschlag: Bestehende Personen bleiben ausführlich, neue starten einfach.

![Übersicht](../bilder/forms-design/7-statistics-simple.webp)

![Schutz vor Bots einfach](../bilder/forms-design/8-statistics-simple-bots.webp)

![Einstellung je Person](../bilder/forms-design/9-statistics-setting.webp)

![Dunkel](../bilder/forms-design/10-dark-desktop.webp)

![Tablet](../bilder/forms-design/11-tablet.webp)

## Zustände

- **Laden:** Platzhalter in der Größe der späteren Einträge.
- **Fehler:** ein Satz, was nicht geklappt hat, und „Erneut versuchen“. Beim Speichern der Vorlage steht am Feld,
  was fehlt oder nicht erlaubt ist; gespeichert wird dann nichts.
- **Leer:** direkt nach dem Update erklärt die Aufschlüsselung, dass erst ab jetzt gezählt wird.
- **Ohne Recht:** Zahlen sichtbar, „Diese Website erlauben“ fehlt, ein Satz sagt, wer das darf.

## Zu entscheiden

1. So bauen (alle drei Teile)?
2. Vorlage im Newsletter-System ohne Prüfsumme, also mit „nur einmal einfügen“ (Vorschlag)?
