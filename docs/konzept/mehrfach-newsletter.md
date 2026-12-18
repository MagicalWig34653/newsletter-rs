# Konzept: Mehrere Newsletter in einer Installation, Einstellungen in die Verwaltung, Login wie Fleet

Stand 9.12.2026 (zweite Fassung nach der Abnahme) · Karten 5E69F4C5 (Mehrere Newsletter), 6F928B30 (`.env` nur für den Start),
601B1325 (Login wie Fleet) · Konzept; Stufe B (Datenmodell) gebaut am 10.12.2026, Stufe E (Rechte je Newsletter) am 11.12.2026, der Rest noch nicht

**Linos Worte (9.12.):** „Das Newsletter System soll nicht nur für genau einen Newsletter sein, alles was Sinn macht per
PWA anpassbar.“ · „kann sich da bei Listmonk orientieren“ · „Warum stelle ich da Überschriften per env ein?“ ·
„Der Login von thermoctl-fleet gefällt mir und kann übernommen werden.“

**Kurz:**

1. Neben dem **Kunden** (Mandant) gibt es neu den **Newsletter**: eine Liste mit eigenen Texten, Aussehen (Logo, Farbe),
   Absender, Website-Anbindung, Zugriffen und Abonnenten. Eine Person (eine Adresse) kann in beliebig vielen Newslettern
   stehen, jede Anmeldung hat ihren eigenen Nachweis und ihren eigenen Abmeldelink. Was heute „Newsletter“ heißt
   (eine einzelne Ausgabe), heißt in der Oberfläche **Versand** (steht schon im Menü) und im Code weiter `campaigns`.
2. Der Bestand wird zu **„Newsletter 1“** (Umbenennen möglich). Die Migration fügt nur hinzu, kopiert Anmeldungen
   in die neue Tabelle `abos` und lässt die alten Spalten stehen; der Rückweg ist abgesichert (Abschnitt 3).
3. **Rechte je Newsletter:** Gruppen bekommen eine Auswahl „Alle Newsletter“ oder einzelne; die Versand- und
   Empfängerrechte gelten nur dort (Abschnitt 5).
4. **`.env` nur für den Start:** Von 65 Namen bleiben **8 Einträge** (Adresse, Datenbank, zwei Schlüssel, Stack-Name) plus
   4 nur für Sonderfälle. Alles andere wandert in die Verwaltung, wird fest im Programm oder im Stack, entsteht von selbst
   oder fällt weg. Jeder Name steht mit „heute“, „künftig“ und Grund in Abschnitt 8.
5. **Login:** Optik und Ablauf von thermoctl-fleet (zweispaltig, Illustration, Logo, Schritt-Anzeige, Konto-Seite),
   Bilder 20–30. Ob Passwort und Authenticator-Code zurückkommen, steht im Widerspruch zu Linos Entscheidung vom 4.12.
   und ist Entscheidung 1; **beide Varianten haben ein eigenes Bild**.

Alle Entwürfe sind unter „Entwurf 1“ bis „Entwurf 30“ durchnummeriert (Dateien `e01-…` bis `e30-…`, jeweils `-hell` und
`-dunkel`; das PDF zeigt hell, die dunklen liegen an der Karte). Gesamtaufwand und Reihenfolge: Abschnitt 10.
Offene Fragen an Lino: Abschnitt 11.

## 1. Bestandsaufnahme: wie fest ist das Modell auf einen Newsletter gebaut?

| Bereich | Heute | Fundstelle |
|---|---|---|
| **Empfänger** | `contacts` trägt Status (`pending`, `subscribed`, `unsubscribed`, `cleaned`), Einwilligung, Bestätigungs- und Abmelde-Token **in der Zeile der Person**. Es gibt keine Zuordnung Person ↔ Liste; die Adresse ist je Kunde eindeutig. | `migrations/0001_contacts.sql`, `0004`, `0014`, `src/store.rs` |
| **Ausgaben** | `campaigns` (Betreff, Text, HTML, Status) und `deliveries` (je Person eine Sendung, eindeutig je Ausgabe + Person). Empfänger einer Ausgabe = alle `subscribed` des Kunden. | `migrations/0003`, `src/versand.rs` |
| **Konfiguration** | Überschrift, Einleitung, Knopf, Thema der Anmeldeseite, Akzentfarbe und Einwilligungsversion je Installation in `NEWSLETTER_*`; Stufe 2 legt sie je Kunde in die Datenbank, der erste Kunde fällt noch auf die Umgebung zurück. | `src/config.rs:199-241`, `.env.example`, Migration `0020` auf `k7/mandanten-stufe2` |
| **Texte und Absender** | Absender, Antwortadresse und Grenzen am Mailserver (je Kunde mehrere). Bestätigungs-, Willkommens-, Abmelde-Mail und Fußzeile sind feste Programmtexte ohne Bezug zu einem Newsletter. | `migrations/0014`, `src/mailer.rs:45-170`, `src/web.rs:449-452, 830` |
| **Versand** | Neue Ausgabe nimmt hart Kunde 1 und dessen Standard-Mailserver. Drosselung je Mailserver. | `src/versand.rs:115` |
| **Rechte** | Gruppen und Rechte je Kunde (`user_groups.mandant_id`), Superadmin und `mandant_mitglieder` in Stufe 2. **Keine Rechte je Newsletter.** | `migrations/0010`, `0014`, `src/benutzer.rs:16-60` |
| **Öffentliche Seiten** | `/anmelden`, `/bestaetigen`, `/abmelden`, Website-Weg `/api/website/anmelden`, in Stufe 2 `/k/<kennung>/`. Eine Anmeldung = eine Person, ein Zweck. | `src/web.rs:169-230`, `src/website.rs` |
| **Assistent (MCP)** | Werkzeuge kennen `kunde`, nicht Newsletter; `newsletter_liste` meint die Ausgaben. | `src/mcp.rs:60-145` |

