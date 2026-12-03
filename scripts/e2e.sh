#!/usr/bin/env bash
# Echte End-to-End-Tests: Rust-Tests (Programm als Prozess) und Browser-Tests (Playwright) gegen
# MariaDB und Mailpit. Lokal startet das Skript eigene Container und entfernt danach nur diese.
# In der CI (E2E_EXTERN=1) kommen TEST_DATABASE_URL, E2E_SMTP_ADDR und E2E_MAILPIT_API von außen.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=newsletter-rs-e2e-mariadb
MP_NAME=newsletter-rs-e2e-mailpit
TMP=$(mktemp -d)
APP_PID=""

aufraeumen() {
  if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; fi
  if [[ -z "${E2E_EXTERN:-}" ]]; then container_weg "$DB_NAME" "$MP_NAME"; fi
  rm -rf "$TMP"
}
trap aufraeumen EXIT

if [[ -z "${E2E_EXTERN:-}" ]]; then
  echo "Container $DB_NAME und $MP_NAME …"
  mariadb_start "$DB_NAME"
  mailpit_start "$MP_NAME"
  DB_CONTAINER=$DB_NAME
else
  DB_CONTAINER=""
fi

echo "Rust-E2E-Tests …"
cargo build --features e2e
cargo test --features e2e --test e2e -- --test-threads=2

echo "Browser-E2E-Tests …"
playwright_bereit
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB:-browser}"
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API node "$ROOT/e2e/browser.mjs" || { cat "$TMP/app.log"; exit 1; }
echo "E2E grün."
