#!/usr/bin/env bash
# Pictures of "Entwürfe" and "Versände" to docs/bilder/entwuerfe/ (light/dark, desktop 1280×800 and phone 390×844):
# empty lists, lists, draft with preview beside it or behind the switch, report, state after approval.
# Own MariaDB and own Mailpit (sample data under example.test only), only these containers are cleaned up.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/entwuerfe}
bilder_rahmen newsletter-rs-bilder-entw

# Like a real mail server: addresses under alt.example.test do not exist (failures in the report).
bilder_dienste --smtp-allowed-recipients '^[^@]+@example\.test$'
# Small limits: the first sending fits, the second stops midway ("läuft").
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" -- \
  --per-minute 12 --per-hour 8 --per-day 500
VERWALTER_LINK=$(verwalter_link chef@example.test)
echo "Bilder nach $OUT (Teil 1) …"
BILDER_TEIL=1 STATE=$TMP/sitzung.json BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-entwuerfe.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
# Part 2: same database but without the small limits. The sendings complete after approval, and every display mode
# gets its own newsletter with its own subject (no pile of identical, seemingly stuck sendings).
app_stopp
# The limits are stored with the mail server in the database (e2e-seed fills them only for an empty database).
docker exec "$DB_NAME" mariadb -uroot -p"$DB_ROOT_PW" bilder -e "UPDATE mailserver SET pro_minute = 500, pro_stunde = 500, pro_tag = 5000" >/dev/null
app_start "$ROOT/target/debug/newsletter" "$TMP/app2.log"
echo "Bilder nach $OUT (Teil 2) …"
BILDER_TEIL=2 STATE=$TMP/sitzung.json BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$OUT DB_CONTAINER=$DB_NAME \
  node "$ROOT/scripts/bilder-entwuerfe.mjs" || { tail -40 "$TMP/app2.log"; exit 1; }
echo "fertig."
