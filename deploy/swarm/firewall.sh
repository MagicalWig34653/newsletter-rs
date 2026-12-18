#!/usr/bin/env bash
# Block the published Swarm ports on the external interface while keeping the local TLS proxy reachable.
# The service reapplies the rules when Docker starts. Run this on every Swarm node.
set -euo pipefail
SCRIPT_PATH="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/firewall.sh"
UNIT_DIR="${NEWSLETTER_SYSTEMD_DIR:-/etc/systemd/system}"
UNIT=newsletter-firewall.service
fail() { echo "Fehler: $*" >&2; exit 1; }
usage() {
  cat <<'HELP'
Aufruf (als root): deploy/swarm/firewall.sh block|apply|check|remove [--port PORT ...] [--interface NAME]
  block      Ports sperren und Regeln nach Neustarts wieder anwenden
  apply      Ports sperren (für den Start durch systemd)
  check      Prüfen, ob die Regeln aktiv sind
  remove     Regeln und den Dienst zum Wiederanwenden entfernen
  --port     Standard 38090, mehrfach möglich
  --interface  Standard: die Schnittstelle der Standardroute
HELP
}

ACTION="${1-}"
case "$ACTION" in
  block|apply|check|remove) shift ;;
  -h|--help) usage; exit 0 ;;
  *) usage >&2; exit 1 ;;
esac
PORTS=() INTERFACE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --port)
      [[ ${2-} =~ ^[0-9]{1,5}$ ]] || fail "--port braucht einen Port von 1 bis 65535"
      port=$((10#$2))
      (( port > 0 && port <= 65535 )) || fail "--port braucht einen Port von 1 bis 65535"
      PORTS+=("$port"); shift 2 ;;
    --interface) [[ ${2-} =~ ^[A-Za-z0-9_.:@-]+$ ]] || fail "--interface braucht den Namen der Schnittstelle"; INTERFACE="$2"; shift 2 ;;
    *) fail "unbekannte Option $1" ;;
  esac
done
[ ${#PORTS[@]} -gt 0 ] || PORTS=(38090)
root="${NEWSLETTER_FIREWALL_ROOT:-$([ "$(id -u)" = 0 ] && echo 1 || echo 0)}"
PORT_ARGS=""; for port in "${PORTS[@]}"; do PORT_ARGS+=" --port $port"; done
[ "$root" = 1 ] || fail "braucht root: sudo $SCRIPT_PATH $ACTION$PORT_ARGS${INTERFACE:+ --interface $INTERFACE}"
command -v iptables >/dev/null || fail "iptables fehlt"
[ -n "$INTERFACE" ] || INTERFACE="$(ip route show default 2>/dev/null | sed -n 's/.* dev \([^ ]*\).*/\1/p' | sed -n '1p')"
[ -n "$INTERFACE" ] || fail "äußere Schnittstelle nicht erkannt: mit --interface angeben"

CHAINS=("iptables DOCKER-USER")
command -v ip6tables >/dev/null && CHAINS+=("ip6tables INPUT")
manage_rule() { # COMMAND CHAIN ACTION PORT
  "$1" "$3" "$2" -i "$INTERFACE" -p tcp --dport "$4" -j DROP
}
for_each_rule() { # FUNCTION
  local chain port status=0
  for chain in "${CHAINS[@]}"; do
    for port in "${PORTS[@]}"; do "$1" "${chain% *}" "${chain#* }" "$port" || status=1; done
  done
  return "$status"
}
rule_exists() { manage_rule "$1" "$2" -C "$3" 2>/dev/null; }
add_rule() { rule_exists "$@" || manage_rule "$1" "$2" -I "$3" || fail "Regel nicht angelegt ($1 $2, Port $3). Prüfen Sie, ob Docker läuft."; }
remove_rule() {
  local count=0
  while rule_exists "$@" && [ "$count" -lt 10 ]; do
    manage_rule "$1" "$2" -D "$3" || return 1
    count=$((count + 1))
  done
}
uses_systemd() { [ -d "$UNIT_DIR" ] && command -v systemctl >/dev/null; }

case "$ACTION" in
  check)
    for_each_rule rule_exists || { echo "Port ${PORTS[*]} auf $INTERFACE nicht gesperrt" >&2; exit 1; }
    echo "Port ${PORTS[*]} auf $INTERFACE gesperrt" ;;
  apply) for_each_rule add_rule ;;
  block)
    for_each_rule add_rule
    for_each_rule rule_exists || fail "Regel angelegt, aber nicht wiederzufinden (iptables -S DOCKER-USER)"
    echo "Port ${PORTS[*]} auf $INTERFACE nach außen gesperrt (geprüft)."
    if uses_systemd; then
      cat > "$UNIT_DIR/$UNIT" <<UNIT_FILE
[Unit]
Description=Newsletter: Port nach außen sperren
After=docker.service
Requires=docker.service
PartOf=docker.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$(command -v bash) "$SCRIPT_PATH" apply$PORT_ARGS --interface $INTERFACE

[Install]
WantedBy=multi-user.target docker.service
UNIT_FILE
      { systemctl daemon-reload && systemctl enable "$UNIT" >/dev/null; } || fail "Dienst $UNIT nicht eingeschaltet. Die Regel gilt nur bis zum Neustart."
      echo "Dauerhaft über $UNIT_DIR/$UNIT."
    else
      echo "Achtung: kein systemd. Die Regel gilt nur bis zum Neustart. Danach erneut ausführen: $SCRIPT_PATH apply$PORT_ARGS --interface $INTERFACE" >&2
    fi ;;
  remove)
    for_each_rule remove_rule
    if uses_systemd && [ -f "$UNIT_DIR/$UNIT" ]; then
      systemctl disable "$UNIT" >/dev/null 2>&1 || true
      rm -f "${UNIT_DIR:?}/$UNIT"
      systemctl daemon-reload
    fi
    echo "Sperre für Port ${PORTS[*]} auf $INTERFACE entfernt." ;;
esac
