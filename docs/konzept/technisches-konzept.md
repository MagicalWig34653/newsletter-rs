# Newsletter-System: Technisches Konzept

Stand 3. Dezember 2026, geprüft gegen `main` (Commit `ad33f9f`), 2. Fassung. Angaben wie `src/store.rs:150` verweisen auf
Datei und Zeile in diesem Stand. Was noch nicht gebaut ist, steht ausdrücklich als **geplant** oder **offen** da.
Ergänzt am 4. Dezember 2026 um Stufe 2, Fotos aus dem Chat (Abschnitt 1.5 und die Tabelle `fotos` in 2.1). Diese
Teile sind gegen Commit `186266d` geprüft, ihre Zeilenangaben beziehen sich auf diesen Stand.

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
| Fotos aus dem Chat | `src/fotos.rs` | Foto über den Download-Link eines Chat-Anhangs laden, verkleinern, in der Datenbank ablegen, unter `/fotos/` ausliefern (Abschnitt 1.5) | gebaut (Stufe 2) |
| Oberfläche | `frontend/` | Svelte 5 + Tailwind, beim Build ins Programm eingebettet | gebaut |
| MCP-Schnittstelle | `src/mcp.rs`, `src/oauth.rs` | Bedienung durch Claude (Entwurf, Test-Mail, Freigabe, Anhalten, Bericht, Liste, Import): öffentlich unter `/mcp` mit OAuth (`NEWSLETTER_MCP_HTTP=an`), `newsletter mcp` über stdio nur für lokale Tests | gebaut |
| Mitarbeiter-Oberfläche | – | Mitarbeiter pflegen Empfänger-Adressen; Rechte über Benutzergruppen, Anmeldung per Passkey | **geplant** (Abschnitt 2.3) |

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
   genau eine Test-Mail; oben darin stehen die Empfängerzahl und ein zufälliger Freigabe-Code für genau diese Fassung.
2. `campaign approve ID CODE` (nur mit diesem Code, nicht bei leerem Verteiler) legt in einer Transaktion je Kontakt mit Status `subscribed` genau eine Sendung an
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

### 1.5 Fotos aus dem Chat (Stufe 2)

Für den ersten Versand reichen Fotos als `https://`-Link im HTML. Stufe 2 übernimmt Fotos, die die Person dem
Assistenten im Chat schickt (Entscheidungen vom 4.12. in `docs/entscheidungen.md`). Der Assistent gibt dafür
nicht die Bilddaten weiter, sondern den Download-Link des Chat-Anhangs: Ein Handyfoto wären als Werkzeug-Argument
Millionen Zeichen Base64, einen Link geben Chat-Plattformen für Anhänge her.

| Schritt | Was passiert | Beleg |
|---|---|---|
| 1 | Werkzeug `foto_uebernehmen` mit `link` (Download-Link des Anhangs) und `beschreibung` (Alternativtext, Pflicht, 1 bis 300 Zeichen). Recht `assistent.versenden` wie beim Entwurf. Ist keine Quelle eingetragen, lehnt das Werkzeug mit Hinweis ab | `src/mcp.rs:69`, `src/mcp.rs:349-364`, `src/fotos.rs:20` |
| 2 | **Quellen:** Der Link muss zu einem Ursprung aus `NEWSLETTER_FOTO_QUELLEN` gehören (Schema, Name und Port, durch Komma getrennt; leer = Übernahme aus). Links mit Benutzername werden abgelehnt | `src/fotos.rs:28-43`, `src/fotos.rs:62` |
| 3 | **Laden:** ohne Umleitungen (eine Weiterleitung gilt als Fehler), 20 s Zeitlimit, höchstens **15 MB** (15 × 1024 × 1024 Byte): Abbruch schon bei zu großem `Content-Length`, sonst beim Mitzählen der Daten. 403, 404 und 410 melden „Link abgelaufen“ | `src/fotos.rs:13`, `:19`, `:66-67`, `:81-87`, `:100-112` |
| 4 | **Verarbeiten:** nur JPEG, PNG und WebP (am Inhalt erkannt, nicht an der Endung); HEIC wird mit Hinweis abgelehnt. Kanten über 12 000 Pixel werden nicht entpackt. Exif-Drehung angewendet, breitere Bilder auf 1200 Pixel verkleinert (nie vergrößert), als JPEG mit Qualität 82 neu gespeichert. Das neue Speichern entfernt Exif-Daten wie Aufnahmeort und Gerät | `src/fotos.rs:118-158` |
| 5 | **Ablegen:** in der Tabelle `fotos` (Abschnitt 2.1) mit zufälligem Token aus 32 Byte (43 Zeichen), damit sich Fotos nicht durchzählen lassen | `src/fotos.rs:187-191`, `src/links.rs:3-8` |
| 6 | **Antwort:** öffentlicher Link `<NEWSLETTER_PUBLIC_URL>/fotos/<token>.jpg` und ein fertiges `<img>` (höchstens 600 Pixel breit, Höhe passend, Alternativtext maskiert), das der Assistent mit `entwurf_speichern` in den HTML-Teil setzt | `src/fotos.rs:161-174`, `src/mcp.rs:366-379` |
| 7 | **Prüfung beim Entwurf:** `<img src>` nur mit `https://` oder auf die eigene Adresse `/fotos/`; eingebettete (`data:`), lokale und `http://`-Bilder lehnt `entwurf_speichern` mit Erklärung ab | `src/mcp.rs:171`, `src/mcp.rs:505-529` |

