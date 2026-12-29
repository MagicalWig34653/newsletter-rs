#!/usr/bin/env bash
# Images and control counts of "write, check, send" (card BB05585F) to target/write-send-images (or $1).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=$(mkdir -p "${1:-target/write-send-images}" && cd "${1:-target/write-send-images}" && pwd)
bilder_rahmen newsletter-rs-bilder-write-send
bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$LINK DB_CONTAINER=$DB_NAME DB_NAME=bilder OUT=$OUT \
  node "$ROOT/scripts/write-send-images.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
