#!/usr/bin/env bash
# Smoke-Test eines fertig gebauten Abbilds für EINE Plattform:
#   scripts/smoke.sh linux/amd64 [ABBILD]      (Standard-Abbild: newsletter-rs:abnahme)
# Startet eigene Container (Präfix newsletter-rs-smoke-) mit MariaDB und Mailpit in einem eigenen Netz,
# prüft Start, Migrationen, /healthz, das Unterkommando healthcheck, die Anmeldung bis zur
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
# Mailserver und Absender stehen nicht in der Umgebung, sondern in der Datenbank (Verwaltung); sie werden unten angelegt.
docker run -d --name "$APP" --platform "$PLATTFORM" --network "$NETZ" -p "127.0.0.1:$PORT:8080" \
  -e DATABASE_URL="mysql://newsletter:$DB_PW@db:3306/newsletter" \
  -e NEWSLETTER_PUBLIC_URL="$BASE" \
  -e NEWSLETTER_ENCRYPTION_KEY="$(openssl rand -base64 32)" \
  "$ABBILD" >/dev/null
# Unter Emulation (fremde Architektur) startet das Programm langsamer.
for _ in $(seq 1 240); do
  [[ "$(docker inspect -f '{{.State.Running}}' "$APP")" == true ]] || fehler "Programm beendet sich"
  curl -fs "$BASE/healthz" >/dev/null && break
  sleep 0.5
done
curl -fs "$BASE/healthz" >/dev/null || fehler "/healthz antwortet nicht"
log "Programm gestartet, /healthz 200"

docker exec "$APP" /usr/local/bin/newsletter healthcheck || fehler "Unterkommando healthcheck meldet krank"
log "Unterkommando healthcheck im Container: gesund"

ERWARTET=$(find migrations -name '*.sql' | wc -l | tr -d ' ')
MIGRIERT=$(docker exec "$DB" mariadb -unewsletter -p"$DB_PW" newsletter -N -e \
  'SELECT COUNT(*) FROM _sqlx_migrations WHERE success = 1')
[[ "$MIGRIERT" == "$ERWARTET" ]] || fehler "Migrationen: $MIGRIERT von $ERWARTET"
log "Migrationen: $MIGRIERT von $ERWARTET eingespielt"

# Das Abbild kennt keinen Test-Zugang: Mailserver und Absender legt der Betreiber in der Verwaltung an (Seite „Server“).
# Hier direkt in der Datenbank, mit denselben Spalten wie die Verwaltung (Standard-Mailserver des Kunden 1, ohne TLS,
# kein Passwort). Mailpit liegt im eigenen Netz; wie im Betrieb gibt der Betreiber den Mailserver im eigenen Netz frei.
# Das Programm liest die Einstellung nach höchstens 2 Sekunden.
docker exec "$DB" mariadb -unewsletter -p"$DB_PW" newsletter -e "
INSERT INTO mailserver (mandant_id, bezeichnung, host, port, tls, benutzer, absender_name, absender_adresse, standard)
  VALUES (1, 'Smoke-Mailserver', 'mailpit', 1025, 'none', '', 'Beispielpraxis', 'newsletter@example.test', 1);
INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
sleep 3
CODE=$(curl -s -o /dev/null -w '%{http_code}' "$BASE/anmelden")
[[ "$CODE" == 200 ]] || fehler "GET /anmelden: $CODE"
log "Anmeldeseite /anmelden: 200"

ADRESSE="smoke-$ARCH-$(date +%s)@example.test"
CODE=$(curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/json' \
  -d "{\"email\":\"$ADRESSE\",\"einwilligung\":true,\"website\":\"\"}" "$BASE/api/anmelden")
[[ "$CODE" == 200 ]] || fehler "POST /api/anmelden: $CODE"
log "Anmeldung $ADRESSE: 200"

# mail_an ANZAHL -> wartet, bis Mailpit so viele Mails an ADRESSE hat, und gibt die ID der neuesten aus.
mail_an() {
  local antwort
  for _ in $(seq 1 60); do
    antwort=$(curl -fsG --data-urlencode "query=to:\"$ADRESSE\"" "$MAILPIT/api/v1/search") || true
    if [[ -n "$antwort" && $(json 'd["messages_count"]' <<<"$antwort") -ge $1 ]]; then
      json 'd["messages"][0]["ID"]' <<<"$antwort"
      return 0
    fi
    sleep 0.5
  done
  return 1
}
ID=$(mail_an 1) || fehler "keine Bestätigungs-Mail in Mailpit"
MAIL=$(curl -fs "$MAILPIT/api/v1/message/$ID")
log "Bestätigungs-Mail in Mailpit: Betreff \"$(json 'd["Subject"]' <<<"$MAIL")\""
TOKEN=$(json 'd["Text"]' <<<"$MAIL" | grep -o '/bestaetigen?token=[A-Za-z0-9_-]*' | head -1 | cut -d= -f2)
[[ -n "$TOKEN" ]] || fehler "kein Bestätigungs-Link in der Mail"
[[ "$(json 'd["Text"]' <<<"$MAIL")" == *"$BASE/bestaetigen?token="* ]] || fehler "Link zeigt nicht auf $BASE"
log "Bestätigungs-Link zeigt auf $BASE/bestaetigen"

CODE=$(curl -s -o /dev/null -w '%{http_code}' -H 'content-type: application/json' \
  -d "{\"token\":\"$TOKEN\"}" "$BASE/api/bestaetigen")
[[ "$CODE" == 200 ]] || fehler "POST /api/bestaetigen: $CODE"
ID=$(mail_an 2) || fehler "keine Willkommens-Mail in Mailpit"
log "Bestätigt; Willkommens-Mail in Mailpit: Betreff \"$(curl -fs "$MAILPIT/api/v1/message/$ID" | json 'd["Subject"]')\""

log "SMOKE GRÜN: $PLATTFORM"