**Route `GET /fotos/<token>.jpg`** (`src/web.rs:190`, `src/web.rs:361-383`): öffentlich und ohne Anmeldung, weil
Mail-Programme die Bilder beim Öffnen laden. Nur Namen aus 43 Zeichen mit `.jpg` werden nachgeschlagen, alles
andere und gelöschte Fotos ergeben 404, ein Datenbankfehler 503. Antwort `image/jpeg` mit
`Cache-Control: public, max-age=31536000, immutable`, denn ein Foto ändert sich unter seinem Namen nie.

**Löschung nach 7 Tagen** (`src/fotos.rs:23-25`, `src/fotos.rs:229-238`): Fotos, die älter als 7 Tage sind und
in keinem Newsletter vorkommen (der Token steht in keinem `campaigns.body_html`, gleich welcher Status), löscht
das Programm. Es räumt nach jedem neuen Foto auf (`src/fotos.rs:192`) und stündlich im Versand-Task, das erste
Mal direkt nach dem Start (`src/versand.rs:852-864`). Fotos in Newslettern bleiben, solange der Newsletter da
ist; ein Löschen von Newslettern gibt es heute nicht. Grund: Mail-Programme laden Bilder auch Wochen nach dem
Versand. Folge: Nimmt der Assistent ein Foto aus dem Entwurf wieder heraus, verschwindet es 7 Tage nach der
Übernahme; ein Foto, das erst später als 7 Tage nach der Übernahme in einen Entwurf käme, wäre schon weg.

**Grenzen:** Die Quelle ist an die Chat-Plattform gebunden, die beim Einsatz läuft; ihren Ursprung trägt man in
`NEWSLETTER_FOTO_QUELLEN` ein. Die Download-Links der Anhänge sind oft nur kurz gültig, abgelaufene Links meldet das
Werkzeug verständlich. Transparenz (PNG, WebP) geht bei der Umwandlung in JPEG verloren.

**Belege:** E2E-Test `y_assistent_foto_aus_dem_chat_in_der_test_mail` (`tests/e2e.rs:2800`) mit einer
nachgebauten Chat-Ablage: aus ohne Quelle, Ablehnung fremder Quelle, Umleitung, Nicht-Bild, abgelaufener Link und
fehlender Beschreibung; Hochkant-Foto gedreht und auf 1200 Pixel verkleinert, ohne Exif; Foto in Entwurf und
Test-Mail; nach 8 Tagen bleibt das Foto im Newsletter, das unbenutzte ist weg (404). Zur Prüfung der
`<img>`-Quellen: `r_assistent_leerer_verteiler_und_fotos` (`tests/e2e.rs:1503`).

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

**`fotos`** (`migrations/0012_fotos.sql`, Stufe 2, Abschnitt 1.5)

