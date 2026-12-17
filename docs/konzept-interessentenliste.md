# Konzept: Tags und Interessentenliste (Karte 1214D1B3)

Stand main `2302561`. Anlass: Leser fragen, ob es schon Karten für eine Veranstaltung gibt. Auf der Website soll man
sich dafür vormerken können (zweites Double-Opt-in). Das Formular gehört **der Website und läuft über das PHP-SDK**;
das Newslettersystem bekommt keine eigene Formularseite, nur die Schnittstelle. Einwilligungs- und Formulartexte werden
hier **nicht** geschrieben (kommt laut Lino erst morgen, auf der Website). Das Ergebnis ist **nur ein Tag an der Adresse**.
Beispielwerte hier: Tag „Kartenverkauf“, Kennung `kartenverkauf`.

## 1. Entscheidungen auf einen Blick

| Frage | Entscheidung | Grund |
|---|---|---|
| Bekommen Vorgemerkte den Newsletter? | Nein. Kein Häkchen „auch Newsletter“. | Eigene Einwilligung; Auftrag sagt „nur einen Tag“. |
| Wann entsteht ein Empfänger? | Erst beim Bestätigen. Vorher nur eine Zeile in `tag_anmeldungen`. | Offene Newsletter-Anmeldungen und deren Token bleiben unberührt. |
| Status neuer Adressen | Neuer Status `ohne` (Anzeige „kein Newsletter“) | `pending`/`unsubscribed` wären falsch und verfälschten Zahlen. |
| Tags gelten | je Kunde (`mandant_id`) | Empfänger sind je Kunde eindeutig. |
| Was nennt Website/SDK/MCP? | unveränderliche `kennung` | Umbenennen bricht die Website nicht. |
| Versand an einen Tag (Shop-Eröffnung) | Vorgesehen, Skizze in Abschnitt 11. Bau bis 18.12. 09:00 nur, wenn nach A und B Zeit bleibt, sonst Folgekarte. | Lino 17.12.: zweite, eigene Mail, wenn der Shop eröffnet ist. |
| Wo ist das Formular? | Nur auf der Website (PHP-SDK). Keine Formularseite, kein öffentlicher Anmelde-Endpunkt ohne Signatur. | Lino 17.12. 21:11. |
| Woher kommt der Einwilligungstext? | Der Aufrufer schickt Version (Pflicht) und Wortlaut (optional); beides wird protokolliert. Kein Standardtext. | Lino 17.12. 21:11. |
| Tags anlegen per MCP | nein, nur lesen und setzen | So beauftragt. |

## 2. Datenmodell – `migrations/0028_tags.sql` (nur Hinzufügen)

```sql
CREATE TABLE tags (
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,           -- FK mandanten
  kennung VARCHAR(40) NOT NULL,                  -- [a-z0-9-]
  name VARCHAR(100) NOT NULL,
  mail_betreff VARCHAR(200) NULL,                -- Bestätigungs-Mail; NULL = neutraler Platzhalter
  mail_text VARCHAR(2000) NULL,
  created_at DATETIME(3) NOT NULL DEFAULT CURRENT_TIMESTAMP(3),
  UNIQUE KEY (mandant_id, kennung), UNIQUE KEY (mandant_id, name));

CREATE TABLE contact_tags (
  contact_id BIGINT UNSIGNED NOT NULL,           -- FK contacts ON DELETE CASCADE
  tag_id BIGINT UNSIGNED NOT NULL,               -- FK tags ON DELETE CASCADE
  seit DATETIME(3) NOT NULL,
  herkunft VARCHAR(16) NOT NULL,                 -- 'formular' | 'verwaltung' | 'assistent'
  PRIMARY KEY (contact_id, tag_id), KEY (tag_id));

CREATE TABLE tag_anmeldungen (                    -- offene Anfragen und Einwilligungsprotokoll
  id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY,
  mandant_id BIGINT UNSIGNED NOT NULL,
  tag_id BIGINT UNSIGNED NULL,                   -- FK tags ON DELETE SET NULL
  tag_name VARCHAR(100) NOT NULL,
  contact_id BIGINT UNSIGNED NULL,               -- FK contacts ON DELETE CASCADE
  email VARCHAR(254) COLLATE utf8mb4_bin NOT NULL,
  email_norm VARCHAR(254) COLLATE utf8mb4_bin AS (LOWER(email)) STORED,
  offen TINYINT NULL,                            -- 1 bis zur Bestätigung, dann NULL
  token CHAR(43) CHARACTER SET ascii COLLATE ascii_bin NOT NULL UNIQUE,
  einwilligung_version VARCHAR(64) NOT NULL,     -- vom Aufrufer
  einwilligung_text VARCHAR(1000) NULL,          -- vom Aufrufer, falls mitgeschickt
  quelle VARCHAR(64) NOT NULL,
  signup_at DATETIME(3) NOT NULL, signup_ip VARCHAR(45) NULL,
  expires_at DATETIME(3) NOT NULL,
  confirmed_at DATETIME(3) NULL, confirm_ip VARCHAR(45) NULL,
  widerrufen_at DATETIME(3) NULL,
  UNIQUE KEY (tag_id, email_norm, offen));
```

