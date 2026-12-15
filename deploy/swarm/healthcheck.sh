#!/usr/bin/env bash
# Prüft von außen, ob die laufende Instanz antwortet, und nennt Version und Abbild: /health (Prozess) und /ready
# (Datenbank und Schema). Exit 0 nur, wenn alles stimmt. Gilt für Swarm und (über deploy/compose/healthcheck.sh) Compose.
# Mit bevorzugtem Node im Swarm (NEWSLETTER_BEVORZUGTER_NODE in .env) werden beide Dienste geprüft, der bevorzugte auf
# NEWSLETTER_BEVORZUGT_PORT und der allgemeine auf NEWSLETTER_SWARM_PORT; fällt der bevorzugte aus, sagt die Ausgabe,
# dass der Ersatz arbeitet (der Proxy nimmt dann den allgemeinen Port, backup).
#
# Aufruf: deploy/swarm/healthcheck.sh [Optionen]
#   --preferred-url URL  Basisadresse des bevorzugten Dienstes (nur mit bevorzugtem Node; zusammen mit --url von einem anderen Rechner)
#   --url URL        nur diese Basisadresse prüfen (Standard: http://127.0.0.1:<Port aus .env>, Swarm NEWSLETTER_SWARM_PORT, Compose NEWSLETTER_PORT)
#   --env-file DATEI .env (Standard: im Projektordner)
#   --no-color       ohne Farben (auch NO_COLOR=1)
set -euo pipefail
DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$DIR/lib.sh"
MODE="${NEWSLETTER_MODE:-swarm}"
ROOT="$(cd "$DIR/../.." && pwd)"
ENV_FILE="$ROOT/.env" URL="" URL_GEGEBEN="" URL_BEV=""
while [ $# -gt 0 ]; do
  case "$1" in
    --url) URL="${2:?Wert fehlt für --url}"; URL_GEGEBEN=1; shift 2 ;;
    --preferred-url) URL_BEV="${2:?Wert fehlt für --preferred-url}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,13p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
command -v curl >/dev/null || fail "curl fehlt"
TAG="" PORT="" NODE="" PORT_BEV="" STACK=""
wert() { sed -n "s/^$1=//p" "$ENV_FILE" | tail -1 | tr -d "'\""; } # der letzte Eintrag gilt, wie beim Einlesen mit Bash
if [ -f "$ENV_FILE" ]; then
  TAG="$(wert NEWSLETTER_IMAGE_TAG)"
  if [ "$MODE" = compose ]; then PORT="$(wert NEWSLETTER_PORT)"; PORT="${PORT:-8080}"
  else
    PORT="$(wert NEWSLETTER_SWARM_PORT)"; PORT="${PORT:-38090}"
    NODE="$(wert NEWSLETTER_BEVORZUGTER_NODE)"; PORT_BEV="$(wert NEWSLETTER_BEVORZUGT_PORT)"; PORT_BEV="${PORT_BEV:-38091}"
    STACK="$(wert STACK)"; STACK="${STACK:-newsletter}"
  fi
fi
[ -n "$URL" ] || URL="http://127.0.0.1:${PORT:-$([ "$MODE" = compose ] && echo 8080 || echo 38090)}"
URL="${URL%/}"
[ -n "$URL_BEV" ] || URL_BEV="http://127.0.0.1:$PORT_BEV"
URL_BEV="${URL_BEV%/}"

VERSION=""
pruefen() { # URL -> Exit 0, wenn /health und /ready antworten
  local u="$1" pfad antwort v r=0
  for pfad in health ready; do
    if antwort="$(curl -fsS --max-time 5 "$u/$pfad" 2>/dev/null)"; then
      ok "/$pfad antwortet"
      v="$(sed -n 's/.*"version" *: *"\([^"]*\)".*/\1/p' <<<"$antwort")"
      [ -z "$v" ] || VERSION="$v"
    else
      printf '    %s✗%s /%s antwortet nicht (%s)\n' "$C_ROT" "$C_AUS" "$pfad" "$u" >&2
      r=1
    fi
  done
  return "$r"
}
wo_laeuft() { # Dienst: auf welchen Nodes die Instanzen laufen (nur auf einem Manager lesbar)
  [ "$MODE" = swarm ] && command -v docker >/dev/null 2>&1 || return 0
  [ "$(docker info --format '{{.Swarm.ControlAvailable}}' 2>/dev/null)" = true ] || return 0
  local n
  n="$(docker service ps --filter desired-state=running --format '{{.Node}} ({{.CurrentState}})' "${STACK}_$1" 2>/dev/null | paste -sd, - | sed 's/,/, /g')"
  [ -z "$n" ] || echo "    läuft auf: $n"
}

rc=0
if [ "$MODE" = swarm ] && [ -n "$NODE" ] && { [ -z "${URL_GEGEBEN:-}" ] || [ "$URL_BEV" != "http://127.0.0.1:$PORT_BEV" ]; }; then
  step "Bevorzugter Dienst auf Node $NODE ($URL_BEV)"
  bev=0; pruefen "$URL_BEV" || bev=1
  wo_laeuft app-bevorzugt
  step "Allgemeiner Dienst, Ersatz auf den übrigen Nodes ($URL)"
  allg=0; pruefen "$URL" || allg=1
  wo_laeuft app
  if [ "$bev" = 1 ] && [ "$allg" = 0 ]; then
    printf '    %sAchtung:%s Der bevorzugte Dienst antwortet nicht: der Ersatz arbeitet (Proxy: nur der allgemeine Port, backup). Prüfen: docker service ps %s_app-bevorzugt\n' "$C_GELB$C_FETT" "$C_AUS" "$STACK" >&2
  elif [ "$allg" = 1 ] && [ "$bev" = 0 ]; then
    printf '    %sAchtung:%s Der allgemeine Dienst antwortet nicht: kein Ersatz, falls der bevorzugte ausfällt. Prüfen: docker service ps %s_app\n' "$C_GELB$C_FETT" "$C_AUS" "$STACK" >&2
  fi
  [ "$bev" = 0 ] && [ "$allg" = 0 ] || rc=1
else
  pruefen "$URL" || rc=1
fi
[ -z "$VERSION" ] || echo "    Version: $VERSION"
[ -z "$TAG" ] || echo "    Abbild:  $TAG (laut .env)"
[ "$rc" = 0 ] && step "gesund: $URL${NODE:+ und $URL_BEV (bevorzugt)}" || echo "Fehler: nicht bereit" >&2
exit "$rc"