| Spalte | Bedeutung |
|---|---|
| `id` | fortlaufend, nur intern |
| `token` | 43 Zeichen, zufällig, eindeutig (`fotos_token`); Name in `/fotos/<token>.jpg` |
| `breite`, `hoehe` | Pixel nach dem Verkleinern (Breite höchstens 1200) |
| `daten` | JPEG ohne Exif-Daten (`MEDIUMBLOB`, bis 16 MB; nach dem Verkleinern meist 100 bis 300 KB) |
| `created_at` | Zeitpunkt der Übernahme (UTC), Index `fotos_created` für die Löschung nach 7 Tagen |

Keine Fremdschlüssel: Ob ein Foto gebraucht wird, ergibt sich daraus, ob sein Token im HTML eines Newsletters
steht. Die Fotos liegen damit in der Datensicherung der Datenbank (Abschnitt 3.4), ein eigenes Volume braucht es
nicht.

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
- **Zuordnung zu Personen**: Über `/mcp` meldet sich jede Person mit ihrem Benutzer an (OAuth); Werkzeugaufrufe stehen mit Benutzer-ID im Protokoll (`event=mcp.tool`).

### 2.3 Geplant: Mitarbeiter-Benutzer und Benutzergruppen (nur Konzept)

Nichts davon ist gebaut und nichts davon ist für den ersten Versand nötig. **Zweck:** Mitarbeiter pflegen die
**Empfänger-Adressen** (ansehen, suchen, anlegen, ändern, abmelden). Newsletter schreiben, testen und
freigeben gehört nicht dazu; das bleibt beim Unterkommando `campaign` bzw. der späteren Bedienung. Was ein
Mitarbeiter darf, bestimmt allein seine **Benutzergruppe**. Mitarbeiter mit dem passenden Recht legen
weitere Benutzer selbst an. Angemeldet wird nur per Passkey (WebAuthn), ein Passwort gibt es nicht (Stand
4.12.2026, siehe `docs/entscheidungen.md`).

| Tabelle (geplant) | Spalten | Zweck |
|---|---|---|
| `users` | `id`, `email` (eindeutig), `name`, `webauthn_handle` (16 Zufallsbytes, eindeutig), `created_by` → `users.id`, `created_at`, `last_login_at`, `disabled_at` | Mitarbeiter-Zugang. Keine Rechte am Benutzer selbst. |
| `passkeys` | `id`, `user_id`, `credential_id` (eindeutig), `public_key` (P-256, SEC1), `sign_count`, `name`, `created_at`, `last_used_at` | Mehrere Passkeys je Benutzer; der letzte lässt sich nicht entfernen |
| `passkey_challenges` | `challenge_hash`, `purpose` (`anmelden`/`registrieren`), `user_id`, `link_id`, `expires_at` | Einmalige Challenge, 5 Minuten |
| `user_groups` | `id`, `name` (eindeutig), `description` | Benutzergruppe, z. B. „Adresspflege“, „Verwaltung“ |
| `user_group_members` | `user_id`, `group_id`; PK aus beiden | Zugehörigkeit; ein Benutzer kann in mehreren Gruppen sein |
| `user_group_rights` | `group_id`, `right`; PK aus beiden | Rechte der Gruppe, siehe Liste unten |
| `setup_links` | `id`, `user_id`, `token_hash` (eindeutig), `expires_at`, `used_at`, `requested_ip` | Einrichtungslink für den ersten oder einen neuen Passkey |
| `sessions` | `id`, `user_id`, `token_hash`, `created_at`, `expires_at`, `ip` | Anmeldung im Browser (Cookie `HttpOnly`, `Secure`, `SameSite=Strict`) |
| `consent_events` | `id`, `contact_id`, `at`, `kind` (`signup`, `confirm`, `unsubscribe`, `import`, `clean`, `staff_add`, `staff_change`), `ip`, `source`, `consent_text_version`, `user_id` NULL, `note` | Verlauf des Nachweises statt Überschreiben (Lücke 2.2) |
| `audit_log` | `id`, `at`, `user_id` NULL, `actor` (`web`, `cli`, `system`), `action`, `object_type`, `object_id`, `details` (JSON, ohne Adressen) | Protokoll: wer hat wann was geändert |

