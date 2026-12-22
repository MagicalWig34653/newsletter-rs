#!/usr/bin/env bash
# Concept "grouped menu entries": pictures and a click-through of a prototype in the real admin UI (no product code).
# Own containers, invented data only. Build the UI before (`npm run build` in frontend/).
set -euo pipefail
cd "$(dirname "$0")/../.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/menu-groups-concept}
bilder_rahmen newsletter-rs-menu-img
bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
CHEF_LINK=$(verwalter_link chef@example.test)
mkdir -p "$OUT"
BASE=$BASE OUT=$OUT CHEF_LINK=$CHEF_LINK node "$ROOT/docs/konzept/menu-groups-mockups.mjs" ||
  { tail -40 "$TMP/app.log"; exit 1; }