Dazu `contacts_status` und `abos_status` je um `'ohne'` erweitern (Muster: DROP/ADD CONSTRAINT wie beim Status
`cleaned`). `abos` muss `ohne` zulassen, weil der Abgleich jeden Kontakt spiegelt – auch im vorigen Abbild nach
einem Rückweg. `KOPIE` in `src/newsletter.rs` bleibt unverändert. Damit sehen Personen mit Rechten nur auf
Newsletter 1 auch die Vorgemerkten.

**Was `ohne` im Bestandscode bedeutet** (je ein Test):

- Versand: unverändert nur `subscribed`. Vorgemerkte bekommen nie einen Newsletter.
- Newsletter-Anmeldung: normaler Double-Opt-in, danach `subscribed`, Tags bleiben.
- Verwaltung „Empfänger hinzufügen“ und Mailchimp-Import: `ohne` wie „noch nicht angemeldet“ behandeln (Bestätigungs-Mail
  bzw. Status aus der Datei), keine zweite Zeile.
- Abmeldelink anfordern: keine Mail bei `ohne` (es gibt kein Abo).
- Adresse ändern: abgelehnt mit „Diese Adresse ist nur vorgemerkt. Die Person kann sich mit der neuen Adresse selbst vormerken.“
- Newsletter abmelden entfernt **keine** Tags; Vormerkung widerrufen ändert **nicht** den Newsletter-Status.

## 3. Ablauf Vormerkung (Double-Opt-in)

1. Nur `POST /api/website/interesse` (signiert, vom PHP-SDK): Felder wie `/api/website/anmelden` plus `tag`,
   `einwilligung_version` (Pflicht, 1–64 Zeichen) und `einwilligung_text` (optional, bis 1000). Gleiche Prüfungen:
   Signatur, Turnstile, Drossel, Honeypot, Mail-Grenze; `einwilligung` muss `true` sein; fehlende Version: 422.
   Unbekannter Tag: 404. Ein Schalter je Tag ist nicht nötig: nur wer den Website-Schlüssel hat, kommt durch.
   `/api/website/anmelden` lehnt Anfragen **mit** Feld `tag` ab (400), damit eine signierte Vormerkung nie als
   Newsletter-Anmeldung eingespielt werden kann.
2. Antwort immer `{"ergebnis":"danke"}`. Hat die Adresse den Tag schon: keine Mail. Sonst offene Zeile anlegen oder
   erneuern (neuer Token, neue Version und Wortlaut); innerhalb des bestehenden Mindestabstands zweier Bestätigungs-Mails: nichts.
   Nebenbei offene Zeilen löschen, die seit 30 Tagen abgelaufen sind.
3. Bestätigungs-Mail, Absender und Gestaltung des Kunden. Nur neutrale Platzhalter, je Tag anpassbar (`mail_betreff`,
   `mail_text`; Ersetzungen `{{tag}}`, `{{kunde}}`):
   Betreff `Bitte bestätigen: {{tag}}`, Text `Bitte bestätigen Sie Ihren Eintrag „{{tag}}“. Wenn Sie das nicht waren,
   müssen Sie nichts tun.` Darunter hängt das Programm immer die Links „Bestätigen“ und „Austragen“ an.