**Rechte** (feste Liste im Programm, Zuordnung zur Gruppe in der Datenbank): `kontakte.lesen`,
`kontakte.anlegen`, `kontakte.aendern`, `kontakte.abmelden`, `kontakte.export`, `benutzer.verwalten`
(Benutzer anlegen, sperren, Gruppen zuweisen), `gruppen.verwalten`. Jede Route prüft genau ein Recht; ohne
Gruppe darf ein Benutzer nichts. Der erste Benutzer entsteht über ein Unterkommando auf dem Server, das einen
einmaligen Einrichtungslink ausgibt; es gibt keinen Standardzugang. Der letzte Benutzer mit `benutzer.verwalten` lässt sich nicht sperren.

**Benutzer anlegen:** Wer `benutzer.verwalten` hat, legt Name, Adresse und Gruppen fest. Das Programm
schickt eine Einladung mit einmaligem Link (48 Stunden); der neue Benutzer richtet darüber seinen Passkey ein.

**Passkey:** ES256 mit `residentKey` und `userVerification` „required“, ohne Attestierung. Die Challenge
gilt 5 Minuten, einmal und nur für ihren Zweck; Ursprung, RP-ID, Benutzerprüfung und Signatur werden geprüft,
ein zurückfallender Zähler wird abgelehnt. Nach außen gibt es für jeden Fehler dieselbe Antwort.

**Neuer Passkey:** „Kein Passkey zur Hand?“ nimmt die Adresse und antwortet immer gleich (kein Hinweis, ob es
den Benutzer gibt); alternativ schickt ein Verwalter den Link. Der Link enthält 32 Zufallsbytes, gespeichert
wird nur der Hash, einmal verwendbar; selbst angefordert gilt er 60 Minuten, vom Verwalter geschickt 48 Stunden. Nach dem Einlösen enden alle Sitzungen des Benutzers. Drosselung je Adresse und IP wie bei
der Anmeldung der Leser.

**Adressen, die Mitarbeiter anlegen oder ändern:**

- *Anlegen:* Vorschlag als Vorgabe: Der Kontakt entsteht als `pending` mit `source = "mitarbeiter"` und
  bekommt die normale Bestätigungs-Mail. Aktiv wird er erst durch seine eigene Bestätigung, der Nachweis ist
  dann derselbe wie bei der Formular-Anmeldung. Ein direktes Aktivsetzen ohne Bestätigung wäre nur mit Pflichtfeld
  „Woher stammt die Einwilligung“ (`consent_events.note`) vertretbar, siehe Entscheidung 9.
- *Adresse ändern:* gilt als neue Adresse, also neue Bestätigungs-Mail an die neue Adresse; bis dahin bleibt
  die alte gültig.
- *Abmelden:* sofort, ohne Rückfrage. Ein abgemeldeter oder bereinigter Kontakt lässt sich von Mitarbeitern
  **nicht** wieder aktiv setzen; das geht nur über eine neue Anmeldung des Lesers.
- Jede dieser Handlungen schreibt eine Zeile in `consent_events` (mit `user_id`) und in `audit_log`.

Zielgruppen für Empfänger (Themen, Verteiler) sind davon unabhängig und nicht Teil dieses Abschnitts.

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
| Fotos aus dem Chat | `NEWSLETTER_FOTO_QUELLEN`: erlaubte Ursprünge der Chat-Anhänge, durch Komma getrennt; leer = aus. Ein ungültiger Eintrag verhindert den Start, sobald `/mcp` an ist (`src/main.rs:102`, `src/main.rs:279-281`) |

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
Weg (c) ist ohne eigene Technik abgedeckt und getestet: direkt, weitergereicht und gefälschte Angabe eines
nicht eingetragenen Servers (E2E-Test `n2_weitergereichte_anmeldung_ueber_den_website_server`, README
„Anmeldung über den Server der Website weiterreichen“, `docs/entscheidungen.md`).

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

Heute wird außer unbenutzten Fotos aus dem Chat (7 Tage, Abschnitt 1.5) nichts gelöscht. Vorschlag als
täglicher Lauf im Versand-Task:

