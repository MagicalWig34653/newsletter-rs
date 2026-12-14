#!/usr/bin/env bash
# Echte Swarm-Installation auf einem Wegwerf-Swarm (Docker in Docker, Container newsletter-rs-bild-swarm), Maske für Maske
# als Bild (hell und dunkel) nach docs/bilder/deploy/swarm-*.png. Kein Docker-Attrappe: setup.sh, healthcheck.sh, admin.sh
# und update.sh laufen in einem tmux-Fenster gegen den Swarm (DOCKER_HOST); Anmeldung (Passkey) und Test-Mail mit
# e2e/verwaltung.mjs, Test-Mail zusätzlich als Bild der Mailpit-Oberfläche. Nur erfundene Adressen unter example.test.
#   ABBILD=newsletter-rs-lokal:abnahme scripts/bilder-swarm.sh
# Entfernt am Ende nur den eigenen Container samt Volumes und die lokal gebauten Test-Tags.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
ABBILD=${ABBILD:-newsletter-rs-lokal:abnahme}
DIND_IMAGE=${DIND_IMAGE:-docker:29-dind}
C=newsletter-rs-bild-swarm
REPO=ghcr.io/magicalwig34653/newsletter-rs
SESSION=newsletter-rs-bild-swarm
OUT=${OUT:-$ROOT/docs/bilder/deploy}
ARCH=$(docker version --format '{{.Server.Arch}}')
TMP=$(mktemp -d /tmp/newsletter.XXXXXX)
P=$TMP/srv/newsletter
mkdir -p "$OUT" "$TMP/ans" "$P"
# shellcheck source=scripts/dienste.sh
source "$ROOT/scripts/dienste.sh"
# shellcheck source=scripts/bilder-lib.sh
source "$ROOT/scripts/bilder-lib.sh"

aufraeumen() {
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  (unset DOCKER_HOST; docker rm -fv "$C" >/dev/null 2>&1 || true; docker rmi "$REPO:sha-aaaaaaa" "$REPO:sha-bbbbbbb" >/dev/null 2>&1 || true)
  rm -rf "$TMP"
}
trap aufraeumen EXIT
aufraeumen
mkdir -p "$TMP/ans" "$P"

docker run -d --privileged --name "$C" -e DOCKER_TLS_CERTDIR= \
  -p 127.0.0.1::2375 -p 127.0.0.1::8025 -p 127.0.0.1::38090 "$DIND_IMAGE" >/dev/null
DOCKER_PORT=$(docker port "$C" 2375/tcp | head -1)
MAILPIT=http://$(docker port "$C" 8025/tcp | head -1)
APP=http://$(docker port "$C" 38090/tcp | head -1)
PUB=http://localhost:${APP##*:}
for _ in $(seq 1 120); do DOCKER_HOST=tcp://$DOCKER_PORT docker info >/dev/null 2>&1 && break; sleep 0.5; done
abbilder_bauen "$ABBILD" "$REPO"
for bild in "$REPO:sha-aaaaaaa" "$REPO:sha-bbbbbbb" mariadb:11 axllent/mailpit:latest; do
  docker image inspect "$bild" >/dev/null 2>&1 || docker pull -q --platform "linux/$ARCH" "$bild" >/dev/null
  { docker save --platform "linux/$ARCH" "$bild" 2>/dev/null || docker save "$bild"; } | DOCKER_HOST=tcp://$DOCKER_PORT docker load -q >/dev/null