4. `/vormerkung/bestaetigen?token=` zeigt einen Knopf (GET ändert nichts, `POST /api/interesse/bestaetigen`
   bestätigt – wie beim Newsletter). In einer Transaktion: Kontakt je `(mandant_id, email_norm)` suchen, sonst mit
   `status='ohne'`, `signup_at/ip`, `source` anlegen (Doppelklick und Parallelfälle: `INSERT … ON DUPLICATE KEY UPDATE
   id=id`); **bestehender Kontakt: kein Feld ändert sich**, auch nicht bei `unsubscribed` oder `cleaned`. Dann
   `contact_tags` (INSERT IGNORE), Zeile mit `confirmed_at`, `confirm_ip`, `contact_id`, `offen=NULL`,
   `abo_abgleichen`. Zweiter Aufruf: wieder Erfolg. Abgelaufen: „Dieser Link ist abgelaufen.“
5. `/vormerkung/abmelden?token=` (gleicher Token, läuft nicht ab), Knopf „Austragen“: entfernt den Tag,
   setzt `widerrufen_at`. Kontakt und Protokoll bleiben als Nachweis (wie bei Abgemeldeten).

Alle Links mit `kunde.basis(…)`, also auch unter `/k/<kennung>/`.

Die Seiten aus Schritt 4 und 5 sind keine Formularseiten, sondern die Ziele der Mail-Links (wie beim Newsletter).

**Protokoll:** öffentliche Schritte stehen in `tag_anmeldungen` (Version, ggf. Wortlaut, Zeit, IP, Quelle, Bestätigung, Widerruf),
sichtbar auf der Empfänger-Seite. Verwaltungs- und Assistenten-Aktionen (Tag anlegen/ändern/löschen, setzen/entfernen)
in `audit_log`. Von Hand gesetzte Tags verschicken keine Mail und erzeugen keinen Einwilligungsnachweis (Herkunft
sichtbar).

## 4. Rechte (keine neuen)

| Aktion | Recht |
|---|---|
| Tags anlegen, umbenennen, löschen, Mail-Text ändern | `newsletter.verwalten` (Kundenrecht) |
| Tags sehen, nach Tag filtern | `kontakte.lesen` |
| Tag bei Empfänger setzen/entfernen | `kontakte.aendern` (+ `kontakt_gate`) |
| Export | `kontakte.export` |

Zahlen und Listen immer mit dem `Umfang`-Filter. Öffentliche Abfragen tragen `// nl-frei:`; `tests/rechte.rs` bekommt
die neuen Routen.

## 5. API (Vertrag zwischen beiden Strängen)

| Route | Inhalt |
|---|---|
| `GET /verwaltung/api/tags` | `[{id,kennung,name,mail_betreff,mail_text,anzahl}]` |
| `POST /verwaltung/api/tags` | `{name,kennung?}`; Kennung sonst aus dem Namen |
| `POST /verwaltung/api/tags/{id}` | `{name,mail_betreff,mail_text}` |
| `POST /verwaltung/api/tags/{id}/loeschen` | – |
| `POST /verwaltung/api/empfaenger/{id}/tags` | `{tag_id,aktiv}` |
| bestehend: Empfänger-Liste und `empfaenger.csv` | neuer Parameter `tag=<id>`, Status `ohne` (Filterwert `ohne`); Zeilen mit `tags:[{id,name}]` |
| bestehend: Empfänger einzeln | dazu `tags:[{id,name,seit,herkunft}]`, `vormerkungen:[{tag_name,signup_at,confirmed_at,widerrufen_at,quelle,einwilligung_version,einwilligung_text}]` |
| `POST /api/website/interesse` | Abschnitt 3 |
| `GET/POST /api/interesse/bestaetigen`, `GET/POST /api/interesse/abmelden` | nur Token aus der Mail |
| Seiten (Ziele der Mail-Links) | `/vormerkung/bestaetigen`, `/vormerkung/abmelden`, je auch unter `/k/{kunde}/…` |

Fehler wie bisher `{"fehler": "<deutscher Satz>", "feld"?}`. CSV bekommt am Ende die Spalte `tags` (Namen mit `, `),
bei `tag=` zusätzlich `tag_seit`; vorhandene Spalten bleiben. Formelschutz wie bisher.

## 6. Oberfläche (bestehendes Design, vorhandene Bausteine)

