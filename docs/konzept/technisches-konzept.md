# Newsletter-System: Technisches Konzept

Stand 3. Dezember 2026, geprüft gegen `main` (Commit `ad33f9f`). Angaben wie `src/store.rs:150` verweisen auf
Datei und Zeile in diesem Stand. Was noch nicht gebaut ist, steht ausdrücklich als **geplant** oder **offen** da.

**Kurz:** Ein einzelnes Rust-Programm (axum, tokio, sqlx, lettre) mit MariaDB. Es liefert die Seiten für
Anmeldung, Bestätigung und Abmeldung, verschickt Bestätigungs-, Willkommens- und Newsletter-Mails über SMTP und
bringt zwei Unterkommandos mit: `campaign` (Newsletter anlegen, testen, freigeben, steuern) und
`import mailchimp`. Einsatzspezifisches (Name, Farbe, Texte, Adressen, Zugangsdaten) kommt nur aus
Umgebungsvariablen und liegt außerhalb des Repos.

## 1. Architektur

![Komponenten](architektur.svg)

| Komponente | Datei | Aufgabe | Stand |
|---|---|---|---|
| Start und Unterkommandos | `src/main.rs` | Konfiguration lesen, Store verbinden, Versand-Task starten (`src/main.rs:52`), HTTP-Server mit sauberem Herunterfahren (`src/main.rs:76`) | gebaut |
| Web | `src/web.rs` | Routen `src/web.rs:68-80`, Sicherheits-Header `src/web.rs:87-96`, JSON-API | gebaut |
| Leser-IP | `src/proxy.rs` | `X-Forwarded-For` nur von eingetragenen Proxys (`src/proxy.rs:47`) | gebaut |
| Store | `src/store.rs` | Kontakte, Migrationen beim Start unter `GET_LOCK` (`src/store.rs:107-119`) | gebaut |
| Versand | `src/versand.rs` | Newsletter, Sendungen, Drosselung, Wiederholungen | gebaut |
| Mailer | `src/mailer.rs` | Mails bauen, SMTP über lettre | gebaut |
| Import | `src/import.rs` | Mailchimp-CSV lesen, zusammenführen, abgleichen | gebaut |
| Oberfläche | `frontend/` | Svelte 5 + Tailwind, beim Build ins Programm eingebettet | gebaut |
| MCP-Schnittstelle | – | Bedienung durch Claude (Import, Test-Mail, Freigabe, Bericht) | **geplant** |
| Mitarbeiter-Oberfläche | – | Anmeldung für Mitarbeiter, Gruppen pflegen | **geplant** (Abschnitt 2.3) |

### 1.1 Anmeldung und Double-Opt-in

| Schritt | Was passiert | Beleg |
|---|---|---|
| 1 | `POST /api/anmelden` (JSON: `email`, `einwilligung`, `quelle`, verstecktes Feld `website`). Drosselung 5 je IP und Minute in festen Minutenfenstern, Zähler im Prozessspeicher | `src/web.rs:264-276`, `src/main.rs:67` |
| 2 | Honeypot gefüllt → Antwort „danke“, sonst nichts. Ungültige Adresse oder fehlendes Häkchen → 422 | `src/web.rs:297-313` |
| 3 | In einer Transaktion mit `SELECT … FOR UPDATE`: neu → `pending`; wartend/abgemeldet/bereinigt → wieder `pending` mit neuem Token; schon angemeldet → keine Änderung, keine Mail, gleiche Antwort | `src/store.rs:137-187`, `src/store.rs:150` |
| 4 | Bestätigungs-Mail direkt im Request (Timeout 30 s). Scheitert SMTP, bleibt der Kontakt `pending` und der Leser bekommt einen Fehler | `src/web.rs:336-341` |
| 5 | `GET /bestaetigen?token=…` zeigt nur die Seite; erst `POST /api/bestaetigen` bestätigt (Link-Scanner bestätigen nichts). Token 32 Zufallsbytes, 7 Tage gültig | `src/links.rs:4-7`, `src/store.rs:23-24` |
| 6 | Bestätigung: `subscribed`, `confirmed_at`, `confirm_ip`; Token gelöscht; Willkommens-Mail mit `List-Unsubscribe` | `src/store.rs:202-222` |

### 1.2 Versand

