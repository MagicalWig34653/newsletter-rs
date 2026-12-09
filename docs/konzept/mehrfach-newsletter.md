# Konzept: Mehrere Newsletter in einer Installation, Einstellungen in die Verwaltung, Login wie Fleet

Stand 9.12.2026 · Karten 5E69F4C5 (Mehrere Newsletter), 6F928B30 (`.env` nur für den Start), 601B1325 (Login wie Fleet) ·
nur Konzept, nichts gebaut, nichts ausgerollt

**Linos Worte (9.12.):** „Das Newsletter System soll nicht nur für genau einen Newsletter sein, alles was Sinn macht per
PWA anpassbar.“ · „kann sich da bei Listmonk orientieren“ · „Warum stelle ich da Überschriften per env ein?“ ·
„Der Login von thermoctl-fleet gefällt mir und kann übernommen werden.“

**Kurz:**

1. Neben dem **Kunden** (Mandant) gibt es neu den **Newsletter**: eine Liste mit eigenen Texten, Absender, Zugriffen und
   Abonnenten. Eine Person (eine Adresse) kann in beliebig vielen Newslettern stehen, jede Anmeldung hat ihren
   eigenen Nachweis und ihren eigenen Abmeldelink. Was heute „Newsletter“ heißt (eine einzelne Ausgabe), heißt
   in der Oberfläche **Versand** (steht schon im Menü) und im Code weiter `campaigns`.
2. Der Bestand wird zu **„Newsletter 1“** (Umbenennen möglich). Die Migration fügt nur hinzu, kopiert Anmeldungen
   in die neue Tabelle `abos` und lässt die alten Spalten stehen; der Rückweg ist abgesichert (Abschnitt 3).
3. **Rechte je Newsletter:** Gruppen bekommen eine Auswahl „Alle Newsletter“ oder einzelne; die Versand- und
   Empfängerrechte gelten nur dort.
4. Von rund 65 Einträgen der `.env` bleiben **etwa 35 Start-/Betriebswerte** (davon 8 nur Compose); Texte, Farbe, Rückmeldeadressen,
   Foto-Quellen und Einwilligungsversion wandern in die Verwaltung, der Rest ist Altlast oder wird fest im Code.
5. **Login:** Optik und Ablauf von thermoctl-fleet (zweispaltig, Schritt-Anzeige, Passkey-Knopf, Konto-Seite). Ob
   Passwort und Authenticator-Code zurückkommen, steht im Widerspruch zu Linos Entscheidung vom 4.12. und ist
   Entscheidung 1.

Gesamtaufwand und Reihenfolge: Abschnitt 10. Offene Fragen an Lino: Abschnitt 11.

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

