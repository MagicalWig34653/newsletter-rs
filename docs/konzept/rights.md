# Konzept: Rechte je Kunde

Karte 7425E3BB (Personen, Kunden und Rechte zusammen verwalten). Stand 19.12.2026. **Nur Konzept, gebaut wird nach
deinem Ja.** Alle Bilder zeigen erfundene Beispieldaten.

Baut auf dem Konzept „Kunden und Personen“ (`lifecycle.md`, Karten 8466046A, 2599BBF6, A47DE3A2) auf. Person
zuordnen, verschieben, entfernen, sperren, anlegen, Zugang zurücksetzen und Kunden löschen stehen **nur dort** und
werden hier nicht noch einmal vorgeschlagen.

## Kurz

- **Rollen statt Einzelhäkchen:** Je Kunde gibt man einer Person eine Rolle: Verwaltung, Redaktion, Adresspflege,
  Nur ansehen. Eigene Rollen bleiben möglich.
- **Alles auf der Seite der Person:** je Kunde die Rolle und in Worten, was sie darf.
- **Sicherer:** Niemand vergibt mehr, als sie oder er selbst darf.

## Fragen (Bilder dazu weiter unten)

1. **„Gruppen“ in „Rollen“ umbenennen**, mit den vier fertigen Rollen? Empfehlung: ja. (Bild „Reiter Rollen“.)
2. Soll **Redaktion** Newsletter selbst **freigeben** (verschicken) dürfen? Empfehlung: nein, das macht Verwaltung.
3. **Niemand vergibt mehr, als sie oder er selbst darf?** Empfehlung: ja. (Bild „Niemand vergibt mehr“.)
4. Soll man **„Alle Kunden verwalten“ in der Oberfläche** einer zweiten Person geben und nehmen können? Empfehlung: ja,
   mit Bestätigung; die letzte solche Person bleibt.
5. Rollen auch **im Assistenten** ändern? Empfehlung: ja, mit demselben Code per E-Mail wie beim Löschen
   (Frage 5 im anderen Konzept). „Alle Kunden verwalten“ nie im Assistenten.

## Was es heute gibt

| Thema | Heute | Fehlt |
|---|---|---|
| Rechte je Kunde | ja, Gruppen gehören zu einem Kunden | man sieht nicht je Person, was sie wo darf |
| Rechte je Newsletter | ja, an der Gruppe | – (bleibt so) |
| Fertige Rollen | „Verwaltung“, „Adresspflege“ | „Redaktion“, „Nur ansehen“ |
| Gruppe umbenennen, löschen | – | beides |
| Grenze beim Vergeben | – | Wer Personen verwaltet, kann jede Gruppe vergeben, auch an sich selbst |
| Alle Kunden verwalten | nur die am Server eingerichtete Person | in der Oberfläche nicht sichtbar und nicht zu vergeben |
| Bestätigen mit Passkey oder Passwort | Gruppen, Personen, Mailserver | Seite „Server“, Kunde anlegen und umbenennen (043A3814) |

## Wer darf was

| | Mitarbeiter | Verwaltung eines Kunden | Alle Kunden verwalten |
|---|---|---|---|
| Sieht | nur seine Kunden, je nach Rolle | alles bei seinem Kunden | alle Kunden |
| Lädt Personen ein | nein | ja, bei seinem Kunden | ja, überall |
| Gibt Rollen | nein | bis zu den eigenen Rechten | alle |
| Fügt vorhandene Person einem weiteren Kunden hinzu, verschiebt, entfernt | nein | nein | ja |
| Legt Kunden an, löscht sie, ändert Server-Einstellungen | nein | nein | ja |

Die letzten beiden Zeilen gelten heute schon oder kommen aus dem anderen Konzept.

## 1. Rolle je Kunde, sichtbar

![Liste, Rechner](../bilder/rights-concept/01-users-rechner.png)
![Liste, Handy](../bilder/rights-concept/01-users-handy.png)
![Seite je Person, Rechner](../bilder/rights-concept/02-person-rechner.png)
![Seite je Person, Handy](../bilder/rights-concept/02-person-handy.png)

Die Seite je Person aus dem anderen Konzept bekommt statt der zwei Abschnitte „Gruppen“ und „Kunden“ **eine Karte je
Kunde**. Wer nur einen Kunden verwaltet, sieht nur dessen Karte, ohne „Verschieben“, „Entfernen“, „Weiterer Kunde“
und „Alle Kunden verwalten“.

![Rollen wählen, Rechner](../bilder/rights-concept/03-role-picker-rechner.png)
![Rollen wählen, Handy](../bilder/rights-concept/03-role-picker-handy.png)
![Gespeichert, Rechner](../bilder/rights-concept/04-saved-rechner.png)
![Gespeichert, Handy](../bilder/rights-concept/04-saved-handy.png)
![Speichern fehlgeschlagen, Rechner](../bilder/rights-concept/04b-save-failed-rechner.png)
![Speichern fehlgeschlagen, Handy](../bilder/rights-concept/04b-save-failed-handy.png)

## 2. Rollen verwalten

![Reiter Rollen, Rechner](../bilder/rights-concept/05-roles-rechner.png)
![Reiter Rollen, Handy](../bilder/rights-concept/05-roles-handy.png)
![Rolle bearbeiten, Rechner](../bilder/rights-concept/06-role-editor-rechner.png)
![Rolle bearbeiten, Handy](../bilder/rights-concept/06-role-editor-handy.png)
![Löschen nicht möglich, Rechner](../bilder/rights-concept/07-role-delete-blocked-rechner.png)
![Löschen nicht möglich, Handy](../bilder/rights-concept/07-role-delete-blocked-handy.png)

