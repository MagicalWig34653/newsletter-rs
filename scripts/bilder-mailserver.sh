#!/usr/bin/env bash
# Screenshots der Mailserver-Seite nach docs/bilder/mailserver/ (hell/dunkel, 1280 und 390 Pixel breit):
# leer, Liste, Bearbeiten, Test-Mail ok, Test-Mail fehlgeschlagen, ohne Recht, Wahl im Newsletter.
# Startet das Programm ohne Übernahme aus der Umgebung (leere Liste), mit eigener MariaDB und eigenem Mailpit
# (nur Testdaten unter example.test) und räumt danach nur diese Container ab. make bilder-mailserver baut vorher die Oberfläche.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${CONTAINER_PRAEFIX:-newsletter-rs-bilder-ms}-mariadb
MP_NAME=${CONTAINER_PRAEFIX:-newsletter-rs-bilder-ms}-mailpit
OUT=${OUT:-$ROOT/docs/bilder/mailserver}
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
cargo build ${CARGO_JOBS:+-j "$CARGO_JOBS"}
neue_db "$DB_NAME" bilder
export APP_SMTP_FROM=
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_TRUSTED_PROXIES=127.0.0.1,::1
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app.log"; exit 1; }

# Prüfliste: jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein.
fehlt=0
for n in leer liste bearbeiten test-erfolg test-fehler ohne-recht newsletter-wahl; do
  for modus in hell dunkel; do
    for f in "$OUT/mailserver-$n-$modus.png" "$OUT/mailserver-$n-$modus-handy.png"; do
      [[ "$f" -nt "$TMP/beginn" ]] || { echo "fehlt: $f" >&2; fehlt=1; }
    done
  done
done
[[ $fehlt == 0 ]] || { echo "Bilder fehlen." >&2; exit 1; }
echo "fertig."
