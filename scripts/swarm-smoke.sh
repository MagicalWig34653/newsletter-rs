#!/usr/bin/env bash
# Smoke des Swarm-Stacks auf einem eigenen Wegwerf-Swarm (Docker in Docker, Container newsletter-rs-swarm-smoke):
#   scripts/swarm-smoke.sh [ABBILD]        (Standard: newsletter-rs:abnahme, Plattform des Hosts)
#
# Der Projektordner wird wie ein Checkout des Branches deploy aufgebaut (.env.example, deploy/swarm/*), dann laufen
# setup.sh, settings.sh und update.sh genau wie auf dem Server, nur mit DOCKER_HOST auf den Wegwerf-Swarm:
#   1. setup.sh --dry-run: zeigt alles, ändert nichts (keine .env, keine Secrets, kein Stack)
#   2. Erstinstallation mit setup.sh --yes --tag sha-aaaaaaa auf einem Swarm ohne weitere Netze: .env (0600), Secrets
#      (Schlüssel der Mailserver-Passwörter nur als Secret), Backup-Befehl, Migrationsjob, Stack, /ready, erster
#      Verwalter (Einrichtungslink); kein Netz außer dem eigenen
#   3. Mailserver Mailpit eintragen (sonst in der Verwaltung), dann wie der TLS-Proxy des Servers über den
#      veröffentlichten Port 38090: Anmeldung bis zur Bestätigungs-Mail in
#      Mailpit (nie echte Adressen), gespeichert ist die Leser-IP aus X-Forwarded-For (Proxy-Netz = ingress)
#   4. settings.sh --set (Überschrift mit Leerzeichen, zwei Repliken), update.sh --redeploy: neue Werte laufen
#   5. Update --tag sha-bbbbbbb (rollierend, start-first), danach --rollback zurück auf sha-aaaaaaa
#   6. healthcheck.sh, admin.sh und Browser-E2E (Passkey-Anmeldung, Test-Mail an chef@example.test in Mailpit)
# Entfernt am Ende nur den eigenen Container samt Volumes. Mit SMOKE_LOG=DATEI zusätzlich als Beleg in eine Datei.
set -euo pipefail
cd "$(dirname "$0")/.."

ABBILD=${1:-newsletter-rs:abnahme}
DIND_IMAGE=${DIND_IMAGE:-docker:29-dind}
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
  -p 127.0.0.1::2375 -p 127.0.0.1::8025 -p 127.0.0.1::38090 "$DIND_IMAGE" >/dev/null
DOCKER_PORT=$(docker port "$C" 2375/tcp | head -1)
MAILPIT=http://$(docker port "$C" 8025/tcp | head -1)
# Der Port des Newsletters im Wegwerf-Swarm (Standard NEWSLETTER_SWARM_PORT), so wie ihn der TLS-Proxy erreicht.
APP=http://$(docker port "$C" 38090/tcp | head -1)
for _ in $(seq 1 120); do DOCKER_HOST=tcp://$DOCKER_PORT docker info >/dev/null 2>&1 && break; sleep 0.5; done
for bild in "$ABBILD" mariadb:11 axllent/mailpit:latest; do
  docker image inspect "$bild" >/dev/null 2>&1 || docker pull -q --platform "linux/$ARCH" "$bild" >/dev/null
  { docker save --platform "linux/$ARCH" "$bild" 2>/dev/null || docker save "$bild"; } |
    DOCKER_HOST=tcp://$DOCKER_PORT docker load -q >/dev/null ||
    fehler "$bild nicht in den Wegwerf-Swarm geladen"