1. `newsletter campaign create` legt einen Entwurf an (Text, optional HTML); `campaign test ID ADRESSE` schickt
   genau eine Test-Mail und ändert nichts.
2. `campaign approve ID` legt in einer Transaktion je Kontakt mit Status `subscribed` genau eine Sendung an
   (`src/versand.rs:153-180`); der eindeutige Schlüssel `deliveries_once` verhindert Doppelte
   (`migrations/0003_campaigns.sql:26`). Ein zweiter Aufruf ändert nichts.
3. Der Versand-Task läuft alle `NEWSLETTER_SEND_POLL_MS` (`src/versand.rs:454-468`). Je Datenbank läuft nur ein
   Durchlauf gleichzeitig (`GET_LOCK`, `src/versand.rs:326`).
4. Je Sendung: Grenzen je Minute/Stunde/Tag aus den Sendezeiten in der Datenbank prüfen (gilt über Neustarts),
   Zeile mit `FOR UPDATE SKIP LOCKED` holen (`src/versand.rs:368`), abgemeldete Kontakte → `skipped`, sonst vor
   dem SMTP-Aufruf als `sending` festschreiben.
5. Ergebnis: `sent`; vorübergehender Fehler → neuer Versuch nach 1, 5, dann je 30 Minuten
   (`src/versand.rs:45-51`); endgültiger Fehler → `failed`. Hängt eine Sendung länger als 10 Minuten in
   `sending` (Absturz), wird sie `failed` und **nicht** erneut gesendet (`src/versand.rs:347-355`).
6. Keine offenen Sendungen mehr → Newsletter `done`. `campaign report ID` liefert JSON.

Jede Mail hat eine Fußzeile mit persönlichem Abmelde-Link sowie `List-Unsubscribe` und
`List-Unsubscribe-Post` (`src/links.rs`, `src/mailer.rs:115`).

### 1.3 Abmeldung

- `GET /abmelden?token=…` zeigt die Seite, `POST /api/abmelden` meldet ab. Mehrfacher Aufruf ändert den
  Zeitpunkt nicht (`src/store.rs:238-264`).
- Ein-Klick nach RFC 8058: `POST /abmelden?token=…` direkt vom Mail-Programm, ohne JavaScript
  (`src/web.rs:73`, `src/web.rs:465`).
- Ungültiger Link: neuen Link per Mail anfordern (`POST /api/abmeldelink`); Mail nur an angemeldete Adressen,
  Antwort immer gleich, ebenfalls gedrosselt (`src/web.rs:355-366`).
- Nach der Abmeldung übersprungen: Sendungen, die schon angelegt waren, werden `skipped`.

### 1.4 Import aus Mailchimp

`newsletter import mailchimp --angemeldet … --abgemeldet … --bereinigt … [--ausfuehren]` braucht nur
`DATABASE_URL` und verschickt nie Mails (`src/main.rs:40-43`).

- Ohne `--ausfuehren` Trockenlauf mit demselben Bericht; mit `--ausfuehren` alles in einer Transaktion
  (`src/import.rs:389`, Commit `src/import.rs:493`).
- Datei bestimmt den Status (`subscribed`, `unsubscribed`, `cleaned`). Doppelte werden zusammengeführt,
  inaktiv gewinnt.
- Abgleich: Inaktive werden nie aktiv. Aktive werden durch eine Abgemeldet-/Bereinigt-Zeile inaktiv, außer sie
  haben sich hier nach dieser Abmeldung neu bestätigt (`confirmed_at` > `UNSUB_TIME`, `src/import.rs:439-444`).
  Wartende haben kein `confirmed_at` und werden daher inaktiv (siehe offene Frage 6).
- Neue Kontakte bekommen einen Abmelde-Token; ein zweiter Lauf ändert nichts.

## 2. Datenmodell

### 2.1 Vorhanden

**`contacts`** (`migrations/0001_contacts.sql`, ergänzt durch `0002`, `0004`)

