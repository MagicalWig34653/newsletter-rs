#!/usr/bin/env bash
# Smoke-Test eines fertig gebauten Abbilds für EINE Plattform:
#   scripts/smoke.sh linux/amd64 [ABBILD]      (Standard-Abbild: newsletter-rs:abnahme)
# Startet eigene Container (Präfix newsletter-rs-smoke-) mit MariaDB und Mailpit in einem eigenen Netz,
# richtet den Bestand mit dem Vorgänger-Release ein, aktualisiert auf das Abbild und prüft Start, Migrationen, /healthz, das Unterkommando healthcheck, die Anmeldung bis zur
# Bestätigungs-Mail in Mailpit und die Bestätigung bis zur Willkommens-Mail. Entfernt danach nur
# die eigenen Container und das eigene Netz. Mit SMOKE_LOG=DATEI wird die Ausgabe zusätzlich dorthin
# geschrieben (als Beleg). Mails gehen ausschließlich an Mailpit, Adressen nur unter example.test.
set -euo pipefail
cd "$(dirname "$0")/.."

PLATTFORM=${1:?Aufruf: scripts/smoke.sh linux/amd64|linux/arm64 [ABBILD]}
ABBILD=${2:-newsletter-rs:abnahme}
case "$PLATTFORM" in linux/amd64 | linux/arm64) ;; *) echo "Plattform $PLATTFORM nicht unterstützt" >&2; exit 2 ;; esac
ARCH=${PLATTFORM#linux/}
MARIADB_IMAGE=${MARIADB_IMAGE:-mariadb:11}
# The smoke is an update run: this published release sets up the data, then the built image takes over the database.
PREVIOUS_IMAGE=${PREVIOUS_IMAGE:-ghcr.io/magicalwig34653/newsletter-rs:0.24.0}
MAILPIT_IMAGE=${MAILPIT_IMAGE:-axllent/mailpit}
NETZ=newsletter-rs-smoke-netz-$ARCH
DB=newsletter-rs-smoke-mariadb-$ARCH
MP=newsletter-rs-smoke-mailpit-$ARCH
APP=newsletter-rs-smoke-app-$ARCH
DB_PW=nur-smoke-test # Wegwerf-Passwort der Smoke-Datenbank, existiert nur während des Laufs

if [[ -n "${SMOKE_LOG:-}" ]]; then exec > >(tee "$SMOKE_LOG") 2>&1; fi
START=$(date +%s)
log() { printf '[%s +%3ss] %s\n' "$(date -u +%H:%M:%S)" "$(($(date +%s) - START))" "$*"; }
fehler() {
  log "FEHLER: $*"
  echo "--- Protokoll des Programms ---"
  docker logs "$APP" 2>&1 | tail -40 || true
  exit 1
}
aufraeumen() {
  docker rm -fv "$APP" "$DB" "$MP" >/dev/null 2>&1 || true
  docker network rm "$NETZ" >/dev/null 2>&1 || true
}
trap aufraeumen EXIT
json() { python3 -I -c "import json,sys; d=json.load(sys.stdin); print($1)"; }
frei() { python3 -I -c 'import socket; s=socket.socket(); s.bind(("127.0.0.1",0)); print(s.getsockname()[1])'; }

log "Smoke $PLATTFORM, Abbild $ABBILD"
log "Docker $(docker version --format '{{.Server.Version}}'), Host $(uname -sm)"
# Ohne containerd-Abbildspeicher (z. B. CI) kennt inspect kein --platform; dann ist das Abbild einarchitektonisch.
INFO=$(docker image inspect --platform "$PLATTFORM" "$ABBILD" --format '{{.Os}}/{{.Architecture}} {{.Id}}' 2>/dev/null ||
  docker image inspect "$ABBILD" --format '{{.Os}}/{{.Architecture}} {{.Id}}' 2>/dev/null) ||
  fehler "Abbild $ABBILD für $PLATTFORM fehlt (erst scripts/image-lokal.sh bauen)"
[[ "$INFO" == "$PLATTFORM "* ]] || fehler "Abbild meldet ${INFO%% *}, erwartet $PLATTFORM"
log "Abbild: $INFO"

aufraeumen
docker network create "$NETZ" >/dev/null
docker run -d --name "$DB" --network "$NETZ" --network-alias db \
  -e MARIADB_DATABASE=newsletter -e MARIADB_USER=newsletter -e MARIADB_PASSWORD="$DB_PW" \
  -e MARIADB_RANDOM_ROOT_PASSWORD=1 "$MARIADB_IMAGE" >/dev/null
docker run -d --name "$MP" --network "$NETZ" --network-alias mailpit -p 127.0.0.1::8025 "$MAILPIT_IMAGE" >/dev/null
MAILPIT=http://$(docker port "$MP" 8025/tcp | head -1)
for _ in $(seq 1 120); do
  docker exec "$DB" healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 && break
  sleep 0.5
done
docker exec "$DB" healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 || fehler "MariaDB startet nicht"
for _ in $(seq 1 50); do curl -fs "$MAILPIT/api/v1/info" >/dev/null && break; sleep 0.2; done
log "MariaDB und Mailpit (Test-Mailserver) bereit"

PORT=$(frei)
BASE=http://127.0.0.1:$PORT
ENCRYPTION_KEY=$(openssl rand -base64 32)
# start_app IMAGE [docker run options]: runs the program against the smoke database and waits for /healthz.
start_app() {
  local image=$1
  shift
  docker run -d --name "$APP" "$@" --network "$NETZ" -p "127.0.0.1:$PORT:8080" \
    -e DATABASE_URL="mysql://newsletter:$DB_PW@db:3306/newsletter" \
    -e NEWSLETTER_PUBLIC_URL="$BASE" \
    -e NEWSLETTER_ENCRYPTION_KEY="$ENCRYPTION_KEY" \
    "$image" >/dev/null
  # Under emulation (foreign architecture) the program starts more slowly.
  for _ in $(seq 1 240); do
    [[ "$(docker inspect -f '{{.State.Running}}' "$APP")" == true ]] || fehler "Programm beendet sich"
    curl -fs "$BASE/healthz" >/dev/null && return 0
    sleep 0.5
  done
  fehler "/healthz antwortet nicht"
}
sql() { docker exec "$DB" mariadb -unewsletter -p"$DB_PW" newsletter -N -e "$1"; }
# signup PATH ADDRESS
signup() {
  local code
  code=$(curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/json' \
    -d "{\"email\":\"$2\",\"einwilligung\":true,\"website\":\"\"}" "$BASE$1")
  [[ "$code" == 200 ]] || fehler "POST $1: $code"
  log "Anmeldung $2: 200"
}
# mail_an ADDRESS COUNT -> waits until Mailpit holds that many mails to ADDRESS and prints the ID of the newest.
mail_an() {
  local antwort
  for _ in $(seq 1 60); do
    antwort=$(curl -fsG --data-urlencode "query=to:\"$1\"" "$MAILPIT/api/v1/search") || true
    if [[ -n "$antwort" && $(json 'd["messages_count"]' <<<"$antwort") -ge $2 ]]; then
      json 'd["messages"][0]["ID"]' <<<"$antwort"
      return 0
    fi
    sleep 0.5
  done
  return 1
}

# The existing installation: previous release, its mail server entered as its administration stores it (default of
# customer 1, no TLS, no password). Mailpit is in the own network, so the operator allows internal mail servers.
start_app "$PREVIOUS_IMAGE"
sql "
INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, absender_name, absender_adresse, standard)
  VALUES (1, 'Smoke-Mailserver', 'mailpit', 1025, 'none', '', 'Beispielpraxis', 'newsletter@example.test', 1);
INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
sleep 3
OLD_ADDRESS="smoke-old-$ARCH-$(date +%s)@example.test"
signup /api/anmelden "$OLD_ADDRESS"
mail_an "$OLD_ADDRESS" 1 >/dev/null || fehler "keine Bestätigungs-Mail vom Vorgänger $PREVIOUS_IMAGE"
log "Vorgänger $PREVIOUS_IMAGE verschickt die Bestätigungs-Mail"
docker rm -f "$APP" >/dev/null

# Update: the built image takes over the same database; nothing is entered again.
start_app "$ABBILD" --platform "$PLATTFORM"
log "Update auf das neue Abbild, /healthz 200"

docker exec "$APP" /usr/local/bin/newsletter healthcheck || fehler "Unterkommando healthcheck meldet krank"
log "Unterkommando healthcheck im Container: gesund"

ERWARTET=$(find migrations -name '*.sql' | wc -l | tr -d ' ')
MIGRIERT=$(sql 'SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1')
[[ "$MIGRIERT" == "$ERWARTET" ]] || fehler "Migrationen: $MIGRIERT von $ERWARTET"
log "Migrationen: $MIGRIERT von $ERWARTET eingespielt"

SENDER=$(sql "SELECT CONCAT(s.address, ' über ', m.bezeichnung) FROM senders s
  JOIN mailserver m ON m.id = s.mail_server_id WHERE s.is_default = 1")
[[ "$SENDER" == "newsletter@example.test über Smoke-Mailserver" ]] ||
  fehler "Update verliert den Mailserver: Standard-Absender ist '$SENDER'"
log "Nach dem Update: Standard-Absender $SENDER"
CODE=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/subscribe")
[[ "$CODE" == 200 ]] || fehler "GET /subscribe: $CODE"
log "Anmeldeseite /subscribe: 200"

ADRESSE="smoke-$ARCH-$(date +%s)@example.test"
signup /api/subscribe "$ADRESSE"

ID=$(mail_an "$ADRESSE" 1) || fehler "keine Bestätigungs-Mail in Mailpit"
MAIL=$(curl -fs "$MAILPIT/api/v1/message/$ID")
log "Bestätigungs-Mail in Mailpit: Betreff \"$(json 'd["Subject"]' <<<"$MAIL")\""
TOKEN=$(json 'd["Text"]' <<<"$MAIL" | grep -o '/confirm?token=[A-Za-z0-9_-]*' | head -1 | cut -d= -f2)
[[ -n "$TOKEN" ]] || fehler "kein Bestätigungs-Link in der Mail"
[[ "$(json 'd["Text"]' <<<"$MAIL")" == *"$BASE/confirm?token="* ]] || fehler "Link zeigt nicht auf $BASE"
log "Bestätigungs-Link zeigt auf $BASE/confirm"

CODE=$(curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/json' \
  -d "{\"token\":\"$TOKEN\"}" "$BASE/api/confirm")
[[ "$CODE" == 200 ]] || fehler "POST /api/confirm: $CODE"
ID=$(mail_an "$ADRESSE" 2) || fehler "keine Willkommens-Mail in Mailpit"
log "Bestätigt; Willkommens-Mail in Mailpit: Betreff \"$(curl -fs "$MAILPIT/api/v1/message/$ID" | json 'd["Subject"]')\""

log "SMOKE GRÜN: $PLATTFORM"
