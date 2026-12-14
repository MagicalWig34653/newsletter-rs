#!/usr/bin/env bash
# Screenshots der Seiten für mehrere Kunden nach docs/bilder/mandanten/ (hell/dunkel, Desktop/Handy).
# Eigene MariaDB und eigener Mailpit (nur Testdaten unter example.test); räumt danach nur diese Container ab.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${BILDER_DB_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-kunden}-mariadb}
MP_NAME=${BILDER_MP_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-kunden}-mailpit}
OUT=${OUT:-$ROOT/docs/bilder/mandanten}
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
mailpit_start "$MP_NAME"
cargo build --features e2e
neue_db "$DB_NAME" bilder
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK node "$ROOT/scripts/bilder-mandanten.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
echo "fertig."
