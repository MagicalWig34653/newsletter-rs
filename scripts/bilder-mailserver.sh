#!/usr/bin/env bash
# Screenshots der Mailserver-Seite nach docs/bilder/mailserver/ (hell/dunkel, 1280 und 390 Pixel breit):
# leer, Liste, Bearbeiten (oben und unten), Test-Mail ok und fehlgeschlagen, Löschen-Rückfrage, Standard gewechselt,
# ohne Recht, Wahl im Newsletter, Passwort fehlt, Passwort nicht lesbar (Neustart mit anderem Schlüssel), Ziel geändert
# (Passwort neu verlangen, Fehler, Erfolg), der Schalter „Mailserver im eigenen Netz“ auf der Seite „Server“, die
# Ablehnung eines internen Ziels, ein Newsletter, der auf die Freigabe wartet (Versandseite, Übersicht), und die
# Test-Mail eines Entwurfs bei gesperrtem Ziel und der Versand nach der Freigabe (läuft, Sendungen noch offen).
# Startet das Programm ohne Übernahme aus der Umgebung (leere Liste), mit eigener MariaDB und eigenem Mailpit
# (nur Testdaten unter example.test) und räumt danach nur diese Container ab. make bilder-mailserver baut vorher die Oberfläche.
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

# Dienst ohne Freigabe für Mailserver im eigenen Netz (wie nach dem Update): ein freigegebener Newsletter wartet,
# und ein internes Ziel wird abgelehnt. Die Befehlszeile hat den Testhaken (Freigabe über die Test-Mail wie im
# Betrieb), der Dienst nicht.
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
# Ein Entwurf für die Test-Mail bei gesperrtem Ziel.
echo "Guten Tag,

der Förderverein lädt zum Sommerfest ein." >"$TMP/text2.txt"
ENTWURF=$(app_befehl "$ROOT/target/debug/newsletter" campaign create --subject "Entwurf zur Test-Mail" --text "$TMP/text2.txt" | grep -Eo '[0-9]+' | head -1)
VERWALTER_LINK=$(verwalter_link chef3@example.test)
# Die Freigabe am Ende dieser Phase braucht die Rechte des Betreibers (Seite „Server“).
docker exec "$DB_NAME" mariadb -uroot -p"$DB_ROOT_PW" bilder -e "UPDATE users SET superadmin = 1 WHERE email = 'chef3@example.test'"
PHASE=gesperrt VERSAND=$VERSAND ENTWURF=$ENTWURF BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app-gesperrt.log"; exit 1; }

# Neustart mit einem anderen Schlüssel: die gespeicherten Passwörter lassen sich nicht mehr lesen.
app_stopp
TEST_SCHLUESSEL=$(printf '%s' 'fedcba9876543210fedcba9876543210' | base64)
app_start "$ROOT/target/debug/newsletter" "$TMP/app2.log"
VERWALTER_LINK=$(verwalter_link chef2@example.test)
PHASE=unlesbar BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR OUT=$OUT VERWALTER_LINK=$VERWALTER_LINK \
  node "$ROOT/scripts/bilder-mailserver.mjs" || { tail -40 "$TMP/app2.log"; exit 1; }

# Prüfliste: jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein.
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
