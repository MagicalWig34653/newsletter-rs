#!/usr/bin/env bash
# Verwalter von der Kommandozeile: legt einen Verwalter an und gibt den einmaligen Einrichtungslink für den Passkey aus
# (60 Minuten gültig). Läuft im App-Container (Swarm: auf dem Knoten mit der Replik; Compose: deploy/compose/admin.sh).
#
# Aufruf: deploy/swarm/admin.sh anlegen --email ADRESSE --name NAME [--env-file DATEI]
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$DIR/lib.sh"
MODE="${NEWSLETTER_MODE:-swarm}"
EMAIL="" NAME="" ENV_FILE=""
[ "${1:-}" = anlegen ] || { sed -n '2,6p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; [ "${1:-}" = -h ] || [ "${1:-}" = --help ] && exit 0; exit 64; }
shift
while [ $# -gt 0 ]; do
  case "$1" in
    --email) EMAIL="${2:?Wert fehlt für --email}"; shift 2 ;;
    --name) NAME="${2:?Wert fehlt für --name}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
[[ $EMAIL =~ ^[^@[:space:]]+@[^@[:space:]]+\.[^@[:space:]]+$ ]] || fail "--email: E-Mail-Adresse erwartet"
[ -n "$NAME" ] || fail "--name fehlt (Name des Verwalters)"
if [ "$MODE" = compose ]; then
  compose_init "$DIR"
  step "Verwalter $EMAIL anlegen (Compose)"
  compose_exec app /usr/local/bin/newsletter benutzer anlegen --email "$EMAIL" --name "$NAME"
else
  ENV_FILE="${ENV_FILE:-$(cd "$DIR/../.." && pwd)/.env}"
  STACK="$(sed -n 's/^STACK=//p' "$ENV_FILE" 2>/dev/null | head -1 | tr -d "'\"")"
  id="$(docker ps -q -f "label=com.docker.swarm.service.name=${STACK:-newsletter}_app" | head -1)"
  [ -n "$id" ] || fail "keine Replik von ${STACK:-newsletter}_app auf diesem Knoten. Noch nicht ausgerollt: zuerst deploy/swarm/update.sh; sonst auf dem Knoten mit der App ausführen."
  step "Verwalter $EMAIL anlegen (Swarm)"
  docker exec "$id" /usr/local/bin/newsletter benutzer anlegen --email "$EMAIL" --name "$NAME"
fi
hinweis "Den Link oben an $EMAIL geben: damit richtet die Person ihren Passkey ein (60 Minuten gültig)."