| Spalte | Bedeutung |
|---|---|
| `email`, `email_norm` | Adresse; `email_norm = LOWER(email)`, eindeutig (`migrations/0001_contacts.sql:6`, `:18`) |
| `status` | `pending`, `subscribed`, `unsubscribed`, `cleaned` (`migrations/0004_cleaned.sql`) |
| `source`, `consent_text_version` | Herkunft (`?quelle=`, sonst `website`; Import: `mailchimp-import`) und Version des Einwilligungstexts |
| `signup_at`, `signup_ip`, `confirmed_at`, `confirm_ip` | Einwilligungsnachweis (UTC, IPv6 bis 45 Zeichen) |
| `unsubscribed_at` | Abmeldung bzw. Bereinigung |
| `confirm_token`, `confirm_expires_at`, `unsubscribe_token` | je 43 Zeichen, eindeutig |

**`campaigns`**: Betreff, `body_text`, `body_html`, Status `draft → approved → sending ⇄ paused → done`.
**`deliveries`**: je Newsletter und Kontakt eine Zeile, Status `pending/sending/sent/failed/skipped`,
`attempts`, `next_attempt_at`, `locked_at`, `last_error`, `sent_at`. Fremdschlüssel auf `campaigns` mit
`ON DELETE CASCADE`, auf `contacts` **ohne** (`migrations/0003_campaigns.sql:29-30`) – ein Kontakt lässt sich
erst löschen, wenn seine Sendungen weg sind (wichtig für Löschfristen, Abschnitt 4.3).

### 2.2 Bekannte Lücken im heutigen Modell

- **Kein Verlauf der Einwilligung.** Meldet sich eine wartende, abgemeldete oder bereinigte Adresse neu an,
  werden `signup_*` überschrieben und `confirmed_at`, `confirm_ip`, `unsubscribed_at` geleert
  (`src/store.rs:171`). Der Nachweis zeigt also immer nur die letzte Einwilligung.
- **Kein Ereignisprotokoll** in der Datenbank (wer hat wann freigegeben, importiert, abgemeldet).
- **Keine Zuordnung zu Personen**: Freigaben laufen per Shell, ohne Benutzer.

### 2.3 Geplant: Mitarbeiter-Benutzer und Nutzergruppen (nur Konzept)

Nichts davon ist gebaut. Vorschlag für spätere Migrationen:

| Tabelle (geplant) | Spalten | Zweck |
|---|---|---|
| `users` | `id`, `email` (eindeutig), `name`, `role` (`redaktion`, `freigabe`, `admin`), `password_hash` *oder* `oidc_subject`, `created_at`, `disabled_at` | Mitarbeiter, die Newsletter schreiben oder freigeben |
| `groups` | `id`, `slug` (eindeutig), `name`, `description`, `selectable` (bool) | Zielgruppen bzw. Themen |
| `contact_groups` | `contact_id`, `group_id`, `added_at`, `source`, `consent_text_version`; PK aus beiden IDs | Zugehörigkeit eines Kontakts |
| `campaign_groups` | `campaign_id`, `group_id` | Empfängerkreis eines Newsletters; keine Zeile = alle Angemeldeten |
| `consent_events` | `id`, `contact_id`, `at`, `kind` (`signup`, `confirm`, `unsubscribe`, `import`, `clean`), `ip`, `source`, `consent_text_version`, `group_id` NULL | Verlauf statt Überschreiben (Lücke 2.2) |
| `audit_log` | `id`, `at`, `user_id` NULL, `actor` (`web`, `cli`, `mcp`, `system`), `action`, `object_type`, `object_id`, `details` (JSON, ohne Adressen) | Protokoll der Bedienung |

Zusätzlich `campaigns.created_by` und `campaigns.approved_by` → `users.id`. Die Freigabe
(`src/versand.rs:165-166`) würde dann über `campaign_groups` und `contact_groups` filtern. Der Status bleibt am
Kontakt: Abmelden bedeutet weiterhin „keine Mail mehr“, unabhängig von Gruppen.

Entscheidend vor dem Bau: Sind Gruppen **intern** (Mitarbeiter sortieren Kontakte ein) oder **vom Leser
wählbar** (Themen auf der Anmeldeseite)? Im zweiten Fall braucht jede Gruppe eine eigene Einwilligung mit
Nachweis (`contact_groups.consent_text_version`, `consent_events.group_id`) und die Abmeldeseite eine Auswahl.

## 3. Betrieb

### 3.1 Deployment

