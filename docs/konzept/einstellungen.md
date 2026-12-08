# Einstellungen: was bleibt auf dem Server, was steht in der Verwaltung

Karte 322ED949 (Lino 7.12. 18:40): „Es soll aber alles was möglich ist, über die PWA einstellbar sein.“

Regel: In der Umgebung bleibt nur, was vor der ersten Anmeldung gebraucht wird, was Docker oder die Skripte selbst
lesen, was ein Geheimnis zum Entschlüsseln ist, oder was in der Verwaltung gefährlich wäre (Zugriff auf Dateien,
Befehle oder fremde Rechner des Servers). „Verwaltung“ = Seite *Einstellungen* bzw. *Mailserver* je Kunde.
Vorhandene Werte übernimmt das Programm beim ersten Start einmal; danach zählt nur die Verwaltung.

„Erweitert“ = `setup.sh` fragt es nur im Punkt *Erweitert* bzw. `settings.sh` zeigt es dort; es hat eine Vorgabe.
„Sonderfall“ = bleibt in der `.env`, steht aber in keinem Menü; ändern mit `settings.sh --set NAME=WERT`.

## Bleibt ENV

| Variable | Wo gefragt | Warum nicht in der Verwaltung |
|---|---|---|
| `STACK` | Setup | Name des Swarm-Stacks; nur Docker und die Skripte lesen ihn. |
| `NEWSLETTER_IMAGE` | Setup | Docker braucht das Abbild, bevor das Programm läuft. |
| `NEWSLETTER_IMAGE_TAG`, `NEWSLETTER_IMAGE_TAG_PREVIOUS`, `NEWSLETTER_MIGRATE_ON_START` | nie | Setzt `update.sh` selbst (Update und Rückweg). |
| `NEWSLETTER_SWARM_PORT` | Setup | Port, den Docker veröffentlicht. |
| `NEWSLETTER_PUBLIC_URL` | Setup | Adresse für Passkeys und Einrichtungslink; ohne sie kommt niemand in die Verwaltung. |
| `NEWSLETTER_TRUSTED_PROXIES` | Setup | Netze des Proxys vor dem Server; wer sie ändern kann, kann Leser-IPs fälschen. |
| `DATABASE_URL` | Setup (Secret) | Ohne Datenbank gibt es keine Verwaltung. |
| `NEWSLETTER_ENCRYPTION_KEY`, `…_OLD` | Setup erzeugt ihn | Schlüssel zu den Geheimnissen in der Datenbank; darf nicht daneben liegen. |
| `NEWSLETTER_REPLICAS`, `NEWSLETTER_CPU_LIMIT`, `NEWSLETTER_MEMORY_LIMIT` | Erweitert | Ressourcen setzt Docker beim Ausrollen. |
| `RUST_LOG` | Erweitert | Protokollstufe, gilt schon vor der Datenbankverbindung. |
| `NEWSLETTER_BACKUP_COMMAND` | Erweitert | Shell-Befehl auf dem Server; aus der Oberfläche änderbar wäre das Fernsteuerung des Servers. |
| `NEWSLETTER_PASSKEY_RP_ID`, `NEWSLETTER_PASSKEY_ORIGIN` | Sonderfall | Gilt für die Anmeldung selbst; ein falscher Wert sperrt alle aus. |
| `NEWSLETTER_MCP_IMPORT_DIR` | Sonderfall | Ordner im Container; aus der Oberfläche wäre es Lesezugriff auf beliebige Dateien. |
| `NEWSLETTER_TURNSTILE_VERIFY_URL` | Sonderfall | Nur für Tests; aus der Oberfläche ginge das Turnstile-Geheimnis an jede Adresse. |
| `COMPOSE_PROJECT_NAME`, `NEWSLETTER_PLATFORM`, `NEWSLETTER_PORT`, `MAILPIT_UI_PORT`, `MARIADB_*` | Compose | Betrifft die Container von Docker Compose. |

`NEWSLETTER_LISTEN` setzt das Abbild selbst und steht in keiner `.env`.

## Wandert in die Verwaltung (ENV nur noch Startwert)

| Variable | In der Verwaltung | Vorgabe | Warum |
|---|---|---|---|
| `NEWSLETTER_ACCENT_COLOR` | je Kunde, Anmeldeseite | `#0054a3` | Gestaltung. |
| `NEWSLETTER_SIGNUP_HEADING`, `…_INTRO`, `…_BUTTON` | je Kunde, Anmeldeseite | „Newsletter“, Standardsatz, „Anmelden“ | Texte. |
| `NEWSLETTER_TOPIC` | je Kunde, Anmeldeseite | Standardtext | Text nach der Bestätigung. |
| `NEWSLETTER_CONSENT_VERSION` | je Kunde, Einwilligung | `2026-12` | Ändert sich mit dem Einwilligungstext, nicht mit dem Server. |
| `NEWSLETTER_REPORT_TO` | je Kunde, Adressen | leer (aus) | Wer den Bericht liest, weiß der Kunde. |
| `NEWSLETTER_MCP_TEST_ADDRESSES` | je Kunde, Adressen | leer | Prüfadressen des Kunden. |
| `NEWSLETTER_SEND_MAX_ATTEMPTS` | je Kunde, Versand | 4 | Versandverhalten. |
| `NEWSLETTER_SEND_POLL_MS` | Versandtakt, nur Superadmin | 5 s | Ein Takt für den ganzen Server (ein Versandlauf für alle). |
| `NEWSLETTER_FOTO_QUELLEN` | je Kunde, Assistent, nur Superadmin | leer (aus) | Das Programm ruft diese Adressen ab; nur wer den Server verantwortet, darf sie setzen. |
| `NEWSLETTER_MCP_HTTP` | je Kunde, Assistent an/aus | aus | Ist er bei keinem Kunden an, antwortet `/mcp` wie bisher mit „nicht gefunden“. Braucht https. |
| `NEWSLETTER_WEBSITE_KEY`, `NEWSLETTER_TURNSTILE_SECRET` | je Kunde, Website-Anbindung | leer (aus) | Seit Mandanten Stufe 2 verschlüsselt in der Datenbank; Setup fragt sie nicht mehr, sie sind technisch nicht nötig. |

## Entfällt (nur noch einmalige Übernahme vom alten Stand)

| Variable | Stattdessen | Warum |
|---|---|---|
| `NEWSLETTER_SENDER_NAME`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_TLS`, `SMTP_USER`, `SMTP_FROM`, `SMTP_PASS` | *Mailserver* | Seit Mandanten Stufe 1 je Mailserver; die Übernahme läuft von selbst. |
| `NEWSLETTER_SEND_PER_MINUTE`, `…_PER_HOUR`, `…_PER_DAY` | *Mailserver*, Versandgrenzen | wie oben. |

Diese neun stehen nicht mehr in `.env.example`, `setup.sh` und `settings.sh`. Eine alte `.env`, die sie noch hat,
bleibt gültig.
