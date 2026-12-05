#!/usr/bin/env bash
# Gesamtprobe der ersten Stufe: der ganze Ablauf vom ersten Verwalter bis zum Versand, wie docs/deploy-anleitung.md ihn
# beschreibt (Weg Docker Compose, deploy/compose/compose.yaml), aber lokal mit MariaDB und Mailpit. Es läuft das
# Abbild aus GHCR, das die CI aus dem Stand von main gebaut hat (derselbe Tag wie auf dem Server). Nur erfundene
# Adressen unter example.test, es geht keine Mail hinaus.
#
#   scripts/gesamtprobe.sh [TAG]     TAG = sha-<kurz> des Abbilds (Standard: sha-<kurz> von origin/main)
#
# Schreibt Bilder nach docs/bilder/gesamtprobe/ und den Mitschnitt nach docs/abnahme/gesamtprobe-ablauf.md.
# Eigene Container und Volumes tragen den Projektnamen newsletter-rs-gesamtprobe; nur diese werden entfernt.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
TAG=${1:-sha-$(git rev-parse --short=7 origin/main)}
IMAGE=${GESAMTPROBE_IMAGE:-ghcr.io/magicalwig34653/newsletter-rs}
PLATTFORM=${GESAMTPROBE_PLATTFORM:-linux/arm64}
PROJEKT=newsletter-rs-gesamtprobe
# Unter dem Repo statt /var/folders: Docker Desktop teilt den Temp-Ordner des Macs nicht mit den Containern.
mkdir -p "$ROOT/target" && TMP=$(mktemp -d "$ROOT/target/gesamtprobe.XXXXXX")
frei() { node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})'; }
PORT=$(frei)
MAILPIT_PORT=$(frei)
zufall() { openssl rand -hex 16; }

mkdir -p "$TMP/import" && chmod 755 "$TMP/import"
# Werte wie in .env.example; nur der Probelauf weicht ab (Mailpit, kurzer Versandtakt, Docker-Netze als Proxy).
cat >"$TMP/.env" <<ENV
NEWSLETTER_IMAGE=$IMAGE
NEWSLETTER_IMAGE_TAG=$TAG
NEWSLETTER_PLATFORM=$PLATTFORM
NEWSLETTER_PORT=$PORT
MAILPIT_UI_PORT=$MAILPIT_PORT
COMPOSE_PROJECT_NAME=$PROJEKT
MARIADB_PASSWORD=$(zufall)
MARIADB_ROOT_PASSWORD=$(zufall)
NEWSLETTER_PUBLIC_URL=http://localhost:$PORT
NEWSLETTER_SENDER_NAME=Beispielpraxis
NEWSLETTER_ACCENT_COLOR=#0054a3
NEWSLETTER_CONSENT_VERSION=2026-12
NEWSLETTER_TOPIC="Neuigkeiten aus der Beispielpraxis"
# Docker Desktop reicht Verbindungen vom Rechner über das Netz der virtuellen Maschine herein; auf einem Server
# genügt das Netz des Proxys (Deploy-Anleitung, Schritt 4).
NEWSLETTER_TRUSTED_PROXIES=172.16.0.0/12,192.168.0.0/16,10.0.0.0/8
SMTP_HOST=mailpit
SMTP_PORT=1025
SMTP_TLS=none
SMTP_FROM=newsletter@example.test
NEWSLETTER_SEND_PER_MINUTE=${GESAMTPROBE_PRO_MINUTE:-4}
NEWSLETTER_SEND_PER_HOUR=60
NEWSLETTER_SEND_PER_DAY=500
NEWSLETTER_SEND_POLL_MS=2000
NEWSLETTER_REPORT_TO=rueckmeldung@example.test
NEWSLETTER_MCP_TEST_ADDRESSES=pruefer@example.test
NEWSLETTER_MCP_HTTP=an
RUST_LOG=info
ENV
chmod 600 "$TMP/.env"
C() { docker compose --env-file "$TMP/.env" -f deploy/compose/compose.yaml "$@"; }

aufraeumen() {
  C down -v --remove-orphans >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

playwright_bereit
echo "Abbild $IMAGE:$TAG ($PLATTFORM) holen …"
docker pull --platform "$PLATTFORM" "$IMAGE:$TAG" >/dev/null
DIGEST=$(docker image inspect "$IMAGE:$TAG" --format '{{index .RepoDigests 0}}')
echo "Stack starten …"
C up -d
for _ in $(seq 1 120); do
  [[ $(C ps --format '{{.Health}}' | grep -c '^healthy$') -ge 3 ]] && break
  sleep 1
done
C ps

export BASE=http://localhost:$PORT MAILPIT_API=http://127.0.0.1:$MAILPIT_PORT MAILPIT_UI=http://127.0.0.1:$MAILPIT_PORT
export IMPORT_DIR=$TMP/import COMPOSE_ENV=$TMP/.env COMPOSE_DATEI=$ROOT/deploy/compose/compose.yaml
export PROJEKT ROOT STAND="Abbild $DIGEST, Betriebsdateien und Skripte aus $(git rev-parse --short=7 HEAD) (enthält origin/main $(git rev-parse --short=7 origin/main))"
node "$ROOT/scripts/gesamtprobe.mjs"