| Baustein | Stand |
|---|---|
| Image: dreistufiges Dockerfile, Laufzeit `distroless/cc-debian12:nonroot`, Port 8080, ohne Root (`Dockerfile:23-28`) | gebaut |
| CI baut das Image für `linux/amd64` und `linux/arm64` auf nativen Runnern, **ohne Push** (`.github/workflows/ci.yml:95-113`) | gebaut |
| Image-Push nach GHCR (Tags kurzer SHA und `latest`) | **geplant** |
| Deploy-Branch (Push baut und veröffentlicht das Image; Ausrollen bleibt manuell) | **geplant** |
| Swarm-Stack: Dienst + MariaDB mit Volume, Healthcheck, hinter vorhandenem Reverse-Proxy | **geplant** |
| Healthcheck: `GET /healthz` pingt die Datenbank (`src/web.rs:128-129`). Das distroless-Image hat weder Shell noch curl; ein Docker-`HEALTHCHECK` braucht ein eigenes Unterkommando (z. B. `newsletter healthz`) | Endpunkt gebaut, Unterkommando **offen** |

Wichtig für den Stack: **genau eine Instanz**. Die Drosselung der Anmeldungen zählt im Prozessspeicher
(`src/web.rs:56`); mehrere Instanzen hätten je eigene Zähler. Der Versand selbst wäre durch `GET_LOCK` und
`SKIP LOCKED` auch mit mehreren Instanzen sicher. Migrationen laufen beim Start, ebenfalls unter Sperre.

### 3.2 Konfiguration

Alle Werte aus Umgebungsvariablen (`src/config.rs:96`), vollständige Liste im README. Pflicht sind nur
`DATABASE_URL` und `SMTP_FROM`. Ungültige Werte, ausdrücklich leere Pflichttexte und die alte Variable
`NEWSLETTER_TRUST_PROXY` verhindern den Start (`src/config.rs:179-180`).

