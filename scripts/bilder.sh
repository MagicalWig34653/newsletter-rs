#!/usr/bin/env bash
# Creates screenshots of all page states to docs/bilder/stufe1/ (light/dark, desktop/phone).
# Starts the program with its own MariaDB and its own Mailpit and afterwards removes only these.
# Needs Docker, Rust and Node; the UI has to be built (make bilder does that).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/stufe1}
bilder_rahmen newsletter-rs-bilder

bilder_dienste
# Trust in the proxy so that every picture series can set its own sender IP (throttling).
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT node "$ROOT/scripts/bilder.mjs"

# Checklist: every expected picture must have been written anew in this run.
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