- „Redaktion“ und „Nur ansehen“ kommen bei allen Kunden dazu. Bestehende Personen behalten genau ihre Rechte.
- „Verwaltung“ lässt sich nicht löschen.
- Die Auswahl „für welche Newsletter“ bleibt, wie sie ist.
- Beim Anlegen einer Person (anderes Konzept) heißt das Feld dann „Rollen“ statt „Gruppen“.

## 3. Grenzen beim Vergeben

![Niemand vergibt mehr, Rechner](../bilder/rights-concept/08-limited-rechner.png)
![Niemand vergibt mehr, Handy](../bilder/rights-concept/08-limited-handy.png)

Gilt beim Einladen, beim Ändern der Rollen und beim Bearbeiten einer Rolle, auch für die Newsletter-Auswahl und im
Assistenten.

## 4. Alle Kunden verwalten

![Geben, Rechner](../bilder/rights-concept/09-all-customers-rechner.png)
![Geben, Handy](../bilder/rights-concept/09-all-customers-handy.png)
![Letzte Person, Rechner](../bilder/rights-concept/10-last-one-rechner.png)
![Letzte Person, Handy](../bilder/rights-concept/10-last-one-handy.png)

Die neue Person bekommt eine Hinweis-Mail. Wer nur ein Passwort ohne zweite Stufe hat, muss diese zuerst einrichten
(diese Regel gibt es schon).

## 5. Eine Art zu bestätigen (043A3814)

![Server, Rechner](../bilder/rights-concept/11-confirm-server-rechner.png)
![Server, Handy](../bilder/rights-concept/11-confirm-server-handy.png)

Die Seite „Server“ sowie „Kunde anlegen“ und „umbenennen“ nutzen dasselbe Fenster wie alle anderen sensiblen
Änderungen; das eigene Bestätigungsfeld der Server-Seite entfällt. Dasselbe gilt für das Stilllegen, Löschen,
Verschieben und Entfernen aus dem anderen Konzept. Der zweite Teil der Karte 043A3814 (Newsletter-Auswahl einer
Gruppe mit Bestätigung, alles in einem Schritt) ist schon gebaut.

## Fehler, Laden, ohne Rolle

![Laden, Rechner](../bilder/rights-concept/12-loading-rechner.png)
![Laden, Handy](../bilder/rights-concept/12-loading-handy.png)
![Ladefehler, Rechner](../bilder/rights-concept/13-load-error-rechner.png)
![Ladefehler, Handy](../bilder/rights-concept/13-load-error-handy.png)
![Ohne Rolle, Rechner](../bilder/rights-concept/14-no-role-rechner.png)
![Ohne Rolle, Handy](../bilder/rights-concept/14-no-role-handy.png)

Ohne das nötige Recht: „Nicht freigegeben“ wie heute. Jede Änderung steht im Protokoll.

## Nicht empfohlen

- **Eine große Ankreuz-Tabelle** (Personen mal Rechte): auf dem Handy nicht lesbar, und jede Person wird zum Einzelfall.
- **Feste Rollen ohne eigene:** einfacher, aber die Auswahl je Newsletter und Sonderfälle gingen verloren.
- **Rechte direkt an der Person** zusätzlich zu Rollen: ein zweiter Weg für dasselbe.

![Ankreuz-Tabelle, Rechner](../bilder/rights-concept/v1-matrix-rechner.png)
![Ankreuz-Tabelle, Handy](../bilder/rights-concept/v1-matrix-handy.png)

## Größe und Reihenfolge

Schätzung für den Bau durch Agenten, je mit Tests (erst rot), E2E, Bildern und Gegenlesen:

| Teil | Größe | Zeit | Was drin ist |
|---|---|---|---|
| Rolle je Kunde sichtbar | S | 2–3 h | „Darf / darf nicht“ auf der Seite der Person und in der Liste |
| Rollen verwalten | M | 3–4 h | Umbenennen der Beschriftung, zwei neue Vorlagen, Rolle umbenennen und löschen |
| Grenzen beim Vergeben | S | 2–3 h | eine zentrale Prüfung, Matrix-Test erweitern |
| Alle Kunden verwalten | S | 2–3 h | geben, nehmen, letzte Person, Hinweis-Mail |
| Eine Art zu bestätigen | S | 1–2 h | Server-Seite und Kunden (043A3814) |
| Assistent | S | 2–3 h | Rollen ansehen und ändern |
| **Zusammen** | **L** | **12–18 h** | |

**Empfehlung:** bauen, **nach** 8466046A (die Seite je Person ist die Grundlage). Die Grenze beim Vergeben und die
Bestätigung auf der Server-Seite sind unabhängig davon und können zuerst kommen.

## Für den Bau

- Kein neues Rechtesystem: Rollen sind die heutigen Gruppen, die Prüfung bleibt `src/rechte.rs`. Neue Namen im Code
  Englisch.
- „Darf / darf nicht“ entsteht aus den Rechten selbst, nicht aus der Beschreibung der Rolle.
- Gibt es bei einem Kunden schon eine eigene Gruppe „Redaktion“ oder „Nur ansehen“, bleibt sie unverändert.
- Kein Weg am Server vorbei: Die Grenze prüft der Server, das ausgegraute Feld ist nur die Anzeige.
