#!/usr/bin/env bash
# Erzeugt Screenshots aller Seitenzustände nach docs/bilder/stufe1/ (hell/dunkel, Desktop/Handy).
# Startet das Programm mit eigener MariaDB und eigenem Mailpit und räumt danach nur diese ab.
# Braucht Docker, Rust und Node; die Oberfläche muss gebaut sein (make bilder erledigt das).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/stufe1}
bilder_rahmen newsletter-rs-bilder

bilder_dienste
# Vertrauen in den Proxy, damit jede Bildserie eine eigene Absender-IP vorgeben kann (Drosselung).
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT node "$ROOT/scripts/bilder.mjs"

# Prüfliste: jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein.
DESKTOP="anmelden anmelden-fehler anmelden-danke bestaetigen bestaetigt link-ungueltig abmelden abgemeldet
  abmeldelink-ungueltig abmeldelink-danke seite-unbekannt drosselung abmeldelink-drosselung stoerung"
HANDY="anmelden anmelden-danke bestaetigen bestaetigt abmelden abgemeldet abmeldelink-ungueltig
  drosselung stoerung seite-unbekannt abmeldelink-drosselung"
for modus in hell dunkel; do
  for n in $DESKTOP; do f=$OUT/$n-$modus.png; bild_neu "$f"; done
  for n in $HANDY; do f=$OUT/$n-$modus-handy.png; bild_neu "$f"; done
done
bilder_vollstaendig
echo "fertig."
