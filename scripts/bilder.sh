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
STOERUNG_PID=""

aufraeumen() {
  for p in "$APP_PID" "$STOERUNG_PID"; do
    if [[ -n "$p" ]]; then kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; fi
  done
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
# Zweite Instanz ohne erreichbaren Mailserver (Port 9 nimmt nichts an) für den Zustand „Störung“.
SMTP_ECHT=$E2E_SMTP_ADDR
E2E_SMTP_ADDR=127.0.0.1:9
app_start "$ROOT/target/debug/newsletter" "$TMP/stoerung.log" NEWSLETTER_TRUST_PROXY=1
STOERUNG_PID=$APP_PID BASE_STOERUNG=$BASE
E2E_SMTP_ADDR=$SMTP_ECHT
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_TRUST_PROXY=1
echo "Screenshots nach $OUT …"
BASE=$BASE BASE_STOERUNG=$BASE_STOERUNG MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT node "$ROOT/scripts/bilder.mjs"
echo "fertig."
