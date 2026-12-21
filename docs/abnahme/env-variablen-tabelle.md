# Variablen der .env: heute, Soll, Umsetzung, Grund (Karte 6F928B30)

> Nachtrag (Karte 6126F783): Die einmalige Übernahme alter `.env`-Werte (Spalte „Umgesetzt“: „Übernahme …“) ist entfernt. Das Programm
> liest diese Variablen nicht mehr; Update nur ab v0.12.0, ältere Stände zuerst auf v0.16.0. Die Tabelle zeigt den Stand der Karte 6F928B30.

Quelle der Spalten „heute“ und „Soll“: Konzept §8.2 (angenommen 10.12.). Spalte „Umgesetzt“: Stand dieses Branches.

| Variable | Heute | Soll | Umgesetzt | Grund |
|---|---|---|---|---|
| `NEWSLETTER_PUBLIC_URL` | Pflicht | bleibt (B) | bleibt in .env | Basis aller Links und der Passkey-Domain |
| `DB_HOST` | Pflicht (Swarm) | bleibt (B) | bleibt in .env | ohne Datenbank keine Verwaltung |
| `DB_PORT, DB_NAME, DB_USER` | 3306, newsletter, newsletter | bleibt (B), nur bei Abweichung | bleibt in .env | wie DB_HOST |
| `DB_PASSWORD` | Secret | bleibt (B) | Swarm-Secret | Passwort kann nicht in der Datenbank stehen |
| `NEWSLETTER_ENCRYPTION_KEY` | Pflicht, Secret | bleibt (B) | bleibt (Compose .env, Swarm Secret) | darf nie in der Datenbank liegen |
| `STACK` | newsletter | bleibt (B) | bleibt in .env | Skripte brauchen den Namen vor dem Start |
| `NEWSLETTER_SWARM_PORT, NEWSLETTER_PORT` | 38090, 8080 | Sonderfall (S) | bleibt, als „Nur Sonderfälle“ | nur bei belegtem Port |
| `NEWSLETTER_BACKUP_COMMAND` | leer | Sonderfall (S) | bleibt, als „Nur Sonderfälle“ | Betrieb des Servers |
| `NEWSLETTER_PASSKEY_RP_ID, _ORIGIN` | leer = aus PUBLIC_URL | Sonderfall (S) | bleibt, als „Nur Sonderfälle“ | normalerweise abgeleitet |
| `NEWSLETTER_ACCENT_COLOR` | #0054a3 | Verwaltung (V) | aus Vorlage und Settings entfernt; Übernahme beim ersten Start | Aussehen gehört zum Kunden |
| `NEWSLETTER_SIGNUP_HEADING, _INTRO, _BUTTON, NEWSLETTER_TOPIC` | Standardtexte | Verwaltung (V) | aus Vorlage und Settings entfernt; Übernahme beim ersten Start | Anlass der Karte |
| `NEWSLETTER_CONSENT_VERSION` | 2026-12 | Verwaltung (V) | aus Vorlage entfernt; Stand in der Datenbank, Hinweis in Einstellungen | Version gehört zum Einwilligungstext |
| `NEWSLETTER_REPORT_TO, NEWSLETTER_MCP_TEST_ADDRESSES` | leer | Verwaltung (V) | aus Vorlage entfernt; Übernahme, Einstellungen > Adressen | Personen wechseln |
| `NEWSLETTER_MCP_HTTP, NEWSLETTER_FOTO_QUELLEN` | aus / leer | Verwaltung (V, Superadmin) | aus Vorlage entfernt; Übernahme, Seite Server | Schalter der Installation, ohne Neustart |
| `NEWSLETTER_TRUSTED_PROXIES` | leer | automatisch (E) + Verwaltung | aus Vorlage entfernt; private Netze automatisch, Zusätze unter Server | Proxy-Netz wird erkannt |
| `NEWSLETTER_MCP_IMPORT_DIR` | leer | Verwaltung je Kunde (V) | noch Umgebung (Mount-Ordner), nicht in der Vorlage | Betrieb des Stacks, Zuordnung je Kunde folgt |
| `NEWSLETTER_WEBSITE_KEY, NEWSLETTER_TURNSTILE_SECRET` | Secret | Verwaltung (V) | aus Vorlage entfernt; nur Übernahme, Einstellungen | je Kunde verschlüsselt in der Datenbank |
| `NEWSLETTER_IMAGE` | ghcr.io/… | fest (F) | aus Vorlage entfernt; fest in Stack/update.sh, nicht überschreibbar | Abbild ist das Produkt |
| `NEWSLETTER_IMAGE_TAG, _PREVIOUS, NEWSLETTER_MIGRATE_ON_START` | von update.sh | Zustand (Z) | IMAGE_TAG bleibt als „von update.sh gesetzt“; PREVIOUS/MIGRATE nicht mehr in der Vorlage | Zustand, keine Einstellung |
| `NEWSLETTER_REPLICAS, _CPU_LIMIT, _MEMORY_LIMIT` | 1, 1.0, 256M | fest (F) | aus Vorlage entfernt; fest im Stack, nicht überschreibbar | nie geändert |
| `RUST_LOG, NEWSLETTER_SEND_MAX_ATTEMPTS, NEWSLETTER_SEND_POLL_MS, NEWSLETTER_TURNSTILE_VERIFY_URL` | info, 4, 5000, Cloudflare | fest (F) | aus Vorlage, Stack und Settings entfernt; fest im Programm | niemand stellt das im Betrieb |
| `NEWSLETTER_PLATFORM, MARIADB_DATABASE, MARIADB_USER, COMPOSE_PROJECT_NAME, MAILPIT_UI_PORT` | Standards | fest (F) | aus Vorlage entfernt; Standard gilt | doppelte Namen / nur Entwicklung |
| `*_SECRET (DB_PASSWORD_SECRET, ENCRYPTION_KEY_SECRET, WEBSITE_KEY_SECRET, TURNSTILE_SECRET_SECRET, DATABASE_URL_SECRET)` | leer = <STACK>_<Zweck> | fest (F) | aus Vorlage entfernt; Regel <STACK>_<Zweck> gilt | Umbenennung kam nie vor |
| `MARIADB_PASSWORD, MARIADB_ROOT_PASSWORD` | von Hand (Compose) | erzeugt (E) | setup.sh erzeugt; Platzhalter in der Vorlage | Mensch muss sie nie kennen |
| `NEWSLETTER_ENCRYPTION_KEY_OLD` | leer | nur beim Wechsel | aus Vorlage entfernt; Deploy-Anleitung „Schlüssel wechseln“ | vorübergehend |
| `NEWSLETTER_SENDER_NAME, SMTP_HOST/PORT/TLS/USER/FROM/PASS, NEWSLETTER_SEND_PER_MINUTE/HOUR/DAY` | leer | Altlast (A) | aus Vorlage entfernt; Übernahme beim Update bleibt, Entfernen in der Aufräum-Fassung (Schritt 7) | Mailserver stehen in der Verwaltung |
| `NEWSLETTER_TRUST_PROXY, NEWSLETTER_LISTEN` | – | A / F | Start bricht ab bzw. fest 0.0.0.0:8080 | unverändert |
| `DATABASE_URL, DATABASE_URL_FILE` | alter Weg | Altlast (A) | nur Rückweg | bleibt bis zur Aufräum-Fassung |

Ergebnis: `.env.example` hat 15 statt 60 Zuweisungen (Konzept: 8 + 4 Sonderfälle, dazu Compose-Platzhalter und Zustand von update.sh). Die Stacks reichen Übernahmequellen und feste Werte weiter durch (Standardwerte), damit ein bestehendes `.env` beim Update gelesen wird; dort gelten sie nur beim ersten Start.
