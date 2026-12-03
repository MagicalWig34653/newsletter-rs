# Newsletter

Schlankes, quelloffenes Newsletter-System in Rust: Menschen melden sich auf einer Webseite an, bestätigen
ihre Anmeldung per E-Mail (Double-Opt-in) und können sich jederzeit wieder abmelden – auch mit einem Klick
direkt im Mail-Programm.

## Funktionsumfang (Stufe 1)

- **Anmeldung** unter `/anmelden`: E-Mail-Adresse, Pflicht-Häkchen zur Einwilligung, verstecktes Feld gegen
  Spam-Programme, optionale Herkunft über `?quelle=…`. Gespeichert werden Status `pending`, Zeitpunkt der
  Anmeldung, IP-Adresse, Herkunft und Version des Einwilligungstexts (siehe [Einwilligungsnachweis](#einwilligungsnachweis)). Neue, wartende und bereits angemeldete Adressen
  bekommen dieselbe Antwort. Höchstens 5 Anmeldungen je IP und Minute.
- **Bestätigung** über den Link aus der Mail (`/bestaetigen?token=…`, 7 Tage gültig). Erst der Klick auf den
  Knopf bestätigt; das bloße Öffnen des Links (z. B. durch Link-Scanner) ändert nichts. Danach kommt eine
  Willkommens-Mail mit Abmelde-Link und den Kopfzeilen `List-Unsubscribe` und
  `List-Unsubscribe-Post: List-Unsubscribe=One-Click`.
- **Abmeldung** unter `/abmelden?token=…` mit Knopf, beliebig oft wiederholbar. Mail-Programme melden nach
  RFC 8058 mit einem `POST` auf genau diesen Link ab (Body `List-Unsubscribe=One-Click`); das erledigt das
  Programm selbst, ohne JavaScript. `newsletter::links::unsubscribe` liefert Link und Kopfzeilen für jede
  künftige Mail.
- **Neuer Abmelde-Link**: Ist ein Abmelde-Link ungültig oder wird `/abmelden` ohne Link aufgerufen, kann man
  seine E-Mail-Adresse eingeben und bekommt einen neuen Link per Mail („Newsletter abbestellen“, mit
  `List-Unsubscribe`). Mail nur an angemeldete Adressen; die Antwort ist für jede gültige Adresse gleich, damit
  niemand erfährt, ob eine Adresse bekannt ist. Verstecktes Feld gegen Spam-Programme, höchstens 5 Anfragen je
  IP und Minute.
- **Oberfläche**: Svelte 5, Tailwind 4 und shadcn-svelte-Komponenten (bits-ui), als statische Seite ins
  Programm eingebettet. Deutsch in Sie-Form, hell und dunkel, ab 320 px bedienbar, Kontrast mindestens 4,5:1.
  Name, Akzentfarbe und die Texte der Anmeldeseite kommen aus der Konfiguration; die Farbe wird für beide
  Modi automatisch so angepasst, dass der Kontrast reicht.
- **Sicherheit**: strenge Content-Security-Policy ohne fremde Quellen, `nosniff`, `Referrer-Policy:
  no-referrer`, `Cache-Control: no-store` auf allen API-Antworten.
- `GET /healthz` prüft die Datenbankverbindung.

## Einwilligungsnachweis

Zu jeder Adresse speichert das Programm in der Tabelle `contacts`:

| Angabe | Spalte |
|---|---|
| Zeitpunkt der Anmeldung | `signup_at` |
| IP-Adresse bei der Anmeldung | `signup_ip` |
| Zeitpunkt der Bestätigung | `confirmed_at` |
| IP-Adresse bei der Bestätigung | `confirm_ip` |
| Quelle der Anmeldung (`?quelle=…`, sonst `website`) | `source` |
| Version des Einwilligungstexts | `consent_text_version` |

Zeitpunkte in UTC. Die IP-Adresse wird wie bei der Drosselung ermittelt (siehe
[Leser-IP hinter Proxys](#leser-ip-hinter-proxys)). Meldet sich eine wartende oder abgemeldete Adresse erneut an, überschreibt die neue
Anmeldung diese Angaben; Zeitpunkt und IP der alten Bestätigung werden geleert.

Bilder aller Seitenzustände: [`docs/bilder/stufe1/`](docs/bilder/stufe1/).

## Routen

| Methode | Pfad | Zweck |
|---|---|---|
| GET | `/anmelden`, `/bestaetigen`, `/abmelden` | Oberfläche |
| POST | `/abmelden?token=…` | Ein-Klick-Abmeldung (RFC 8058), auch ohne JavaScript |
| GET | `/thema.css` | Farben aus der Konfiguration |
| GET | `/api/einstellungen` | Absendername, Akzentfarbe und Texte der Anmeldeseite |
| POST | `/api/anmelden` | Anmeldung (JSON) |
| GET/POST | `/api/bestaetigen` | Link prüfen / bestätigen |
| GET/POST | `/api/abmelden` | Link prüfen / abmelden |
| POST | `/api/abmeldelink` | Neuen Abmelde-Link per Mail anfordern (JSON) |
| GET | `/healthz` | Healthcheck mit Datenbank-Ping |

## Konfiguration

| Variable | Standard | Bedeutung |
|---|---|---|
| `DATABASE_URL` | – (Pflicht) | MariaDB/MySQL, z. B. `mysql://nutzer:passwort@db:3306/newsletter` |
| `SMTP_FROM` | – (Pflicht) | Absenderadresse |
| `SMTP_HOST` / `SMTP_PORT` | `localhost` / `25` | SMTP-Server (STARTTLS, wenn angeboten) |
| `SMTP_USER` / `SMTP_PASS` | leer | Anmeldung am SMTP-Server, falls nötig |
| `NEWSLETTER_LISTEN` | `0.0.0.0:8080` | Adresse und Port |
| `NEWSLETTER_PUBLIC_URL` | `http://localhost:8080` | Öffentliche Adresse für Links in Mails |
| `NEWSLETTER_SENDER_NAME` | `Beispielpraxis` | Name in Mails und auf den Seiten |
| `NEWSLETTER_ACCENT_COLOR` | `#0054a3` | Akzentfarbe (`#rrggbb`) |
| `NEWSLETTER_CONSENT_VERSION` | `2026-12` | Version des Einwilligungstexts, wird je Anmeldung gespeichert |
| `NEWSLETTER_TRUSTED_PROXIES` | leer | Kommagetrennte Adressen/Netze der eigenen Proxys (z. B. `10.0.0.0/8, ::1`); siehe unten |
| `NEWSLETTER_SIGNUP_HEADING` | `Newsletter` | Überschrift der Anmeldeseite (höchstens 200 Zeichen) |
| `NEWSLETTER_SIGNUP_INTRO` | `Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein.` | Einleitungssatz der Anmeldeseite (höchstens 200 Zeichen) |
| `NEWSLETTER_SIGNUP_BUTTON` | `Anmelden` | Beschriftung des Anmeldeknopfs (höchstens 40 Zeichen) |
| `NEWSLETTER_TOPIC` | leer | Worüber der Newsletter informiert, für „Ab jetzt erhalten Sie unseren Newsletter mit …“ auf der Seite nach der Bestätigung und in der Willkommens-Mail; leer: Satz ohne Zusatz (höchstens 200 Zeichen) |

Die Texte erscheinen als reiner Text (kein HTML); Zeilenumbrüche und andere Steuerzeichen lehnt das Programm
beim Start ab. Eine nicht gesetzte Variable ergibt den Standardwert. Wird `NEWSLETTER_SENDER_NAME`,
`NEWSLETTER_SIGNUP_HEADING`, `NEWSLETTER_SIGNUP_INTRO` oder `NEWSLETTER_SIGNUP_BUTTON` dagegen ausdrücklich leer
(oder nur mit Leerzeichen) gesetzt, startet das Programm nicht und nennt die Variable in der Fehlermeldung.
`NEWSLETTER_TOPIC` darf leer sein.

Die Konfiguration eines Einsatzes (Name, Farbe, Texte, Adressen, Zugangsdaten) liegt außerhalb dieses Repos,
z. B. in einer Umgebungsdatei auf dem Server; hier stehen nur neutrale Beispielwerte.

Die Datenbanktabellen legt das Programm beim Start selbst an (`migrations/`).

## Leser-IP hinter Proxys

Drosselung und Einwilligungsnachweis brauchen die IP-Adresse des Lesers. Steht das Programm hinter eigenen
Proxys (Reverse-Proxy, Load-Balancer), nennt `NEWSLETTER_TRUSTED_PROXIES` deren Adressen oder Netze
(CIDR, IPv4 und IPv6, kommagetrennt):

- **Leer (Standard):** keinem Header trauen; es gilt die Adresse der Verbindung.
- **Verbindung von einem eingetragenen Proxy:** `X-Forwarded-For` wird von rechts nach links gelesen; es
  zählt der erste Eintrag, der kein eingetragener Proxy ist. Ist die Kette leer oder enthält sie einen
  ungültigen Eintrag, gilt die Adresse der Verbindung; besteht sie nur aus eingetragenen Proxys, der äußerste
  Eintrag.
- **Verbindung von einer anderen Adresse:** der Header wird ignoriert – so kann niemand eine fremde IP
  vortäuschen.

**Nur die eigenen Proxys eintragen**, nie ganze fremde Netze oder `0.0.0.0/0`: Jede eingetragene Adresse
darf die Leser-IP bestimmen. Ein ungültiger Eintrag verhindert den Start. Die frühere Variable
`NEWSLETTER_TRUST_PROXY` gibt es nicht mehr; ist sie noch gesetzt, bricht der Start mit einem Hinweis ab.

## Versand

Ein Newsletter wird als Entwurf angelegt, kann als Test-Mail an eine einzelne Adresse gehen und wird dann
freigegeben. Die Freigabe legt für jeden Kontakt mit Status `subscribed` (nie für `unsubscribed` oder `cleaned`) genau eine Sendung an (eindeutig je
Newsletter und Kontakt; ein zweiter Aufruf ändert nichts). Ein Hintergrund-Task im Programm arbeitet die
wartenden Sendungen ab. Eine öffentliche HTTP-Schnittstelle dafür gibt es noch nicht; gesteuert wird über ein
internes Unterkommando mit derselben Konfiguration wie das Programm:

```sh
newsletter campaign create --subject "Betreff" --text text.txt [--html text.html]   # gibt die ID aus
newsletter campaign update ID --subject "Betreff" --text text.txt [--html text.html] # nur Entwürfe
newsletter campaign test ID pruefer@example.test   # Test-Mail an genau eine Adresse, ändert nichts
newsletter campaign approve ID                     # freigeben, gibt die Zahl der Sendungen aus
newsletter campaign pause ID | resume ID           # anhalten, fortsetzen
newsletter campaign report ID                      # Bericht als JSON
```

Jeder Empfänger bekommt eine eigene Mail: Text (`text/plain`), mit HTML-Fassung als `multipart/alternative`.
Das System hängt eine Fußzeile mit dem persönlichen Abmelde-Link an und setzt `List-Unsubscribe` und
`List-Unsubscribe-Post`. Wer sich nach der Freigabe abmeldet oder bereinigt wird, wird übersprungen (Status `skipped`).

| Variable | Standard | Bedeutung |
|---|---|---|
| `NEWSLETTER_SEND_PER_MINUTE` | `10` | Höchstens so viele Mails je Minute; `0` = keine Grenze |
| `NEWSLETTER_SEND_PER_HOUR` | `60` | je Stunde; `0` = keine Grenze |
| `NEWSLETTER_SEND_PER_DAY` | `500` | je 24 Stunden; `0` = keine Grenze |
| `NEWSLETTER_SEND_MAX_ATTEMPTS` | `4` | Versuche je Empfänger bei vorübergehenden Fehlern |
| `NEWSLETTER_SEND_POLL_MS` | `5000` | Abstand der Versanddurchläufe in Millisekunden |

Die Werte oben sind neutrale Beispiele; die passenden Grenzen hängen vom Postausgang des Einsatzes ab.

- **Drosselung:** Die Grenzen werden aus den Sendezeiten in der Datenbank berechnet (gleitende Fenster über
  alle Newsletter) und gelten daher auch über Neustarts hinweg.
- **Fehler:** Vorübergehende Fehler (SMTP 4xx, Verbindungsfehler) werden nach 1, 5 und dann je 30 Minuten
  wiederholt, bis `NEWSLETTER_SEND_MAX_ATTEMPTS` erreicht ist. Endgültige Fehler (5xx) gelten sofort als
  fehlgeschlagen. Der Bericht nennt Adresse und Fehlertext.
- **Kein Doppelversand:** Ein Durchlauf läuft je Datenbank immer nur einmal gleichzeitig (benannte Sperre).
  Jede Sendung wird vor dem Aufruf des Mailservers in einer eigenen Transaktion als `sending` markiert
  (`SELECT … FOR UPDATE SKIP LOCKED`). Bricht das Programm mitten im Senden ab, bleibt sie in diesem Zustand;
  nach 10 Minuten wird sie als fehlgeschlagen gemeldet („Versand unterbrochen … Zustellung unklar“) und
  **nicht** erneut gesendet. Lieber einmal nicht zugestellt und gemeldet als doppelt.
- Sind alle Sendungen erledigt, wechselt der Newsletter in den Status `done`.

## Import aus Mailchimp

Bestehende Kontakte lassen sich aus dem CSV-Export von Mailchimp übernehmen. Der Import verschickt **keine**
Mails (weder Bestätigung noch Willkommen) und braucht nur `DATABASE_URL`.

**Exportieren:** In Mailchimp unter *Audience → All contacts → Export Audience* den Export anfordern und das
ZIP entpacken. Es enthält bis zu drei CSV-Dateien: angemeldete (subscribed), abgemeldete (unsubscribed) und
bereinigte (cleaned, dauerhaft unzustellbare) Kontakte.

```sh
newsletter import mailchimp --angemeldet subscribed.csv --abgemeldet unsubscribed.csv --bereinigt cleaned.csv \
  [--zeitzone Europe/Berlin] [--einwilligung-version mailchimp-import] \
  [--ohne-bestaetigung uebernehmen|ueberspringen] [--json] [--ausfuehren]
```

Jede Datei ist optional, mindestens eine ist nötig. **Ohne `--ausfuehren` ist es ein Trockenlauf**: nichts wird
gespeichert, es kommt nur der Bericht. Mit `--ausfuehren` läuft alles in einer Transaktion – alles oder
nichts. Eine Datei, die sich nicht lesen lässt (z. B. falsche Spaltenzahl), bricht vor dem Speichern mit
Datei und Zeilennummer und einem Exit-Code ≠ 0 ab.

**Lesen:** Spalten werden über ihren Namen gefunden (Groß-/Kleinschreibung egal); Pflicht ist nur
`Email Address`, fehlende und unbekannte Spalten sind in Ordnung. BOM, CRLF und Felder in Anführungszeichen
mit Kommas oder Zeilenumbrüchen werden verarbeitet. Zeitangaben (`YYYY-MM-DD HH:MM:SS`) gelten in der Zeitzone
aus `--zeitzone` (Standard UTC) und werden in UTC gespeichert.

**Regeln:**

- Die Datei bestimmt den Status: angemeldet → `subscribed`, abgemeldet → `unsubscribed`, bereinigt → `cleaned`.
  Bereinigte Kontakte bekommen wie abgemeldete nie eine Mail. Meldet sich eine abgemeldete oder bereinigte
  Adresse später selbst über das Formular an, läuft das normale Double-Opt-in.
- Einwilligungsnachweis: `OPTIN_TIME` → `signup_at`, `OPTIN_IP` → `signup_ip`, `CONFIRM_TIME` →
  `confirmed_at`, `CONFIRM_IP` → `confirm_ip`, `source` = `mailchimp-import`, `consent_text_version` aus
  `--einwilligung-version`. `UNSUB_TIME` bzw. `CLEAN_TIME` → `unsubscribed_at` (bei bereinigten Kontakten der
  Zeitpunkt der Bereinigung).
- Angemeldete ohne `CONFIRM_TIME` werden übernommen (`confirmed_at` bleibt leer) und gezählt; mit
  `--ohne-bestaetigung ueberspringen` werden sie nicht übernommen.
- Doppelte Adressen (ohne Groß-/Kleinschreibung, ohne Leerzeichen am Rand) werden zusammengeführt, auch über
  Dateien hinweg: inaktiv gewinnt (bereinigt vor abgemeldet vor angemeldet), bei gleichem Status die früheste
  Anmeldung.
- Abgleich mit der Datenbank: Ein hier abgemeldeter oder bereinigter Kontakt wird durch den Import **nie**
  aktiv (ein abgemeldeter kann noch bereinigt werden). Ein aktiver Kontakt (wartend oder angemeldet) wird durch
  eine Zeile aus der Abgemeldet- oder Bereinigt-Datei inaktiv – außer er hat sich hier nach dieser Abmeldung
  neu bestätigt (`confirmed_at` jünger als `UNSUB_TIME`/`CLEAN_TIME`); dann bleibt er aktiv und wird eigens
  gezählt. Ein wartender Kontakt wird durch eine Angemeldet-Zeile angemeldet und übernimmt den Nachweis aus
  Mailchimp. Der Nachweis eines bereits angemeldeten Kontakts wird nie überschrieben.
- Jeder neue Kontakt bekommt einen Abmelde-Token. Ein zweiter Lauf mit denselben Dateien ändert nichts.
- Ungültige oder leere Adressen werden übersprungen, nicht lesbare Zeitangaben oder IP-Adressen bleiben leer;
  beides nennt der Bericht mit Datei, Zeilennummer und gekürzter Adresse (`a…@example.test`).

**Bericht** (Text auf Deutsch, mit `--json` maschinenlesbar): gelesene Zeilen je Datei, neu angelegt je
Status, geändert je Art (z. B. `pending -> subscribed`), unverändert, zusammengeführte Doppelte, ohne
Bestätigungszeit, nach Abmeldung neu angemeldet und deshalb aktiv geblieben (zählt auch als unverändert),
übersprungene Zeilen und leer gelassene Angaben mit Grund – und ob gespeichert wurde
(„Trockenlauf – nichts gespeichert“). Trockenlauf und echter Lauf liefern dieselben Zahlen.

**Echte Exportdateien gehören nie ins Repo.** Sie enthalten personenbezogene Daten; `.gitignore` schließt
übliche Exportnamen aus. Testdaten liegen erfunden unter `tests/fixtures/mailchimp/`.

## Bedienung durch den Assistenten (MCP)

`newsletter mcp` ist ein MCP-Server (Model Context Protocol) über stdio: Ein KI-Assistent wie Claude startet
das Programm als Kindprozess und bedient darüber Entwurf, Test-Mail, Freigabe, Bericht und den Import aus
Mailchimp. Die Konfiguration ist dieselbe wie beim Unterkommando `campaign` (Datenbank, SMTP, Absender),
dazu:

| Variable | Bedeutung |
|---|---|
| `NEWSLETTER_MCP_TEST_ADDRESSES` | Prüfadressen, durch Komma getrennt. Test-Mails gehen nur an diese Adressen; ohne Eintrag gibt es keine Test-Mail und damit auch keine Freigabe. |
| `NEWSLETTER_MCP_IMPORT_DIR` | Ordner mit den Mailchimp-Exportdateien. Importiert wird nur aus diesem Ordner (keine absoluten Pfade, kein `..`); ohne Eintrag ist der Import über den Assistenten aus. |

Werkzeuge:

| Werkzeug | Wirkung |
|---|---|
| `entwurf_speichern` | Entwurf anlegen (ohne `id`) oder ändern; verschickt nichts |
| `test_mail_senden` | Test-Mail „[Test] …“ an eine Prüfadresse; liefert den **Freigabe-Code** genau dieser Fassung |
| `freigeben` | Versand an alle Angemeldeten; nur mit dem Freigabe-Code der letzten Test-Mail |
| `bericht` | gesendet, wartend, übersprungen, nicht erreichbare Adressen mit Grund |
| `import_mailchimp` | ohne `ausfuehren_code` Probelauf mit Bericht und Code; mit dem Code des Probelaufs wird gespeichert |

**Schutz vor ungewolltem Versand:** Der Freigabe-Code hängt am Inhalt (SHA-256 über Betreff, Text und HTML,
gespeichert beim Test in `campaigns.tested_hash`). Jede Änderung nach der Test-Mail macht den Code ungültig,
es braucht dann eine neue Test-Mail. Eine zweite Freigabe ist ein Fehler. Werkzeugbeschreibungen und
`instructions` verlangen, dass die Person die Test-Mail gesehen und den Versand an alle ausdrücklich verlangt
hat; `freigeben` ist als folgenreich (`destructiveHint`) markiert, damit der Assistent vorher nachfragt. Der
Import speichert nur mit dem Code eines Probelaufs mit genau denselben Dateien (Inhalt) und Einstellungen.

**Zugang:** Es gibt keine Netzwerk-Schnittstelle. Wer den Server starten kann, braucht ohnehin die
Zugangsdaten der Datenbank; die Rechte sind damit die des Unterkommandos `campaign`. Der eigentliche Versand
läuft wie immer im Hintergrund des Hauptprogramms.

Einbindung, z. B. in `.mcp.json` des Assistenten (Werte nur als Beispiel):

```json
{"mcpServers": {"newsletter": {"command": "newsletter", "args": ["mcp"],
  "env": {"NEWSLETTER_MCP_TEST_ADDRESSES": "pruefer@example.test", "NEWSLETTER_MCP_IMPORT_DIR": "/daten/import"}}}}
```

## Entwicklung und Tests

Voraussetzungen: Rust (stable), Node 24, Docker.

```sh
make test    # Oberfläche prüfen und bauen, cargo fmt/clippy, alle Rust-Tests gegen eine eigene MariaDB
make e2e     # echte E2E-Tests: Programm als Prozess, MariaDB, Mailpit, dazu Browser-Tests (Playwright)
make bilder  # Screenshots aller Seitenzustände nach docs/bilder/stufe1/
make image   # Container-Abbild für linux/amd64 und linux/arm64 bauen (ohne Push)
```

Die Skripte starten nur eigene Container (Präfix `newsletter-rs-`) und entfernen sie danach wieder.
Mails gehen in Tests ausschließlich an den Testmailserver Mailpit, Adressen nur unter `example.test`.

Oberfläche lokal entwickeln: Programm auf Port 8080 starten, dann `cd frontend && npm run dev`.

## Lizenz

MIT, siehe [LICENSE](LICENSE).