| Gruppe | Variablen |
|---|---|
| Datenbank, Mail | `DATABASE_URL`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM` |
| Adresse | `NEWSLETTER_LISTEN`, `NEWSLETTER_PUBLIC_URL` (steht in jedem Link jeder Mail) |
| Erscheinung | `NEWSLETTER_SENDER_NAME`, `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_SIGNUP_*`, `NEWSLETTER_TOPIC` |
| Nachweis, Proxy | `NEWSLETTER_CONSENT_VERSION`, `NEWSLETTER_TRUSTED_PROXIES` |
| Versand | `NEWSLETTER_SEND_PER_MINUTE/_HOUR/_DAY` (Standard 10/60/500, `src/config.rs:173-175`), `NEWSLETTER_SEND_MAX_ATTEMPTS`, `NEWSLETTER_SEND_POLL_MS` |

### 3.3 Secrets

- Geheim sind `DATABASE_URL` (enthält das DB-Passwort) und `SMTP_PASS`. Beide gehören in Swarm-Secrets oder
  eine Umgebungsdatei mit Rechten `600` auf dem Server, nie ins Repo. **Offen:** Das Programm liest heute nur
  Umgebungsvariablen, keine `*_FILE`-Varianten; für Swarm-Secrets braucht es entweder diese Varianten oder einen
  Wrapper (im distroless-Image ohne Shell schwierig). Vorschlag: `SMTP_PASS_FILE` und `DATABASE_URL_FILE`
  ergänzen.
- Das SMTP-Passwort erscheint nie in Logs (`src/config.rs:15-24`).
- Das Repo wird in der CI über die ganze Historie mit gitleaks geprüft (`.github/workflows/ci.yml:118-127`).

### 3.4 Backups (geplant)

Nicht gebaut. Die Datenbank ist zugleich der Einwilligungsnachweis, daher Vorschlag: täglich
`mariadb-dump --single-transaction` als eigener Dienst im Stack, verschlüsselt auf ein zweites System,
14 Tagesstände und 6 Monatsstände; Wiederherstellung einmal probeweise in eine leere Datenbank (das Programm
legt fehlende Tabellen beim Start selbst an). Gelöschte Kontakte bleiben in alten Sicherungen bis zu deren
Ablauf; das gehört in die Datenschutzinformation.

### 3.5 Proxy und Leser-IP

`NEWSLETTER_TRUSTED_PROXIES` nennt die eigenen Proxys als Adressen oder CIDR-Netze (`src/proxy.rs:20`).
`X-Forwarded-For` wird nur ausgewertet, wenn die Verbindung von einem dieser Proxys kommt, und dann von rechts
gelesen; es zählt der erste Eintrag, der kein eingetragener Proxy ist (`src/proxy.rs:47-65`). Leer = keinem
Header trauen. Beleg: E2E-Test `n_leser_ip_hinter_vertrauenswuerdigem_proxy` (`tests/e2e.rs:1085`).

**Vor dem ersten Deploy setzen**: Ohne Eintrag sehen Drosselung und Nachweis nur die Adresse des Proxys – alle
Leser teilen sich dann die Grenze von 5 Anmeldungen je Minute, und `signup_ip` ist wertlos. Im Swarm-Overlay
ist das typischerweise das Overlay-Netz des Proxys (z. B. `10.0.0.0/8`), aber nur, wenn außer dem Proxy niemand
in dieses Netz kommt.

**Offen: Einbindung in eine bestehende Website.** Die API nimmt heute nur JSON an und setzt keine CORS-Header.
Ein Formular auf einer fremden Domain kann also nicht direkt posten. Wege: (a) Link oder iframe auf die eigene
Seite `/anmelden` (einfach, IP stimmt), (b) API auf derselben Domain über den Proxy einbinden, (c) die Website
reicht serverseitig weiter – dann muss sie `X-Forwarded-For` setzen und als Proxy eingetragen sein.

## 4. Sicherheit und Datenschutz

### 4.1 Sicherheit (gebaut)

- Strenge CSP ohne fremde Quellen (`src/web.rs:41`), `nosniff`, `Referrer-Policy: no-referrer`,
  `Cache-Control: no-store` auf API-Antworten (Tokens stehen in URLs).
- Tokens aus 32 Zufallsbytes (`src/links.rs:4-7`); Bestätigung und Abmeldung nur per POST.
- Keine Auskunft, ob eine Adresse bekannt ist (gleiche Antworten bei Anmeldung und Abmeldelink).
- Honeypot und Drosselung je IP. Kein Captcha, keine Fremdskripte.
- Container ohne Root. SQL nur mit gebundenen Parametern (sqlx).
- **Offen:** SMTP mit `Tls::Opportunistic` (`src/mailer.rs:224-226`): Bietet der Server kein STARTTLS an,
  geht die Mail unverschlüsselt samt Anmeldedaten. Für einen externen Postausgang Vorschlag: TLS erzwingen
  (eigene Variable, z. B. `SMTP_TLS=required|implicit`, damit auch Port 465 geht); Mailpit in Tests bleibt ohne.

### 4.2 Einwilligungsnachweis und Protokoll

Je Kontakt gespeichert: Zeitpunkt und IP der Anmeldung und der Bestätigung, Quelle, Version des
Einwilligungstexts (Abschnitt 2.1). Den Wortlaut je Version führt das Repo nicht; er muss beim Einsatz zu jeder
Version von `NEWSLETTER_CONSENT_VERSION` archiviert werden.

Protokoll heute: nur Programm-Log auf stderr (`src/main.rs:11-16`). Es nennt Kontakte nur mit ID, nie mit
Adresse (z. B. `src/versand.rs:422`, `:431`); die Sendungen in `deliveries` mit `sent_at` und `last_error`
belegen, wer wann welchen Newsletter bekam. Ein dauerhaftes Protokoll der Bedienung fehlt (geplant:
`audit_log`, Abschnitt 2.3).

### 4.3 Löschfristen (offen, nicht gebaut)

Heute wird nie etwas gelöscht. Vorschlag als täglicher Lauf im Versand-Task:

| Daten | Vorschlag | Begründung |
|---|---|---|
| `pending`, nie bestätigt | löschen 30 Tage nach `signup_at` | keine Einwilligung zustande gekommen |
| `unsubscribed` | Adresse bleibt als Sperreintrag; `signup_ip`, `confirm_ip` nach Frist leeren | verhindert erneutes Anschreiben, z. B. durch einen späteren Import |
| `cleaned` | wie `unsubscribed` | |
| `deliveries` | nach 12 Monaten löschen oder auf Zahlen je Newsletter verdichten | Zustellnachweis nur begrenzt nötig |
| Löschung auf Wunsch | Kontakt samt Sendungen löschen (FK ohne Cascade beachten) | Recht auf Löschung |

Die Frist für die IP nach Abmeldung ist eine Entscheidung (Frage 4).

## 5. Tests und E2E

| Ebene | Was | Wo |
|---|---|---|
| Einheitentests | Konfiguration, Proxy-Liste, CSV-Lesen, Mails | `src/*.rs` (`#[cfg(test)]`) |
| Integration gegen MariaDB | Store, API, Versand, Import; jede Testdatenbank frisch | `tests/api.rs`, `tests/versand.rs`, `tests/import.rs` |
| E2E (Feature `e2e`) | Programm als Prozess, echte MariaDB, Mails über Mailpit | `tests/e2e.rs` (Tests `a_` bis `o_`) |
| Browser-E2E | Playwright gegen zwei laufende Instanzen | `e2e/browser.mjs` |

Beispiele: Neustart mitten im Versand sendet nicht doppelt (`tests/e2e.rs:636`), Import mit Trockenlauf,
Wiederholung und anschließendem Versand (`tests/e2e.rs:830`), alte Proxy-Variable verhindert den Start
(`tests/e2e.rs:1113`).

- **Lokal:** `make test` (fmt, clippy, alle Tests gegen eigenen Container `newsletter-rs-test-mariadb`),
  `make e2e` (eigene Container `newsletter-rs-e2e-mariadb` und `newsletter-rs-e2e-mailpit`, danach entfernt,
  `scripts/e2e.sh`).
- **CI** (`.github/workflows/ci.yml`): Jobs `test`, `e2e` (MariaDB 11 und Mailpit als Service-Container),
  `image` (amd64 und arm64) und `gitleaks`.
- Testadressen nur unter `example.test`; Mailchimp-Testdateien erfunden unter `tests/fixtures/mailchimp/`;
  echte Exportnamen stehen in `.gitignore`.

## 6. Offene Entscheidungen für Lino

| # | Frage | Hintergrund und Vorschlag |
|---|---|---|
| 1 | SMTP-Ausgang und seine Grenzen | Postfach beim Hoster oder Versanddienst? Davon hängen `NEWSLETTER_SEND_PER_*`, Versanddauer, TLS-Modus und SPF/DKIM ab. Ohne Zahlen bleibt es bei 10/60/500. |
| 2 | Öffentliche Adresse des Systems | `NEWSLETTER_PUBLIC_URL` steht in jedem Bestätigungs- und Abmeldelink; nach dem ersten Versand nicht mehr ändern. |
| 3 | Alter einsatzbezogener Satz in frühen öffentlichen Commits | Bleibt er in der Historie (nur Text, kein Secret) oder wird die Historie bereinigt? Bereinigen hieße Force-Push. |
| 4 | Aufbewahrung der IP nach Abmeldung | Vorschlag: IP 3 Jahre nach Abmeldung leeren (Nachweisfrist), Adresse als Sperreintrag behalten. |
| 5 | Vertrauenswürdige Proxys | `NEWSLETTER_TRUSTED_PROXIES` muss vor dem ersten Deploy auf das Netz des eigenen Proxys gesetzt werden. Eine noch gesetzte `NEWSLETTER_TRUST_PROXY` bricht den Start ab. |
| 6 | Import: Ausnahme „nach Abmeldung neu angemeldet“ | Heute zählt nur `confirmed_at`. Soll bei wartenden Kontakten auch `signup_at` jünger als die Abmeldung reichen, damit eine frische, noch unbestätigte Anmeldung nicht durch den Import inaktiv wird? |
| 7 | Einbindung in die Website | Link/iframe auf `/anmelden`, API über denselben Proxy oder serverseitig weiterreichen (Abschnitt 3.5)? |
| 8 | Secrets im Swarm | `*_FILE`-Varianten ins Programm aufnehmen (Vorschlag) oder Umgebungsdatei auf dem Server. |
| 9 | Gruppen intern oder vom Leser wählbar | Bestimmt, ob je Gruppe eine eigene Einwilligung nötig ist (Abschnitt 2.3). |
| 10 | Löschfristen und Backups | Fristen aus Abschnitt 4.3 und Aufbewahrung der Sicherungen bestätigen. |
