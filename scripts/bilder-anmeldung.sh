#!/usr/bin/env bash
# Bilder der Anmeldung mit Passwort nach docs/bilder/anmeldung/ (hell/dunkel, Desktop/Handy): Der Browser-Test
# e2e/anmeldung.mjs läuft gegen eigene Container und legt dabei jeden Zustand ab. Nur Testdaten unter example.test.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/anmeldung}
bilder_rahmen newsletter-rs-bilder-anm

bilder_dienste
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" -- --mcp-http
# Die erste Person vom Server hat Rechte über alle Kunden; die zweite ist eine normale Mitarbeiterin.
app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef >/dev/null
EINLADUNG=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
EINLADUNG2=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email tom.muster@example.test --name "Tom Muster")
EINLADUNG3=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email ada.muster@example.test --name "Ada Muster")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API EINLADUNG=$EINLADUNG BILDER=$OUT EINLADUNG2=$EINLADUNG2 EINLADUNG3=$EINLADUNG3 MAIL_CONTAINER=$MP_NAME DB_CONTAINER=$DB_NAME DB_NAME=bilder \
  node "$ROOT/e2e/anmeldung.mjs" || { tail -40 "$TMP/app.log"; exit 1; }
