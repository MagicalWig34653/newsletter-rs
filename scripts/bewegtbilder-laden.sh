#!/usr/bin/env bash
# Kurze Bewegtbilder (animiertes WebP) der Platzhalter beim Laden: je Hauptansicht Rechner hell und Handy dunkel.
# Startet das Programm mit eigener MariaDB und eigenem Mailpit (nur Testdaten unter example.test) und räumt danach
# nur diese Container ab. Braucht Docker, Rust, Node und img2webp (libwebp). Ausgabe: OUT (Standard target/bewegtbilder-laden,
# nicht im Repository).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${BEWEGT_DB_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bewegt}-mariadb}
MP_NAME=${BEWEGT_MP_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bewegt}-mailpit}
OUT=${OUT:-$ROOT/target/bewegtbilder-laden}
TMP=$(mktemp -d)
APP_PID=""

aufraeumen() {
  if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; fi
  container_weg "$DB_NAME" "$MP_NAME"
  rm -rf "$TMP"
}
trap aufraeumen EXIT

command -v img2webp >/dev/null || { echo "img2webp fehlt (libwebp)" >&2; exit 1; }
playwright_bereit
mariadb_start "$DB_NAME"
mailpit_start "$MP_NAME"
cargo build --features e2e
neue_db "$DB_NAME" bewegt
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_TRUSTED_PROXIES=127.0.0.1
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
echo "Bewegtbilder nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT FRAMES=${FRAMES:-} DAUER=${DAUER:-4.8} TMP=$TMP VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bewegtbilder-laden.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
echo "fertig."
