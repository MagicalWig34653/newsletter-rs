#!/usr/bin/env bash
# Bilder zur Adresse in E-Mails (Karte 9BE7E000): Einstellungen, Formular-Dialog, Leserseite auf der Kunden-Adresse,
# hell und dunkel, Handy und Rechner, nach docs/bilder/kundendomain/. Eigene Container newsletter-rs-bilder-kd-*.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/kundendomain}
bilder_rahmen newsletter-rs-bilder-kd
bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_LINK_CHECK_LOCAL=an
VERWALTER_LINK=$(verwalter_link chef@example.test)
BASE=$BASE OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME node "$ROOT/scripts/bilder-kundendomain.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
