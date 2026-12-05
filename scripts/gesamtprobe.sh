#!/usr/bin/env bash
# Gesamtprobe der ersten Stufe: der ganze Ablauf vom ersten Verwalter bis zum Versand in Portionen, wie
# docs/deploy-anleitung.md ihn für den Server beschreibt, aber lokal mit Docker Compose (deploy/compose.beispiel.yml),
# MariaDB und Mailpit. Nur erfundene Adressen unter example.test, es geht keine Mail hinaus.
#
#   scripts/gesamtprobe.sh [ABBILD]      (Standard: newsletter-rs:gesamtprobe, vorher bauen:
#                                         docker build -t newsletter-rs:gesamtprobe .)
#
# Schreibt Bilder nach docs/bilder/gesamtprobe/ und den Mitschnitt nach docs/abnahme/gesamtprobe-ablauf.md.
# Eigene Container und Volumes tragen den Projektnamen newsletter-rs-gesamtprobe; nur diese werden entfernt.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
ABBILD=${1:-newsletter-rs:gesamtprobe}
PROJEKT=newsletter-rs-gesamtprobe
# Unter dem Repo statt /var/folders: Docker Desktop teilt den Temp-Ordner des Macs nicht mit den Containern.
mkdir -p "$ROOT/target" && TMP=$(mktemp -d "$ROOT/target/gesamtprobe.XXXXXX")
frei() { node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})'; }
PORT=$(frei)
MAILPIT_PORT=$(frei)
zufall() { openssl rand -hex 16; }

mkdir -p "$TMP/import" && chmod 755 "$TMP/import"
cat >"$TMP/.env" <<EOF
NEWSLETTER_IMAGE=$ABBILD
NEWSLETTER_PLATFORM=${GESAMTPROBE_PLATTFORM:-linux/arm64}
NEWSLETTER_PORT=$PORT
MAILPIT_UI_PORT=$MAILPIT_PORT
COMPOSE_PROJECT_NAME=$PROJEKT
MARIADB_PASSWORD=$(zufall)
MARIADB_ROOT_PASSWORD=$(zufall)
NEWSLETTER_PUBLIC_URL=http://localhost:$PORT
NEWSLETTER_SENDER_NAME=Beispielpraxis
NEWSLETTER_ACCENT_COLOR=#0054a3
NEWSLETTER_CONSENT_VERSION=2026-12
NEWSLETTER_TOPIC=Neuigkeiten aus der Beispielpraxis
# Docker Desktop reicht Verbindungen vom Rechner über das Netz der virtuellen Maschine herein; auf einem Server
# genügt das Gateway des Stack-Netzes (Deploy-Anleitung, Schritt 4).
NEWSLETTER_TRUSTED_PROXIES=172.16.0.0/12,192.168.0.0/16,10.0.0.0/8
SMTP_HOST=mailpit
SMTP_PORT=1025
SMTP_TLS=none
SMTP_FROM=newsletter@example.test
NEWSLETTER_SEND_PER_MINUTE=${GESAMTPROBE_PRO_MINUTE:-4}
NEWSLETTER_SEND_PER_HOUR=60
NEWSLETTER_SEND_PER_DAY=500
NEWSLETTER_REPORT_TO=rueckmeldung@example.test
NEWSLETTER_MCP_TEST_ADDRESSES=pruefer@example.test
NEWSLETTER_MCP_IMPORT_DIR=/import
NEWSLETTER_MCP_HTTP=an
RUST_LOG=info
EOF
chmod 600 "$TMP/.env"
# Ordner für Mailchimp-Exporte hineinhängen (README, Abschnitt MCP) und den Versandtakt verkürzen.
cat >"$TMP/override.yml" <<EOF
services:
  app:
    volumes:
      - $TMP/import:/import:ro
    environment:
      NEWSLETTER_SEND_POLL_MS: "2000"
EOF
C() { docker compose --env-file "$TMP/.env" -f deploy/compose.beispiel.yml -f "$TMP/override.yml" "$@"; }

aufraeumen() {
  C logs app >"$TMP/app.log" 2>&1 || true
  [[ -n "${GESAMTPROBE_LOG:-}" ]] && cp "$TMP/app.log" "$GESAMTPROBE_LOG" || true
  C down -v --remove-orphans >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

docker image inspect "$ABBILD" >/dev/null 2>&1 || { echo "Abbild $ABBILD fehlt (docker build -t $ABBILD .)" >&2; exit 1; }
playwright_bereit
echo "Stack starten …"
C up -d
for _ in $(seq 1 120); do
  [[ $(C ps --format '{{.Health}}' | grep -c '^healthy$') -ge 3 ]] && break
  sleep 1
done
C ps

C_APP=$(C ps -q app)
export BASE=http://localhost:$PORT MAILPIT_API=http://127.0.0.1:$MAILPIT_PORT MAILPIT_UI=http://127.0.0.1:$MAILPIT_PORT
export IMPORT_DIR=$TMP/import COMPOSE_ENV=$TMP/.env COMPOSE_OVERRIDE=$TMP/override.yml COMPOSE_DATEI=$ROOT/deploy/compose.beispiel.yml
export PROJEKT ROOT
node "$ROOT/scripts/gesamtprobe.mjs"
