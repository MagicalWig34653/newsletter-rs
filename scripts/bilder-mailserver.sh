#!/usr/bin/env bash
# Screenshots of the mail server page to docs/bilder/mailserver/ (light/dark, 1280 and 390 pixels wide):
# empty, list, editing (top and bottom), test mail ok and failed, delete confirmation, default switched,
# without the right, choice in the newsletter, password missing, password unreadable (restart with another key), target
# changed (asks for the password again, error, success), the switch "Mailserver im eigenen Netz" on the page "Server",
# the rejection of an internal target, a newsletter waiting for the permission (sending page, overview), and the
# test mail of a draft with a blocked target and the sending after the permission (running, deliveries still open).
# Starts the program without taking over from the environment (empty list), with its own MariaDB and its own Mailpit
# (test data under example.test only) and afterwards removes only these containers. make bilder-mailserver builds the UI
# first.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
OUT=${OUT:-$ROOT/docs/bilder/mailserver}
bilder_rahmen newsletter-rs-bilder-ms

bilder_dienste
export APP_SMTP_FROM=
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log"
VERWALTER_LINK=$(verwalter_link chef@example.test)
echo "Screenshots nach $OUT …"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app.log"; exit 1; }

# Service without permission for mail servers in the own network (as after the update): an approved newsletter waits,
# and an internal target is rejected. The command line has the test hook (approval via the test mail as in
# production), the service does not.
app_stopp
APP_INTERN=aus app_start "$ROOT/target/debug/newsletter" "$TMP/app-gesperrt.log"
echo "Guten Tag,

der Förderverein lädt zum Sommerfest ein." >"$TMP/text.txt"
VERSAND=$(app_befehl "$ROOT/target/debug/newsletter" campaign create --subject "Einladung zum Sommerfest" --text "$TMP/text.txt" | grep -Eo '[0-9]+' | head -1)
app_befehl "$ROOT/target/debug/newsletter" campaign test "$VERSAND" pruefer@example.test >/dev/null
CODE=""
for _ in $(seq 1 100); do
  ID=$(curl -fs "$E2E_MAILPIT_API/api/v1/search?query=to%3A%22pruefer%40example.test%22" | grep -Eo '"ID":"[^"]+"' | head -1 | cut -d'"' -f4 || true)
  [[ -n "$ID" ]] && CODE=$(curl -fs "$E2E_MAILPIT_API/api/v1/message/$ID" | grep -Eo 'Freigabe-Code: [0-9]+' | grep -Eo '[0-9]+' | head -1 || true)
  [[ -n "$CODE" ]] && break
  sleep 0.1
done
[[ -n "$CODE" ]] || { echo "Freigabe-Code fehlt" >&2; exit 1; }
app_befehl "$ROOT/target/debug/newsletter" campaign approve "$VERSAND" "$CODE" >/dev/null
# A draft for the test mail with a blocked target.
echo "Guten Tag,

der Förderverein lädt zum Sommerfest ein." >"$TMP/text2.txt"
ENTWURF=$(app_befehl "$ROOT/target/debug/newsletter" campaign create --subject "Entwurf zur Test-Mail" --text "$TMP/text2.txt" | grep -Eo '[0-9]+' | head -1)
VERWALTER_LINK=$(verwalter_link chef3@example.test)
# The permission at the end of this phase needs the operator's rights (page "Server").
docker exec "$DB_NAME" mariadb -uroot -p"$DB_ROOT_PW" bilder -e "UPDATE users SET superadmin = 1 WHERE email = 'chef3@example.test'"
PHASE=gesperrt VERSAND=$VERSAND ENTWURF=$ENTWURF BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app-gesperrt.log"; exit 1; }

# Restart with a different key: the stored passwords can no longer be read.
app_stopp
TEST_SCHLUESSEL=$(printf '%s' 'fedcba9876543210fedcba9876543210' | base64)
app_start "$ROOT/target/debug/newsletter" "$TMP/app2.log"
VERWALTER_LINK=$(verwalter_link chef2@example.test)
PHASE=unlesbar BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app2.log"; exit 1; }

# Checklist: every expected picture must have been written anew in this run.
for n in leer liste bearbeiten bearbeiten-unten test-erfolg test-fehler loeschen-rueckfrage standard-gewechselt \
  ohne-recht newsletter-wahl passwort-fehlt passwort-unlesbar passwort-unlesbar-bearbeiten ziel-geaendert ziel-fehler \
  ziel-erfolg server-schalter-aus server-schalter-an ziel-abgelehnt versand-wartet uebersicht-wartet test-mail-gesperrt; do
  for modus in hell dunkel; do
    for f in "$OUT/mailserver-$n-$modus.png" "$OUT/mailserver-$n-$modus-handy.png"; do
      bild_neu "$f"
    done
  done
done
for f in "$OUT/mailserver-versand-laeuft-hell.png" "$OUT/mailserver-uebersicht-laeuft-dunkel-handy.png"; do
  bild_neu "$f"
done
bilder_vollstaendig
echo "fertig."
