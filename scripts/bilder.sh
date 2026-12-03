#!/usr/bin/env bash
# Erzeugt Screenshots aller Seitenzustände nach docs/bilder/stufe1/ (hell/dunkel, Desktop/Handy).
# Startet das Programm mit eigener MariaDB und eigenem Mailpit und räumt danach nur diese ab.
# Braucht Docker, Rust und Node; die Oberfläche muss gebaut sein (make bilder erledigt das).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=newsletter-rs-bilder-mariadb
MP_NAME=newsletter-rs-bilder-mailpit
OUT=${OUT:-$ROOT/docs/bilder/stufe1}
TMP=$(mktemp -d)
APP_PID=""

aufraeumen() {
  if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; fi
  container_weg "$DB_NAME" "$MP_NAME"
  rm -rf "$TMP"
}
trap aufraeumen EXIT

playwright_bereit
mariadb_start "$DB_NAME"
mailpit_start "$MP_NAME"
cargo build
neue_db "$DB_NAME" bilder
# Vertrauen in den Proxy, damit jede Bildserie eine eigene Absender-IP vorgeben kann (Drosselung).
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_TRUST_PROXY=1
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT node "$ROOT/scripts/bilder.mjs"
echo "fertig."
