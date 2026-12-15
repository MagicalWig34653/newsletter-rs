#!/usr/bin/env bash
# Bilder zum Newsletter-Icon oben links nach docs/bilder/icon-oben-links/ (hell/dunkel, Rechner und Handy).
# Eigene MariaDB und eigenes Mailpit (nur Beispieldaten unter example.test), Aufräumen nur dieser Container.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${BILDER_DB_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-icon}-mariadb}
MP_NAME=${BILDER_MP_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-icon}-mailpit}
OUT=${OUT:-$ROOT/docs/bilder/icon-oben-links}
TMP=$(mktemp -d)
APP_PID=""

aufraeumen() {
  if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; fi
  container_weg "$DB_NAME" "$MP_NAME"
  rm -rf "$TMP"
}
trap aufraeumen EXIT
touch "$TMP/beginn"
sleep 1

playwright_bereit
mariadb_start "$DB_NAME"
# Wie ein echter Mailserver: Adressen unter alt.example.test gibt es nicht (Fehlschläge im Bericht).
mailpit_start "$MP_NAME" --smtp-allowed-recipients '^[^@]+@example\.test$'
cargo build --features e2e
neue_db "$DB_NAME" bilder
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
echo "Bilder nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-icon.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
echo "fertig."
