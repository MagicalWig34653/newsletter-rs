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
touch "$TMP/beginn"
sleep 1

playwright_bereit
mariadb_start "$DB_NAME"
mailpit_start "$MP_NAME"
cargo build
neue_db "$DB_NAME" bilder
# Vertrauen in den Proxy, damit jede Bildserie eine eigene Absender-IP vorgeben kann (Drosselung).
# Zweite Instanz ohne erreichbaren Mailserver (Port 9 nimmt nichts an) für den Zustand „Störung“.
SMTP_ECHT=$E2E_SMTP_ADDR
E2E_SMTP_ADDR=127.0.0.1:9
app_start "$ROOT/target/debug/newsletter" "$TMP/stoerung.log" NEWSLETTER_TRUSTED_PROXIES=127.0.0.1,::1
STOERUNG_PID=$APP_PID BASE_STOERUNG=$BASE
E2E_SMTP_ADDR=$SMTP_ECHT
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_TRUSTED_PROXIES=127.0.0.1,::1
echo "Screenshots nach $OUT …"
BASE=$BASE BASE_STOERUNG=$BASE_STOERUNG MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT node "$ROOT/scripts/bilder.mjs"

# Prüfliste: jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein.
DESKTOP="anmelden anmelden-fehler anmelden-danke bestaetigen bestaetigt link-ungueltig abmelden abgemeldet
  abmeldelink-ungueltig abmeldelink-danke seite-unbekannt drosselung abmeldelink-drosselung stoerung"
HANDY="anmelden anmelden-danke bestaetigen bestaetigt abmelden abgemeldet abmeldelink-ungueltig
  drosselung stoerung seite-unbekannt abmeldelink-drosselung"
fehlt=0
for modus in hell dunkel; do
  for n in $DESKTOP; do f=$OUT/$n-$modus.png; [[ "$f" -nt "$TMP/beginn" ]] || { echo "fehlt: $f" >&2; fehlt=1; }; done
  for n in $HANDY; do f=$OUT/$n-$modus-handy.png; [[ "$f" -nt "$TMP/beginn" ]] || { echo "fehlt: $f" >&2; fehlt=1; }; done
done
[[ $fehlt == 0 ]] || { echo "Bilder fehlen." >&2; exit 1; }
echo "fertig."
