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
- **Sicherer:** Niemand vergibt mehr, als man selbst darf, und im Chat geht nie mehr als in der
  Oberfläche.

## Fragen (Bilder dazu weiter unten)

1. **„Gruppen“ in „Rollen“ umbenennen**, mit den vier fertigen Rollen? Empfehlung: ja. (Bild „Reiter Rollen“.)
2. Soll **Redaktion** Newsletter selbst **freigeben** (verschicken) dürfen? Empfehlung: nein, das macht Verwaltung. Dafür
   muss sich der **Chat** mit ändern: Heute erlaubt das eine Chat-Häkchen „schreiben“ dort auch das Verschicken.
   (Abschnitt 6.)
3. **Niemand vergibt oder ändert mehr, als man selbst darf?** Empfehlung: ja. (Bild „Niemand vergibt mehr“.)
4. Soll man **„Alle Kunden verwalten“ in der Oberfläche** einer zweiten Person geben und nehmen können? Empfehlung: ja,
   mit Bestätigung; die letzte solche Person bleibt.
5. Rollen auch **im Assistenten** ändern? Empfehlung: ja, mit demselben Code per E-Mail wie beim Löschen
   (Frage 5 im anderen Konzept). „Alle Kunden verwalten“ nie im Assistenten.
6. Darf die **Verwaltung eines Kunden** Personen **bei ihrem Kunden selbst entfernen**? Empfehlung: ja. (Im anderen
   Konzept kann das bisher nur, wer alle Kunden verwaltet.)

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
| Legt Personen an (mit mindestens einer Rolle) | nein | ja, bei seinem Kunden | ja, überall |
| Gibt und nimmt Rollen | nein | bis zu den eigenen Rechten | alle |
| Ändert, sperrt, setzt zurück oder entfernt Personen, die mehr dürfen | nein | nein | ja |
| Entfernt eine Person bei diesem Kunden (Frage 6) | nein | ja, wenn die Person nicht mehr darf | ja |
| Fügt vorhandene Person einem weiteren Kunden hinzu oder verschiebt sie | nein | nein | ja |
| Legt Kunden an, löscht sie, ändert Server-Einstellungen | nein | nein | ja |

Die letzten beiden Zeilen gelten heute schon oder kommen aus dem anderen Konzept. „Verwaltung eines Kunden“ heißt:
jede Person mit dem Recht „Personen anlegen“; hat sie weniger Rechte als die Rolle „Verwaltung“, gelten ihre.

## Die vier fertigen Rollen

| Recht | Verwaltung | Redaktion | Adresspflege | Nur ansehen |
|---|---|---|---|---|
| Empfänger und Übersicht ansehen | ja | ja | ja | ja |
| Empfänger hinzufügen | ja | – | ja | – |
| Adresse eines Empfängers ändern | ja | – | ja | – |
| Empfänger abmelden | ja | – | ja | – |
| Empfängerliste herunterladen | ja | – | – | – |
| Adressen aus Mailchimp übernehmen | ja | – | – | – |
| Newsletter und Berichte ansehen | ja | ja | – | ja |
| Newsletter schreiben und Test-Mails schicken | ja | ja | – | – |
| Freigeben (verschicken), anhalten, fortsetzen | ja | – (Frage 2) | – | – |
| Name eines Newsletters ändern | ja | ja | ja | – |
| Kennung eines Newsletters ändern | ja | – | – | – |
| Im Chat nachfragen | ja | ja | – | ja |
| Im Chat arbeiten, soweit die anderen Rechte es erlauben | ja | ja | – | – |
| Personen anlegen, sperren, Rollen geben | ja | – | – | – |
| Rollen anlegen und ändern | ja | – | – | – |
| Mailserver und Absender einrichten | ja | – | – | – |
| Einstellungen ansehen | ja | – | – | – |
| Farbe, Texte der Anmeldeseite, Website-Anbindung ändern | ja | – | – | – |

„Verwaltung“ und „Adresspflege“ gibt es schon, ihre Rechte bleiben genau so. „Redaktion“ und „Nur ansehen“ sind neu.
Alle vier gelten für alle Newsletter. „Adresspflege“ darf heute Newsletter-Namen ändern; das geht nur im Chat, und
dorthin hat die Rolle keinen Zugang.

## 1. Rolle je Kunde, sichtbar

![Liste, Rechner](../bilder/rights-concept/01-users-rechner.png)
![Liste, Handy](../bilder/rights-concept/01-users-handy.png)
![Seite je Person, Rechner](../bilder/rights-concept/02-person-rechner.png)
![Seite je Person, Handy](../bilder/rights-concept/02-person-handy.png)

Die Seite je Person aus dem anderen Konzept bekommt statt der zwei Abschnitte „Gruppen“ und „Kunden“ **eine Karte je
Kunde**. Wer nur einen Kunden verwaltet, sieht nur dessen Karte, mit „Rollen ändern“ und „Entfernen“ (Abschnitt 3). Aus „Benutzer“ wird überall **„Personen“**, wie in der Überschrift der Seite (auch der Knopf „Person anlegen“,
im anderen Konzept noch „Benutzer anlegen“).

**Für welche Newsletter** eine Rolle gilt, gehört zur Rolle, nicht zur Person; die Karte sagt das so. Wer jemandem nur
einen Newsletter geben will, legt dafür eine eigene Rolle an (im Beispiel „Ansehen Vereinsnachrichten“).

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
- Die Auswahl „für welche Newsletter“ bleibt in der Rolle, wie heute in der Gruppe.
- Beim Anlegen einer Person (anderes Konzept) heißt das Feld dann „Rollen“ statt „Gruppen“.

