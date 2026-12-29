#!/usr/bin/env bash
# Fresh Compose installation as at the operator's, screen by screen as pictures (light and dark) to docs/bilder/deploy/.
# Flow: empty project folder (only the files of the branch deploy) -> setup.sh in a tmux window -> every screen is read
# as colored text and rendered as PNG -> sign-in and test mail with e2e/verwaltung.mjs against the fresh instance
# (Mailpit, made-up addresses) -> update.sh (what's new, one confirmation) -> settings.sh -> healthcheck,
# backup, way back, restore -> remove everything again. The swarm is recorded for real in scripts/bilder-swarm.sh.
# Own containers and projects with prefix newsletter-rs- only. Requires: tmux, whiptail, Docker, ABBILD (built locally).
#   ABBILD=newsletter-rs-lokal:abnahme scripts/bilder-setup.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
ABBILD=${ABBILD:-newsletter-rs-lokal:abnahme}
IMG=ghcr.io/magicalwig34653/newsletter-rs  # fixed in the stack; the local image is tagged under it
PROJEKT=newsletter-rs-abnahme
SESSION=newsletter-rs-bild
PORT=${PORT:-18080} UI_PORT=${UI_PORT:-18025}
OUT=${OUT:-$ROOT/docs/bilder/deploy}
TMP=$(mktemp -d /tmp/newsletter.XXXXXX)
P=$TMP/projekt
mkdir -p "$OUT" "$TMP/ans" "$P"
# shellcheck source=scripts/dienste.sh
source "$ROOT/scripts/dienste.sh"
# shellcheck source=scripts/bilder-lib.sh
source "$ROOT/scripts/bilder-lib.sh"