done
export DOCKER_HOST=tcp://$DOCKER_PORT
docker swarm init >/dev/null 2>&1 || docker swarm init --advertise-addr eth0 >/dev/null
KNOTEN=$(docker info --format '{{.Swarm.NodeAddr}}')
INGRESS=$(docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}')
NETZE_VORHER=$(docker network ls --format '{{.Name}}' | sort)
log "Swarm bereit (Knoten $KNOTEN, Docker $(docker version --format '{{.Server.Version}}'))"
# Gleiches Abbild unter zwei festen Tags: genug für Update und Rückweg.
docker tag "$ABBILD" "$REPO:$TAG_A"
docker tag "$ABBILD" "$REPO:$TAG_B"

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
cp CHANGELOG.md "$P/"
cp deploy/swarm/*.sh deploy/swarm/*.tsv deploy/swarm/stack.yaml deploy/swarm/stack.smtp-pass.yaml "$P/deploy/swarm/"
PUB=http://localhost:${APP##*:} # so erreicht auch der Browser des E2E den Stack (WebAuthn bindet an den Namen localhost)
U=$P/deploy/swarm/update.sh
S=$P/deploy/swarm/settings.sh
# Passwort der Wegwerf-MariaDB aus scripts/swarm-smoke-dienste.yaml.
printf 'nur-smoke-test\n' >"$TMP/db-pw"
# Website-Anbindung an: Schlüssel und Turnstile-Geheimnis kommen als Secret an und gelten (Prüfung in Schritt 3).
openssl rand -hex 32 >"$TMP/website-key"
printf 'nur-smoke-test\n' >"$TMP/turnstile"
SETUP=("$P/deploy/swarm/setup.sh" --yes --tag "$TAG_A"
  --public-url "$PUB"
  --report-to pruefer@example.test --test-addresses pruefer@example.test --trusted-proxies "$INGRESS"
  --db-host "$KNOTEN" --db-tls aus --db-password-file "$TMP/db-pw"
  --website-key-file "$TMP/website-key" --turnstile-secret-file "$TMP/turnstile"
  --backup-command "echo sicherung >> $TMP/sicherungen")

log "1. Trockenlauf der Erstinstallation (setup.sh --dry-run)"
"${SETUP[@]}" --dry-run || fehler "Trockenlauf scheitert"
[[ ! -e "$P/.env" ]] || fehler "Trockenlauf hat .env angelegt"
[[ -z "$(docker secret ls -q)" ]] || fehler "Trockenlauf hat Secrets angelegt"
[[ -z "$(docker stack ls --format '{{.Name}}' | grep -x "$STACK" || true)" ]] || fehler "Trockenlauf hat den Stack angelegt"
[[ ! -e "$TMP/sicherungen" ]] || fehler "Trockenlauf hat gesichert"
log "Trockenlauf ändert nichts"

log "2. Erstinstallation $TAG_A (setup.sh --yes)"
"${SETUP[@]}" --admin-email chef@example.test --admin-name Chef | tee "$TMP/setup.out" ||
  fehler "Erstinstallation scheitert"
# Außer dem eigenen Netz des Stacks (dem des Test-Stacks und docker_gwbridge, das Docker beim ersten Dienst selbst
# anlegt) entsteht keins; ein vorhandenes braucht es nicht.
neu=$(comm -13 <(echo "$NETZE_VORHER") <(docker network ls --format '{{.Name}}' | sort) |
  grep -v -x -e "${STACK}_intern" -e newsletter-test_default -e docker_gwbridge || true)
[[ -z "$neu" ]] || fehler "unerwartete Netze: $neu"
grep -qF "127.0.0.1:38090" "$TMP/setup.out" || fehler "setup.sh nennt das Ziel des TLS-Proxys nicht"
[[ "$(stat -c %a "$P/.env" 2>/dev/null || stat -f %Lp "$P/.env")" == 600 ]] || fehler ".env nicht mit Modus 600 angelegt"
grep -qx "NEWSLETTER_IMAGE_TAG=$TAG_A" "$P/.env" || fehler ".env ohne NEWSLETTER_IMAGE_TAG=$TAG_A"
! grep -q '^NEWSLETTER_ENCRYPTION_KEY=.' "$P/.env" || fehler "Schlüssel der Mailserver-Passwörter steht in .env"
! grep -q 'nur-smoke-test' "$P/.env" || fehler "DB-Passwort steht in .env"
for s in "${STACK}_database_url" "${STACK}_encryption_key" "${STACK}_website_key" "${STACK}_turnstile_secret"; do
  docker secret inspect "$s" >/dev/null || fehler "Secret $s fehlt"
done
! docker secret inspect "${STACK}_smtp_pass" >/dev/null 2>&1 || fehler "Secret smtp_pass angelegt (gibt es nicht mehr)"
[[ "$(wc -l <"$TMP/sicherungen")" -eq 1 ]] || fehler "Backup-Befehl lief nicht genau einmal"
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "1/1" ]] || fehler "nicht 1/1 Repliken bereit"
grep -q "^$PUB/verwaltung/einrichten" "$TMP/setup.out" || fehler "kein Einrichtungslink für den ersten Verwalter"
"${SETUP[@]}" >/dev/null 2>&1 && fehler "zweiter Lauf von setup.sh hat nicht abgebrochen"
log "Stack läuft: $(docker service ls --filter name=${STACK}_ --format '{{.Name}} {{.Replicas}} {{.Image}}' | tr '\n' ';')"

log "3. Über den veröffentlichten Port $APP: /ready, Anmeldung bis zur Bestätigungs-Mail, Leser-IP"
h() { curl -fsS "$@"; }
h "$APP/health" >/dev/null || fehler "/health antwortet nicht"
h "$APP/ready" >/dev/null || fehler "/ready antwortet nicht mit 200"
# Den Mailserver trägt sonst die Verwaltung in der Oberfläche ein (braucht einen Passkey); hier direkt in der
# Datenbank: Mailpit ohne Anmeldung, also ohne Passwort.
DB_ID=$(docker ps -q -f label=com.docker.swarm.service.name=newsletter-test_db | head -1)
docker exec "$DB_ID" mariadb -unewsletter -pnur-smoke-test newsletter -e "INSERT INTO mailserver \
  (bezeichnung, host, port, tls, absender_name, absender_adresse, standard) \
  VALUES ('Mailpit', '$KNOTEN', 1025, 'none', 'Beispielpraxis', 'newsletter@example.test', 1)" 2>/dev/null ||
  fehler "Mailserver nicht eingetragen"
ADRESSE="swarm-smoke-$(date +%s)@example.test"
h -X POST -H 'content-type: application/json' -H "origin: $PUB" -H 'x-forwarded-for: 203.0.113.7' \
  -d "{\"email\":\"$ADRESSE\",\"einwilligung\":true}" "$APP/api/anmelden" >/dev/null ||
  fehler "Anmeldung abgelehnt"
gefunden=0
for _ in $(seq 1 60); do
  n=$(curl -fs "$MAILPIT/api/v1/search?query=to:%22$ADRESSE%22" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["messages_count"])')
  [[ "$n" -ge 1 ]] && { gefunden=1; break; }
  sleep 1
done
[[ $gefunden == 1 ]] || fehler "keine Bestätigungs-Mail an $ADRESSE in Mailpit"
log "Bestätigungs-Mail an $ADRESSE liegt in Mailpit"
# Der Proxy kommt über das Routing Mesh aus dem Netz ingress: dessen X-Forwarded-For zählt als Leser-IP.
ip=$(docker exec "$DB_ID" mariadb -N -unewsletter -pnur-smoke-test newsletter \
  -e "SELECT signup_ip FROM contacts WHERE email='$ADRESSE'" 2>/dev/null)
[[ "$ip" == 203.0.113.7 ]] || fehler "gespeicherte Anmelde-IP ist '$ip' statt der Leser-IP 203.0.113.7 (Netz ingress: $INGRESS)"
log "Leser-IP 203.0.113.7 gespeichert (Proxy-Netz ingress $INGRESS)"
# Website-Anbindung ist aus den Secrets an: ohne Signatur 401 (aus wäre 404).
code=$(curl -s -o /dev/null -w '%{http_code}' -X POST \
  -H 'content-type: application/json' -d '{}' "$APP/api/website/anmelden")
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
  [[ "$(h "$APP/api/einstellungen")" == *'"Neuigkeiten aus der Praxis"'* ]] || fehler "neue Überschrift nicht ausgerollt"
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
h "$APP/ready" >/dev/null || fehler "/ready nach dem Rückweg nicht 200"
[[ "$(wc -l <"$TMP/sicherungen")" -eq 2 ]] || fehler "Update ohne Backup"
log "Update und Rückweg grün"

log "6. healthcheck.sh, Anmeldung und Test-Mail an eine erfundene Adresse (Browser-E2E), admin.sh"
"$P/deploy/swarm/healthcheck.sh" --url "$APP" | tee "$TMP/health.out" || fehler "healthcheck.sh scheitert"
grep -q "$TAG_A" "$TMP/health.out" || fehler "healthcheck.sh nennt den laufenden Stand nicht"
LINK=$(grep -Eo "$PUB/verwaltung/einrichten[^ ]*token=[A-Za-z0-9_%-]+" "$TMP/setup.out" | head -1)
[[ -n "$LINK" ]] || fehler "kein Einrichtungslink der ersten Person in der Ausgabe von setup.sh"
# shellcheck source=scripts/dienste.sh
ROOT=$PWD
source scripts/dienste.sh
playwright_bereit
E2E_OHNE_MCP=1 BASE="$PUB" MAILPIT_API="$MAILPIT" VERWALTER_LINK="$LINK" node e2e/verwaltung.mjs >"$TMP/e2e.log" 2>&1 ||
  { cat "$TMP/e2e.log"; fehler "Browser-E2E gegen den Swarm scheitert"; }
tail -1 "$TMP/e2e.log"
# Erst nach der Browser-Prüfung: deren Einladungszähler soll die zweite Person nicht sehen.
"$P/deploy/swarm/admin.sh" anlegen --email zweite@example.test --name Zweite >"$TMP/admin.out" 2>&1 ||
  { cat "$TMP/admin.out"; fehler "admin.sh scheitert"; }
grep -q "verwaltung/einrichten" "$TMP/admin.out" || fehler "admin.sh gibt keinen Einrichtungslink aus"
log "Anmeldung (Passkey) und Test-Mail an chef@example.test über den Swarm grün"
log "SMOKE GRÜN ($ARCH)"
