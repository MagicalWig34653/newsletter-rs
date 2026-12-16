# shellcheck shell=bash
# shellcheck disable=SC2034,SC2154  # STACK_DATEIEN, DIENSTE, PRUNE gehören scripts/swarm-deploy.sh
# Platzierung für scripts/swarm-deploy.sh: bevorzugter Node (NEWSLETTER_BEVORZUGTER_NODE, leer = Swarm verteilt frei).
# Gesourct von scripts/swarm-deploy.sh. Die Auswahl des Nodes im Menü steht in lib.sh (node_waehlen).

# Bevorzugter Node: ein eigener Dienst app-bevorzugt fest auf diesem Node mit eigenem Port (stack.node.yaml); der
# allgemeine Dienst app bleibt auf den übrigen Nodes als Ersatz. Vorbild: Todolino placement.sh.
BEVORZUGT_WEG=0 PRUNE="--prune"
node_einbinden() {
  local node="${NEWSLETTER_BEVORZUGTER_NODE:-}" host anzahl
  DIENSTE=(app) BEVORZUGT_WEG=0 PRUNE="--prune"
  if [[ -z "$node" ]]; then
    # Node aus .env genommen, der bevorzugte Dienst läuft noch: erst ohne --prune ausrollen (der allgemeine Dienst
    # übernimmt), dann den bevorzugten Dienst entfernen (bevorzugt_abbauen). So bleibt keine Anfrage ohne Ziel.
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

# Rest der ersten Fassung (Vorliebe mit Wächter-Dienst und Kennzeichen am Node): einmal aufräumen. Der Wächter braucht
# den Docker-Socket und hat keinen Platz mehr im Stack; mit dem eigenen Dienst ist er überflüssig.
waechter_aufraeumen() {
  local kennzeichen="$STACK.bevorzugt" id
  dienst_da "${STACK}_node-waechter" || return 0
  step "Alter Wächter-Dienst ${STACK}_node-waechter und Kennzeichen $kennzeichen werden entfernt (jetzt: eigener Dienst)"
  if [[ $DRY == 1 ]]; then trocken "docker service rm ${STACK}_node-waechter; Kennzeichen $kennzeichen von den Nodes nehmen"; return 0; fi
  docker service rm "${STACK}_node-waechter" >/dev/null || fail "Wächter ${STACK}_node-waechter nicht entfernt"
  for id in $(docker node ls -q --filter "node.label=$kennzeichen"); do
    docker node update --label-rm "$kennzeichen" "$id" >/dev/null || warn "Kennzeichen $kennzeichen am Node $id nicht entfernt"
  done
}

# Nach dem Ausrollen ohne bevorzugten Node: den bevorzugten Dienst entfernen, sobald der allgemeine bereit ist.
bevorzugt_abbauen() {
  [[ $BEVORZUGT_WEG == 1 ]] || return 0
  step "Kein bevorzugter Node mehr: Dienst ${STACK}_app-bevorzugt wird entfernt"
  run docker service rm "${STACK}_app-bevorzugt"
  echo "    Im TLS-Proxy den Port ${NEWSLETTER_BEVORZUGT_PORT:-38091} (bevorzugter Dienst) aus dem upstream nehmen; es bleibt der Port ${NEWSLETTER_SWARM_PORT:-38090}."
}

# Was der Proxy braucht, wenn es einen bevorzugten Node gibt.
proxy_hinweis() {
  [[ "${DIENSTE[*]}" == *app-bevorzugt* ]] || return 0
  echo "    Im TLS-Proxy: bevorzugter Dienst auf Node ${NEWSLETTER_BEVORZUGTER_NODE} zuerst (127.0.0.1:${NEWSLETTER_BEVORZUGT_PORT:-38091}), \
allgemeiner Dienst nur als Ersatz (127.0.0.1:${NEWSLETTER_SWARM_PORT:-38090}, backup); Beispiel: deploy/proxy/nginx.conf.example"
}