## 3. Grenzen beim Vergeben, Ändern und Entfernen

![Niemand vergibt mehr, Rechner](../bilder/rights-concept/08-limited-rechner.png)
![Niemand vergibt mehr, Handy](../bilder/rights-concept/08-limited-handy.png)

Gilt beim Anlegen, beim Geben und Wegnehmen von Rollen, beim Bearbeiten und Löschen einer Rolle, auch für die
Newsletter-Auswahl und im Assistenten.

![Person darf mehr, Rechner](../bilder/rights-concept/17-more-rights-rechner.png)
![Person darf mehr, Handy](../bilder/rights-concept/17-more-rights-handy.png)

Wer **weniger** darf als eine Person, kann an ihr nichts ändern: keine Rolle nehmen, nicht entfernen, nicht sperren,
nicht zurücksetzen.

![Sicht der Verwaltung eines Kunden, Rechner](../bilder/rights-concept/15-own-customer-rechner.png)
![Sicht der Verwaltung eines Kunden, Handy](../bilder/rights-concept/15-own-customer-handy.png)
![Entfernen, Rechner](../bilder/rights-concept/16-remove-confirm-rechner.png)
![Entfernen, Handy](../bilder/rights-concept/16-remove-confirm-handy.png)

- **Entfernen** ist ein eigener Knopf (Frage 6). Heute geschieht es versteckt: alle Häkchen weg, und bei Personen mit
  weiteren Kunden endet die Zuordnung. Ist es der einzige Kunde, wird der Zugang gesperrt, wie im anderen Konzept. Die
  Verwaltung erfährt dabei nichts über andere Kunden der Person.
- **Ohne Rolle** kann man nicht mehr speichern. Wer heute schon keine hat, bleibt sichtbar mit „keine Rolle“, sieht
  nichts und wird gebeten, sich an die Verwaltung zu wenden (Bild „Ohne Rolle“).
- Sperren und Zurücksetzen bei Personen mit mehreren Kunden bleiben wie heute dem vorbehalten, der alle verwaltet.

## 4. Alle Kunden verwalten

![Geben, Rechner](../bilder/rights-concept/09-all-customers-rechner.png)
![Geben, Handy](../bilder/rights-concept/09-all-customers-handy.png)
![Recht vorhanden, Rechner](../bilder/rights-concept/09b-has-all-rechner.png)
![Recht vorhanden, Handy](../bilder/rights-concept/09b-has-all-handy.png)
![Wegnehmen, Rechner](../bilder/rights-concept/09c-take-confirm-rechner.png)
![Wegnehmen, Handy](../bilder/rights-concept/09c-take-confirm-handy.png)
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

## 6. Im Chat nie mehr als in der Oberfläche

Heute prüft der Assistent beim Verschicken nur das Chat-Häkchen „Newsletter schreiben, testen, freigeben und anhalten“,
nicht das Recht zum Freigeben. Eine „Redaktion“ könnte also entweder im Chat gar nicht schreiben oder dort auch
verschicken. Vorschlag: Jede Aktion im Chat braucht **beides**, das Chat-Häkchen **und** das Recht, das dieselbe Aktion
in der Oberfläche braucht (Verschicken und Anhalten: „freigeben“; Mailchimp: „übernehmen“; Schreiben: „schreiben“).

- „Verwaltung“ merkt davon nichts.
- **Folge:** Wer eine eigene Gruppe mit dem Chat-Häkchen, aber ohne „freigeben“ hat, kann danach im Chat nicht mehr
  verschicken. Das Chat-Häkchen heißt dann nur noch „Im Chat arbeiten, soweit die anderen Häkchen es erlauben“.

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
| Grenzen beim Vergeben und Entfernen | M | 3–4 h | eine zentrale Prüfung, Entfernen-Knopf, Matrix-Test erweitern |
| Chat richtet sich nach den Rechten | S | 2–3 h | jedes Werkzeug prüft zusätzlich das Recht der Oberfläche, Häkchen umbenennen, Test je Werkzeug |
| Alle Kunden verwalten | S | 2–3 h | geben, nehmen, letzte Person, Hinweis-Mail |
| Eine Art zu bestätigen | S | 1–2 h | Server-Seite und Kunden (043A3814) |
| Assistent | S | 2–3 h | Rollen ansehen und ändern |
| **Zusammen** | **L** | **15–22 h** | |

**Empfehlung:** bauen, **nach** 8466046A (die Seite je Person ist die Grundlage). Die Grenze beim Vergeben, der Chat und
die Bestätigung auf der Server-Seite sind unabhängig davon und können zuerst kommen.

## Für den Bau

- Kein neues Rechtesystem: Rollen sind die heutigen Gruppen, die Prüfung bleibt `src/rechte.rs`. Neue Namen im Code
  Englisch.
- „Darf / darf nicht“ entsteht aus den Rechten selbst, nicht aus der Beschreibung der Rolle.
- Gibt es bei einem Kunden schon eine eigene Gruppe „Redaktion“ oder „Nur ansehen“, bleibt sie unverändert.
- Kein Weg am Server vorbei: Die Grenze prüft der Server, das ausgegraute Feld ist nur die Anzeige.