**Wichtig:** Mandanten Stufe 2 (PR #25, `k7/mandanten-stufe2`) ist **nicht** auf `main`. Dieses Konzept baut auf
Stufe 2 auf (Kunde, Superadmin, Kunden-Texte); gebaut wird erst nach deren Merge.

## 2. Zielmodell

```
Kunde (mandanten)                 Akzentfarbe, Website-Schlüssel, Turnstile, Kennung /k/<kennung>/
 ├── Mailserver 1..n              wie heute
 ├── Newsletter 1..n   (neu)      Name, Kennung, Beschreibung, Sichtbarkeit (öffentlich / nur Einladung),
 │    │                           Überschrift, Einleitung, Knopf, Thema, Einwilligungstext + Version,
 │    │                           Texte der Mails, Fußzeile, Mailserver (Vorgabe), Absendername/Antwort-an
 │    │                           (leer = Mailserver), Rückmeldeadresse, Prüfadressen, archiviert_am
 │    ├── Abos (neu)              Person ↔ Newsletter: Status, Einwilligung, Zeitpunkte, Tokens
 │    └── Versände (campaigns)   + newsletter_id; Empfänger = Abos dieses Newsletters
 ├── Kontakte (Person, Adresse)   Adresse, bereinigt/unzustellbar, Adressverlauf (gilt für alle Newsletter)
 └── Gruppen ↔ Newsletter (neu)   „Alle“ oder Auswahl; Rechte gelten dort
```

- **Kunde vs. Newsletter:** Der Kunde trennt Daten und Zugänge (Isolation, wie Stufe 2). Der Newsletter ist eine
  Liste *innerhalb* eines Kunden. Eine Adresse ist je Kunde einmal vorhanden und kann dort mehrere Abos haben;
  zwischen Kunden gibt es weiter nichts Gemeinsames.
- **`abos`:** `contact_id`, `newsletter_id`, `status` (`pending`, `subscribed`, `unsubscribed`), `source`,
  `consent_text_version`, `signup_at`, `confirmed_at`, `unsubscribed_at`, `confirm_token`, `confirm_expires_at`,
  `unsubscribe_token`; eindeutig je (Person, Newsletter). Die Tokens ziehen von `contacts` hierher: Ein
  Abmeldelink in einer Mail meldet **nur diesen Newsletter** ab.
- **`cleaned` (unzustellbar)** bleibt an der Person: eine tote Adresse ist für alle Newsletter tot.
- **Einwilligungsversion** ist keine Hand-Variable mehr: Ändert jemand den Einwilligungstext, vergibt das Programm
  eine neue Version (Zähler); frühere Anmeldungen behalten die ihre.
- **Kennung** (`praxis-neuigkeiten`) ist eindeutig je Kunde, bleibt beim Umbenennen gleich (Links in versandten
  Mails gelten weiter, wie bei Kennungen der Kunden).
- **Nicht übernommen:** ein dritter Baum (Kunde → Marke → Newsletter). Zwei Ebenen reichen für „mehrere
  Newsletter, auch für mehrere Kunden“.

### 2.1 Öffentliche Wege

| Weg | Verhalten |
|---|---|
| `/anmelden` | Nur ein öffentlicher Newsletter: Formular wie heute. Mehrere: **Auswahlseite** mit Haken je Newsletter (Skizze 3). |
| `/anmelden/<newsletter>` | Formular dieses Newsletters, Texte aus seiner Seite (auch als Link für Website und Plakate). Unter `/k/<kunde>/…` für weitere Kunden. |
| Bestätigung | **Je Abo eine eigene Bestätigungs-Mail**, die den Newsletter nennt. Auch wenn die Adresse woanders schon bestätigt ist (Einwilligung gilt je Zweck). Antwort nach außen bleibt immer gleich (verrät nicht, ob die Adresse bekannt ist). |
| Abmeldung | Link in der Ausgabe: „Von *Praxis-Neuigkeiten* abmelden“; die Seite bietet danach „Auch von allen anderen Newslettern abmelden“. One-Click-Header je Abo. |
| Website-Weg | `POST /api/website/anmelden` bekommt das optionale Feld `newsletter` (Kennung, Teil der Signatur); ohne Angabe gilt der Standard-Newsletter des Kunden. `sdk/php` bekommt einen Parameter, bestehende Aufrufer laufen unverändert. |
| Nicht öffentlich | „Nur Einladung“: nicht auf der Auswahlseite, `/anmelden/<kennung>` liefert 404; Anmeldung nur über Einladung durch die Verwaltung (Bestätigung bleibt Pflicht). |

### 2.2 Mails je Newsletter

Bestätigung, Willkommen, Fußzeile (Anschrift/Impressum, Abmeldehinweis) und Betreff-Zusatz sind je Newsletter
einstellbar; leer = Standardtext des Programms (wie heute). Absendername und Antwortadresse dürfen je Newsletter
abweichen, die **Absenderadresse bleibt am Mailserver** (SPF/DKIM hängen an der Domain). Wer eine andere Adresse
braucht, legt einen weiteren Mailserver an und wählt ihn im Newsletter. Die Test-Mail-Regel (Freigabe nur nach
Test-Mail an die Prüfadressen) gilt je Ausgabe unverändert; die Prüfadressen kommen aus dem Newsletter.

## 3. Umzug des Bestands zu „Newsletter 1“

**Prinzip:** Erweitern, umschalten, erst viel später aufräumen (expand / contract). Migration `0021_newsletter.sql`
(Nummer nach Stufe 2 `0020`).

| Schritt | Was passiert | Datenverlust? |
|---|---|---|
| 1. Sicherung | `update.sh` sichert die Datenbank vor der Migration (besteht). Zusätzlich vorher ein Trockenlauf-Bericht „Kunden, Kontakte je Status“. | – |
| 2. Neue Tabellen | `newsletters` (je Kunde ein Eintrag „Newsletter 1“, Standard), `abos`, `gruppe_newsletter`. | nein |
| 3. Kopieren | `INSERT … SELECT` aus `contacts` in `abos` (Status, Nachweise, Zeitpunkte, **Tokens unverändert**, damit alle bereits versandten Links weiter gelten). `campaigns.newsletter_id` wird auf „Newsletter 1“ gesetzt. Gruppen: `gruppe_newsletter` = „Alle“. | nein |
| 4. Texte einmalig | Aus Umgebung/Kunde: Überschrift, Einleitung, Knopf, Thema, Einwilligungsversion, Rückmeldeadresse, Prüfadressen in „Newsletter 1“ (siehe 6.2). Zeitstempel `newsletters.env_uebernommen`; später ändert die Umgebung nichts mehr. | nein |
| 5. Prüfung beim Start | `newsletter migrate` meldet: Zahl `abos` = Zahl `contacts` je Kunde, jede Ausgabe hat einen Newsletter, keine Waise. Weicht etwas ab, bricht der Job ab, bevor die neue Fassung startet. | – |
| 6. Spiegel | Solange es **genau einen** Newsletter je Kunde gibt, schreibt das Programm Statusänderungen **zusätzlich** in die alten Spalten von `contacts`. | – |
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

Skizzen: `docs/bilder/konzept-mehrfach/` (hell und dunkel, Handy und Desktop), Quelle `docs/konzept/mehrfach-skizzen.html`.

### 4.1 Newsletter wählen und anlegen

![Newsletter-Seite](../bilder/konzept-mehrfach/s1-newsletter-liste-hell.png)

*Hier prüfen: Umschalter „Newsletter“ neben „Kunde“; Karte je Newsletter.*

- **Umschalter** in der Kopfleiste erscheint **nur bei mehr als einem Newsletter**. Er wirkt wie der Kundenumschalter:
  die Wahl geht mit jeder Anfrage mit (`X-Newsletter`), jeder Reiter merkt sich seine. „Alle“ ist erlaubt für
  Übersicht und Empfänger; für ein neues Versand-Entwurf wird ein Newsletter gewählt (Vorgabe: der aktive).
- **Seite „Newsletter“** (Bereich Verwaltung): Karten mit Name, Sichtbarkeit, Abonnenten, offene Bestätigungen,
  letzter Versand, Absender. Aktionen: Bearbeiten, Anmeldeseite öffnen/Link kopieren, Archivieren.
- **Anlegen:** Dialog mit Name, „Kopie von“ (Texte, Mailserver und Fußzeile übernehmen, Abonnenten **nie**),
  Sichtbarkeit. Die Kennung entsteht aus dem Namen und lässt sich vor dem ersten Speichern ändern. Danach geht die
  Bearbeiten-Seite auf.
- **Archivieren statt Löschen:** Ein archivierter Newsletter nimmt keine Anmeldungen an, versendet nichts,
  behält Abos, Berichte und Nachweise. Löschen gibt es nur für einen Newsletter **ohne** Abos und Versände.
- **Leer / Fehler / ohne Recht:** Ohne Newsletter (neuer Kunde) sagt die Seite „Noch kein Newsletter. Ohne Newsletter
  nimmt die Anmeldeseite keine Adressen an“ mit Knopf „Ersten Newsletter anlegen“. Ohne Recht: „Nicht freigegeben“.

### 4.2 Texte und Absender je Newsletter

![Newsletter bearbeiten](../bilder/konzept-mehrfach/s2-newsletter-texte-hell.png)

*Hier prüfen: Reiter Allgemein · Anmeldeseite · Mails · Absender & Versand · Zugriff; rechts Vorschau.*

Reiter und Felder sind in Abschnitt 7 aufgelistet. Speichern wirkt sofort (kein Neustart, kein Ausrollen). Jede
Änderung steht im Protokoll (ohne Adressen). Die Vorschau zeigt hell und dunkel. Ein geänderter Einwilligungstext
fragt: „Neue Version anlegen? Bisherige Anmeldungen behalten die alte.“ (nur Hinweis, kein Zwang).

### 4.3 Anmeldeseite mit Auswahl (öffentlich)

![Auswahlseite, Handy](../bilder/konzept-mehrfach/s3-anmelden-auswahl-handy-hell.png)

*Hier prüfen: Haken je Newsletter, Hinweis auf je eine Bestätigungs-Mail.*

Bei genau einem öffentlichen Newsletter sieht die Seite aus wie heute (Überschrift, Einleitung, Knopf aus
diesem Newsletter). Ist ein Newsletter vorgewählt (`/anmelden/<kennung>`), steht er angehakt oben, weitere sind
einblendbar. Pflichtfeld: mindestens ein Haken.

### 4.4 Abonnenten in mehreren Listen

![Empfänger mit Abos](../bilder/konzept-mehrfach/s4-empfaenger-abos-hell.png)

*Hier prüfen: Eine Person, Tabelle der Abos mit eigenem Status und Nachweis je Newsletter.*

- **Empfängerliste:** Filter Newsletter; Spalte mit Chips „Praxis-Neuigkeiten, Rezepte“. Zählung je Newsletter.
- **Einzelansicht:** Abo-Tabelle wie oben; „Zu weiterem Newsletter einladen“ löst immer die Bestätigungs-Mail aus
  (Mitarbeiter setzen nie ohne Bestätigung aktiv, Entscheidung vom 8.12.). Abmelden je Abo; wieder anmelden nach
  einer Abmeldung kann nur die Person selbst (Entscheidung vom 8.12., gilt je Abo).
- **Adresswechsel** (bestehend) ändert die Adresse der Person für alle Abos.
- **Import:** Auswahl „In Newsletter“ (ein Ziel je Datei); die Importprüfung zeigt, wie viele schon in diesem
  Newsletter stehen. **Export:** gefiltert nach erlaubten Newslettern.

### 4.5 Versände

Entwurf trägt den Newsletter (Pflicht, nach Freigabe nicht mehr änderbar, wie Mailserver); die Empfängerzahl in der
Freigabe nennt den Newsletter. Die Test-Mail geht an dessen Prüfadressen. Der Assistent (MCP) bekommt den
Parameter `newsletter` (wie `kunde`): gibt es nur einen erlaubten, ist keine Angabe nötig, sonst fragt er nach.
Neues Werkzeug `newsletter_liste` bleibt Name der Versandliste (Abwärtskompatibilität), daneben `newsletter_uebersicht`
für die Newsletter selbst.

## 5. Rechte je Newsletter

![Zugriff je Newsletter](../bilder/konzept-mehrfach/s5-zugriff-hell.png)

*Hier prüfen: Gruppe wählt Newsletter links, Rechte rechts; unten ein Satz zur Sichtbarkeit der Empfänger.*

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

## 6. Was Listmonk hat, übernehmen wir, lassen wir weg

Quelle: Dokumentation und ein Wegwerf-Klon (lokal, eigene Container, nur erfundene Daten, nichts ins Netz, am Ende
entfernt): Oberfläche, Einstellungen, Listen, Vorlagen, Rollen und öffentliche Seiten angesehen. **Nur Ideen und
Abläufe**, kein Code, kein Branding, keine Texte.

| Listmonk hat | Übernehmen? | Wie bei uns | Grund |
|---|---|---|---|
| **Listen** (öffentlich/privat, Double/Single-Opt-in, Tags, Beschreibung) | **übernehmen**, angepasst | Newsletter: öffentlich / nur Einladung, immer Double-Opt-in. Keine Tags. | Opt-in je Liste ist rechtlich richtig; Single-Opt-in widerspricht unserer Regel „nie ohne Bestätigung aktiv“. Tags braucht bei wenigen Newslettern niemand. |
| **Abonnent in mehreren Listen**, Status je Listenzugehörigkeit (unconfirmed/confirmed/unsubscribed) | **übernehmen** | Tabelle `abos` | Kern des Auftrags. |
| **Kampagnen** wählen eine oder mehrere Listen | **übernehmen**, eine Liste | Versand gehört einem Newsletter. | Einfacher Bericht und Nachweis; mehrere Ziele ohne Doppelsendung wären später möglich (`deliveries` ist je Person eindeutig). |
| **Vorlagen** (HTML-Rahmen, Kampagne/Transaktion) | **später** | Fußzeile und Akzentfarbe je Newsletter; der Assistent liefert das komplette HTML. | Ein Vorlagenbaukasten ist viel Oberfläche für kleinen Nutzen; Fußzeile deckt Impressum. |
| **Rollen**: Nutzerrolle + Listenrolle (je Liste lesen/verwalten) | **übernehmen**, vereinfacht | Gruppe = Rechte + Newsletter-Auswahl in einem | Zwei getrennte Rollen verdoppeln die Pflege; unsere Gruppen tragen schon Rechte. |
| **Öffentliche Anmeldeseite** mit Listenauswahl, Name optional | **übernehmen** | Auswahlseite mit Haken; Name nicht abgefragt | Datensparsamkeit: wir speichern nur die Adresse. |
| **Abmelde-/Einstellungsseite** („Einstellungen verwalten“, alle abmelden, Datenexport, Löschung) | **übernehmen** (Abmelden je Abo + „alle“) | Datenexport/Löschung auf Wunsch weiter über Verwaltung | Eine Seite weniger zu bauen und abzusichern; Anfragen sind selten. |
| **Double-Opt-in-Mail** mit Liste im Text, Wiederholen möglich | **übernehmen** | Bestätigungs-Mail nennt den Newsletter; „Mail erneut senden“ in der Einzelansicht | Nachweis je Newsletter. |
| **Öffentliches Archiv** der Kampagnen, RSS | **weglassen** | – | Kein Auftrag; verändert den Datenschutzrahmen. |
| **Segmente per SQL-Abfrage** | **weglassen** | – | Gefahr: freie SQL-Eingabe; Bedarf unklar. |
| **Bounce-Verwaltung** (IMAP, Webhooks) | **weglassen** | `cleaned` bleibt manuell/über Import | Schon im Konzept „Nicht Teil“ (mandanten.md). |
| **Tracking** (Öffnungen, Klicks) | **weglassen** | – | Datenschutz; Listmonk schaltet es selbst abschaltbar. |
| **Medien-Upload, S3** | **weglassen** | Fotos wie bisher (`fotos`) | Entschieden am 4.12. |
| **Einstellungsseite** (Seitenname, Logo, Absender, Limits je SMTP, Datenschutzoptionen) | **übernehmen** als Muster | Eine Seite je Ebene (Kunde, Newsletter), Speichern wirkt sofort | Zeigt, wie viel Listmonk in die Oberfläche legt: alles außer Datenbank und Adresse. |
| **Mehrere SMTP-Server** | schon vorhanden | Mailserver (Stufe 1) | – |

## 7. Was ist per PWA einstellbar (Liste)

| Einstellung | Ebene | Recht | Heute |
|---|---|---|---|
| Name, Kennung, Beschreibung, Sichtbarkeit, archivieren | Newsletter | `newsletter.verwalten` (anlegen/archivieren), `newsletter.bearbeiten` (Name, Beschreibung) | – (neu) |
| Überschrift, Einleitung, Knopf, Thema, Einwilligungstext | Newsletter | `newsletter.bearbeiten` | Umgebung / Kunde (Stufe 2) |
| Bestätigungs-, Willkommens-, Abmelde-Text, Fußzeile | Newsletter | `newsletter.bearbeiten` | fest im Programm |
| Absendername, Antwort an | Newsletter (leer = Mailserver) | `newsletter.bearbeiten` | Mailserver |
| Mailserver (Vorgabe für Versände) | Newsletter | `newsletter.bearbeiten` | je Versand |
| Rückmeldeadresse, Prüfadressen | Newsletter (Vorgabe: Kunde) | `newsletter.bearbeiten` | Umgebung / Kunde |
| Wer darf was an diesem Newsletter | Gruppe | `gruppen.verwalten` | – |
| Mailserver, Zugangsdaten, Grenzen | Kunde | `mailserver.verwalten` | Stufe 1 |
| Akzentfarbe, Website-Schlüssel, Turnstile-Geheimnis, Kennung, Name des Kunden | Kunde | `kunde.verwalten` | Stufe 2 |
| Erlaubte Foto-Quellen, Import-Unterordner des Assistenten | Kunde | Superadmin (Sicherheit: Abruf fremder Adressen) | Umgebung |
| Assistent: Schalter, Zugang | Installation | **nicht** in der Oberfläche (Start, siehe 8) | Umgebung |
| Personen, Einladungen, Passkeys | Installation/Kunde | `benutzer.verwalten` | besteht |
| Öffentliche Adresse, Datenbank, Image, Ports, Schlüssel | Installation | **nur beim Start** | `.env` |

**Nicht in die Oberfläche** (weil sie die Oberfläche selbst tragen oder Sicherheit öffnen würden): Datenbank,
öffentliche Adresse und Passkey-Domain, Verschlüsselungsschlüssel, der Schalter für den öffentlichen Assistenten-Zugang.

## 8. Inventur der `.env` (Karte 6F928B30)

Quelle: `.env.example`, `deploy/swarm/config-registry.tsv` (63 Schlüssel) und `src/config.rs` (weitere Namen).
Klassen: **S** nur beim Start nötig · **V** in die Verwaltung · **C** fest im Code · **A** Altlast (entfällt).
Geheimnisse stehen nie im Klartext in Doku oder Karte; hier nur Namen.

### 8.1 Antwort auf „Warum stelle ich Überschriften per env ein?“

Weil das Programm als **ein Kunde, ein Newsletter** gebaut wurde: Alles, was eine Installation von der anderen
unterschied, ging in die Umgebung. Mit Mailservern (Stufe 1) und Kunden (Stufe 2) ist das überholt; die Texte sind
die letzte Gruppe, die noch dort hängt, und gehören zum Newsletter.

### 8.2 Einordnung

| Variable | Klasse | Begründung |
|---|---|---|
| `STACK`, `NEWSLETTER_IMAGE`, `NEWSLETTER_IMAGE_TAG`, `…_TAG_PREVIOUS`, `NEWSLETTER_REPLICAS`, `NEWSLETTER_CPU_LIMIT`, `NEWSLETTER_MEMORY_LIMIT`, `NEWSLETTER_SWARM_PORT`, `NEWSLETTER_BACKUP_COMMAND` | S | Betrieb des Stacks; steht vor dem ersten Prozess fest. |
| `NEWSLETTER_MIGRATE_ON_START` | S | Steuerung des Starts (Update/Rückweg). |
| `NEWSLETTER_LISTEN`, `RUST_LOG` | S | Port im Container, Protokollstufe; vor dem Start. |
| `NEWSLETTER_PUBLIC_URL` | S | Basis aller Links und der Passkey-Domain; ohne sie startet nichts sinnvoll. Weitere Kunden haben Pfade `/k/<kennung>/` darunter. |
| `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN` | S | Ableitbar aus der öffentlichen Adresse; nur für Sonderfälle; Änderung macht Passkeys ungültig, gehört in die Betreiberhand. |
| `NEWSLETTER_TRUSTED_PROXIES` | S | Sicherheitsgrenze der Leser-IP; darf keine Oberfläche ändern. |
| `NEWSLETTER_MCP_HTTP` | S | Schaltet einen öffentlichen Zugang ein; Entscheidung des Betreibers vor dem Start. |
| `NEWSLETTER_MCP_IMPORT_DIR` | S (Wurzel) + V (Unterordner je Kunde) | Der Ordner im Container ist ein Mount; welcher Unterordner zu welchem Kunden gehört, ist Verwaltung. |
| `DB_HOST`, `DB_PORT`, `DB_NAME`, `DB_USER`, `DB_PASSWORD` (Secret) | S | Ohne Datenbank gibt es keine Verwaltung. |
| `NEWSLETTER_ENCRYPTION_KEY` (Secret), `…_OLD` (Schlüsselwechsel) | S | Schlüssel zu den Mailserver-Passwörtern; darf nie in der Datenbank liegen, die er schützt. |
| `DB_PASSWORD_SECRET`, `ENCRYPTION_KEY_SECRET`, `WEBSITE_KEY_SECRET`, `TURNSTILE_SECRET_SECRET` | S | Namen der Swarm-Secrets. Die letzten beiden entfallen mit der Übernahme (unten). |
| `COMPOSE_PROJECT_NAME`, `NEWSLETTER_PLATFORM`, `NEWSLETTER_PORT`, `MAILPIT_UI_PORT`, `MARIADB_DATABASE`, `MARIADB_USER`, `MARIADB_PASSWORD`, `MARIADB_ROOT_PASSWORD` | S | Nur der Compose-Weg; Betrieb. |
| `NEWSLETTER_ACCENT_COLOR` | V | Je Kunde (Stufe 2 hat das Feld; die Umgebung ist nur noch Übernahmequelle). |
| `NEWSLETTER_SIGNUP_HEADING`, `NEWSLETTER_SIGNUP_INTRO`, `NEWSLETTER_SIGNUP_BUTTON`, `NEWSLETTER_TOPIC` | V | Je Newsletter; der Anlass der Frage. |
| `NEWSLETTER_CONSENT_VERSION` | V | Je Newsletter, nicht mehr von Hand: Version entsteht beim Ändern des Einwilligungstextes. |
| `NEWSLETTER_REPORT_TO`, `NEWSLETTER_MCP_TEST_ADDRESSES` | V | Je Newsletter (Vorgabe Kunde); Personen wechseln, ein Neustart dafür ist falsch. |
| `NEWSLETTER_FOTO_QUELLEN` | V (Superadmin) | Je Kunde; die Liste ändert sich mit neuen Chat-Anbietern, Sicherheitsbezug erlaubt nur Superadmins. |
| `NEWSLETTER_WEBSITE_KEY`, `NEWSLETTER_TURNSTILE_SECRET` | V | Seit Stufe 2 je Kunde in der Datenbank (verschlüsselt); Umgebung nur einmalige Übernahme. |
| `NEWSLETTER_SEND_MAX_ATTEMPTS`, `NEWSLETTER_SEND_POLL_MS` | C | Standard 4 und 5000 ms; niemand stellt das im Betrieb. Die Tests setzen sie über einen Testhaken (nur im Testlauf, nicht in `.env.example`). |
| `NEWSLETTER_TURNSTILE_VERIFY_URL` | C | Adresse des Dienstes ist fest; Tests setzen sie über den Testhaken. |
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `NEWSLETTER_SEND_PER_MINUTE/HOUR/DAY`, `SMTP_PASS`, `SMTP_PASS_FILE`, `SMTP_PASS`-Secret | A (nach Übernahme) | Seit Stufe 1 einmalige Quelle für den ersten Mailserver; Entfernen in der Aufräum-Fassung (3, Schritt 7), vorher Warnung im Log. |
| `NEWSLETTER_TRUST_PROXY` | A | Alte Schaltvariable, bricht heute schon den Start ab; Eintrag streichen. |
| `DATABASE_URL`, `DATABASE_URL_FILE`, `DATABASE_URL_SECRET` | A | Alter Weg; bleibt nur für den Rückweg auf die vorige Fassung, danach löschen. |

Ergebnis (66 Namen, Doppelnennungen wie `*_FILE` mitgezählt): S 37, V 11, C 3, A 15; von den Start-Werten sind 8 reine
Compose-Werte, 2 Secret-Namen entfallen mit der Übernahme. Die `.env.example` schrumpft von 63 auf etwa 35 Einträge; `config-registry.tsv` und `settings.sh`
folgen (Test `scripts/test-deploy-skripte.sh` hält beide gleich).

### 8.3 Einmalige Übernahme der Altwerte

Wie bei Mailservern (Entscheidung vom 5.12.) und Website-Schlüsseln (7.12.): Beim **ersten Start nach dem Update**,
solange `newsletters.env_uebernommen` leer ist, legt das Programm in einer Transaktion mit Zeilensperre „Newsletter 1“
an und füllt ihn aus den Werten (Überschrift, Einleitung, Knopf, Thema, Einwilligungsversion, Rückmeldeadresse,
Prüfadressen), am Kunden 1 die Akzentfarbe. Zeitstempel setzen, auch wenn nichts in der Umgebung stand. Danach gilt nur
noch die Verwaltung; stehen die Werte noch in `.env`, schreibt das Programm einen Hinweis ins Protokoll („… steht noch
in der Umgebung, gilt aber nicht mehr“), nie ein stilles Überschreiben. **Änderung gegenüber Stufe 2:** Der erste
Kunde fällt dort noch dauerhaft auf die Umgebung zurück; das entfällt, sonst ändert ein alter `.env`-Eintrag weiter
still Texte, die jemand in der Verwaltung gesetzt hat. `setup.sh`/`settings.sh` fragen keine dieser Werte mehr.

## 9. Login wie Fleet (Karte 601B1325)

### 9.1 Ist: Fleet

Fundstellen im Fleet-Repo (nur gelesen): `fleet/ui_auth.py`, `fleet/webauthn_auth.py`, `fleet/totp_crypto.py`,
`fleet/templates/ui/login.html`, `invite.html`, `webauthn_account.html`, Bilder `docs/ui-redesign/login-*.png`, `konto-*.png`.

| Baustein | Fleet |
|---|---|
| **Seite** | Zweispaltig: links Marken-Fläche mit Slogan und Illustration, rechts Formular. Auf dem Handy nur das Formular. Schritt-Anzeige „1 Anmelden · 2 Bestätigen“. Ohne JavaScript ein Formular mit allen Feldern. |
| **Ablauf** | Benutzername + Passwort (Argon2) → sechsstelliger Code der Authenticator-App (TOTP, Replay-Schutz, ±30 s, Geheimnis AES-GCM verschlüsselt) **oder** Passkey als Alternative („oder ohne Passwort“, „oder anders bestätigen“); optional Passkey allein aus bekannten Netzen. Code wird nach der sechsten Ziffer automatisch geprüft, Einfügen geht. |
| **Fehlerzustände** | Immer **ein** Satz („Anmeldung fehlgeschlagen. Bitte Benutzername, Passwort und Bestätigungscode prüfen.“); unbekannter Benutzer kostet dieselbe Zeit wie ein falsches Passwort. Sperre je Adresse (IP) als Hauptschutz, Sperre je Konto als Notbremse mit Alarm; Fenster und Dauer einstellbar. |
| **Einladung** | Link: Passwort wählen + Authenticator einrichten (Schlüssel/QR, Code zur Bestätigung). Erstes Konto per Kommandozeile. |
| **Konto-Seite** | Rolle, Passkeys (Liste, hinzufügen mit Code zur Bestätigung), Zwei-Faktor-Status. |
| **Sitzung** | Neues Token je Anmeldung, nur Hash gespeichert, absolute und Leerlauf-Dauer. |

![Fleet Anmeldung](../bilder/konzept-mehrfach/fleet-login.png)

*Fleet, Schritt 1: Benutzername, Passwort, Passkey als Alternative.*

![Fleet zweiter Schritt, Handy](../bilder/konzept-mehrfach/fleet-login-2fa-handy.png)

*Fleet, Schritt 2 auf dem Handy: Code-Felder, Passkey als Alternative, Zurück.*

![Fleet Konto, Handy](../bilder/konzept-mehrfach/fleet-konto-handy.png)

*Fleet, Konto: Rolle, Passkeys, Zwei-Faktor.*

### 9.2 Ist: Newsletter

![Newsletter Anmeldung heute](../bilder/konzept-mehrfach/newsletter-anmelden-heute.png)

*Heute: eine Karte, „Mit Passkey anmelden“, „Kein Passkey zur Hand?“.*

Nur Passkey (Entscheidung vom 4.12., Karte 37B8D811: Passwort-Anmeldung entfernt, kein Benutzername, auffindbare
Schlüssel); Mail-Link für neuen Passkey (60 min, einmalig, Antwort immer gleich); Einladung 48 h; mehrere Passkeys, der
letzte bleibt; Konto-Seite; Sitzung 12 h. Technik: Rust, Svelte, Prüfung im Programm (`src/passkey.rs`,
`frontend/src/verwaltung/Anmelden.svelte`, `Einrichten.svelte`, `seiten/Konto.svelte`).

### 9.3 Vergleich und Übernahmeplan

| Baustein | Newsletter heute | Soll (Empfehlung) | Aufwand |
|---|---|---|---|
| Seite zweispaltig, Marken-Fläche, Schritt-Anzeige, Handy-Layout, hell/dunkel | schlichte Karte | **übernehmen** (Optik/Ablauf, Texte für Newsletter) | 1,5 Tage |
| Passkey-Knopf, „Kein Passkey zur Hand?“ | ja | bleibt, wandert in den neuen Rahmen | 0,5 |
| Fehlerzustände: ein Satz, Sperre je Adresse + Konto, Alarm | gleiche Antwort für jeden Fehler, Drosselung von Passkey-Versuchen nur teilweise | **übernehmen**: Sperre je IP und Konto, Hinweis „zu viele Versuche“, Mail an Verwalter bei Kontosperre | 1,5 |
| Konto-Seite im Fleet-Stil (Karten Rolle/Passkeys) | Konto-Seite vorhanden | Optik angleichen | 0,5 |
| Einladung/Einrichtung im Fleet-Stil | vorhanden | Optik angleichen, Text wie Fleet | 0,5 |
| **Passwort + Authenticator-Code (TOTP)** | entfernt am 4.12. | **nur nach Linos Antwort (Entscheidung 1)**, Standard: nicht | +4 bis 5 Tage |
| Passkey allein aus bekannten Netzen | – | entfällt (Passkey ist ohnehin allein genug) | – |

**Gemeinsame Konto-Bausteine mit Fleet-Karte DE463E28:** Der Auftrag verlangt, sie dort **nicht doppelt** zu konzipieren.
Der Kartentext von DE463E28 war in dieser Sitzung nicht lesbar (kein Zugang zum Board). Daher hier nur die
Bausteine, die beide Produkte teilen müssen, als Vorschlag zum Abgleich: (1) Sperre je IP und Konto mit Alarm,
(2) Passkey-Verwaltung auf der Konto-Seite, (3) TOTP-Verschlüsselung und Replay-Schutz **falls** Entscheidung 1 „ja“,
(4) Einladungs- und Einrichtungsablauf, (5) Seitenrahmen der Anmeldung. Der Abgleich mit DE463E28 ist vor Baubeginn
Aufgabe des Brains; abweichende Bausteine werden dort gebaut, hier nur eingebunden. Fleet ist Python, Newsletter Rust:
**Konzepte und Texte werden geteilt, Code nicht.**

## 10. Aufwand und Bau-Reihenfolge

Geschätzt in Arbeitstagen eines Agenten mit Tests (Rust, Svelte, E2E, Bilder hell/dunkel, Update-Probe).

| Stufe | Inhalt | Tage |
|---|---|---|
| **0** | PR #25 (Stufe 2) abnehmen und mergen (Voraussetzung, nicht Teil dieses Aufwands) | – |
| **A** | Login-Optik und Fehlerzustände (Abschnitt 9.3, ohne Passwort/TOTP) | 4,5 |
| **B** | Datenmodell: `newsletters`, `abos`, Migration `0021`, Spiegel, Übernahme, Prüfungen, Update-Probe | 5 |
| **C** | Öffentliche Wege: Auswahlseite, `/anmelden/<kennung>`, Bestätigung/Abmeldung je Abo, Website-Weg + PHP | 4 |
| **D** | Verwaltung: Seite Newsletter, Umschalter, Texte/Mails/Absender je Newsletter, Empfänger-Abos, Import/Export, Versand | 6 |
| **E** | Rechte je Newsletter (`gruppe_newsletter`, zentrale Prüfung, Matrixtest), MCP-Parameter | 3 |
| **F** | `.env` verkleinern: Registry, `settings.sh`, `setup.sh`, Rückzug der Umgebungs-Fallbacks, Doku | 2 |
| **Summe** | | **24,5** (mit Passwort + TOTP **29**) |

**Reihenfolge, nicht parallel im selben Zweig, ein Zweig je Stufe, jeweils nach grüner CI und Abnahme in `main`:**
0 → B → E (Rechte brauchen das Modell, bevor Oberfläche Newsletter anlegen lässt) → C → D → F → A. Begründung: B und E
sind unsichtbar und gefährlich, wenn später gebaut; D erst, wenn Modell und Rechte stehen. A ist unabhängig und kann
jederzeit dazwischen, aber nie im selben Zweig (Tests/Bilder stören sich), F zuletzt, weil es die Übernahmen aus B/D
voraussetzt.

## 11. Offene Entscheidungen für Lino (Empfehlung vorn)

1. **Passwort und Authenticator-Code zurück?** **Empfehlung: Nein.** Optik und Ablauf von Fleet übernehmen, Passkey
   bleibt der einzige Weg. *Widerspruch:* Am 4.12. entschied Lino „nur Passkey“, jetzt gefällt ihm der Fleet-Login (der
   Passwort + Code kennt). Mit „Ja“ kommen 4 bis 5 Tage und wieder erratbare Zugänge dazu.
2. **Begriffe:** **Empfehlung:** In der Oberfläche heißt die Liste **„Newsletter“**, die einzelne Ausgabe **„Versand“**
   (steht schon so im Menü). Alternativ „Liste“ wie Listmonk. Gleich zu klären, weil Texte und Mails es nennen.
3. **Bestätigung je Newsletter?** **Empfehlung: ja,** jede Anmeldung bekommt ihre eigene Bestätigungs-Mail, auch bei
   bekannter Adresse (saubere Einwilligung je Zweck, kein „verrät, ob bekannt“). Alternative: eine schon bestätigte
   Adresse sofort für weitere Newsletter freischalten (bequemer, rechtlich dünner).
4. **Abmelden:** **Empfehlung:** Link meldet **nur diesen Newsletter** ab, die Seite bietet danach „von allen
   abmelden“. Alternative: der Link meldet immer von allen ab.
5. **Rückweg nach dem zweiten Newsletter:** **Empfehlung:** einfacher Rückweg gilt nur bis zum zweiten Newsletter
   (Warnung beim Anlegen), danach nur über die Sicherung. Alternative: dauerhaft spiegeln (kostet etwa 2 Tage mehr und
   hält die alten Spalten länger).

Nicht gefragt, sondern festgelegt: Archivieren statt Löschen; Absenderadresse bleibt am Mailserver; Vorlagen später;
Gruppen „alle Newsletter“ als Vorgabe; `NEWSLETTER_MCP_HTTP` bleibt Startwert.

## 12. Risiken

- **Stufe 2 noch nicht in `main`:** Migration `0021` und Rechte hängen daran.
- **Leaks zwischen Newslettern:** Jede neue Abfrage ohne Filter wäre ein Datenleck; deshalb zentrale Prüfung und
  Matrixtest (Abschnitt 5).
- **Begriff „Newsletter“ im Code und im Assistenten** meint heute die Ausgabe (`newsletter_liste`, `newsletter campaign`);
  Umbenennung nur in der Oberfläche, Namen im Code und in Werkzeugen bleiben aus Abwärtskompatibilität.
- **Migration an einer laufenden Installation:** deshalb Prüfzahlen im Migrationsjob, Sicherung, Update-Probe.
