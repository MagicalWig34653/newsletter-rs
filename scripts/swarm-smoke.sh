#!/usr/bin/env bash
# Smoke des Swarm-Stacks auf einem eigenen Wegwerf-Swarm (Docker in Docker, Container newsletter-rs-swarm-smoke):
#   scripts/swarm-smoke.sh [ABBILD]        (Standard: newsletter-rs:abnahme, Plattform des Hosts)
#
# Der Projektordner wird wie ein Checkout des Branches deploy aufgebaut (.env.example, deploy/swarm/*), dann laufen
# setup.sh, settings.sh und update.sh genau wie auf dem Server, nur mit DOCKER_HOST auf den Wegwerf-Swarm:
#   0. Netz proxy gibt es als Bridge-Netz: setup.sh bricht ab und legt nichts an
#   1. setup.sh --dry-run ohne Netz proxy: zeigt alles, ändert nichts (keine .env, keine Secrets, kein Netz, kein Stack)
#   2. Erstinstallation mit setup.sh --yes --tag sha-aaaaaaa: Overlay-Netz proxy (fehlt vorher), .env (0600), Secrets,
#      Backup-Befehl, Migrationsjob, Stack, /ready, erster Verwalter (Einrichtungslink)
#   3. Anmeldung über das Programm bis zur Bestätigungs-Mail in Mailpit (nie echte Adressen)
#   4. settings.sh --set (Überschrift mit Leerzeichen, zwei Repliken), update.sh --redeploy: neue Werte laufen
#   5. Update --tag sha-bbbbbbb (rollierend, start-first), danach --rollback zurück auf sha-aaaaaaa
# Entfernt am Ende nur den eigenen Container samt Volumes. Mit SMOKE_LOG=DATEI zusätzlich als Beleg in eine Datei.
set -euo pipefail
cd "$(dirname "$0")/.."

ABBILD=${1:-newsletter-rs:abnahme}
DIND_IMAGE=${DIND_IMAGE:-docker:29-dind}
CURL_IMAGE=${CURL_IMAGE:-curlimages/curl:8.11.1}
C=newsletter-rs-swarm-smoke
REPO=ghcr.io/magicalwig34653/newsletter-rs
TAG_A=sha-aaaaaaa
TAG_B=sha-bbbbbbb
STACK=newsletter
ARCH=$(docker version --format '{{.Server.Arch}}')
TMP=$(mktemp -d)

