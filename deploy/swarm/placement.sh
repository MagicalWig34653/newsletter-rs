# shellcheck shell=bash
# shellcheck disable=SC2034,SC2154  # STACK_DATEIEN, DIENSTE, PRUNE belong to scripts/swarm-deploy.sh
# Placement for scripts/swarm-deploy.sh: preferred node (NEWSLETTER_BEVORZUGTER_NODE, empty = swarm places freely).
# Sourced by scripts/swarm-deploy.sh. The node selection in the menu is in lib.sh (node_waehlen).

# Preferred node: a separate service app-bevorzugt pinned to that node with its own port (stack.node.yaml); the
# general service app stays on the other nodes as fallback. Modelled on Todolino placement.sh.
BEVORZUGT_WEG=0 PRUNE="--prune"
node_einbinden() {
  local node="${NEWSLETTER_BEVORZUGTER_NODE:-}" host anzahl
  DIENSTE=(app) BEVORZUGT_WEG=0 PRUNE="--prune"
  if [[ -z "$node" ]]; then
    # Node removed from .env, the preferred service still runs: first roll out without --prune (the general service
    # takes over), then remove the preferred service (bevorzugt_abbauen). So no request is left without a target.
    if dienst_da "${STACK}_app-bevorzugt"; then BEVORZUGT_WEG=1 PRUNE=""; fi
    return 0
  fi
  host="$(docker node inspect --format '{{.Description.Hostname}}' "$node" 2>/dev/null)" ||
    fail "NEWSLETTER_BEVORZUGTER_NODE=$node ist kein Node dieses Swarms (Namen: docker node ls); an den Diensten \
ist nichts geändert. Ändern: deploy/swarm/settings.sh"
  [[ "${NEWSLETTER_BEVORZUGT_PORT:-38091}" != "${NEWSLETTER_SWARM_PORT:-38090}" ]] ||
    fail "NEWSLETTER_BEVORZUGT_PORT und NEWSLETTER_SWARM_PORT sind beide ${NEWSLETTER_SWARM_PORT:-38090}: der bevorzugte \
Dienst braucht einen eigenen Port (Standard 38091). Ändern: deploy/swarm/settings.sh; an den Diensten ist nichts geändert."
  anzahl="$(docker node ls -q | grep -c . || true)"
  [[ "$anzahl" -ge 2 ]] ||
    fail "NEWSLETTER_BEVORZUGTER_NODE=$node, aber der Swarm hat keinen anderen Node: der allgemeine Dienst (Ersatz) hätte \
keinen Platz. Mit nur einem Node den Eintrag leeren (deploy/swarm/settings.sh); an den Diensten ist nichts geändert."
  export NEWSLETTER_BEVORZUGTER_NODE="$host"
  STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.node.yaml")
  DIENSTE=(app app-bevorzugt)
}

# After rolling out without a preferred node: remove the preferred service once the general one is ready.
bevorzugt_abbauen() {
  [[ $BEVORZUGT_WEG == 1 ]] || return 0
  step "Kein bevorzugter Node mehr: Dienst ${STACK}_app-bevorzugt wird entfernt"
  run docker service rm "${STACK}_app-bevorzugt"
  echo "    Im TLS-Proxy den Port ${NEWSLETTER_BEVORZUGT_PORT:-38091} (bevorzugter Dienst) aus dem upstream nehmen; es bleibt der Port ${NEWSLETTER_SWARM_PORT:-38090}."
}

# What the proxy needs when there is a preferred node.
proxy_hinweis() {
  [[ "${DIENSTE[*]}" == *app-bevorzugt* ]] || return 0
  echo "    Im TLS-Proxy: bevorzugter Dienst auf Node ${NEWSLETTER_BEVORZUGTER_NODE} zuerst (127.0.0.1:${NEWSLETTER_BEVORZUGT_PORT:-38091}), \
allgemeiner Dienst nur als Ersatz (127.0.0.1:${NEWSLETTER_SWARM_PORT:-38090}, backup); Beispiel: deploy/proxy/nginx.conf.example"
}
