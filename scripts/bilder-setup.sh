#!/usr/bin/env bash
# Frische Compose-Installation wie beim Betreiber, Maske für Maske als Bild (hell und dunkel) nach docs/bilder/deploy/.
# Ablauf: leerer Projektordner (nur die Dateien des Branches deploy) -> setup.sh in einem tmux-Fenster -> jede Maske wird
# als Text mit Farben gelesen und als PNG gerendert -> Anmeldung und Test-Mail mit e2e/verwaltung.mjs gegen die frische
# Instanz (Mailpit, erfundene Adressen) -> update.sh (Was ist neu, eine Bestätigung) -> settings.sh -> healthcheck,
# Sicherung, Rückweg, Zurückspielen -> alles wieder entfernen. Der Swarm wird in scripts/bilder-swarm.sh echt aufgenommen.
# Nur eigene Container und Projekte mit Präfix newsletter-rs-. Voraussetzung: tmux, whiptail, Docker, ABBILD (lokal gebaut).
#   ABBILD=newsletter-rs-lokal:abnahme scripts/bilder-setup.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
ABBILD=${ABBILD:-newsletter-rs-lokal:abnahme}
IMG=ghcr.io/magicalwig34653/newsletter-rs  # fest im Stack; das lokale Abbild wird darunter getaggt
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

# Projektordner wie der Branch deploy (feste Dateiliste aus .github/workflows/deploy-branch.yml)
mkdir -p "$P/deploy/swarm" "$P/deploy/compose" "$P/deploy/proxy"
cp .env.example CHANGELOG.md "$P/"
cp deploy/swarm/*.sh deploy/swarm/*.tsv deploy/swarm/stack.yaml deploy/swarm/stack.smtp-pass.yaml "$P/deploy/swarm/"
cp deploy/compose/* "$P/deploy/compose/"
cp deploy/proxy/* "$P/deploy/proxy/"
# lokal gebautes Abbild statt ghcr.io, eigene Ports und Projektname
# Zeilen, die nicht (mehr) in der Vorlage stehen, hängt das Skript an.
{
  printf 'COMPOSE_PROJECT_NAME=%s\nMAILPIT_UI_PORT=%s\n' "$PROJEKT" "$UI_PORT"
  # das lokal gebaute Abbild hat nur die Architektur dieses Rechners (das veröffentlichte hat beide)
  printf 'NEWSLETTER_PLATFORM=linux/%s\n' "$(docker version --format '{{.Server.Arch}}')"
} >> "$P/.env.example"
sed -i.bak "s#^NEWSLETTER_PORT=.*#NEWSLETTER_PORT=$PORT#" "$P/.env.example"
rm -f "$P/.env.example.bak"
# zwei Stände aus demselben Programm: alt (0.1.0) und neu (0.2.0 mit Breaking-Eintrag in der Änderungsliste)
abbilder_bauen "$ABBILD" "$IMG"

echo "== Compose: setup.sh (zwei Themen)"
fenster 24
taste 'deploy/compose/setup.sh --tag sha-aaaaaaa' Enter
warte "Zwei kurze Fragen"; schuss compose-01-willkommen "deploy/compose/setup.sh"; taste Enter
warte "1 von 2"; schuss compose-02-adresse "deploy/compose/setup.sh"; tippe "http://localhost:$PORT"; taste Enter
warte "2 von 2"; schuss compose-03-verwalter "deploy/compose/setup.sh"; tippe chef@example.test; taste Enter
warte "Noch ist nichts angelegt"; schuss compose-03b-uebersicht "deploy/compose/setup.sh"
taste Up; sleep 0.2; taste Enter   # Trockenlauf
warte "nichts wird angelegt" 120; schuss compose-03c-trockenlauf "deploy/compose/setup.sh"; taste Tab; sleep 0.3; taste Enter
warte "Noch ist nichts angelegt"; taste Enter
warte "Anlegen"; schuss compose-04-bestaetigung "deploy/compose/setup.sh"; taste Enter
warte "Prüfen:" 300
sleep 2
# Ende der Ausgabe samt Einrichtungslink und Proxy-Hinweis (die letzten 45 Zeilen, nicht nur das 24-Zeilen-Fenster)
schuss compose-05-fertig "deploy/compose/setup.sh" 45
tmux capture-pane -p -J -S - -t "$SESSION" > "$TMP/setup.txt"
LINK=$(grep -Eo 'http://localhost:[0-9]+/[^ ]*token=[A-Za-z0-9_%-]+' "$TMP/setup.txt" | head -1)
[ -n "$LINK" ] || { echo "kein Einrichtungslink in der Ausgabe" >&2; cat "$TMP/setup.txt" >&2; exit 1; }
grep -q "127.0.0.1:$PORT" "$TMP/setup.txt" || { echo "Proxy-Hinweis nennt nicht Port $PORT" >&2; exit 1; }

echo "== healthcheck.sh"
fenster 16
taste 'deploy/compose/healthcheck.sh' Enter; warte "ready"; schuss compose-06-healthcheck "deploy/compose/healthcheck.sh"

echo "== Anmeldung und Test-Mail (Browser-E2E gegen die frische Instanz)"
# Den Mailserver trägt sonst die Verwaltung unter „Mailserver“ ein; hier direkt in der Datenbank (Mailpit ohne Anmeldung).
docker compose -p "$PROJEKT" --env-file "$P/.env" -f "$P/deploy/compose/compose.yaml" exec -T db \
  sh -c 'mariadb -u"$MARIADB_USER" -p"$MARIADB_PASSWORD" "$MARIADB_DATABASE" -e "$1"' sh \
  "INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse, standard) VALUES ('Testmailserver', 'mailpit', 1025, 'none', 'Beispielpraxis', 'newsletter@example.test', 1); INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
playwright_bereit
# Der E2E lässt Sitzungen in der Datenbank altern: Container, Name und Root-Passwort der frischen Installation.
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
taste Tab; sleep 0.3; taste Enter   # Ja (Tab springt von der Liste auf die Knöpfe)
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
DATEI=$(find "$P/backups" -type f | head -1)
taste "deploy/compose/restore.sh $DATEI" Enter
warte "<Nein>" 60
schuss compose-15-restore-frage "deploy/compose/restore.sh"   # Standard ist Nein (--defaultno)
taste Enter; warte "abgebrochen" 30; sleep 1
schuss compose-16-restore-abgebrochen "deploy/compose/restore.sh" 20
taste 'deploy/compose/restore.sh '"$DATEI" Enter
warte "<Nein>" 60
taste Left; taste Enter   # Ja
warte "zurückgespielt" 300; sleep 1
schuss compose-17-restore-fertig "deploy/compose/restore.sh" 30

echo "== Bilder rendern"
rendern
# Einrichtungs-Token nicht ins Repo (gitleaks), auch wenn die Instanz weg ist
sed -E 's/token=[A-Za-z0-9_%-]+/token=…/g' "$TMP/setup.txt" > "$OUT/setup-compose-mitschnitt.txt"
echo "fertig: $OUT"
