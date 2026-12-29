#!/usr/bin/env bash
# Screenshots of the pages for several customers to docs/bilder/mandanten/ (light/dark, desktop/phone).
# Own MariaDB and own Mailpit (test data under example.test only); afterwards removes only these containers.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/mandanten}
bilder_rahmen newsletter-rs-bilder-kunden

bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
VERWALTER_LINK=$(verwalter_link chef@example.test)
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK node "$ROOT/scripts/bilder-mandanten.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
echo "fertig."