done
export DOCKER_HOST=tcp://$DOCKER_PORT
docker swarm init >/dev/null 2>&1 || docker swarm init --advertise-addr eth0 >/dev/null
KNOTEN=$(docker info --format '{{.Swarm.NodeAddr}}')
docker stack deploy -c scripts/swarm-smoke-dienste.yaml newsletter-test >/dev/null 2>&1
for _ in $(seq 1 120); do
  [[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] && break
  sleep 2
done
for _ in $(seq 1 60); do curl -fs "$MAILPIT/api/v1/info" >/dev/null && break; sleep 1; done
echo "Wegwerf-Swarm bereit (Knoten $KNOTEN), Test-Datenbank und Mailpit laufen"

mkdir -p "$P/deploy/swarm"
cp .env.example CHANGELOG.md "$P/"
cp deploy/swarm/*.sh deploy/swarm/*.tsv deploy/swarm/stack.yaml deploy/swarm/stack.smtp-pass.yaml deploy/swarm/stack.database-url.yaml "$P/deploy/swarm/"
D="export DOCKER_HOST=tcp://$DOCKER_PORT"

echo "== Swarm: setup.sh (drei Themen) bis zum laufenden Stack"
fenster 24 "$D"
taste "deploy/swarm/setup.sh --tag sha-aaaaaaa --test-addresses chef@example.test" Enter
warte "Drei kurze Fragen"; schuss swarm-01-willkommen "deploy/swarm/setup.sh"; taste Enter
warte "1 von 3"; schuss swarm-02-adresse "deploy/swarm/setup.sh"; tippe "$PUB"; taste Enter
warte "2 von 3) · Server"; schuss swarm-03-datenbank-host "deploy/swarm/setup.sh"; tippe "$KNOTEN"; taste Enter
for teil in Port Datenbank Benutzer; do warte "2 von 3) · $teil"; taste Enter; done # Vorgaben übernehmen
warte "2 von 3) · Secret"; schuss swarm-03b-datenbank-secret "deploy/swarm/setup.sh"; taste Enter
warte "2 von 3) · Passwort"; schuss swarm-04-datenbank-passwort "deploy/swarm/setup.sh"; tippe nur-smoke-tset; taste Enter   # vertippt: die Prüfung schlägt echt fehl
warte "3 von 3"; schuss swarm-05-verwalter "deploy/swarm/setup.sh"; tippe chef@example.test; taste Enter
warte "Noch ist nichts angelegt"; schuss swarm-05a-uebersicht "deploy/swarm/setup.sh"
taste Up; sleep 0.2; taste Enter   # Trockenlauf (ein Eintrag über „Weiter“)
warte "nichts wird angelegt" 120; schuss swarm-05a2-trockenlauf "deploy/swarm/setup.sh"; taste Tab; sleep 0.3; taste Enter
warte "Noch ist nichts angelegt"; taste Enter
warte "Erreichbarkeit" 20; schuss swarm-05b-pruefung "deploy/swarm/setup.sh"; taste Enter
warte "Anmeldung an der Datenbank ist fehlgeschlagen" 120; schuss swarm-05c-pruefung-fehlgeschlagen "deploy/swarm/setup.sh"; taste Enter
warte "Noch ist nichts angelegt"; for _ in 1 2 3; do taste Up; sleep 0.2; done; taste Enter   # DB-Passwort
warte "Übersicht · DB-Passwort"; schuss swarm-05d-korrektur "deploy/swarm/setup.sh"; tippe nur-smoke-test; taste Enter
warte "Noch ist nichts angelegt"; taste Enter
warte "Anlegen" 60; schuss swarm-06-bestaetigung "deploy/swarm/setup.sh"; taste Enter
warte "Den Port von außen sperren" 600
warte "TLS-Proxy" 120; sleep 2
schuss swarm-07-fertig "deploy/swarm/setup.sh" 60
tmux capture-pane -p -J -S - -t "$SESSION" > "$TMP/setup.txt"
LINK=$(grep -Eo "$PUB/verwaltung/einrichten[^ ]*token=[A-Za-z0-9_%-]+" "$TMP/setup.txt" | head -1)
[ -n "$LINK" ] || { echo "kein Einrichtungslink in der Ausgabe" >&2; cat "$TMP/setup.txt" >&2; exit 1; }

echo "== healthcheck.sh gegen den Swarm"
fenster 16 "$D"
taste "deploy/swarm/healthcheck.sh --url $APP" Enter; warte "ready"; schuss swarm-08-healthcheck "deploy/swarm/healthcheck.sh"

echo "== Anmeldung (Passkey) und Test-Mail über den Swarm (Browser-E2E)"
(unset DOCKER_HOST; playwright_bereit)
# Den Mailserver trägt sonst die Verwaltung unter „Mailserver“ ein; hier direkt in der Datenbank (Mailpit ohne Anmeldung).
docker exec "$(docker ps -q -f label=com.docker.swarm.service.name=newsletter-test_db | head -1)" \
  mariadb -unewsletter -pnur-smoke-test newsletter -e "INSERT INTO mailserver (bezeichnung, host, port, tls, absender_name, absender_adresse, standard) VALUES ('Testmailserver', '$KNOTEN', 1025, 'none', 'Beispielpraxis', 'newsletter@example.test', 1); INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
DB_CONTAINER="$(docker ps -q -f label=com.docker.swarm.service.name=newsletter-test_db | head -1)" DB_NAME=newsletter DB_ROOT_PW=nur-smoke-root \
E2E_OHNE_MCP=1 E2E_ZIELE_GESPERRT=1 BASE="$PUB" MAILPIT_API="$MAILPIT" VERWALTER_LINK="$LINK" node "$ROOT/e2e/verwaltung.mjs" >"$TMP/e2e.log" 2>&1 ||
  { cat "$TMP/e2e.log"; exit 1; }
{ echo "Browser-E2E gegen den echten Wegwerf-Swarm ($PUB, Docker $(docker version --format '{{.Server.Version}}')): Passkey einrichten, anmelden, Test-Mail an chef@example.test, Freigabe mit Code"; tail -3 "$TMP/e2e.log"; } > "$OUT/swarm-e2e-anmeldung-testmail.txt"
mailpit_bild "$MAILPIT" swarm-09-testmail-mailpit chef@example.test Neuigkeiten

# Erst nach der Browser-Prüfung: deren Einladungszähler soll die zweite Person nicht sehen.
echo "== admin.sh gegen den Swarm"
fenster 16 "$D"
taste 'deploy/swarm/admin.sh anlegen --email zweite@example.test --name Zweite' Enter; warte "einrichten"; sleep 1
schuss swarm-10-admin "deploy/swarm/admin.sh anlegen"

echo "== update.sh: Was ist neu im Dialog, Update, Rückweg"
fenster 32 "$D"
taste 'deploy/swarm/update.sh --tag sha-bbbbbbb' Enter
warte "<Ja>" 60
schuss swarm-11-update-dialog "deploy/swarm/update.sh"
taste Enter
warte "fertig: sha-bbbbbbb" 600; sleep 1
schuss swarm-12-update-fertig "deploy/swarm/update.sh" 40
fenster 24 "$D"
taste 'deploy/swarm/update.sh --rollback' Enter
warte "<Ja>" 60
schuss swarm-13-rollback-frage "deploy/swarm/update.sh --rollback"
taste Enter
warte "fertig (rollback)" 600; sleep 1
schuss swarm-14-rollback-fertig "deploy/swarm/update.sh --rollback" 30

echo "== Bilder rendern"
rendern
# Einrichtungs-Token nicht ins Repo (gitleaks), auch wenn die Instanz weg ist
sed -E 's/token=[A-Za-z0-9_%-]+/token=…/g' "$TMP/setup.txt" > "$OUT/setup-swarm-mitschnitt.txt"
echo "fertig: $OUT"
