#!/usr/bin/env bash
# Bildbeleg der Bedienung durch den Assistenten: spielt den Ablauf über `newsletter mcp` durch und
# schreibt Bilder der echten Mails (aus Mailpit) nach docs/bilder/assistent/ sowie den Wortlaut aller
# Werkzeug-Antworten nach docs/abnahme/assistent-ablauf.md. Eigene Container, nur Testadressen.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=newsletter-rs-assistent-mariadb
MP_NAME=newsletter-rs-assistent-mailpit
aufraeumen() { container_weg "$DB_NAME" "$MP_NAME"; }
trap aufraeumen EXIT

playwright_bereit
mariadb_start "$DB_NAME"
# Wie ein echter Mailserver: Adressen unter alt.example.test gibt es nicht (Ablehnung beim Empfänger),
# damit die Rückmeldung auch nicht erreichbare Adressen zeigt.
mailpit_start "$MP_NAME" --smtp-allowed-recipients '^[^@]+@example\.test$'
cargo build --features e2e  # mit dem Testhaken für Mailpit im eigenen Netz
neue_db "$DB_NAME" assistent
BIN=$ROOT/target/debug/newsletter DB_URL=$APP_DB_URL SMTP_ADDR=$E2E_SMTP_ADDR MAILPIT_API=$E2E_MAILPIT_API \
  ROOT=$ROOT node "$ROOT/scripts/bilder-assistent.mjs"