**Wichtig:** Mandanten Stufe 2 (PR #25) ist seit dem 10.12.2026 auf `main`; dieses Konzept baut darauf auf
(Kunde, Superadmin, Kunden-Texte).

## 2. Zielmodell

```
Kunde (mandanten)                 Kennung /k/<kennung>/, Name, Vorgaben für alle seine Newsletter
 ├── Mailserver 1..n              wie heute
 ├── Newsletter 1..n   (neu)      Name, Kennung, Beschreibung, Sichtbarkeit (öffentlich / nur Einladung),
 │    │                           Logo, Akzentfarbe, Überschrift, Einleitung, Knopf, Thema, Einwilligungstext + Version,
 │    │                           Website-Schlüssel, Turnstile-Geheimnis, Texte der Mails, Fußzeile,
 │    │                           Mailserver (Vorgabe), Absendername/Antwort-an (leer = Mailserver),
 │    │                           Rückmeldeadresse, Prüfadressen, archiviert_am
 │    ├── Abos (neu)              Person ↔ Newsletter: Status, Einwilligung, Zeitpunkte, Tokens
 │    └── Versände (campaigns)   + newsletter_id; Empfänger = Abos dieses Newsletters
 ├── Kontakte (Person, Adresse)   Adresse, bereinigt/unzustellbar, Adressverlauf (gilt für alle Newsletter)
 └── Gruppen ↔ Newsletter (neu)   „Alle“ oder Auswahl; Rechte gelten dort
```

- **Kunde vs. Newsletter:** Der Kunde trennt Daten und Zugänge (Isolation, wie Stufe 2). Der Newsletter ist eine
  Liste *innerhalb* eines Kunden. Eine Adresse ist je Kunde einmal vorhanden und kann dort mehrere Abos haben;
  zwischen Kunden gibt es weiter nichts Gemeinsames.
- **Was je Newsletter gilt (Karte 5E69F4C5, Soll 1):** Name, Thema, Anmeldeseite, **Logo, Akzentfarbe**, Einwilligung,
  Absender/Mailserver, Berichtsempfänger, Prüfadressen und **Website-Schlüssel samt Turnstile**. Jedes dieser Felder
  hat eine **Vorgabe des Kunden**: Ist es beim Newsletter leer, gilt der Wert des Kunden (so muss ein Kunde mit einem
  Logo und einer Website nichts doppelt eintragen). *Grund für Schlüssel und Turnstile je Newsletter:* Zwei Newsletter
  hängen oft an zwei Websites; mit eigenem Schlüssel kann der Server der einen Website nie für den anderen Newsletter
  anmelden, und das Turnstile-Geheimnis gehört ohnehin zu genau einer Website-Adresse. Der Kunde behält beides nur als Vorgabe.
- **`abos`:** `contact_id`, `newsletter_id`, `status` (`pending`, `subscribed`, `unsubscribed`), `source`,
  `consent_text_version`, `signup_at`, `confirmed_at`, `unsubscribed_at`, `confirm_token`, `confirm_expires_at`,
  `unsubscribe_token`; eindeutig je (Person, Newsletter). Die Tokens ziehen von `contacts` hierher: Ein
  Abmeldelink in einer Mail meldet **nur diesen Newsletter** ab.
- **`cleaned` (unzustellbar)** bleibt an der Person: eine tote Adresse ist für alle Newsletter tot.
- **Einwilligungsversion** ist keine Hand-Variable mehr: Ändert jemand den Einwilligungstext, vergibt das Programm
  eine neue Version (laufende Nummer 1, 2, 3 …, dazu das Datum; so zeigt es Entwurf 16); frühere Anmeldungen behalten die ihre.
- **Kennung** (`praxis-neuigkeiten`) ist eindeutig je Kunde, bleibt beim Umbenennen gleich (Links in versandten
  Mails gelten weiter, wie bei Kennungen der Kunden).
- **Logo:** Bilddatei (PNG, JPG oder WebP, höchstens 200 kB) je Newsletter, in der Datenbank gespeichert und unter
  `/logo/<kennung>` ausgeliefert; es erscheint auf der Anmeldeseite und im Kopf der Mails. **Kein SVG**, weil eine
  hochgeladene SVG-Datei Skripte enthalten kann. Ein Medienbaukasten wie bei Listmonk entsteht dadurch nicht.
- **Nicht übernommen:** ein dritter Baum (Kunde → Marke → Newsletter). Zwei Ebenen reichen für „mehrere
  Newsletter, auch für mehrere Kunden“.

### 2.1 Öffentliche Wege

| Weg | Verhalten |
|---|---|
| `/anmelden` | Nur ein öffentlicher Newsletter: Formular wie heute. Mehrere: **Auswahlseite** mit Haken je Newsletter (Entwurf 14). |
| `/anmelden/<newsletter>` | Formular dieses Newsletters, Texte aus seiner Seite (auch als Link für Website und Plakate). Unter `/k/<kunde>/…` für weitere Kunden. |
| Bestätigung | **Je Abo eine eigene Bestätigungs-Mail**, die den Newsletter nennt. Auch wenn die Adresse woanders schon bestätigt ist (Einwilligung gilt je Zweck). Antwort nach außen bleibt immer gleich (verrät nicht, ob die Adresse bekannt ist). |
| Abmeldung | Link in der Ausgabe: „Von *Praxis-Neuigkeiten* abmelden“; die Seite bietet danach „Auch von allen anderen Newslettern abmelden“. Ein-Klick-Abmeldung im Mailprogramm (Kopfzeile) je Abo. |
| Website-Weg | `POST /api/website/anmelden` bekommt das optionale Feld `newsletter` (Kennung, Teil der Signatur); ohne Angabe gilt der Standard-Newsletter des Kunden. `sdk/php` bekommt einen Parameter, bestehende Aufrufer laufen unverändert. |
| Nicht öffentlich | „Nur Einladung“: nicht auf der Auswahlseite, `/anmelden/<kennung>` liefert 404; Anmeldung nur über Einladung durch die Verwaltung (Bestätigung bleibt Pflicht). |

### 2.2 Mails je Newsletter

Bestätigung, Willkommen, Fußzeile (Anschrift/Impressum, Abmeldehinweis) und Betreff-Zusatz sind je Newsletter
einstellbar; leer = Standardtext des Programms (wie heute). Absendername und Antwortadresse dürfen je Newsletter
abweichen, die **Absenderadresse bleibt am Mailserver** (SPF/DKIM hängen an der Domain). Wer eine andere Adresse
braucht, legt einen weiteren Mailserver an und wählt ihn im Newsletter. Die Test-Mail-Regel (Freigabe nur nach
Test-Mail an die Prüfadressen) gilt je Ausgabe unverändert; die Prüfadressen kommen aus dem Newsletter.

## 3. Umzug des Bestands zu „Newsletter 1“

**Prinzip:** Erweitern, umschalten, erst viel später aufräumen. Migration `0021_newsletter.sql`
(Nummer nach Stufe 2 `0020`).

| Schritt | Was passiert | Datenverlust? |
|---|---|---|
| 1. Sicherung | `update.sh` sichert die Datenbank vor der Migration (besteht). Zusätzlich vorher ein Trockenlauf-Bericht „Kunden, Kontakte je Status“. | – |
| 2. Neue Tabellen | `newsletters` (je Kunde ein Eintrag „Newsletter 1“, Standard), `abos`, `gruppe_newsletter`. | nein |
| 3. Kopieren | Kopieren aus `contacts` in `abos` (eine Datenbankabfrage) (Status, Nachweise, Zeitpunkte, **Tokens unverändert**, damit alle bereits versandten Links weiter gelten). `campaigns.newsletter_id` wird auf „Newsletter 1“ gesetzt. Gruppen: `gruppe_newsletter` = „Alle“. | nein |
| 4. Texte einmalig | Aus Umgebung/Kunde: Überschrift, Einleitung, Knopf, Thema, Einwilligungsversion, Rückmeldeadresse, Prüfadressen in „Newsletter 1“ (siehe 6.2). Zeitstempel `newsletters.env_uebernommen`; später ändert die Umgebung nichts mehr. | nein |
| 5. Prüfung beim Start | `newsletter migrate` meldet: Zahl `abos` = Zahl `contacts` je Kunde, jede Ausgabe hat einen Newsletter, keine Waise. Weicht etwas ab, bricht der Job ab, bevor die neue Fassung startet. | – |
| 6. Spiegel | Solange es **genau einen** Newsletter je Kunde gibt, sind `contacts` und `abos` gleich. **Gebaut in Stufe B (Richtung umgekehrt):** `contacts` bleibt die Quelle, jede Schreibstelle und jede Migration ziehen `abos` nach (ADR 10.12.); seit Stufe C (ADR 16.12.) arbeiten die öffentlichen Wege auf `abos` und `contacts` spiegelt die Person. | – |
| 7. Aufräumen (später, eigene Freigabe) | Eine spätere Fassung entfernt die alten Spalten (`contacts.status`, Tokens, Nachweise). Nicht Teil dieses Baus. | nur nach Freigabe |

**Rückweg:** (a) Zurück auf das Abbild davor (`update.sh --rollback`) funktioniert, **solange jeder Kunde genau
einen Newsletter hat**: Das alte Abbild liest die gespiegelten Spalten. Sobald ein zweiter Newsletter existiert,
würde das alte Abbild den Newsletter 2 ignorieren und beim Versand die Abmeldung aus Newsletter 2 nicht kennen;
dann gilt (b). (b) Datenbank aus der Sicherung vor der Migration zurückspielen (Verlust: Änderungen seit dem Update).
Die Verwaltung zeigt beim Anlegen des **zweiten** Newsletters eine Warnung: „Danach ist der einfache Rückweg
auf die vorige Fassung nicht mehr möglich.“ (Muster: Stufe 2, „zurück nur, solange es genau einen Kunden gibt“.)
`scripts/update-probe.sh` bekommt einen Lauf „Update → zweiten Newsletter anlegen → Rückweg verweigert“.

**Tests (zuerst rot):** Migrationstest gegen eine Datenbank im Stand von `0020` mit Kontakten in allen Status,
Tokens und Verlauf; E2E: ein vor dem Update verschickter Abmeldelink und Bestätigungslink gelten danach weiter.

## 4. Oberflächenwege in der PWA

Entwürfe: `docs/bilder/konzept-mehrfach/eNN-…-hell.png` und `-dunkel.png` (Desktop 1120 px, Handy 390 px), Quelle
`docs/konzept/mehrfach-skizzen.html`, erzeugt mit `node scripts/konzept-skizzen.mjs`. Texte in den Bildern sind
Beispielwerte (Beispielpraxis, `example.test`). Erklärungen stehen hier in den Bildunterschriften, nicht im Bild.

### 4.1 Newsletter wählen und anlegen

![Entwurf 1](../bilder/konzept-mehrfach/e01-newsletter-seite-desktop-hell.png)

**Entwurf 1 · Newsletter-Seite, Desktop.** *Hier prüfen:* Karte je Newsletter, Umschalter „Newsletter“ neben „Kunde“,
ein primärer Knopf „+ Newsletter anlegen“. Mit nur einem Newsletter sieht die Verwaltung aus wie heute: kein Umschalter,
nur die Seite „Newsletter“ unter Verwaltung.

| | | |
|---|---|---|
| ![Entwurf 2](../bilder/konzept-mehrfach/e02-newsletter-seite-handy-hell.png)<br>**Entwurf 2 · Newsletter-Seite, Handy.** Ein Umschalter in der Kopfleiste, der Kunde steckt im Menü ☰. | ![Entwurf 3](../bilder/konzept-mehrfach/e03-umschalter-handy-hell.png)<br>**Entwurf 3 · Umschalter geöffnet.** Auswahl als Blatt von unten, „Alle“ ist erlaubt. | ![Entwurf 4](../bilder/konzept-mehrfach/e04-alternative-reiter-handy-hell.png)<br>**Entwurf 4 · Alternative: Reiter statt Umschalter.** Newsletter als Chips unter der Kopfleiste. |

**Zwei Wege für das Wählen, mit Empfehlung:**

| | Entwurf 2/3: Umschalter (Empfehlung) | Entwurf 4: Reiter |
|---|---|---|
| Vorteil | Gleiche Bedienung wie der Kundenumschalter; nimmt auf dem Handy nur eine Zeile; die Wahl gilt für alle Seiten (Empfänger, Versände) | Alle Newsletter auf einen Blick, ein Tipp statt zwei |
| Nachteil | Ein Tipp mehr bis zur Auswahl | Bei mehr als 3–4 Newslettern scrollt die Leiste; verdoppelt den Kundenumschalter optisch; gilt nur auf dieser Seite |
| Wenn Sie ihn wählen | Standard | Nur auf der Seite „Newsletter“; andere Seiten bräuchten trotzdem den Umschalter |

- **Umschalter** erscheint **nur bei mehr als einem Newsletter**. Er wirkt wie der Kundenumschalter: die Wahl geht mit
  jeder Anfrage mit (`X-Newsletter`), jeder Reiter merkt sich seine. „Alle“ ist erlaubt für Übersicht und Empfänger;
  für einen neuen Versand wird ein Newsletter gewählt (Vorgabe: der aktive).
- **Seite „Newsletter“** (Bereich Verwaltung): Karten mit Name, Sichtbarkeit, Abonnenten, offene Bestätigungen,
  letzter Versand, Absender. Aktionen auf jeder Karte: Bearbeiten, Anmeldeseite öffnen/Link kopieren, Archivieren.
- **Archivieren statt Löschen:** Ein archivierter Newsletter nimmt keine Anmeldungen an, versendet nichts,
  behält Abos, Berichte und Nachweise. Löschen gibt es nur für einen Newsletter **ohne** Abos und Versände.

**Anlegen** (Dialog mit Name, Adresse der Anmeldeseite, „Kopie von“, Sichtbarkeit). „Kopie von“ übernimmt Texte, Logo,
Mailserver und Fußzeile, Abonnenten **nie**. Die Adresse entsteht aus dem Namen und lässt sich vor dem ersten Speichern
ändern. Danach öffnet sich die Bearbeiten-Seite (Entwurf 11).

| | |
|---|---|
| ![Entwurf 5](../bilder/konzept-mehrfach/e05-anlegen-dialog-desktop-hell.png)<br>**Entwurf 5 · Newsletter anlegen, Desktop,** hier beim **zweiten** Newsletter: die gelbe Warnung zum Rückweg erscheint nur dann (Abschnitt 3). Beim ersten Newsletter eines neuen Kunden fehlt sie. | ![Entwurf 6](../bilder/konzept-mehrfach/e06-anlegen-dialog-handy-hell.png)<br>**Entwurf 6 · Newsletter anlegen, Handy,** als Blatt von unten, ein primärer Knopf, darunter „Abbrechen“. |

**Leer und ohne Recht:**

| | | | |
|---|---|---|---|
| ![Entwurf 7](../bilder/konzept-mehrfach/e07-leer-desktop-hell.png)<br>**Entwurf 7 · Noch kein Newsletter, Desktop.** | ![Entwurf 8](../bilder/konzept-mehrfach/e08-leer-handy-hell.png)<br>**Entwurf 8 · Noch kein Newsletter, Handy.** Sagt, warum die Seite leer ist, und bietet „Ersten Newsletter anlegen“. | ![Entwurf 9](../bilder/konzept-mehrfach/e09-ohne-recht-desktop-hell.png)<br>**Entwurf 9 · Nicht freigegeben, Desktop.** | ![Entwurf 10](../bilder/konzept-mehrfach/e10-ohne-recht-handy-hell.png)<br>**Entwurf 10 · Nicht freigegeben, Handy.** Nennt Gruppe und wen man fragt; kein toter Knopf. |

### 4.2 Texte, Aussehen und Website je Newsletter

![Entwurf 11](../bilder/konzept-mehrfach/e11-texte-desktop-hell.png)

**Entwurf 11 · Newsletter bearbeiten, Reiter „Anmeldeseite“, Desktop.** *Hier prüfen:* Reiter Allgemein · Anmeldeseite · Mails ·
Absender & Versand · Website · Zugriff; links die Felder (Logo, Akzentfarbe, Überschrift, Einleitung, Knopf, Einwilligung),
rechts die Vorschau.

**Ein Speichermodell, kein zweites:** Nichts wird beim Tippen gespeichert. Sobald etwas geändert ist, steht oben
„Ungespeicherte Änderungen“; die Vorschau zeigt den neuen Stand schon, die öffentliche Anmeldeseite ändert sich erst
nach **„Änderungen speichern“** (dann sofort, kein Neustart, kein Ausrollen). „Verwerfen“ setzt zurück. Jede
gespeicherte Änderung steht im Protokoll (ohne Adressen). Ein geänderter Einwilligungstext bekommt beim Speichern
eine neue Version (nur Hinweis, kein Zwang).

| | |
|---|---|
| ![Entwurf 12](../bilder/konzept-mehrfach/e12-texte-handy-hell.png)<br>**Entwurf 12 · Texte, Handy.** Felder untereinander, die Vorschau öffnet sich per „Vorschau ansehen“. | ![Entwurf 13](../bilder/konzept-mehrfach/e13-website-desktop-hell.png)<br>**Entwurf 13 · Reiter „Website“, Desktop.** Schlüssel je Newsletter, „Neuen Schlüssel erzeugen“ verlangt erneute Bestätigung (Abschnitt 9.5); leere Felder fallen auf den Kunden zurück. |

### 4.3 Öffentliche Seiten

| | |
|---|---|
| ![Entwurf 14](../bilder/konzept-mehrfach/e14-auswahlseite-handy-hell.png)<br>**Entwurf 14 · Anmeldeseite mit Auswahl, Handy.** Haken je Newsletter, Logo und Farbe aus dem Newsletter, Hinweis auf je eine Bestätigungs-Mail. | ![Entwurf 15](../bilder/konzept-mehrfach/e15-abmeldeseite-handy-hell.png)<br>**Entwurf 15 · Abmeldeseite, Handy.** Nach der Abmeldung von einem Newsletter bietet sie „Auch von allen anderen Newslettern abmelden“. |

Bei genau einem öffentlichen Newsletter sieht die Anmeldeseite aus wie heute (Überschrift, Einleitung, Knopf aus
diesem Newsletter). Ist ein Newsletter vorgewählt (`/anmelden/<kennung>`), steht er angehakt oben, weitere sind
einblendbar. Pflichtfeld: mindestens ein Haken.

### 4.4 Abonnenten in mehreren Listen

![Entwurf 16](../bilder/konzept-mehrfach/e16-abos-desktop-hell.png)

**Entwurf 16 · Eine Person, Tabelle der Abos, Desktop.** *Hier prüfen:* eigener Status und Nachweis je Newsletter,
Aktion in jeder Zeile (Abmelden, Mail erneut senden). Handy: **Entwurf 17** (je Abo eine Karte).

![Entwurf 17](../bilder/konzept-mehrfach/e17-abos-handy-hell.png)

- **Empfängerliste:** Filter Newsletter; Spalte mit Chips „Praxis-Neuigkeiten, Rezepte“. Zählung je Newsletter.
- **Einzelansicht:** „Zu weiterem Newsletter einladen“ löst immer die Bestätigungs-Mail aus (Mitarbeiter setzen nie
  ohne Bestätigung aktiv, Entscheidung vom 8.12.). Abmelden je Abo; wieder anmelden nach einer Abmeldung kann nur die
  Person selbst (Entscheidung vom 8.12., gilt je Abo).
- **Adresswechsel** (bestehend) ändert die Adresse der Person für alle Abos.
- **Import:** Auswahl „In Newsletter“ (ein Ziel je Datei); die Importprüfung zeigt, wie viele schon in diesem
  Newsletter stehen. **Export:** gefiltert nach erlaubten Newslettern.

### 4.5 Versände

Ein Entwurf trägt den Newsletter (Pflicht, nach Freigabe nicht mehr änderbar, wie Mailserver); die Empfängerzahl in der
Freigabe nennt den Newsletter. Die Test-Mail geht an dessen Prüfadressen. Der Assistent (MCP) bekommt den
Parameter `newsletter` (wie `kunde`): gibt es nur einen erlaubten, ist keine Angabe nötig, sonst fragt er nach.
Das bestehende Werkzeug `newsletter_liste` (es listet die Versände) behält seinen Namen (Abwärtskompatibilität);
**neu** kommt `newsletter_uebersicht` für die Newsletter selbst. Was der Assistent kann, kann die Person in der Oberfläche
(Entwurf 1 bis 13), und umgekehrt.

## 5. Rechte je Newsletter

![Entwurf 18](../bilder/konzept-mehrfach/e18-rechte-desktop-hell.png)

**Entwurf 18 · Rechte je Gruppe, Desktop.** *Hier prüfen:* Gruppe wählt Newsletter links, Rechte rechts (mit „exportieren“, „importieren“, „abmelden“, wie im Text), unten ein Satz zur Sichtbarkeit der Empfänger. Handy: **Entwurf 19**.

![Entwurf 19](../bilder/konzept-mehrfach/e19-rechte-handy-hell.png)

**Vorarbeit:** `docs/konzept/mandanten.md` auf `k7/mandanten-stufe2` (Gruppen je Kunde, Superadmin,
`mandant_mitglieder`). Darauf aufbauend, ohne zweites System:

- **Zwei Arten von Rechten.** *Newsletter-Rechte* gelten nur für die der Gruppe zugeordneten Newsletter:
  `kontakte.lesen/anlegen/aendern/abmelden/export` (Abos dieses Newsletters), `versand.lesen/bearbeiten/freigeben`,
  `assistent.lesen/versenden`, `import.ausfuehren`, neu **`newsletter.bearbeiten`** (Texte, Anmeldeseite, Mails,
  Prüfadressen). *Kundenrechte* gelten für den ganzen Kunden: neu **`newsletter.verwalten`** (anlegen, archivieren,
  Sichtbarkeit, Kennung), `mailserver.verwalten`, `kunde.verwalten`, `benutzer.verwalten`, `gruppen.verwalten`,
  `einstellungen.lesen`.
- **Zuordnung:** Tabelle `gruppe_newsletter (group_id, newsletter_id)` plus Schalter `alle_newsletter` an der Gruppe
  (**Vorgabe bei bestehenden und neuen Gruppen: alle**; ein später angelegter Newsletter ist für „alle“-Gruppen
  sofort sichtbar). Wer in mehreren Gruppen ist, bekommt die Vereinigung (je Newsletter die Summe der Rechte der
  Gruppen, die ihn enthalten). Superadmins haben überall alles (Stufe 2 bleibt).
- **Durchsetzung zentral:** Eine Funktion „darf Person P Recht R für Newsletter N?“ im Programm; jede Abfrage der
  Empfänger, Versände, Importe, Exporte, Berichte und jedes MCP-Werkzeug nimmt Newsletter-Filter aus ihr. Es gibt
  keinen Pfad, der Abos ohne Filter liest (Test: Matrixtest je Recht × Newsletter × Person, API und Oberfläche).
- **Sichtbarkeit der Personen:** Wer nur Newsletter A darf, sieht Personen mit Abo in A, dort den Status, **nicht**
  die Abos in B. Die Adresse selbst ist sichtbar, weil sie zu A gehört. Aktionen (abmelden, einladen) nur für
  erlaubte Newsletter.
- **Heute vorhandene Gruppen** („Verwaltung“, „Adresspflege“) bekommen „alle Newsletter“ und das neue Recht
  `newsletter.verwalten` bzw. `newsletter.bearbeiten` nach dem Muster der Migration von `mailserver.verwalten`;
  nichts ändert sich für bestehende Personen.
- **Passkeys, Sitzungen, OAuth-Tokens des Assistenten** erben die Rechte der Person; ein Token sieht nie mehr als die
  Person.

**Stand Stufe E (11.12.2026):** Gebaut sind `gruppe_newsletter` samt Schalter `alle_newsletter` (aus Migration `0021`, die
Vorgabe „alle“ hält den Bestand), die zentrale Prüfung `src/rechte.rs` (`Zugriff`, `Umfang`: je Recht die Menge der
Newsletter, als SQL-Bausteine für Kontakte und Versände), der Gruppenbildschirm mit Newsletter-Auswahl, der
Newsletter-Parameter aller Assistenten-Werkzeuge (`newsletter`: Kennung, Name oder Nummer) und die Empfänger je Newsletter
bei der Freigabe. Ein Objekt außerhalb des Umfangs gibt „nicht gefunden“ (404), nie „verboten“. Der Matrixtest
(`tests/rechte.rs`) prüft je Recht × Newsletter × Person über die HTTP-Schnittstelle und scannt den Quelltext: jede
Abfrage auf `contacts`, `abos`, `campaigns` oder `deliveries` in einer Datei unter `src/` trägt einen Newsletter-Filter oder die Markierung `// nl-frei: Grund`. Bilder der Gruppenansicht: `docs/abnahme/rechte-je-newsletter.md`.
**Stand 17.12.2026 (Karte 90E4E155):** `newsletter.bearbeiten` (Name) und `newsletter.verwalten` (Kennung) sind gebaut,
über `POST /verwaltung/api/newsletter/{id}/name` bzw. `…/kennung` und das Assistenten-Werkzeug `newsletter_aendern`;
Migration `0027` gibt sie den vorhandenen Gruppen. Die übrigen Angaben (Texte, Mails, Prüfadressen, anlegen,
archivieren, Sichtbarkeit) kommen mit Stufe D und hängen an denselben Rechten; die Beschreibungen in `RECHTE` wachsen
dann mit.
**Noch nicht gebaut:** Seite „Newsletter“ und Abos in einem zweiten Newsletter anlegen (Stufe C/D).

## 6. Was Listmonk hat, übernehmen wir, lassen wir weg

Quelle: Dokumentation und ein Wegwerf-Klon (lokal, eigene Container, nur erfundene Daten, nichts ins Netz, am Ende
entfernt): Oberfläche, Einstellungen, Listen, Vorlagen, Rollen und öffentliche Seiten angesehen. **Nur Ideen und
Abläufe**, kein Code, kein Branding, keine Texte.

| Listmonk hat | Übernehmen? | Wie bei uns | Grund |
|---|---|---|---|
| **Listen** (öffentlich/privat, Double/Single-Opt-in, Tags, Beschreibung) | **übernehmen**, angepasst | Newsletter: öffentlich / nur Einladung, immer Double-Opt-in. Keine Tags. | Opt-in je Liste ist rechtlich richtig; Single-Opt-in widerspricht unserer Regel „nie ohne Bestätigung aktiv“. Tags braucht bei wenigen Newslettern niemand. |
| **Abonnent in mehreren Listen**, Status je Listenzugehörigkeit (unconfirmed/confirmed/unsubscribed) | **übernehmen** | Tabelle `abos` | Kern des Auftrags. |
| **Kampagnen** wählen eine oder mehrere Listen | **übernehmen**, eine Liste | Versand gehört einem Newsletter. | Einfacher Bericht und Nachweis; mehrere Ziele ohne Doppelsendung wären später möglich (`deliveries` ist je Person eindeutig). |
| **Vorlagen** (HTML-Rahmen, Kampagne/Transaktion) | **später** | Fußzeile, Logo und Akzentfarbe je Newsletter; der Assistent liefert das komplette HTML. | Ein Vorlagenbaukasten ist viel Oberfläche für kleinen Nutzen; Fußzeile deckt das Impressum, Logo und Farbe den Auftritt. |
| **Rollen**: Nutzerrolle + Listenrolle (je Liste lesen/verwalten) | **übernehmen**, vereinfacht | Gruppe = Rechte + Newsletter-Auswahl in einem | Zwei getrennte Rollen verdoppeln die Pflege; unsere Gruppen tragen schon Rechte. |
| **Öffentliche Anmeldeseite** mit Listenauswahl, Name optional | **übernehmen** | Auswahlseite mit Haken; Name nicht abgefragt | Datensparsamkeit: wir speichern nur die Adresse. |
| **Abmelde-/Einstellungsseite** („Einstellungen verwalten“, alle abmelden, Datenexport, Löschung) | **übernehmen** (Abmelden je Abo + „alle“) | Datenexport/Löschung auf Wunsch weiter über Verwaltung | Eine Seite weniger zu bauen und abzusichern; Anfragen sind selten. |
| **Double-Opt-in-Mail** mit Liste im Text, Wiederholen möglich | **übernehmen** | Bestätigungs-Mail nennt den Newsletter; „Mail erneut senden“ in der Einzelansicht | Nachweis je Newsletter. |
| **Öffentliches Archiv** der Kampagnen, RSS | **weglassen** | – | Kein Auftrag; verändert den Datenschutzrahmen. |
| **Segmente per SQL-Abfrage** | **weglassen** | – | Gefahr: freie SQL-Eingabe; Bedarf unklar. |
| **Bounce-Verwaltung** (IMAP, Webhooks) | **weglassen** | `cleaned` bleibt manuell/über Import | Schon im Konzept „Nicht Teil“ (mandanten.md). |
| **Tracking** (Öffnungen, Klicks) | **weglassen** | – | Datenschutz; Listmonk lässt es abschalten. |
| **Medien-Upload, S3** | **weglassen** | Fotos wie bisher (`fotos`) | Entschieden am 4.12. |
| **Einstellungsseite** (Seitenname, Logo, Absender, Limits je SMTP, Datenschutzoptionen) | **übernehmen** als Muster | Eine Seite je Ebene (Kunde, Newsletter), Speichern wirkt sofort | Zeigt, wie viel Listmonk in die Oberfläche legt: alles außer Datenbank und Adresse. |
| **Mehrere SMTP-Server** | schon vorhanden | Mailserver (Stufe 1) | – |

## 7. Was ist per PWA einstellbar (Liste)

| Einstellung | Ebene | Recht | Heute |
|---|---|---|---|
| Name, Kennung, Beschreibung, Sichtbarkeit, archivieren | Newsletter | `newsletter.verwalten` (anlegen/archivieren), `newsletter.bearbeiten` (Name, Beschreibung) | – (neu) |
| Logo, Akzentfarbe (Vorgabe: Kunde) | Newsletter | `newsletter.bearbeiten` | Akzentfarbe: Umgebung / Kunde; Logo: gibt es nicht |
| Überschrift, Einleitung, Knopf, Thema, Einwilligungstext | Newsletter | `newsletter.bearbeiten` | Umgebung / Kunde (Stufe 2) |
| Bestätigungs-, Willkommens-, Abmelde-Text, Fußzeile | Newsletter | `newsletter.bearbeiten` | fest im Programm |
| Absendername, Antwort an | Newsletter (leer = Mailserver) | `newsletter.bearbeiten` | Mailserver |
| Mailserver (Vorgabe für Versände) | Newsletter | `newsletter.bearbeiten` | je Versand |
| Rückmeldeadresse, Prüfadressen | Newsletter (Vorgabe: Kunde) | `newsletter.bearbeiten` | Umgebung / Kunde |
| Website-Schlüssel, Turnstile-Geheimnis (Vorgabe: Kunde) | Newsletter | `newsletter.bearbeiten`, mit erneuter Bestätigung | Stufe 2: je Kunde |
| Wer darf was an diesem Newsletter | Gruppe | `gruppen.verwalten` | – |
| Mailserver, Zugangsdaten, Grenzen | Kunde | `mailserver.verwalten`, mit erneuter Bestätigung | Stufe 1 |
| Name, Kennung, Vorgaben (Farbe, Logo, Schlüssel, Rückmeldeadresse) | Kunde | `kunde.verwalten` | Stufe 2 |
| Import-Unterordner des Assistenten je Kunde | Kunde | Superadmin | Umgebung |
| Assistent von außen erreichbar (an/aus) | Installation | Superadmin, mit erneuter Bestätigung | Umgebung (`NEWSLETTER_MCP_HTTP`) |
| Erlaubte Foto-Quellen | Installation | Superadmin, mit erneuter Bestätigung | Umgebung |
| Netz des Proxys (erkannt, von Hand überschreibbar) | Installation | Superadmin, mit erneuter Bestätigung | Umgebung (`NEWSLETTER_TRUSTED_PROXIES`) |
| Ausführliches Protokoll (1 Stunde) | Installation | Superadmin | Umgebung (`RUST_LOG`) |
| Personen, Einladungen, Passkeys | Installation/Kunde | `benutzer.verwalten` | besteht |

Die Installations-Einstellungen zeigen **Entwurf 29 (Desktop) und Entwurf 30 (Handy)**.

| | |
|---|---|
| ![Entwurf 29](../bilder/konzept-mehrfach/e29-installation-desktop-hell.png)<br>**Entwurf 29 · Einstellungen der Installation, Desktop.** *Hier prüfen:* was früher in der `.env` stand und jetzt Schalter ist. | ![Entwurf 30](../bilder/konzept-mehrfach/e30-installation-handy-hell.png)<br>**Entwurf 30 · dasselbe auf dem Handy.** |

**Nicht in die Oberfläche** (weil sie die Oberfläche selbst tragen): Datenbank, öffentliche Adresse und Passkey-Domain,
Verschlüsselungsschlüssel. Alles darüber hinaus steht in Abschnitt 8.

## 8. Inventur der `.env` (Karte 6F928B30)

Quelle: `.env.example` (59 Einträge), `deploy/swarm/config-registry.tsv` (61 Namen, davon `DB_PASSWORD` und `DATABASE_URL`
nicht in der Vorlage) und `src/config.rs` (vier weitere Namen: `NEWSLETTER_LISTEN`, `NEWSLETTER_TRUST_PROXY`,
`DATABASE_URL_FILE`, `SMTP_PASS_FILE`). Zusammen **65 Namen**; `NEWSLETTER_REVISION` ist eine Bauangabe und keine Einstellung.
Geheimnisse stehen nie im Klartext in Doku oder Karte; hier nur Namen.

**Maßstab der Karte:** In die `.env` gehört nur, was vor dem ersten Prozess feststeht und was das Programm nicht selbst
wissen oder ableiten kann. Alles andere gehört in die Verwaltung (V), ist fest im Programm oder im Stack (F), entsteht
von selbst (E), ist Zustand eines Skripts statt Einstellung (Z) oder fällt weg (A). **B** = bleibt in der `.env`,
**S** = bleibt, aber nur in Sonderfällen (steht auskommentiert in der Vorlage).

### 8.1 Antwort auf „Warum stelle ich Überschriften per env ein?“

Weil das Programm als **ein Kunde, ein Newsletter** gebaut wurde: Alles, was eine Installation von der anderen
unterschied, ging in die Umgebung. Mit Mailservern (Stufe 1) und Kunden (Stufe 2) ist das überholt; die Texte sind
die letzte Gruppe, die noch dort hängt, und gehören zum Newsletter.

### 8.2 Jede Variable: heute, künftig, Grund

| Variable | Heute (Standard, wo gelesen) | Künftig | Grund |
|---|---|---|---|
| `NEWSLETTER_PUBLIC_URL` | Pflicht; Basis aller Links, der Passkey-Domain und des Assistenten-Wegs | **B** | Ohne sie weiß das Programm nicht, unter welcher Adresse es erreichbar ist; aus der Anfrage ableiten wäre unsicher (Links in Mails, Passkey-Domain). |
| `DB_HOST` | Pflicht (Swarm); leer = mitgelieferte MariaDB (Compose) | **B** | Ohne Datenbank gibt es keine Verwaltung, in der man sie eintragen könnte. |
| `DB_PORT`, `DB_NAME`, `DB_USER` | 3306, `newsletter`, `newsletter` | **B** (nur bei Abweichung) | wie `DB_HOST`; der Standard gilt, wenn nichts steht. |
| `DB_PASSWORD` (Geheimnis) | Pflicht; im Swarm nur als Secret | **B** | wie `DB_HOST`; ein Passwort der Datenbank kann nicht in der Datenbank stehen. |
| `NEWSLETTER_ENCRYPTION_KEY` (Geheimnis) | Pflicht; Schlüssel für die Mailserver-Passwörter | **B** | Darf nie in der Datenbank liegen, die er schützt. |
| `STACK` | `newsletter`; Name des Stacks, daraus die Namen der Secrets | **B** | Das Betriebsskript braucht den Namen, bevor irgendetwas läuft. `COMPOSE_PROJECT_NAME` ist derselbe Wert und entfällt. |
| `NEWSLETTER_SWARM_PORT`, `NEWSLETTER_PORT` | 38090 (Swarm), 8080 (Compose); Host-Port für den Proxy | **S** als ein Name `NEWSLETTER_PORT` | Nur nötig, wenn der Standard auf dem Server belegt ist (zweiter Stack). Zwei Namen für dasselbe waren Altlast. |
| `NEWSLETTER_BACKUP_COMMAND` | leer = `update.sh` fragt nach | **S** | Betrieb des Servers, kein Wert des Programms; die Abfrage von `update.sh` bleibt der Normalweg. |
| `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN` | leer = aus der öffentlichen Adresse | **S** | Normalerweise aus `NEWSLETTER_PUBLIC_URL` abgeleitet. Nur nötig, wenn die Verwaltung unter einer anderen Domain läuft; eine Änderung macht alle Passkeys ungültig und gehört in die Hand des Betreibers. |
| `NEWSLETTER_IMAGE` | `ghcr.io/…/newsletter-rs`; Abbild ohne Tag | **F** | Das Abbild ist das Produkt: fest im Stack (so verlangt es die Karte „fest im Programm“). Wer ein eigenes Abbild braucht, ruft `update.sh --image` auf. |
| `NEWSLETTER_IMAGE_TAG`, `NEWSLETTER_IMAGE_TAG_PREVIOUS`, `NEWSLETTER_MIGRATE_ON_START` | leer; setzt `update.sh` selbst | **Z** | Das ist Zustand, keine Einstellung: `update.sh` merkt ihn sich in einer eigenen Datei (`.stand`), nicht mehr in der `.env`, die ein Mensch pflegt. |
| `NEWSLETTER_REPLICAS` | 1 | **S** (nur Swarm) | Seit 14.12. einstellbar (Karte 538EB068): Zahl der Instanzen des allgemeinen Dienstes `app`; mit bevorzugtem Node ist er der Ersatz auf den übrigen Nodes. Drosselung und Sperre zählen je Replik und beginnen beim Wechsel auf den Ersatz neu; die Grenze für alle setzt das Ratelimit des Proxys, kein gemeinsamer Zähler in der Datenbank. |
| `NEWSLETTER_BEVORZUGTER_NODE` | leer = ein Dienst, der Swarm verteilt frei | **S** (nur Swarm) | Auf diesem Node läuft ein eigener Dienst `app-bevorzugt` mit eigenem Port (Karte 538EB068, Lino 14.12.: der eigene Port bleibt); `app` läuft auf den übrigen Nodes. Der Proxy ruft den bevorzugten Port zuerst, den allgemeinen nur als Ersatz (`backup`). Kein Wächter, kein Docker-Socket. Betrieb des Clusters, kein Wert des Programms. |
| `NEWSLETTER_BEVORZUGT_REPLICAS` | 1 | **S** (nur Swarm) | Zahl der Instanzen von `app-bevorzugt`; wirkt nur mit bevorzugtem Node. |
| `NEWSLETTER_BEVORZUGT_PORT` | 38091 | **S** (nur Swarm) | Host-Port von `app-bevorzugt` (muss sich vom allgemeinen Port `NEWSLETTER_SWARM_PORT`, 38090, unterscheiden); wirkt nur mit bevorzugtem Node. |
| `NEWSLETTER_CPU_LIMIT`, `NEWSLETTER_MEMORY_LIMIT` | 1.0, 256M | **F** | Fest im Stack (Wert hat sich nie geändert). Wer es für einen Sonderfall ändern muss, tut es am laufenden Dienst mit `docker service update`; ein Eintrag in der `.env` verleitet zum Verstellen. |
| `RUST_LOG` | `info` | **F** + **V** | Fest `info`. Für die Fehlersuche gibt es in Entwurf 29 den Schalter „Ausführliches Protokoll“, der sich nach einer Stunde zurückstellt (sonst bleibt ein Server versehentlich im Debug-Modus). |
| `NEWSLETTER_LISTEN` | `0.0.0.0:8080` im Container | **F** | Port im Container; wer ihn ändert, bricht den Healthcheck. Von außen zählt nur `NEWSLETTER_PORT`. |
| `NEWSLETTER_TRUSTED_PROXIES` | leer = keinem Header trauen; dann sieht das Programm hinter einem Proxy nur dessen Adresse, die Drosselung zählt alle Besucher als einen | **E** + **V** | **Proxy-Netz automatisch erkennen:** Das Programm vertraut `X-Forwarded-For` nur, wenn die Verbindung aus einem privaten Netz kommt (Docker-Netz, 10/8, 172.16/12, 192.168/16, Loopback). Kommt sie direkt aus dem Internet, wird die Angabe ignoriert. Erkannt und überschreibbar in Entwurf 29. |
| `NEWSLETTER_ACCENT_COLOR` | `#0054a3`; ganze Installation | **V** je Newsletter (Vorgabe Kunde) | Karte: je Newsletter. Übernahme beim ersten Start in Newsletter 1 und den Kunden. |
| `NEWSLETTER_SIGNUP_HEADING`, `NEWSLETTER_SIGNUP_INTRO`, `NEWSLETTER_SIGNUP_BUTTON`, `NEWSLETTER_TOPIC` | „Newsletter“, Einleitungssatz, „Anmelden“, leer | **V** je Newsletter | Der Anlass der Frage: Texte gehören zum Newsletter. |
| `NEWSLETTER_CONSENT_VERSION` | `2026-12`; von Hand | **V** (von selbst) | Die Version entsteht beim Ändern des Einwilligungstextes (Abschnitt 2). |
| `NEWSLETTER_REPORT_TO`, `NEWSLETTER_MCP_TEST_ADDRESSES` | leer; Berichts- und Prüfadressen | **V** je Newsletter (Vorgabe Kunde) | Personen wechseln, ein Neustart dafür ist falsch. |
| `NEWSLETTER_MCP_HTTP` | `aus`; `an` macht `/mcp` öffentlich | **V** (Superadmin) | Karte: Verwaltung. Schalter in Entwurf 29, mit erneuter Bestätigung und Protokolleintrag; ist er aus, antwortet `/mcp` mit 404. Die Sicherheitsgrenze ist die Bestätigung, nicht der Neustart. |
| `NEWSLETTER_MCP_IMPORT_DIR` | leer = aus; Ordner im Container | **V** je Kunde (Superadmin) | Der Mount-Ordner bleibt Betrieb des Stacks (fest `/import`); welcher Unterordner zu welchem Kunden gehört, ist Verwaltung. |
| `NEWSLETTER_FOTO_QUELLEN` | leer = aus; erlaubte Ursprünge der Chat-Fotos | **V** (Superadmin) | Die Liste ändert sich mit neuen Chat-Anbietern; Sicherheitsbezug (Abruf fremder Adressen) erlaubt nur Superadmins mit erneuter Bestätigung. |
| `NEWSLETTER_WEBSITE_KEY`, `NEWSLETTER_TURNSTILE_SECRET` (Geheimnisse) | Stufe 2: je Kunde in der Datenbank, verschlüsselt; Umgebung nur Übernahme | **V** je Newsletter (Vorgabe Kunde) | Karte: je Newsletter (Entwurf 13). Die Umgebung ist nur die einmalige Quelle für Newsletter 1. |
| `NEWSLETTER_SEND_MAX_ATTEMPTS`, `NEWSLETTER_SEND_POLL_MS` | 4, 5000 ms | **F** | Niemand stellt das im Betrieb. Die Tests setzen sie über einen Testhaken (nur im Testlauf). |
| `NEWSLETTER_TURNSTILE_VERIFY_URL` | Adresse des Turnstile-Dienstes | **F** | Die Adresse des Dienstes ist fest; Tests setzen sie über den Testhaken. |
| `DB_PASSWORD_SECRET`, `ENCRYPTION_KEY_SECRET`, `WEBSITE_KEY_SECRET`, `TURNSTILE_SECRET_SECRET`, `DATABASE_URL_SECRET` | leer = `<STACK>_<Zweck>` | **F** | Namen der Swarm-Secrets folgen immer der Regel `<STACK>_<Zweck>`; eine Umbenennung kam nie vor. Die beiden Website-Secrets entfallen mit der Übernahme. |
| `NEWSLETTER_PLATFORM` | `linux/amd64` | **F** | Das Abbild ist Multi-Arch; Docker wählt selbst. |
| `MARIADB_DATABASE`, `MARIADB_USER` | `newsletter` (mitgelieferte MariaDB, Compose) | **F** | Gleich `DB_NAME` und `DB_USER`; ein zweiter Name für denselben Wert. |
| `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` (Geheimnisse) | von Hand (Compose) | **E** | `setup.sh` erzeugt sie zufällig und legt sie in eine Datei mit Rechten 0600; ein Mensch muss sie nie kennen. |
| `COMPOSE_PROJECT_NAME` | `newsletter` | **F** | Gleich `STACK`. |
| `MAILPIT_UI_PORT` | 8025 | **F** | Nur für Entwicklung und Test (Mailpit); gehört in die Entwicklungs-Datei von Compose, nicht in die Betriebs-`.env`. |
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `SMTP_PASS`, `SMTP_PASS_FILE`, `NEWSLETTER_SEND_PER_MINUTE`, `NEWSLETTER_SEND_PER_HOUR`, `NEWSLETTER_SEND_PER_DAY` | leer; seit Stufe 1 nur einmalige Quelle für den ersten Mailserver | **A** | Entfernen in der Aufräum-Fassung (Abschnitt 3, Schritt 7); bis dahin Warnung im Protokoll. |
| `NEWSLETTER_TRUST_PROXY` | alte Schaltvariable, bricht heute den Start ab | **A** | Eintrag streichen. |
| `DATABASE_URL`, `DATABASE_URL_FILE` | alter Weg, ganze Datenbank-Adresse | **A** | Bleibt nur für den Rückweg auf die vorige Fassung, danach löschen. |

**Ergebnis:** Von 65 Namen bleiben **8 in der `.env`** (`NEWSLETTER_PUBLIC_URL`, `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`,
`DB_PASSWORD`, `NEWSLETTER_ENCRYPTION_KEY`, `STACK`), davon drei nur bei Abweichung vom Standard; dazu **4 nur für
Sonderfälle** (`NEWSLETTER_PORT`, `NEWSLETTER_BACKUP_COMMAND`, `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN`).
Rest: 14 in die Verwaltung, 21 fest im Stack oder Programm oder von selbst entstehend, 3 Zustand der Skripte, 14 Altlast.
Die `.env.example` schrumpft von 59 auf 12 Zeilen; `config-registry.tsv` und `settings.sh` folgen (Test
`scripts/test-deploy-skripte.sh` hält beide gleich). Wo das hier von der Karte abweicht: nirgends; die Karte
nennt rund 8, hier sind es 8 plus 4 Sonderfälle mit Begründung.

### 8.3 Einmalige Übernahme der Altwerte

Wie bei Mailservern (Entscheidung vom 5.12.) und Website-Schlüsseln (7.12.): Beim **ersten Start nach dem Update**,
solange `newsletters.env_uebernommen` leer ist, legt das Programm in einer Transaktion mit Zeilensperre „Newsletter 1“
an und füllt ihn aus den Werten (Überschrift, Einleitung, Knopf, Thema, Einwilligungsversion, Akzentfarbe, Website-Schlüssel,
Turnstile, Rückmeldeadresse, Prüfadressen); am Kunden 1 stehen dieselben Werte als Vorgabe. Ebenso übernimmt es die
Schalter der Installation (`NEWSLETTER_MCP_HTTP`, Foto-Quellen, Proxy-Netz, wenn dort etwas stand). Zeitstempel setzen,
auch wenn nichts in der Umgebung stand. Danach gilt nur noch die Verwaltung; stehen die Werte noch in `.env`, schreibt das
Programm einen Hinweis ins Protokoll („… steht noch in der Umgebung, gilt aber nicht mehr“), nie ein stilles Überschreiben.
**Änderung gegenüber Stufe 2:** Der erste Kunde fällt dort noch dauerhaft auf die Umgebung zurück; das entfällt, sonst ändert
ein alter `.env`-Eintrag weiter still Texte, die jemand in der Verwaltung gesetzt hat. `setup.sh`/`settings.sh` fragen keine
dieser Werte mehr.

## 9. Login wie Fleet (Karte 601B1325)

### 9.1 Ist: Fleet

Fundstellen im Fleet-Repo (nur gelesen): `fleet/ui_auth.py`, `fleet/webauthn_auth.py`, `fleet/totp_crypto.py`,
`fleet/templates/ui/login.html`, `invite.html`, `webauthn_account.html`, Bilder `docs/ui-redesign/login-*.png`, `konto-*.png`.

| Baustein | Fleet |
|---|---|
| **Seite** | Zweispaltig: links Marken-Fläche mit Logo, Slogan und Illustration, unten die Zeile „Einblicke, die Privatsphäre respektieren“; rechts Formular, unten „Geschützter Zugang“. Auf dem Handy nur das Formular. Schritt-Anzeige „1 Anmelden · 2 Bestätigen“. Ohne JavaScript ein Formular mit allen Feldern. |
| **Ablauf** | Benutzername + Passwort (Argon2) → sechsstelliger Code der Authenticator-App (TOTP, Replay-Schutz, ±30 s, Geheimnis AES-GCM verschlüsselt) **oder** Passkey als Alternative („oder ohne Passwort“, „oder anders bestätigen“). Code wird nach der sechsten Ziffer automatisch geprüft, Einfügen geht. |
| **Fehlerzustände** | Immer **ein** Satz („Anmeldung fehlgeschlagen. Bitte Benutzername, Passwort und Bestätigungscode prüfen.“); unbekannter Benutzer kostet dieselbe Zeit wie ein falsches Passwort. Sperre je Adresse (IP) als Hauptschutz, Sperre je Konto als Notbremse mit Alarm. |
| **Einladung** | Link: Passwort wählen + Authenticator einrichten. Erstes Konto per Kommandozeile. |
| **Konto-Seite** | Rolle, Passkeys (Liste, hinzufügen mit Code zur Bestätigung), Zwei-Faktor-Status. |
| **Sitzung** | Neues Token je Anmeldung, nur Hash gespeichert, absolute und Leerlauf-Dauer. |

![Fleet Anmeldung](../bilder/konzept-mehrfach/fleet-login.png)

**Fleet, Schritt 1** (Vorbild für Entwurf 20 und 22).

| | |
|---|---|
| ![Fleet zweiter Schritt, Handy](../bilder/konzept-mehrfach/fleet-login-2fa-handy.png)<br>**Fleet, Schritt 2 auf dem Handy** (Vorbild für Entwurf 23). | ![Fleet Konto, Handy](../bilder/konzept-mehrfach/fleet-konto-handy.png)<br>**Fleet, Konto** (Vorbild für Entwurf 28). |

### 9.2 Ist: Newsletter

![Newsletter Anmeldung heute](../bilder/konzept-mehrfach/newsletter-anmelden-heute-zugeschnitten.png)

**Newsletter heute (Ausschnitt):** eine Karte, „Mit Passkey anmelden“, „Kein Passkey zur Hand?“.

Nur Passkey (Entscheidung vom 4.12., Karte 37B8D811: Passwort-Anmeldung entfernt, kein Benutzername, auffindbare
Schlüssel); Mail-Link für neuen Passkey (60 min, einmalig, Antwort immer gleich); Einladung 48 h; mehrere Passkeys, der
letzte bleibt; Konto-Seite; Sitzung 12 h. Technik: Rust, Svelte, Prüfung im Programm (`src/passkey.rs`,
`frontend/src/verwaltung/Anmelden.svelte`, `Einrichten.svelte`, `seiten/Konto.svelte`).

### 9.3 Soll: die Entwürfe

**Variante A: nur Passkey (Empfehlung, Entscheidung 1 „Nein“).** Fleet-Rahmen, ein Schritt, kein Passwort.

| | |
|---|---|
| ![Entwurf 20](../bilder/konzept-mehrfach/e20-anmelden-passkey-desktop-hell.png)<br>**Entwurf 20 · Variante A, Desktop.** *Hier prüfen:* Fleet-Rahmen mit Logo, Slogan, Illustration; ein primärer Knopf „Mit Passkey anmelden“; darunter der Weg ohne Passkey. Die Schritt-Anzeige entfällt, weil es nur einen Schritt gibt. | ![Entwurf 21](../bilder/konzept-mehrfach/e21-anmelden-passkey-handy-hell.png)<br>**Entwurf 21 · Variante A, Handy.** Nur das Formular, wie bei Fleet. |

**Variante B: Passwort + Authenticator-Code (Entscheidung 1 „Ja“).** So, wie Fleet es zeigt.

| | |
|---|---|
| ![Entwurf 22](../bilder/konzept-mehrfach/e22-anmelden-passwort-desktop-hell.png)<br>**Entwurf 22 · Variante B, Schritt 1, Desktop.** Benutzername, Passwort, „Weiter zur Bestätigung“, Passkey als Alternative. | ![Entwurf 23](../bilder/konzept-mehrfach/e23-anmelden-code-handy-hell.png)<br>**Entwurf 23 · Variante B, Schritt 2, Handy.** Sechs Code-Felder, Passkey als Alternative, Zurück. |

**Fehler und Sperre (beide Varianten gleich).**

| | |
|---|---|
| ![Entwurf 24](../bilder/konzept-mehrfach/e24-fehler-handy-hell.png)<br>**Entwurf 24 · Fehler.** Immer derselbe eine Satz, egal was falsch war (verrät nichts über Konten). Hauptknopf bleibt aktiv. | ![Entwurf 25](../bilder/konzept-mehrfach/e25-gesperrt-handy-hell.png)<br>**Entwurf 25 · Sperre.** Nur **eine** Meldung mit Uhrzeit; der Hauptknopf ist inaktiv und nennt den Grund; der Weg für die Person bleibt offen (Link per E-Mail, gilt auch während der Sperre). |

**Einladung und erste Person.**

| | |
|---|---|
| ![Entwurf 26](../bilder/konzept-mehrfach/e26-einrichten-handy-hell.png)<br>**Entwurf 26 · Einrichtungslink, Handy.** Name und Adresse sind schon eingetragen; ein Knopf „Passkey einrichten“; der Link nennt seine Restzeit. | **Die erste Person über `setup.sh`:** `setup.sh` fragt (wie heute) Adresse, Datenbank und **Name und Adresse der ersten Person** und legt sie als Superadmin an. Am Ende druckt es **einen Einrichtungslink** (60 Minuten gültig, einmalig). Die Person öffnet ihn auf dem Handy oder Rechner und sieht Entwurf 26. Es gibt kein Passwort und kein Anfangspasswort im Terminal. Läuft der Link ab, fordert die Person auf der Anmeldeseite einen neuen per E-Mail an (Entwurf 20, unterer Knopf); ist noch keine Mail eingerichtet, erzeugt `admin.sh anlegen` einen neuen Link (wie heute). Weitere Personen lädt die Verwaltung ein (Link per Mail, 48 Stunden). Mit Variante B kommen in dieser Seite Passwort wählen und Authenticator-Schlüssel (QR) dazu. |

### 9.4 Vergleich und Übernahmeplan

| Baustein | Newsletter heute | Soll (Empfehlung) | Aufwand |
|---|---|---|---|
| Seite zweispaltig, Marken-Fläche mit Logo und Illustration, Handy-Layout, hell/dunkel | schlichte Karte | **übernehmen** (Entwurf 20, 21) | 1,5 Tage |
| Passkey-Knopf, „Kein Passkey zur Hand?“ | ja | bleibt, wandert in den neuen Rahmen | 0,5 |
| Fehlerzustände: ein Satz, Sperre je Adresse + Konto, Alarm | gleiche Antwort für jeden Fehler, Drosselung von Passkey-Versuchen nur teilweise | **übernehmen** (Entwurf 24, 25); Mail an Verwalter bei Kontosperre | 1,5 |
| Konto-Seite im Fleet-Stil (Profil, Passkeys, Geräte) | Konto-Seite vorhanden | Optik angleichen, Geräteliste ergänzen (Entwurf 28) | 1 |
| Einladung/Einrichtung im Fleet-Stil, erste Person | vorhanden | Optik angleichen (Entwurf 26) | 0,5 |
| Erneute Bestätigung bei sensiblen Änderungen | – | **neu** (Abschnitt 9.5, Entwurf 27) | 1 |
| **Passwort + Authenticator-Code (TOTP)** | entfernt am 4.12. | **nur nach Linos Antwort (Entscheidung 1)**, Standard: nicht | +4 bis 5 Tage |
| Passkey allein aus bekannten Netzen | – | entfällt (Passkey ist ohnehin allein genug) | – |

**Anpassungen gegenüber Fleet, einzeln begründet.** Alles andere bleibt wie bei Fleet (Aufbau, Abstände, Schritt-Anzeige, Knopfarten, Fußzeile).

| Fleet | Newsletter | Grund |
|---|---|---|
| Grün | Blau der Newsletter-Verwaltung (`#0054a3`, im Dunkeln heller) | Die Verwaltung ist blau; Fleet-Grün würde die Seite nach dem Anmelden wie eine andere App aussehen lassen. |
| Logo Haus, „thermoctl FLEET“ | Logo Brief, „newsletter VERWALTUNG“ | eigenes Produkt |
| Illustration Wohnhäuser, Slogan „Ihre Liegenschaften …“ | Illustration Briefe mit Häkchen, Slogan „Ihre Newsletter. Ein guter Eindruck. Ein klarer Überblick.“ | gleiche Form, eigener Inhalt |
| Zeile „Einblicke, die Privatsphäre respektieren“ | „Adressen bleiben auf diesem Server“ | passt zu dem, was hier schützenswert ist |
| Fußzeile „Mit Ruhe verwalten“ und „Geschützter Zugang“ | „Alles im Blick“ und „Geschützter Zugang“ | nur der Slogan unterscheidet sich |
| Schritt-Anzeige | bei Variante A ohne (ein Schritt) | eine Anzeige „1 von 1“ wäre Rauschen |

### 9.5 Erneute Bestätigung (Re-Auth) bei sensiblen Änderungen

![Erneute Bestätigung](../bilder/konzept-mehrfach/e27-neu-bestaetigen-desktop-hell.png)

**Entwurf 27 · Erneut bestätigen, Desktop.** *Hier prüfen:* Das Fenster nennt, was geändert wird, und bietet **einen** Knopf („Mit Passkey bestätigen“, bei Variante B zusätzlich Authenticator-Code).

Wer eine Seite hat, die mit gestohlener Sitzung (offenes Handy) Schaden anrichten kann, bestätigt erneut. Die Bestätigung gilt
**5 Minuten** (auch für weitere solche Änderungen), danach fragt das Programm wieder. Sensibel sind: Zugangsdaten
eines Mailservers, Website-Schlüssel und Turnstile, Schalter des Assistenten, Foto-Quellen, Proxy-Netz, Personen,
Gruppen und Passkeys ändern oder entfernen, Export aller Abonnenten. Scheitert die Bestätigung, bleibt die Änderung
ungespeichert und die Seite bleibt offen. Fleet braucht denselben Baustein für „Passwort ändern“ (DE463E28 Teil 3).

### 9.6 Mein Konto, Abgleich mit Fleet (Karte DE463E28)

![Mein Konto](../bilder/konzept-mehrfach/e28-konto-handy-hell.png)

**Entwurf 28 · Mein Konto, Handy.** *Hier prüfen:* Profil (Name, Adresse, Gruppe), Passkeys (hinzufügen, entfernen; der letzte bleibt),
angemeldete Geräte (einzeln oder „Überall außer hier abmelden“).

**Stand des Abgleichs:** Der Kartentext von DE463E28 ließ sich in dieser Sitzung nicht lesen (kein Zugang zum Board). Lesbar war die Übergabe
des Brains vom 9.12. („Teil 3 Mein Konto“): *Passwort ändern (altes Passwort + zweiter Faktor), TOTP neu mit QR, Name/E-Mail, Sitzungen ansehen
und abmelden; Vorbild Todolino „Konto“; sicherheitsrelevant, Re-Auth beachten.* Gegen diesen Text:

| Baustein von Fleet „Mein Konto“ | Newsletter |
|---|---|
| Name und E-Mail ändern | **ja**; E-Mail-Wechsel nur mit Bestätigungsmail an die neue Adresse und erneuter Bestätigung |
| Sitzungen ansehen und abmelden | **ja** (Entwurf 28, „Angemeldete Geräte“) |
| Passkeys verwalten | **ja**, besteht schon |
| Passwort ändern (altes Passwort + zweiter Faktor) | **nur bei Variante B** |
| Authenticator neu einrichten mit QR | **nur bei Variante B** |
| Erneute Bestätigung | gemeinsamer Baustein (9.5) |

**Offen:** Ob Fleet für die Sitzungsliste dieselbe Beschriftung („Angemeldete Geräte“) verwendet und wie lange die erneute
Bestätigung dort gilt, bleibt beim Abgleich durch das Brain **vor Baubeginn**; abweichende Bausteine werden bei Fleet
gebaut, hier nur eingebunden. Fleet ist Python, Newsletter Rust: **Konzepte und Texte werden geteilt, Code nicht.**

## 10. Aufwand und Bau-Reihenfolge

Geschätzt in Arbeitstagen eines Agenten mit Tests (Rust, Svelte, E2E, Bilder hell/dunkel, Update-Probe).

| Stufe | Inhalt | Tage |
|---|---|---|
| **0** | PR #25 (Stufe 2) abnehmen und mergen (Voraussetzung, nicht Teil dieses Aufwands) | – |
| **A** | Login-Optik, Fehlerzustände, Konto, erneute Bestätigung (Abschnitt 9, ohne Passwort/TOTP) | 5,5 |
| **B** | Datenmodell: `newsletters`, `abos`, Migration `0021`, Spiegel, Übernahme, Prüfungen, Update-Probe | 5 |
| **C** | Öffentliche Wege: Auswahlseite, `/anmelden/<kennung>`, Bestätigung/Abmeldung je Abo, Website-Weg + PHP | 4 |
| **D** | Verwaltung: Seite Newsletter, Umschalter, Texte/Mails/Absender/Logo/Website je Newsletter, Empfänger-Abos, Import/Export, Versand | 7 |
| **E** | Rechte je Newsletter (`gruppe_newsletter`, zentrale Prüfung, Matrixtest), MCP-Parameter. **Gebaut am 11.12.2026** (`src/rechte.rs`, `tests/rechte.rs`) | 3 |
| **F** | `.env` verkleinern: Registry, `settings.sh`, `setup.sh`, Proxy-Netz erkennen, Schalter der Installation, Rückzug der Fallbacks, Doku | 3 |
| **Summe** | | **27,5** (mit Passwort + TOTP **32**) |

**Reihenfolge, nicht parallel im selben Zweig, ein Zweig je Stufe, jeweils nach grüner CI und Abnahme in `main`:**
0 → B → E (Rechte brauchen das Modell, bevor die Oberfläche Newsletter anlegen lässt) → C → D → F → A. Begründung: B und E
sind unsichtbar und gefährlich, wenn später gebaut; D erst, wenn Modell und Rechte stehen. A ist unabhängig und kann
jederzeit dazwischen, aber nie im selben Zweig (Tests/Bilder stören sich), F zuletzt, weil es die Übernahmen aus B/D
voraussetzt.

## 11. Offene Entscheidungen für Lino (Empfehlung vorn)

Höchstens fünf. Zu Karte 6F928B30 und zur Ebene von Logo/Farbe/Schlüssel gibt es **keine Abweichung von den Karten**, also keine Frage.

1. **Passwort und Authenticator-Code zurück?** **Empfehlung: Nein** (Entwurf 20/21). Optik und Ablauf von Fleet übernehmen,
   Passkey bleibt der einzige Weg. Die Alternative sieht aus wie Entwurf 22/23. *Widerspruch:* Am 4.12. entschied Lino
   „nur Passkey“, jetzt gefällt ihm der Fleet-Login (der Passwort + Code kennt). Mit „Ja“ kommen 4 bis 5 Tage und wieder erratbare Zugänge dazu.
2. **Begriffe:** **Empfehlung:** In der Oberfläche heißt die Liste **„Newsletter“**, die einzelne Ausgabe **„Versand“**
   (steht schon so im Menü). Alternativ „Liste“ wie Listmonk. Gleich zu klären, weil Texte und Mails es nennen.
3. **Bestätigung je Newsletter?** **Empfehlung: ja,** jede Anmeldung bekommt ihre eigene Bestätigungs-Mail, auch bei
   bekannter Adresse (saubere Einwilligung je Zweck, kein „verrät, ob bekannt“). Alternative: eine schon bestätigte
   Adresse sofort für weitere Newsletter freischalten (bequemer, rechtlich dünner).
4. **Abmelden:** **Empfehlung:** Link meldet **nur diesen Newsletter** ab, die Seite bietet danach „von allen
   abmelden“ (Entwurf 15). Alternative: der Link meldet immer von allen ab.
5. **Rückweg nach dem zweiten Newsletter:** **Empfehlung:** einfacher Rückweg gilt nur bis zum zweiten Newsletter
   (Warnung beim Anlegen, Entwurf 5), danach nur über die Sicherung. Alternative: dauerhaft spiegeln (kostet etwa 2 Tage mehr und
   hält die alten Spalten länger).

**Linos Antworten (10.12.2026, 06:44–06:46, Karte 5E69F4C5):** alle fünf wie empfohlen. 1: Nein, Passkey bleibt der
einzige Weg (Fleet-Optik ja, Passwort und Code nein). 2: „Newsletter“ für die Liste, „Versand“ für die Ausgabe.
3: Bestätigung je Newsletter, auch bei bekannter Adresse. 4: Der Link meldet nur diesen Newsletter ab, die Seite bietet
„von allen abmelden“. 5: Einfacher Rückweg nur bis zum zweiten Newsletter, danach nur über die Sicherung. Am 10.12.
(08:20) hat Lino das Konzept angenommen. Stufe B baut darauf (Abschnitt 3).

Nicht gefragt, sondern festgelegt (folgt den Karten oder ist rückholbar): Archivieren statt Löschen; Absenderadresse bleibt am Mailserver;
Vorlagenbaukasten später; Gruppen „alle Newsletter“ als Vorgabe; **Logo, Akzentfarbe, Website-Schlüssel und Turnstile je Newsletter, mit Vorgabe vom Kunden**
(wie Karte 5E69F4C5); **`.env` nur mit den 8 Start-Einträgen**, Abschnitt 8 (wie Karte 6F928B30); der öffentliche Assistenten-Zugang wird in der Verwaltung geschaltet
(wie die Karte, mit erneuter Bestätigung); der Login übernimmt die Fleet-Optik in Blau.

## 12. Risiken

- **Stufe 2 ist seit dem 10.12. in `main`:** Migration `0021` setzt darauf auf (erledigt).
- **Leaks zwischen Newslettern:** Jede neue Abfrage ohne Filter wäre ein Datenleck; deshalb zentrale Prüfung und
  Matrixtest (Abschnitt 5).
- **Begriff „Newsletter“ im Code und im Assistenten** meint heute die Ausgabe (`newsletter_liste`, `newsletter campaign`);
  Umbenennung nur in der Oberfläche, Namen im Code und in Werkzeugen bleiben aus Abwärtskompatibilität.
- **Migration an einer laufenden Installation:** deshalb Prüfzahlen im Migrationsjob, Sicherung, Update-Probe.
