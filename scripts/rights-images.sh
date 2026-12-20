#!/usr/bin/env bash
# Screenshots of the rights limits (who may change and remove whom) to docs/bilder/rights/, light and dark, desktop
# and phone. Own containers, test data under example.test only. Build the UI before (`npm run build` in frontend/).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/rights}
bilder_rahmen newsletter-rs-rights-img

bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
CHEF_LINK=$(verwalter_link chef@example.test)
mkdir -p "$OUT"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT CHEF_LINK=$CHEF_LINK node "$ROOT/scripts/rights-images.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
