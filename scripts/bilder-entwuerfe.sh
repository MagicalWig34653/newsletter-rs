#!/usr/bin/env bash
# Bilder zu „Entwürfe“ und „Versände“ nach docs/bilder/entwuerfe/ (hell/dunkel, Rechner 1280×800 und Handy 390×844):
# leere Listen, Listen, Entwurf mit Vorschau daneben bzw. hinter dem Umschalter, Bericht, Zustand nach der Freigabe.
# Eigene MariaDB und eigenes Mailpit (nur Beispieldaten unter example.test), Aufräumen nur dieser Container.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${BILDER_DB_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-entw}-mariadb}
MP_NAME=${BILDER_MP_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-bilder-entw}-mailpit}
OUT=${OUT:-$ROOT/docs/bilder/entwuerfe}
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
# Grenzen klein: der erste Versand passt hinein, der zweite bleibt mitten im Lauf stehen („läuft“).
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" \
  NEWSLETTER_SEND_PER_MINUTE=12 NEWSLETTER_SEND_PER_HOUR=8 NEWSLETTER_SEND_PER_DAY=500
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
echo "Bilder nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-entwuerfe.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
echo "fertig."
