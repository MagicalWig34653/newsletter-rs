#!/usr/bin/env bash
# Sperrt den Port des Newsletters auf der äußeren Netzwerkschnittstelle. Swarm und Docker veröffentlichen auf allen
# Schnittstellen und umgehen ufw; wer den Port direkt erreicht, kann eine fremde Leser-IP vortäuschen. Der TLS-Proxy
# auf demselben Server (127.0.0.1) bleibt erreichbar. IPv4 über die Kette DOCKER-USER, IPv6 über INPUT (dort nimmt
# Docker selbst an). Mit systemd legt ein kleiner Dienst die Regeln nach jedem Neustart von Server oder Docker neu an.
# Gilt für diesen Server; im Swarm mit mehreren Nodes auf jedem ausführen.
#
# Aufruf (als root): deploy/swarm/firewall.sh sperren|pruefen|entfernen [--port PORT ...] [--interface NAME]
#   sperren    Regeln anlegen und dauerhaft machen
#   anwenden   nur anlegen (so ruft es der Dienst auf)
#   pruefen    Exit 0, wenn die Regeln aktiv sind
#   entfernen  Regeln und Dienst wieder weg
#   --port     Standard 38090, mehrfach möglich
#   --interface  Standard: die Schnittstelle der Standardroute
set -euo pipefail
SELBST="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/firewall.sh"
UNIT_DIR="${NEWSLETTER_SYSTEMD_DIR:-/etc/systemd/system}"
UNIT=newsletter-firewall.service
fail() { echo "Fehler: $*" >&2; exit 1; }

TAT="${1-}"; [ $# -eq 0 ] || shift
PORTS=() IF=""
while [ $# -gt 0 ]; do
  case "$1" in
    --port) [[ ${2-} =~ ^[0-9]{1,5}$ ]] || fail "--port braucht eine Zahl"; PORTS+=("$2"); shift 2 ;;
    --interface) [[ ${2-} =~ ^[A-Za-z0-9_.:@-]+$ ]] || fail "--interface braucht den Namen der Schnittstelle"; IF="$2"; shift 2 ;;
    *) fail "unbekannte Option $1" ;;
  esac
done
case "$TAT" in
  sperren|anwenden|pruefen|entfernen) ;;
  *) sed -n '2,/^set -euo/{/^#/p;}' "$SELBST" | sed 's/^# \{0,1\}//'; [[ $TAT == -h || $TAT == --help ]]; exit ;;
esac
[ ${#PORTS[@]} -gt 0 ] || PORTS=(38090)
root="${NEWSLETTER_FIREWALL_ROOT:-$([ "$(id -u)" = 0 ] && echo 1 || echo 0)}"
ARGUMENTE=""; for p in "${PORTS[@]}"; do ARGUMENTE+=" --port $p"; done
[ "$root" = 1 ] || fail "braucht root: sudo $SELBST $TAT$ARGUMENTE${IF:+ --interface $IF}"
command -v iptables >/dev/null || fail "iptables fehlt"
[ -n "$IF" ] || IF="$(ip route show default 2>/dev/null | sed -n 's/.* dev \([^ ]*\).*/\1/p' | head -n 1)"
[ -n "$IF" ] || fail "äußere Schnittstelle nicht erkannt: mit --interface angeben"

KETTEN=("iptables DOCKER-USER")
command -v ip6tables >/dev/null && KETTEN+=("ip6tables INPUT")
regel() { # BEFEHL KETTE AKTION PORT
  "$1" "$3" "$2" -i "$IF" -p tcp --dport "$4" -j DROP
}
fuer_alle() { # FUNKTION: je Kette und Port
  local k p r=0
  for k in "${KETTEN[@]}"; do
    for p in "${PORTS[@]}"; do "$1" "${k% *}" "${k#* }" "$p" || r=1; done
  done
  return "$r"
}
da() { regel "$1" "$2" -C "$3" 2>/dev/null; }
an() { da "$@" || regel "$1" "$2" -I "$3" || fail "Regel nicht angelegt ($1 $2, Port $3); läuft Docker?"; }
ab() { local n=0; while da "$@" && [ "$n" -lt 10 ]; do regel "$1" "$2" -D "$3" || return 1; n=$((n + 1)); done; }
systemd_da() { [ -d "$UNIT_DIR" ] && command -v systemctl >/dev/null; }

case "$TAT" in
  pruefen)
    fuer_alle da || { echo "Port ${PORTS[*]} auf $IF nicht gesperrt" >&2; exit 1; }
    echo "Port ${PORTS[*]} auf $IF gesperrt" ;;
  anwenden) fuer_alle an ;;
  sperren)
    fuer_alle an
    fuer_alle da || fail "Regel angelegt, aber nicht wiederzufinden (iptables -S DOCKER-USER)"
    echo "Port ${PORTS[*]} auf $IF nach außen gesperrt (geprüft)."
    if systemd_da; then
      cat > "$UNIT_DIR/$UNIT" <<UNITDATEI
[Unit]
Description=Newsletter: Port nach außen sperren
After=docker.service
Requires=docker.service
PartOf=docker.service

[Service]
Type=oneshot
RemainAfterExit=yes
ExecStart=$(command -v bash) $SELBST anwenden$ARGUMENTE --interface $IF

[Install]
WantedBy=multi-user.target docker.service
UNITDATEI
      { systemctl daemon-reload && systemctl enable "$UNIT" >/dev/null; } || fail "$UNIT nicht eingeschaltet: die Regel gilt nur bis zum Neustart"
      echo "Dauerhaft über $UNIT_DIR/$UNIT."
    else
      echo "Achtung: kein systemd. Die Regel gilt nur bis zum Neustart; danach erneut: $SELBST anwenden$ARGUMENTE --interface $IF" >&2
    fi ;;
  entfernen)
    fuer_alle ab
    if systemd_da && [ -f "$UNIT_DIR/$UNIT" ]; then
      systemctl disable "$UNIT" >/dev/null 2>&1 || true
      rm -f "${UNIT_DIR:?}/${UNIT:?}"
      systemctl daemon-reload
    fi
    echo "Sperre für Port ${PORTS[*]} auf $IF entfernt." ;;
esac