Jede Ansicht: Laden (`Laden`/Skeleton), Fehler (`Ladefehler` mit „Erneut versuchen“), Leer, ohne Recht; 390 px und
Rechner; hell und dunkel. Keine Fachwörter wie „Token“ oder „Slug“.

- **Neue Seite „Tags“** (Navigation, Gruppe Newsletter): „Merkmale an Adressen, zum Beispiel wer sich für den
  Kartenverkauf vorgemerkt hat“. Je Tag: Name, Anzahl („1 Person“ / „3 Personen“, Klick führt zur gefilterten Liste),
  am Handy untereinander.
  Leer: „Noch keine Tags. Legen Sie einen an, zum Beispiel „Kartenverkauf“.“ Knopf „Neuer Tag“.
  Dialog: Name; Kennung nur zum Lesen („für die Website“); „Bestätigungs-Mail“ mit Betreff und Text (leer = neutraler
  Platzhalter, darunter die Ersetzungen).
  Löschen mit Rückfrage: „Tag „X“ bei 3 Personen entfernen und löschen? Die Adressen selbst bleiben. Die Website kann
  danach niemanden mehr dafür eintragen.“ Doppelter Name: „Diesen Tag gibt es schon.“
- **Empfänger:** Auswahl „Tag: alle“, Statusfilter „Ohne Newsletter“, Tag-Marken je Zeile (umbrechend), Export folgt
  dem Filter. Leer mit Filter: „Niemand hat diesen Tag.“
- **Empfänger einzeln:** Karte „Tags“ (Marken mit Entfernen, Auswahl „Tag hinzufügen“; ohne Recht nur lesen; ohne
  angelegte Tags Verweis auf die Seite Tags) und „Vormerkungen“ (Datum, bestätigt, zurückgenommen, Wortlaut).
- **Mail-Link-Ziele** (`App.svelte`, wie beim Newsletter): Knopf „Bestätigen“ bzw. „Austragen“, danach „Ihr Eintrag
  ist bestätigt.“ bzw. „Sie sind ausgetragen.“; ungültiger oder abgelaufener Link: „Dieser Link ist nicht mehr gültig.“
  Kein Formular, keine Einwilligungstexte.

## 7. PHP-SDK (`sdk/php`)

```php
public function vormerken(string $tag, string $email, bool $einwilligung, string $einwilligungVersion,
    string $turnstile, string $einwilligungText = '', string $quelle = '', string $honeypot = '',
    ?string $leserIp = null): Ergebnis
```

`POST /api/website/interesse`, gleicher Schlüssel, gleiche Signatur, gleiche Auswertung (200 ok, 422/429/503
Ergebnis, 400/401/404 `AbgelehntException`). Gemeinsamer Sende-Teil mit `anmelden()` in eine private Methode; dessen
Signatur bleibt. README: Aufrufbeispiel mit sichtbaren Platzhaltern (`PLATZHALTER_EINWILLIGUNG`), ohne ausformulierten Text. Gegen einen alten Server gibt es 404 statt einer
versehentlichen Newsletter-Anmeldung.

## 8. MCP (`src/mcp.rs`)

Rechteprüfung wie bei den bestehenden Werkzeugen, zusätzlich die Empfänger-Rechte aus Abschnitt 4 (mit `Umfang`).

| Werkzeug | Argumente | Ergebnis | Rechte |
|---|---|---|---|
| `tags` | – | Name, Kennung, Anzahl | `assistent.lesen`, `kontakte.lesen` |
| `tag_setzen` | `email`, `tag`, `aktiv` | nur vorhandene Empfänger; legt nie Adressen an | `assistent.versenden`, `kontakte.aendern` |
| `interessenten` | `tag`, `format` = `anzahl`\|`liste`\|`csv`, `seite` | Anzahl; Liste (100 je Seite); CSV wie in der Verwaltung | `assistent.lesen`, `kontakte.lesen`; csv: `kontakte.export` |

## 9. Testplan (zuerst rot)

- **Rust, MariaDB:** Migration; anlegen/umbenennen/löschen (Protokoll bleibt); Schnittstelle (ohne Version 422, Version und Wortlaut im Protokoll, anpassbarer Mail-Text); Bestätigen für neu, `subscribed`,
  `pending`, `unsubscribed`, `cleaned` (eine Zeile je Adresse, Status und Newsletter-Token unverändert); Doppelklick;
  abgelaufen; Widerruf; Mindestabstand; Fälle aus Abschnitt 2; Rechte und Kundentrennung mit Gegenprobe; CSV.
