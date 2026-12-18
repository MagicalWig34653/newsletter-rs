#!/usr/bin/env bash
# Images for the address in mails (card 9BE7E000): settings, form dialog, reader page on the customer address,
# light and dark, phone and desktop, into docs/bilder/kundendomain/. Own containers newsletter-rs-bilder-kd-*.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/kundendomain}
bilder_rahmen newsletter-rs-bilder-kd
bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" NEWSLETTER_LINK_CHECK_LOCAL=an
VERWALTER_LINK=$(verwalter_link chef@example.test)
BASE=$BASE OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME node "$ROOT/scripts/customer-domain-images.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