aufraeumen() {
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  [ ! -f "$P/.env" ] || docker compose -p "$PROJEKT" --env-file "$P/.env" -f "$P/deploy/compose/compose.yaml" down -v >/dev/null 2>&1 || true
  docker rmi "$IMG:sha-aaaaaaa" "$IMG:sha-bbbbbbb" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

# Project folder like the branch deploy
deploy/branch/export.sh "$P"
# locally built image instead of ghcr.io, own ports and project name
# The script appends lines that are not (or no longer) in the template.
{
  printf 'COMPOSE_PROJECT_NAME=%s\nMAILPIT_UI_PORT=%s\n' "$PROJEKT" "$UI_PORT"
  # the locally built image only has this machine's architecture (the published one has both)
  printf 'NEWSLETTER_PLATFORM=linux/%s\n' "$(docker version --format '{{.Server.Arch}}')"
} >> "$P/.env.example"
sed -i.bak "s#^NEWSLETTER_PORT=.*#NEWSLETTER_PORT=$PORT#" "$P/.env.example"
rm -f "$P/.env.example.bak"
# two states from the same program: old (0.1.0) and new (0.2.0 with a Breaking entry in the change list)
abbilder_bauen "$ABBILD" "$IMG"

echo "== Compose: setup.sh (zwei Themen)"
fenster 24
taste 'deploy/compose/setup.sh --tag sha-aaaaaaa' Enter
warte "Zwei kurze Fragen"; schuss compose-01-willkommen "deploy/compose/setup.sh"; taste Enter
warte "1 von 2"; schuss compose-02-adresse "deploy/compose/setup.sh"; tippe "http://localhost:$PORT"; taste Enter
warte "2 von 2"; schuss compose-03-verwalter "deploy/compose/setup.sh"; tippe chef@example.test; taste Enter
warte "Noch ist nichts angelegt"; schuss compose-03b-uebersicht "deploy/compose/setup.sh"
taste Up; sleep 0.2; taste Enter   # dry run
warte "nichts wird angelegt" 120; schuss compose-03c-trockenlauf "deploy/compose/setup.sh"; taste Tab; sleep 0.3; taste Enter
warte "Noch ist nichts angelegt"; taste Enter
warte "Anlegen"; schuss compose-04-bestaetigung "deploy/compose/setup.sh"; taste Enter
warte "Prüfen:" 300
sleep 2
# End of the output with setup link and proxy hint (the last 45 lines, not just the 24-line window)
schuss compose-05-fertig "deploy/compose/setup.sh" 45
tmux capture-pane -p -J -S - -t "$SESSION" > "$TMP/setup.txt"
LINK=$(grep -Eo 'http://localhost:[0-9]+/[^ ]*token=[A-Za-z0-9_%-]+' "$TMP/setup.txt" | head -1)
[ -n "$LINK" ] || { echo "kein Einrichtungslink in der Ausgabe" >&2; cat "$TMP/setup.txt" >&2; exit 1; }
grep -q "127.0.0.1:$PORT" "$TMP/setup.txt" || { echo "Proxy-Hinweis nennt nicht Port $PORT" >&2; exit 1; }

echo "== healthcheck.sh"
fenster 16
taste 'deploy/compose/healthcheck.sh' Enter; warte "ready"; schuss compose-06-healthcheck "deploy/compose/healthcheck.sh"

echo "== Anmeldung und Test-Mail (Browser-E2E gegen die frische Instanz)"
# The mail server is normally entered in the administration under "Mailserver"; here directly in the database (no
# sign-in).
docker compose -p "$PROJEKT" --env-file "$P/.env" -f "$P/deploy/compose/compose.yaml" exec -T db \
  sh -c 'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE" -e "$1"' sh \
  "INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse, standard) VALUES ('Testmailserver', 'mailpit', 1025, 'none', 'Beispielpraxis', 'newsletter@example.test', 1); INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
playwright_bereit
# The E2E ages sessions in the database: container, name and root password of the fresh installation.
db() { docker compose -p "$PROJEKT" --env-file "$P/.env" -f "$P/deploy/compose/compose.yaml" "$@"; }
DB_CONTAINER="$(db ps -q db)" DB_NAME="$(db exec -T db printenv MARIADB_DATABASE)" \
DB_ROOT_PW="$(sed -n 's/^MARIADB_ROOT_PASSWORD=//p' "$P/.env")" \
E2E_OHNE_MCP=1 E2E_ZIELE_GESPERRT=1 BASE="http://localhost:$PORT" MAILPIT_API="http://localhost:$UI_PORT" VERWALTER_LINK="$LINK" node "$ROOT/e2e/verwaltung.mjs" >"$TMP/e2e.log" 2>&1 ||
  { cat "$TMP/e2e.log"; exit 1; }
echo "Browser-E2E gegen die frische Instanz: grün"
{ echo "Browser-E2E gegen die frische Compose-Installation (http://localhost:$PORT): Passkey einrichten, anmelden, Test-Mail an chef@example.test, Freigabe mit Code"; tail -3 "$TMP/e2e.log"; } > "$OUT/compose-e2e-anmeldung-testmail.txt"
mailpit_bild "http://localhost:$UI_PORT" compose-07-testmail-mailpit chef@example.test Neuigkeiten

echo "== update.sh: Was ist neu (Breaking, Handgriffe, Neu), eine Bestätigung"
fenster 30
taste 'deploy/compose/update.sh --no-tui --tag sha-bbbbbbb' Enter
warte "[j/N]" 60
schuss compose-08-update-zeilenmodus "deploy/compose/update.sh --no-tui" 45
tippe "n"; taste Enter; warte "abgebrochen" 30
fenster 24
taste 'deploy/compose/update.sh --tag sha-bbbbbbb' Enter
warte "<Ja>" 60
schuss compose-09-update-dialog "deploy/compose/update.sh"
taste Tab; sleep 0.3; taste Enter   # yes (Tab jumps from the list to the buttons)
warte "fertig: sha-bbbbbbb" 300; sleep 1
schuss compose-10-update-fertig "deploy/compose/update.sh" 30

echo "== Rückweg (update.sh --rollback)"
fenster 24
taste 'deploy/compose/update.sh --rollback' Enter
warte "<Ja>" 60
schuss compose-11-rollback-frage "deploy/compose/update.sh --rollback"
taste Enter
warte "fertig (Rückweg" 300; sleep 1
schuss compose-12-rollback-fertig "deploy/compose/update.sh --rollback" 20

echo "== backup.sh, settings.sh und restore.sh"
fenster 16
taste 'deploy/compose/backup.sh' Enter; warte "newsletter-" 120; sleep 1; schuss compose-13-backup "deploy/compose/backup.sh"
fenster 24
taste 'deploy/compose/settings.sh' Enter; warte "Gruppe" 30; schuss compose-14-einstellungen "deploy/compose/settings.sh"
taste Escape; sleep 1
fenster 24
DATEI=$(find "$P/backups" -mindepth 1 -maxdepth 1 -type d | head -1)
taste "deploy/compose/restore.sh $DATEI" Enter
warte "<Nein>" 60
schuss compose-15-restore-frage "deploy/compose/restore.sh"   # the default is No (--defaultno)
taste Enter; warte "abgebrochen" 30; sleep 1
schuss compose-16-restore-abgebrochen "deploy/compose/restore.sh" 20
taste 'deploy/compose/restore.sh '"$DATEI" Enter
warte "<Nein>" 60
taste Left; taste Enter   # yes
warte "zurückgespielt" 300; sleep 1
schuss compose-17-restore-fertig "deploy/compose/restore.sh" 30

echo "== Bilder rendern"
rendern
# Keep the setup token out of the repo (gitleaks), even if the instance is gone
sed -E 's/token=[A-Za-z0-9_%-]+/token=…/g' "$TMP/setup.txt" > "$OUT/setup-compose-mitschnitt.txt"
echo "fertig: $OUT"
