#!/usr/bin/env bash
# Bilder der Anmeldung mit Passwort nach docs/bilder/anmeldung/ (hell/dunkel, Desktop/Handy): Der Browser-Test
# e2e/anmeldung.mjs läuft gegen eigene Container und legt dabei jeden Zustand ab. Nur Testdaten unter example.test.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${CONTAINER_PRAEFIX:-newsletter-rs-bilder-anm}-mariadb
MP_NAME=${CONTAINER_PRAEFIX:-newsletter-rs-bilder-anm}-mailpit
OUT=${OUT:-$ROOT/docs/bilder/anmeldung}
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
cargo build --features e2e
neue_db "$DB_NAME" bilder
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_MCP_HTTP=an
# Die erste Person vom Server hat Rechte über alle Kunden; die zweite ist eine normale Mitarbeiterin.
app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef >/dev/null
EINLADUNG=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
EINLADUNG2=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email tom.muster@example.test --name "Tom Muster")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API EINLADUNG=$EINLADUNG BILDER=$OUT EINLADUNG2=$EINLADUNG2 MAIL_CONTAINER=$MP_NAME DB_CONTAINER=$DB_NAME DB_NAME=bilder \
  node "$ROOT/e2e/anmeldung.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
