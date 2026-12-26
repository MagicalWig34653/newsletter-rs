#!/usr/bin/env bash
# Pictures of the sign-in with password to docs/bilder/anmeldung/ (light/dark, desktop/phone): the browser test
# e2e/anmeldung.mjs runs against its own containers and saves every state. Test data under example.test only.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/anmeldung}
bilder_rahmen newsletter-rs-bilder-anm

bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" -- --mcp-http
# The first person from the server has rights over all customers; the second is an ordinary staff member.
app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef >/dev/null
EINLADUNG=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
EINLADUNG2=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email tom.muster@example.test --name "Tom Muster")
EINLADUNG3=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email ada.muster@example.test --name "Ada Muster")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API EINLADUNG=$EINLADUNG BILDER=$OUT EINLADUNG2=$EINLADUNG2 EINLADUNG3=$EINLADUNG3 MAIL_CONTAINER=$MP_NAME DB_CONTAINER=$DB_NAME DB_NAME=bilder \
  node "$ROOT/e2e/anmeldung.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