if [[ -n "${SMOKE_LOG:-}" ]]; then exec > >(tee "$SMOKE_LOG") 2>&1; fi
START=$(date +%s)
log() { printf '[%s +%3ss] %s\n' "$(date -u +%H:%M:%S)" "$(($(date +%s) - START))" "$*"; }
fehler() {
  log "FEHLER: $*"
  if [[ -n "${DOCKER_HOST:-}" ]]; then
    docker service ls 2>/dev/null || true
    docker service ps --no-trunc "${STACK}_app" "${STACK}_migrate" 2>/dev/null | head -20 || true
    docker service logs --tail 30 "${STACK}_app" 2>/dev/null || true
  fi
  exit 1
}
aufraeumen() {
  unset DOCKER_HOST
  docker rm -fv "$C" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

log "Swarm-Smoke, Abbild $ABBILD ($ARCH), Host $(uname -sm)"
docker image inspect "$ABBILD" >/dev/null 2>&1 || fehler "Abbild $ABBILD fehlt (erst scripts/image-lokal.sh bauen)"

# Wegwerf-Swarm: Docker-Daemon ohne TLS nur auf 127.0.0.1 des Hosts, Mailpit-Oberfläche ebenso.
aufraeumen
docker run -d --privileged --name "$C" -e DOCKER_TLS_CERTDIR= \
  -p 127.0.0.1::2375 -p 127.0.0.1::8025 "$DIND_IMAGE" >/dev/null
DOCKER_PORT=$(docker port "$C" 2375/tcp | head -1)
MAILPIT=http://$(docker port "$C" 8025/tcp | head -1)
for _ in $(seq 1 120); do DOCKER_HOST=tcp://$DOCKER_PORT docker info >/dev/null 2>&1 && break; sleep 0.5; done
for bild in "$ABBILD" mariadb:11 axllent/mailpit:latest "$CURL_IMAGE"; do
  docker image inspect "$bild" >/dev/null 2>&1 || docker pull -q --platform "linux/$ARCH" "$bild" >/dev/null
  { docker save --platform "linux/$ARCH" "$bild" 2>/dev/null || docker save "$bild"; } |
    DOCKER_HOST=tcp://$DOCKER_PORT docker load -q >/dev/null ||
    fehler "$bild nicht in den Wegwerf-Swarm geladen"
done
export DOCKER_HOST=tcp://$DOCKER_PORT
docker swarm init >/dev/null 2>&1 || docker swarm init --advertise-addr eth0 >/dev/null
KNOTEN=$(docker info --format '{{.Swarm.NodeAddr}}')
log "Swarm bereit (Knoten $KNOTEN, Docker $(docker version --format '{{.Server.Version}}'))"
# Gleiches Abbild unter zwei festen Tags: genug für Update und Rückweg.
docker tag "$ABBILD" "$REPO:$TAG_A"
docker tag "$ABBILD" "$REPO:$TAG_B"

# Das Overlay-Netz proxy legt erst setup.sh an (Schritt 2), wie auf einem Server ohne zentralen Proxy.
docker stack deploy -c scripts/swarm-smoke-dienste.yaml newsletter-test >/dev/null 2>&1
for _ in $(seq 1 120); do
  [[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] && break
  sleep 2
done
[[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] || fehler "Test-MariaDB startet nicht"
for _ in $(seq 1 60); do curl -fs "$MAILPIT/api/v1/info" >/dev/null && break; sleep 1; done
curl -fs "$MAILPIT/api/v1/info" >/dev/null || fehler "Mailpit nicht erreichbar"
log "Test-MariaDB und Mailpit laufen (eigener Stack newsletter-test)"

# Projektordner wie der Checkout von deploy (kein Git: update.sh prüft lokale Änderungen nur in einem Checkout).
P=$TMP/srv/newsletter
mkdir -p "$P/deploy/swarm"
cp .env.example "$P/"
cp deploy/swarm/stack.yaml deploy/swarm/update.sh deploy/swarm/setup.sh deploy/swarm/settings.sh \
  deploy/swarm/config-registry.tsv deploy/swarm/config-help.tsv "$P/deploy/swarm/"
U=$P/deploy/swarm/update.sh
S=$P/deploy/swarm/settings.sh
# Passwort der Wegwerf-MariaDB aus scripts/swarm-smoke-dienste.yaml; Postausgang ist Mailpit ohne Benutzer.
printf 'nur-smoke-test\n' >"$TMP/db-pw"
# Website-Anbindung an: Schlüssel und Turnstile-Geheimnis kommen als Secret an und gelten (Prüfung in Schritt 3).
openssl rand -hex 32 >"$TMP/website-key"
printf 'nur-smoke-test\n' >"$TMP/turnstile"
SETUP=("$P/deploy/swarm/setup.sh" --yes --tag "$TAG_A"
  --public-url http://newsletter.example.test --sender-name "Praxis am Beispielweg"
  --smtp-from newsletter@example.test --smtp-host "$KNOTEN" --smtp-port 1025 --smtp-tls none
  --report-to pruefer@example.test --test-addresses pruefer@example.test --trusted-proxies 10.0.0.0/8
  --db-host "$KNOTEN" --db-tls aus --db-password-file "$TMP/db-pw"
  --website-key-file "$TMP/website-key" --turnstile-secret-file "$TMP/turnstile"
  --backup-command "echo sicherung >> $TMP/sicherungen")

log "0. Netz proxy als Bridge-Netz: setup.sh bricht ab"
docker network create -d bridge proxy >/dev/null
"${SETUP[@]}" >"$TMP/falsches-netz.out" 2>&1 && fehler "setup.sh hat ein Bridge-Netz proxy hingenommen"
grep -q 'overlay' "$TMP/falsches-netz.out" || fehler "Meldung zum falschen Netz nennt overlay nicht"
[[ ! -e "$P/.env" && -z "$(docker secret ls -q)" ]] || fehler "setup.sh hat trotz falschem Netz angelegt"
docker network rm proxy >/dev/null
log "falsches Netz proxy erkannt, nichts angelegt"

log "1. Trockenlauf der Erstinstallation ohne Netz proxy (setup.sh --dry-run)"
! docker network inspect proxy >/dev/null 2>&1 || fehler "Netz proxy gibt es vor setup.sh schon"
"${SETUP[@]}" --dry-run | tee "$TMP/trocken.out" || fehler "Trockenlauf scheitert"
grep -q 'docker network create --driver overlay --attachable proxy' "$TMP/trocken.out" ||
  fehler "Trockenlauf zeigt nicht, dass proxy angelegt würde"
! docker network inspect proxy >/dev/null 2>&1 || fehler "Trockenlauf hat das Netz proxy angelegt"
[[ ! -e "$P/.env" ]] || fehler "Trockenlauf hat .env angelegt"
[[ -z "$(docker secret ls -q)" ]] || fehler "Trockenlauf hat Secrets angelegt"
[[ -z "$(docker stack ls --format '{{.Name}}' | grep -x "$STACK" || true)" ]] || fehler "Trockenlauf hat den Stack angelegt"
[[ ! -e "$TMP/sicherungen" ]] || fehler "Trockenlauf hat gesichert"
log "Trockenlauf ändert nichts"

log "2. Erstinstallation $TAG_A (setup.sh --yes)"
"${SETUP[@]}" --admin-email verwalter@example.test --admin-name "Verwalter Beispiel" | tee "$TMP/setup.out" ||
  fehler "Erstinstallation scheitert"
[[ "$(docker network inspect proxy --format '{{.Driver}}/{{.Scope}}/{{.Attachable}}' 2>/dev/null)" == overlay/swarm/true ]] ||
  fehler "setup.sh hat das Overlay-Netz proxy nicht angelegt"
grep -q -- '--network-add proxy' "$TMP/setup.out" || fehler "setup.sh nennt den Anschluss des zentralen Proxys nicht"
[[ "$(stat -c %a "$P/.env" 2>/dev/null || stat -f %Lp "$P/.env")" == 600 ]] || fehler ".env nicht mit Modus 600 angelegt"
grep -qx "NEWSLETTER_IMAGE_TAG=$TAG_A" "$P/.env" || fehler ".env ohne NEWSLETTER_IMAGE_TAG=$TAG_A"
grep -qx "NEWSLETTER_SENDER_NAME='Praxis am Beispielweg'" "$P/.env" || fehler "Absender nicht quotiert in .env"
! grep -q 'nur-smoke-test' "$P/.env" || fehler "DB-Passwort steht in .env"
for s in "${STACK}_database_url" "${STACK}_smtp_pass" "${STACK}_website_key" "${STACK}_turnstile_secret"; do
  docker secret inspect "$s" >/dev/null || fehler "Secret $s fehlt"
done
[[ "$(wc -l <"$TMP/sicherungen")" -eq 1 ]] || fehler "Backup-Befehl lief nicht genau einmal"
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "1/1" ]] || fehler "nicht 1/1 Repliken bereit"
grep -q '^http://newsletter.example.test/verwaltung/einrichten' "$TMP/setup.out" || fehler "kein Einrichtungslink für den ersten Verwalter"
"${SETUP[@]}" >/dev/null 2>&1 && fehler "zweiter Lauf von setup.sh hat nicht abgebrochen"
log "Stack läuft: $(docker service ls --filter name=${STACK}_ --format '{{.Name}} {{.Replicas}} {{.Image}}' | tr '\n' ';')"

log "3. /ready und Anmeldung bis zur Bestätigungs-Mail"
h() { docker run --rm --network proxy "$CURL_IMAGE" -fsS "$@"; }
h "http://${STACK}_app:8080/health" >/dev/null || fehler "/health antwortet nicht"
h "http://${STACK}_app:8080/ready" >/dev/null || fehler "/ready antwortet nicht mit 200"
ADRESSE="swarm-smoke-$(date +%s)@example.test"
h -X POST -H 'content-type: application/json' -H 'origin: http://newsletter.example.test' \
  -d "{\"email\":\"$ADRESSE\",\"einwilligung\":true}" "http://${STACK}_app:8080/api/anmelden" >/dev/null ||
  fehler "Anmeldung abgelehnt"
gefunden=0
for _ in $(seq 1 60); do
  n=$(curl -fs "$MAILPIT/api/v1/search?query=to:%22$ADRESSE%22" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["messages_count"])')
  [[ "$n" -ge 1 ]] && { gefunden=1; break; }
  sleep 1
done
[[ $gefunden == 1 ]] || fehler "keine Bestätigungs-Mail an $ADRESSE in Mailpit"
log "Bestätigungs-Mail an $ADRESSE liegt in Mailpit"
# Website-Anbindung ist aus den Secrets an: ohne Signatur 401 (aus wäre 404).
code=$(docker run --rm --network proxy "$CURL_IMAGE" -s -o /dev/null -w '%{http_code}' -X POST \
  -H 'content-type: application/json' -d '{}' "http://${STACK}_app:8080/api/website/anmelden")
[[ "$code" == 401 ]] || fehler "Website-Anmeldung ohne Signatur: $code statt 401"
log "Website-Anbindung aktiv, ohne Signatur abgewiesen"

log "4. Einstellungen ändern (settings.sh --set) und neu ausrollen (update.sh --redeploy)"
"$S" --set "NEWSLETTER_SIGNUP_HEADING=Neuigkeiten aus der Praxis" --set NEWSLETTER_REPLICAS=2 ||
  fehler "settings.sh --set scheitert"
grep -qx "NEWSLETTER_SIGNUP_HEADING='Neuigkeiten aus der Praxis'" "$P/.env" || fehler "Überschrift nicht quotiert in .env"
compgen -G "$P/.env.bak.*" >/dev/null || fehler "settings.sh hat keine Sicherung angelegt"
"$S" --check || fehler "settings.sh --check meldet Fehler"
cp "$P/.env" "$TMP/env-vorher"
"$U" --redeploy --dry-run || fehler "Trockenlauf von --redeploy scheitert"
cmp -s "$P/.env" "$TMP/env-vorher" || fehler "Trockenlauf von --redeploy hat .env geändert"
"$U" --redeploy --yes || fehler "--redeploy scheitert"
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "2/2" ]] || fehler "nicht 2/2 Repliken nach --redeploy"
for _ in 1 2 3 4; do # beide Repliken (Lastverteilung über die VIP) liefern die neue Überschrift
  [[ "$(h "http://${STACK}_app:8080/api/einstellungen")" == *'"Neuigkeiten aus der Praxis"'* ]] || fehler "neue Überschrift nicht ausgerollt"
done
[[ "$(wc -l <"$TMP/sicherungen")" -eq 1 ]] || fehler "--redeploy hat gesichert (ohne Migration nicht nötig)"
log "Neue Werte laufen auf 2/2 Repliken"

log "5. Update auf $TAG_B und Rückweg"
"$U" --tag "$TAG_B" --yes || fehler "Update scheitert"
grep -qx "NEWSLETTER_IMAGE_TAG_PREVIOUS=$TAG_A" "$P/.env" || fehler "Vorgänger nicht gemerkt"
[[ "$(docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' ${STACK}_app)" == "$REPO:$TAG_B"* ]] ||
  fehler "App läuft nicht auf $TAG_B"
"$U" --rollback --yes || fehler "Rückweg scheitert"
[[ "$(docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' ${STACK}_app)" == "$REPO:$TAG_A"* ]] ||
  fehler "App nach dem Rückweg nicht auf $TAG_A"
grep -qx "NEWSLETTER_IMAGE_TAG=$TAG_A" "$P/.env" || fehler ".env nach dem Rückweg nicht auf $TAG_A"
h "http://${STACK}_app:8080/ready" >/dev/null || fehler "/ready nach dem Rückweg nicht 200"
[[ "$(wc -l <"$TMP/sicherungen")" -eq 2 ]] || fehler "Update ohne Backup"
log "Update und Rückweg grün"
log "SMOKE GRÜN ($ARCH)"