- **E2E (`tests/e2e.rs`, MariaDB + Mailpit):** Tag anlegen → vormerken (signiert, `/api/website/interesse`) → Mail in Mailpit → bestätigen → Filter und
  Export → Newsletter-Versand erreicht die vorgemerkte Adresse **nicht** → austragen. MCP alle
  drei Werkzeuge.
- **SDK:** `client_test.php` (Pfad, Body, Signatur, Antworten) und `tests/e2e_vormerken.php` gegen den laufenden
  Server mit Mailpit, eingehängt wie `e2e_anmelden.php`.
- **Browser (`e2e/tags.mjs`):** Seite Tags, Filter, Empfänger einzeln, Mail-Link-Ziele; leer und Fehler;
  390 px und Rechner, hell und dunkel; Bilder nach `docs/bilder/tags/`, angesehen.
- **Rückweg:** `make update-probe` bleibt grün.

## 10. Bauschnitt (zwei Stränge, keine gemeinsame Datei)

**Strang A – Server, SDK, MCP** (zuerst mergen):
`migrations/0028_tags.sql`, `src/tags.rs` (neu: Speicher und Handler), `src/lib.rs`, `src/store.rs`, `src/web.rs`
(auch die neuen Seitenrouten), `src/verwaltung.rs`, `src/website.rs`, `src/mailer.rs`, `src/import.rs`, `src/mcp.rs`,
`sdk/php/**`, `tests/**`, `.github/workflows/**` (falls der SDK-Lauf es braucht).

**Strang B – Oberfläche:** `frontend/src/**` (neu `verwaltung/seiten/Tags.svelte`; `navigation.ts`, `App.svelte` der
Verwaltung, `Status.svelte`, `Empfaenger.svelte`, `EmpfaengerEinzeln.svelte`, `App.svelte` der Mail-Link-Ziele, `lib/api.ts`),
`e2e/**`, `scripts/**`, `Makefile`, `docs/bilder/tags/**`.

B baut gegen den Vertrag in Abschnitt 5 und nimmt die Browser-Tests nach dem Merge von A auf dessen Stand ab.

## 11. Spätere Mail zur Shop-Eröffnung (Skizze, nicht Teil der Stränge A und B)

Vorgemerkte bekommen den Haupt-Newsletter nicht; die meisten sind laut Lino ohnehin schon Abonnenten und bekommen nur
den Tag dazu, ihr Abo bleibt unverändert. Die Shop-Mail ist ein **eigener Versand an einen Tag**:

- **Kein zweiter Newsletter mit eigenen Abos**, sondern ein Versand wie bisher mit Empfängerkreis „Tag“: später
  `campaigns.tag_id` (NULL = wie heute). Editor, Test-Mail, Freigabe, Drosselung und Bericht bleiben dieselben.
- **Empfänger:** Tag gesetzt **und** bestätigte, nicht zurückgenommene Zeile in `tag_anmeldungen`, Status nicht
  `cleaned`. Ob Version/Wortlaut des Aufrufers diese Mail decken, verantwortet die Website. Ein `unsubscribed` beim Haupt-Newsletter schließt nicht aus (eigene Einwilligung). Von Hand gesetzte
  Tags haben keinen Nachweis und bekommen die Mail nicht; die Versandseite nennt beide Zahlen.
- **Austragen:** Link und One-Click-Kopfzeile führen auf `/vormerkung/abmelden` (Token der Anmeldung), nicht auf die
  Newsletter-Abmeldung. Fußzeilen-Text als anpassbarer Platzhalter.
- **Heute schon nötig und in Abschnitt 2 enthalten:** `contact_id`, Version und Wortlaut, Bestätigung, Widerruf und dauerhaft
  gültiger Token je Anmeldung. Eine weitere Änderung an 0028 braucht es nicht.
- Bis dahin: CSV-Export mit `tag=`. Er enthält auch von Hand gesetzte Tags, aber keine zurückgenommenen Vormerkungen; wer ihn für den
  Versand in einem anderen Programm nutzt, verliert den Austragen-Link. Deshalb Folgekarte vor der Shop-Eröffnung:
  „Versand an einen Tag“.
