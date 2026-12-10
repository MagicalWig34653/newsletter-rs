#!/usr/bin/env bash
# Prüft von außen, ob die laufende Instanz antwortet, und nennt Version und Abbild: /health (Prozess) und /ready
# (Datenbank und Schema). Exit 0 nur, wenn beides stimmt. Gilt für Swarm und (über deploy/compose/healthcheck.sh) Compose.
#
# Aufruf: deploy/swarm/healthcheck.sh [Optionen]
#   --url URL        Basisadresse (Standard: http://127.0.0.1:<Port aus .env>, Swarm NEWSLETTER_SWARM_PORT, Compose NEWSLETTER_PORT)
#   --env-file DATEI .env (Standard: im Projektordner)
#   --no-color       ohne Farben (auch NO_COLOR=1)
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$DIR/lib.sh"
MODE="${NEWSLETTER_MODE:-swarm}"
ROOT="$(cd "$DIR/../.." && pwd)"
ENV_FILE="$ROOT/.env" URL=""
while [ $# -gt 0 ]; do
  case "$1" in
    --url) URL="${2:?Wert fehlt für --url}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,8p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
command -v curl >/dev/null || fail "curl fehlt"
TAG="" PORT=""
if [ -f "$ENV_FILE" ]; then
  TAG="$(sed -n 's/^NEWSLETTER_IMAGE_TAG=//p' "$ENV_FILE" | head -1 | tr -d "'\"")"
  if [ "$MODE" = compose ]; then PORT="$(sed -n 's/^NEWSLETTER_PORT=//p' "$ENV_FILE" | head -1 | tr -d "'\"")"; PORT="${PORT:-8080}"
  else PORT="$(sed -n 's/^NEWSLETTER_SWARM_PORT=//p' "$ENV_FILE" | head -1 | tr -d "'\"")"; PORT="${PORT:-38090}"; fi
fi
[ -n "$URL" ] || URL="http://127.0.0.1:${PORT:-$([ "$MODE" = compose ] && echo 8080 || echo 38090)}"
URL="${URL%/}"

rc=0 VERSION=""
for pfad in health ready; do
  if antwort="$(curl -fsS --max-time 5 "$URL/$pfad" 2>/dev/null)"; then
    ok "/$pfad antwortet"
    v="$(sed -n 's/.*"version" *: *"\([^"]*\)".*/\1/p' <<<"$antwort")"
    [ -z "$v" ] || VERSION="$v"
  else
    printf '    %s✗%s /%s antwortet nicht (%s)\n' "$C_ROT" "$C_AUS" "$pfad" "$URL" >&2
    rc=1
  fi
done
[ -z "$VERSION" ] || echo "    Version: $VERSION"
[ -z "$TAG" ] || echo "    Abbild:  $TAG (laut .env)"
[ "$rc" = 0 ] && step "gesund: $URL" || echo "Fehler: nicht bereit" >&2
exit "$rc"
