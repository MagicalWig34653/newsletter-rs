#!/usr/bin/env bash
# Images of the system mails and reader pages (card 055890AC), with own containers (MariaDB, Mailpit).
# OUT=<folder> VARIANT="filled tall long empty" WITH_LOGO=1 scripts/system-mail-images.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/target/system-mail-images}
bilder_rahmen newsletter-rs-system-mails
playwright_bereit
mariadb_start "$DB_NAME"
mailpit_start "$MP_NAME"
cargo build --features e2e
for variant in ${VARIANT:-filled tall long empty}; do
  app_stopp
  neue_db "$DB_NAME" "images_$variant"
  mailpit_start "$MP_NAME"
  app_start "$ROOT/target/debug/newsletter" "$TMP/$variant.log"
  link=$(verwalter_link chef@example.test)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$link OUT=$OUT/$variant VARIANT=$variant \
    node "$ROOT/e2e/system-mail-images.mjs" || { tail -30 "$TMP/$variant.log"; exit 1; }
done