| Daten | Vorschlag | Begründung |
|---|---|---|
| `pending`, nie bestätigt | löschen 30 Tage nach `signup_at` | keine Einwilligung zustande gekommen |
| `unsubscribed` | Adresse bleibt als Sperreintrag; `signup_ip`, `confirm_ip` nach Frist leeren | verhindert erneutes Anschreiben, z. B. durch einen späteren Import |
| `cleaned` | wie `unsubscribed` | |
| `deliveries` | nach 12 Monaten löschen oder auf Zahlen je Newsletter verdichten | Zustellnachweis nur begrenzt nötig |
| Löschung auf Wunsch | Kontakt samt Sendungen löschen (FK ohne Cascade beachten) | Recht auf Löschung |

Die Frist für die IP nach Abmeldung ist eine Entscheidung (Frage 8).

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

Die Fristen gelten für den Plan „Einrichtung Mo 7.12., erster Versand Di 8.12. oder Mi 9.12.“. Ist bis
Mo 7.12. 12:00 nichts abgenommen und eingerichtet, steht die Frage an, ob dieser eine Versand noch über
den bisherigen Dienst geht.

| # | Bis wann | Frage | Hintergrund und Vorschlag |
|---|---|---|---|
| 1 | **Sa 5.12.** | SMTP-Ausgang und seine Grenzen | Postfach beim Hoster oder Versanddienst? Davon hängen `NEWSLETTER_SEND_PER_*`, Versanddauer, TLS-Modus und SPF/DKIM ab. Ohne Zahlen bleibt es bei 10/60/500. Ohne Antwort kein Testversand am Montag. |
| 2 | **So 6.12.** | Öffentliche Adresse des Systems | `NEWSLETTER_PUBLIC_URL` steht in jedem Bestätigungs- und Abmeldelink; nach dem ersten Versand nicht mehr ändern. Nötig für Proxy, Zertifikat und die Einrichtung am Montag. |
| 3 | **So 6.12.** | Einbindung in die Website | Link/iframe auf `/anmelden`, API über denselben Proxy oder serverseitig weiterreichen (Abschnitt 3.5)? Vorschlag für den Start: Link auf `/anmelden`, das braucht keinen Umbau. |
| 4 | **So 6.12.** | Secrets im Swarm | `*_FILE`-Varianten ins Programm aufnehmen (Vorschlag, etwa eine Stunde Arbeit) oder Umgebungsdatei auf dem Server. Muss vor dem Paket für den Server feststehen. |
| 5 | **Mo 7.12., vor der Einrichtung** | Vertrauenswürdige Proxys | `NEWSLETTER_TRUSTED_PROXIES` auf das Netz des eigenen Proxys setzen. Eine noch gesetzte `NEWSLETTER_TRUST_PROXY` bricht den Start ab. |
| 6 | **Mo 7.12., vor dem echten Import** | Import: Ausnahme „nach Abmeldung neu angemeldet“ | Heute zählt nur `confirmed_at`. Soll bei wartenden Kontakten auch `signup_at` jünger als die Abmeldung reichen? Vor dem ersten Versand gibt es kaum eigene Anmeldungen; der Probelauf zeigt, ob der Fall überhaupt vorkommt. |
| 7 | **Mo 7.12., vor dem echten Import** | Angemeldete ohne Bestätigungszeit | Übernehmen (Vorgabe) oder mit `--ohne-bestaetigung ueberspringen` weglassen? Der Probelauf nennt die Zahl. |
| 8 | bis Ende Dezember | Aufbewahrung der IP nach Abmeldung, Löschfristen, Backups | Vorschlag: IP 3 Jahre nach Abmeldung leeren (Nachweisfrist), Adresse als Sperreintrag behalten; Fristen aus Abschnitt 4.3 und Aufbewahrung der Sicherungen bestätigen. Eine tägliche Sicherung sollte ab dem echten Import laufen. |
| 9 | vor dem Bau der Adresspflege (nicht vor dem 7.12.) | Dürfen Mitarbeiter Adressen ohne Bestätigungs-Mail aktiv setzen? | Vorschlag: nein, immer Bestätigungs-Mail (Abschnitt 2.3). Dazu: welche Benutzergruppen es zum Start gibt (Vorschlag „Adresspflege“ und „Verwaltung“) und ob der Reset-Link 60 Minuten gelten soll. |
| 10 | ohne Frist | Alter einsatzbezogener Satz in frühen öffentlichen Commits | Bleibt er in der Historie (nur Text, kein Secret) oder wird die Historie bereinigt? Bereinigen hieße Force-Push. |
