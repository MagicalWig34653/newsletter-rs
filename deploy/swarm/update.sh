#!/usr/bin/env bash
# Update des Newsletter-Stacks auf ein neues Abbild (Regelwerk für Server-Projekte, Vorlage server-projekt).
#
# Bestand mit dem alten Secret <STACK>_database_url (ganze Adresse) stellt jeder Lauf einmal selbst um: Host, Port,
# Name und Benutzer nach .env, das Passwort in das Secret <STACK>_db_password (nie angezeigt).
#
# Ablauf: .env laden -> Tag bestimmen -> Änderungsliste zeigen -> Backup -> Tag in .env schreiben (alter Tag bleibt als
# NEWSLETTER_IMAGE_TAG_PREVIOUS) -> Migrationsjob mit neuem Abbild (hält die DB-Sperre) -> Stack rollierend -> /ready.
#
# Aufruf: deploy/swarm/update.sh [Optionen]
#   --tag TAG         sha-<kurzer Commit-SHA> oder Release 1.2.3 (Standard: der Build hinter latest)
#   --env-file DATEI  Stack-Variablen (Standard: .env im Projektordner, zwei Ebenen über diesem Skript)
#   --stack NAME      Stackname (Standard: STACK aus .env, sonst newsletter)
#   --dry-run         nur zeigen, was passieren würde: keine Änderung an Docker, keine Dateiänderung
#   --rollback        Rückweg: App auf NEWSLETTER_IMAGE_TAG_PREVIOUS zurück (ohne Migration, expand/contract)
#   --redeploy        gleichen Stand mit den Werten aus .env neu ausrollen (nach settings.sh; Migration nur bei neuer DB)
#   --skip-backup     ohne Backup (nur wenn gerade gesichert; wird in der Ausgabe genannt)
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfragen als Zeile statt als Dialog
#   --no-color        ohne Farben (auch NO_COLOR=1)
# Genau eine Bestätigung vor dem Update; sie nennt auch, wie gesichert wird.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
ENV_FILE="$ROOT/.env"
TAG="" STACK_ARG="" DRY=0 ROLLBACK=0 REDEPLOY=0 SKIP_BACKUP=0 YES=0
CHANGELOG_PFAD=/usr/share/newsletter/CHANGELOG.md
# shellcheck source=deploy/swarm/lib.sh
source "$SCRIPT_DIR/lib.sh"
# shellcheck source=deploy/swarm/lock.sh
source "$SCRIPT_DIR/lock.sh"

run() { if [[ $DRY == 1 ]]; then trocken "$*"; else "$@"; fi; }

while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag) TAG="${2:?Wert fehlt für --tag}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --stack) STACK_ARG="${2:?Wert fehlt für --stack}"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --rollback) ROLLBACK=1; shift ;;
    --redeploy) REDEPLOY=1; shift ;;
    --skip-backup) SKIP_BACKUP=1; shift ;;
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,22p' "$0"; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done

[[ -e "$SCRIPT_DIR/stack.env" ]] && fail "veraltete $SCRIPT_DIR/stack.env gefunden: nach $ROOT/.env verschieben (Regel ENV-ORT)"
[[ -f "$ENV_FILE" ]] || fail "$ENV_FILE fehlt: cp $ROOT/.env.example $ROOT/.env und Werte setzen"
set -a
# shellcheck disable=SC1090
. "$ENV_FILE"
set +a
STACK="${STACK_ARG:-${STACK:-newsletter}}"
export STACK
# Deploy-Sperre: nie zugleich mit settings.sh oder einem zweiten update.sh (Trockenlauf ändert nichts und braucht sie nicht).
if [[ $DRY == 0 ]]; then
  trap sperre_geben EXIT
  sperre_nehmen "$STACK" "update.sh" || fail "$SPERRE_MELDUNG"
fi
secret_namen
IMAGE="ghcr.io/magicalwig34653/newsletter-rs"  # fest: das Abbild ist das Produkt
echo "Projektordner: $ROOT"
echo "Env-Datei:     $ENV_FILE"
echo "Stack:         $STACK"

# Server-Änderungen gehen per PR zurück nach main, nie still auf dem Server liegen lassen.
if command -v git >/dev/null && git -C "$ROOT" rev-parse --git-dir >/dev/null 2>&1; then
  if [[ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]]; then
    fail "lokale Änderungen im deploy-Checkout: erst als PR zurückgeben (Deploy-Anleitung, Abschnitt Swarm)"
  fi
fi

confirm() { # eine Frage; mit --yes und im Trockenlauf ohne Rückfrage
  [[ $DRY == 1 ]] && return 0
  ui_yesno Bestätigen "$1" || fail "abgebrochen"
}

dienst_da() { docker service inspect "$1" >/dev/null 2>&1; }

# Swarm schreibt während eines laufenden Updates selbst am Dienst; trifft eine Änderung dazwischen, lehnt Docker sie mit
# „update out of sequence“ ab. Der Befehl liest den Dienst neu, ein neuer Versuch genügt.
wiederholt() { # docker-Befehl...
  local versuch aus
  [[ $DRY == 1 ]] && { trocken "$*"; return 0; }
  for versuch in 1 2 3 4 5; do
    if aus="$("$@" 2>&1)"; then [[ -z "$aus" ]] || printf '%s\n' "$aus"; return 0; fi
    [[ "$aus" == *"update out of sequence"* && $versuch -lt 5 ]] || break
    echo "    Swarm ändert den Dienst gerade selbst, neuer Versuch ($versuch/4) in ${versuch}0 Sekunden"
    sleep "${NEWSLETTER_WARTEN:-${versuch}0}"
  done
  printf '%s\n' "$aus" >&2
  return 1
}
ausrollen_fehlt() { # nach gescheitertem stack deploy: was gilt und was zu tun ist
  fail "Ausrollen nicht abgeschlossen (Meldung von Docker oben). Nicht geänderte Dienste laufen mit den bisherigen Werten weiter." \
    "In einer Minute erneut ausführen: $0 --redeploy; bleibt es dabei: docker service ps ${STACK}_app"
}

# Dienste des Stacks, auf die gewartet wird: app, mit bevorzugtem Node auch app-bevorzugt (setzt node_einbinden).
DIENSTE=(app)
wait_ready() { # bis alle Replikas aller Dienste mit dem Ziel-Abbild laufen und gesund sind (Healthcheck prüft /ready)
  local d
  for d in "${DIENSTE[@]}"; do wait_dienst "$d"; done
}
wait_dienst() { # Dienstname ohne Stack-Präfix
  local dienst="${STACK}_$1"
  [[ $DRY == 1 ]] && { trocken "warten, bis $dienst alle Replikas mit dem neuen Abbild bereit meldet"; return; }
  local soll state tasks n bereit
  for _ in $(seq 1 120); do
    state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$dienst" 2>/dev/null || true)"
    case "$state" in
      rollback_*|paused) fail "$dienst: Update $state (Swarm hat zurückgerollt oder angehalten)" ;;
    esac
    soll="$(docker service inspect --format '{{.Spec.Mode.Replicated.Replicas}}' "$dienst")"
    # Ein Task gilt in Swarm erst als Running, wenn sein Healthcheck gesund meldet.
    tasks="$(docker service ps --filter desired-state=running --format '{{.Image}}|{{.CurrentState}}' "$dienst")"
    n="$(grep -c . <<<"$tasks" || true)"
    bereit="$(grep -c "^$IMAGE:$NEWSLETTER_IMAGE_TAG\(@[^|]*\)\{0,1\}|Running" <<<"$tasks" || true)"
    if [[ "$state" != updating && $soll -gt 0 && $n == "$soll" && $bereit == "$soll" ]]; then
      echo "    bereit ($1): $bereit/$soll Replikas auf $NEWSLETTER_IMAGE_TAG"
      return 0
    fi
    sleep 5
  done
  fail "$dienst: nach 10 Minuten nicht bereit (docker service ps $dienst)"
}

# Schlüssel der Mailserver-Passwörter: fehlt beim Update vom Stand ohne Mailserver-Verwaltung; einmal erzeugen.
# Nie ersetzen: ein neuer Schlüssel macht die gespeicherten Passwörter unlesbar.
schluessel_sicherstellen() {
  local s="$ENCRYPTION_KEY_SECRET"
  docker secret inspect "$s" >/dev/null 2>&1 && return 0
  step "Secret $s fehlt (Update vom alten Stand): wird einmal neu erzeugt (openssl rand -base64 32)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] docker secret create $s - (Wert über stdin)"; return; fi
  command -v openssl >/dev/null || fail "openssl fehlt (für das Secret $s)"
  openssl rand -base64 32 | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
}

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

# Compose-Dateien des Stacks. Solange das alte Secret <STACK>_smtp_pass existiert, wird es mit eingebunden: für die
# einmalige Übernahme des Postausgangs samt Passwort und für den Rückweg auf das Abbild davor.
stack_dateien() {
  STACK_DATEIEN=(-c "$SCRIPT_DIR/stack.yaml")
  [[ -z "${DATABASE_URL_SECRET:-}" ]] || STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.database-url.yaml")
  if docker secret inspect "${STACK}_smtp_pass" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.smtp-pass.yaml")
  fi
  # Schlüsselwechsel: solange der alte Schlüssel als Secret daliegt, bekommt ihn das Programm mit.
  if docker secret inspect "${STACK}_encryption_key_old" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.schluessel-alt.yaml")
  fi
  node_einbinden
  waechter_aufraeumen
}

# Läuft in einem Einmal-Dienst auf diesem Manager (docker:cli): nur dort ist der Inhalt eines Secrets lesbar. Er gibt
# nur Host, Port, Name und Benutzer aus; das Passwort geht per Pipe aus Shell-Bausteinen in das neue Secret und steht
# damit weder in Ausgaben, Dienst-Logs, Dateien noch Prozesslisten.
# shellcheck disable=SC2016
UMSTELLEN_SKRIPT='
set -eu
ende() { echo "FEHLER $1"; exit 1; }
u=""; IFS= read -r u </run/secrets/url || [ -n "$u" ] || ende "das alte Secret ist leer"
u=${u%"$(printf "\r")"}
case "$u" in mysql://*|mariadb://*) ;; *) ende "die alte Adresse beginnt nicht mit mysql://" ;; esac
r=${u#*://}; r=${r%%\?*}
case "$r" in *@*/*) ;; *) ende "die alte Adresse hat nicht die Form benutzer:passwort@host/datenbank" ;; esac
c=${r%@*}; z=${r##*@}
case "$c" in *:*) ;; *) ende "die alte Adresse hat kein Passwort" ;; esac
hp=${z%%/*}; db=${z#*/}
case "$hp" in
  \[*\]:*) host=${hp%]:*}; host=${host#?}; port=${hp##*:} ;;
  \[*\]) host=${hp%]}; host=${host#?}; port=3306 ;;
  *:*) host=${hp%:*}; port=${hp##*:} ;;
  *) host=$hp; port=3306 ;;
esac
klar() { v=${1//\\/\\\\}; v=${v//%/\\x}; printf "%b" "$v"; }
name=$(klar "$db"); nutzer=$(klar "${c%%:*}")
pruefe() { case "$2" in ""|*[!$3]*) ende "$1 der alten Adresse hat unerwartete Zeichen" ;; esac; }
pruefe Host "$host" "A-Za-z0-9.:_-"; pruefe Port "$port" "0-9"
pruefe Datenbankname "$name" "A-Za-z0-9_-"; pruefe Benutzer "$nutzer" "A-Za-z0-9_.-"
[ -n "${c#*:}" ] || ende "die alte Adresse hat ein leeres Passwort"
docker secret inspect "$PW_SECRET" >/dev/null 2>&1 || klar "${c#*:}" | docker secret create "$PW_SECRET" - >/dev/null ||
  ende "Secret $PW_SECRET nicht angelegt"
url=$ALT_SECRET
case "$u" in *\?*) # Zusätze wie ssl-mode kann kein Abbild erfüllen: für den Rückweg eine Adresse ohne sie
  url=$NEU_SECRET
  docker secret inspect "$url" >/dev/null 2>&1 || printf "%s" "${u%%\?*}" | docker secret create "$url" - >/dev/null ||
    ende "Secret $url nicht angelegt" ;;
esac
printf "WERT DB_HOST %s\nWERT DB_PORT %s\nWERT DB_NAME %s\nWERT DB_USER %s\nWERT DATABASE_URL_SECRET %s\nFERTIG\n" \
  "$host" "$port" "$name" "$nutzer" "$url"
'

db_umstellen() {
  [[ -z "${DB_HOST:-}" ]] || return 0
  local alt="${STACK}_database_url" job="${STACK}_db_umstellung" zustand="" log="" k v knoten
  docker secret inspect "$alt" >/dev/null 2>&1 ||
    { [[ $DRY == 1 ]] && return 0; fail "DB_HOST fehlt in $ENV_FILE: deploy/swarm/settings.sh (Gruppe Datenbank)"; }
  step "Datenbank-Angaben umstellen: aus dem Secret $alt nach $ENV_FILE, das Passwort in das Secret $DB_PASSWORD_SECRET"
  if [[ $DRY == 1 ]]; then
    trocken "Einmal-Dienst $job liest $alt (ohne Ausgabe des Passworts)"
    export DB_HOST="<aus $alt>"
    return 0
  fi
  knoten="$(docker info --format '{{.Swarm.NodeID}}')"
  docker service rm "$job" >/dev/null 2>&1 || true
  docker service create --detach --quiet --name "$job" --restart-condition none --constraint "node.id==$knoten" \
    --mount type=bind,source=/var/run/docker.sock,target=/var/run/docker.sock --secret "source=$alt,target=url" \
    --env "PW_SECRET=$DB_PASSWORD_SECRET" --env "ALT_SECRET=$alt" --env "NEU_SECRET=${alt}_ohne_tls" \
    "${NEWSLETTER_HELFER_IMAGE:-docker:29-cli}" sh -c "$UMSTELLEN_SKRIPT" >/dev/null ||
    fail "Umstellung nicht gestartet; an den Diensten ist nichts geändert"
  for _ in $(seq 1 90); do
    zustand="$(docker service ps --format '{{.CurrentState}}' "$job" 2>/dev/null | sed -n 1p)"
    case "$zustand" in Complete*|Failed*|Rejected*) break ;; esac
    sleep 2
  done
  for _ in $(seq 1 15); do
    log="$(docker service logs --raw "$job" 2>/dev/null || true)"
    grep -q '^FERTIG\|^FEHLER' <<<"$log" && break
    sleep 1
  done
  docker service rm "$job" >/dev/null 2>&1 || true
  grep -q '^FERTIG' <<<"$log" || fail "Umstellung abgebrochen ($(grep '^FEHLER' <<<"$log" || echo "${zustand:-keine Antwort}")); \
an den Diensten ist nichts geändert, erneut ausführen"
  # DB_HOST zuletzt: erst damit gilt die Umstellung als fertig.
  for k in DATABASE_URL_SECRET DB_PORT DB_NAME DB_USER DB_HOST; do
    v="$(sed -n "s/^WERT $k //p" <<<"$log")"
    set_env "$k" "$v"
    export "$k=$v"
  done
  set_env DB_PASSWORD_SECRET "$DB_PASSWORD_SECRET"
  echo "    umgestellt: $DB_USER@$DB_HOST:$DB_PORT/$DB_NAME (Passwort im Secret $DB_PASSWORD_SECRET)"
}

# Verbindung des Migrationsjobs wie in .env (der Job behält sonst die des letzten Ausrollens).
verbindung_args() {
  VERBINDUNG=(--env-add "DB_HOST=$DB_HOST" --env-add "DB_PORT=${DB_PORT:-3306}" --env-add "DB_NAME=${DB_NAME:-newsletter}"
    --env-add "DB_USER=${DB_USER:-newsletter}" --env-add DB_PASSWORD_FILE=/run/secrets/db_password)
  local name ziel
  while read -r name ziel; do
    case "$ziel" in db_password|database_url) VERBINDUNG+=(--secret-rm "$name") ;; esac
  done < <(docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{.SecretName}} {{.File.Name}}{{println}}{{end}}' "${STACK}_migrate")
  VERBINDUNG+=(--secret-add "source=$DB_PASSWORD_SECRET,target=db_password")
  if [[ -n "${DATABASE_URL_SECRET:-}" ]]; then
    VERBINDUNG+=(--secret-add "source=$DATABASE_URL_SECRET,target=database_url"
      --env-add DATABASE_URL_FILE=/run/secrets/database_url)
  else VERBINDUNG+=(--env-rm DATABASE_URL_FILE); fi
}

verbindung_geaendert() { # weicht die Datenbank der laufenden App von .env ab?
  local ist soll
  ist="$(docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{println .SecretName}}{{end}}' \
    "${STACK}_app")"
  for soll in "DB_HOST=$DB_HOST" "DB_PORT=${DB_PORT:-3306}" "DB_NAME=${DB_NAME:-newsletter}" \
    "DB_USER=${DB_USER:-newsletter}" "$DB_PASSWORD_SECRET"; do
    grep -qxF -- "$soll" <<<"$ist" || return 0
  done
  return 1
}

deploy_stack() {
  wiederholt docker stack deploy --detach=true --with-registry-auth ${PRUNE:+"$PRUNE"} "${STACK_DATEIEN[@]}" "$STACK" || ausrollen_fehlt
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
  bevorzugt_abbauen
  proxy_hinweis
}

migrieren() { # TAG [bericht]: Einmal-Job; mit „bericht“ steht die Ausgabe dieses Laufs in BERICHT, auch wenn er scheitert
  step "Migrationsjob ${STACK}_migrate mit $1 (DB-Sperre)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] ${STACK}_migrate einmal laufen lassen und auf Abschluss warten"; return; fi
  wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || fail "Migrationsjob ${STACK}_migrate nicht angehalten, nichts migriert: erneut ausführen"
  local s="" task="" vorher VERBINDUNG
  vorher="$(docker service ps -q "${STACK}_migrate")"
  verbindung_args
  [[ -z "${2:-}" ]] || VERBINDUNG+=(--env-add RUST_LOG=info)
  wiederholt docker service update --detach --force --image "$IMAGE:$1" --replicas 1 "${VERBINDUNG[@]}" "${STACK}_migrate" >/dev/null ||
    fail "Migrationsjob ${STACK}_migrate nicht gestartet (Meldung von Docker oben), nichts migriert: erneut ausführen"
  for _ in $(seq 1 120); do
    # nur Tasks dieses Laufs: ein altes „Complete“ darf eine neue Verbindung nicht bestätigen
    s="$(docker service ps --format '{{.ID}} {{.CurrentState}}' "${STACK}_migrate" |
      while read -r id rest; do grep -qx "$id" <<<"$vorher" || echo "$id $rest"; done | sed -n 1p)" # kein head: SIGPIPE
    task="${s%% *}" s="${s#* }"
    case "$s" in
      Complete*) break ;;
      Failed*|Rejected*) [[ -z "${2:-}" ]] || break; docker service logs --tail 30 "${STACK}_migrate" >&2 || true; fail "Migration fehlgeschlagen ($s)" ;;
    esac
    sleep 5
  done
  if [[ -n "${2:-}" ]]; then
    BERICHT=""
    for _ in $(seq 1 15); do # das Protokoll kommt mit etwas Verzug an
      BERICHT="$(docker service logs --raw "$task" 2>&1 || true)"
      [[ -z "$task" || "$BERICHT" == *"Vor der Migration"* ]] && break
      sleep 1
    done
    wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || warn "${STACK}_migrate nicht auf 0 gesetzt"
    return 0
  fi
  [[ "$s" == Complete* ]] || fail "Migration nicht abgeschlossen ($s): docker service logs ${STACK}_migrate"
  wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || warn "${STACK}_migrate nicht auf 0 gesetzt (der Job ist fertig)"
  echo "    Migration abgeschlossen"
}

if [[ $REDEPLOY == 1 ]]; then
  # Nach einer Änderung an .env (settings.sh): gleiches Abbild, neue Werte. Ohne Migration und Backup, denn das Schema
  # bleibt gleich; Swarm ersetzt die Replikas rollierend (start-first) und rollt bei Fehlern zurück.
  [[ $ROLLBACK == 0 && -z "$TAG" ]] || fail "--redeploy nimmt weder --tag noch --rollback (Update: update.sh --tag)"
  CUR="${NEWSLETTER_IMAGE_TAG:-}"
  fest "$CUR" || fail "kein fester NEWSLETTER_IMAGE_TAG in $ENV_FILE: erst installieren (setup.sh bzw. update.sh --tag)"
  step "Neu ausrollen: $IMAGE:$CUR mit den Werten aus $ENV_FILE"
  confirm "Stack $STACK mit den aktuellen Werten neu ausrollen?"
  db_umstellen
  stack_dateien
  schluessel_sicherstellen
  if [[ $DRY == 1 ]]; then deploy_stack; step "fertig (Trockenlauf)"; exit 0; fi
  dienst_da "${STACK}_app" || fail "${STACK}_app läuft nicht: erst installieren (setup.sh bzw. update.sh --tag)"
  # Neue Datenbank-Angaben zuerst am Migrationsjob prüfen: scheitert die Verbindung, bleibt die App unberührt.
  if verbindung_geaendert; then migrieren "$CUR"; fi
  # Dienste, deren Vorlage (Container, Grenzen, Netze, Platz) sich ändert, bekommen neue Instanzen; darauf wird gewartet.
  vorlage='{{json .Spec.TaskTemplate.ContainerSpec}} {{json .Spec.TaskTemplate.Resources}} {{json .Spec.TaskTemplate.Networks}} {{json .Spec.TaskTemplate.Placement}}'
  # Der Platz allein ersetzt keine Instanz, solange sie auf ihrem Node weiter erlaubt ist (Swarm lässt sie dann laufen):
  # nur wenn sich Container, Grenzen oder Netze ändern, ist auf neue Instanzen zu warten.
  vorlage_c='{{json .Spec.TaskTemplate.ContainerSpec}} {{json .Spec.TaskTemplate.Resources}} {{json .Spec.TaskTemplate.Networks}}'
  alt_vorlage=() alt_container=() alt_tasks=()  # nach der Stelle in DIENSTE; leer = Dienst gab es noch nicht
  for i in "${!DIENSTE[@]}"; do
    alt_vorlage[i]="" alt_container[i]="" alt_tasks[i]=""
    dienst_da "${STACK}_${DIENSTE[i]}" || continue
    alt_vorlage[i]="$(docker service inspect --format "$vorlage" "${STACK}_${DIENSTE[i]}")"
    alt_container[i]="$(docker service inspect --format "$vorlage_c" "${STACK}_${DIENSTE[i]}")"
    alt_tasks[i]="$(docker service ps --filter desired-state=running -q "${STACK}_${DIENSTE[i]}" | sort)"
  done
  wiederholt docker stack deploy --detach=true --with-registry-auth ${PRUNE:+"$PRUNE"} "${STACK_DATEIEN[@]}" "$STACK" || ausrollen_fehlt
  geaendert=0
  for i in "${!DIENSTE[@]}"; do
    [[ -z "${alt_vorlage[i]}" || "$(docker service inspect --format "$vorlage" "${STACK}_${DIENSTE[i]}")" == "${alt_vorlage[i]}" ]] || geaendert=1
  done
  if [[ $geaendert == 1 ]]; then
    step "Warten, bis alle Replikas mit den neuen Werten laufen"
    for i in "${!DIENSTE[@]}"; do
      d="${STACK}_${DIENSTE[i]}"
      [[ -n "${alt_vorlage[i]}" && "$(docker service inspect --format "$vorlage" "$d")" != "${alt_vorlage[i]}" ]] || continue
      if [[ "$(docker service inspect --format "$vorlage_c" "$d")" != "${alt_container[i]}" ]]; then
        for _ in $(seq 1 120); do
          state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$d" 2>/dev/null || true)"
          case "$state" in rollback_*|paused) fail "$d: Update $state (Swarm hat zurückgerollt oder angehalten)" ;; esac
          laufend="$(docker service ps --filter desired-state=running -q "$d" | sort)"
          [[ -n "$laufend" && -z "$(comm -12 <(echo "${alt_tasks[i]}") <(echo "$laufend"))" ]] && break
          sleep 5
        done
        [[ -z "$(comm -12 <(echo "${alt_tasks[i]}") <(docker service ps --filter desired-state=running -q "$d" | sort))" ]] ||
          fail "$d: nach 10 Minuten laufen noch Replikas mit den alten Werten (docker service ps $d)"
      fi
      # Auch bei neuem Platz: erst weiter, wenn Swarm das Update (samt Umzug nicht mehr erlaubter Instanzen) abgeschlossen hat.
      for _ in $(seq 1 120); do
        state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$d" 2>/dev/null || true)"
        case "$state" in rollback_*|paused) fail "$d: Update $state (Swarm hat zurückgerollt oder angehalten)" ;; esac
        [[ "$state" == updating ]] || break
        sleep 5
      done
      [[ "$state" != updating ]] || fail "$d: Update nach 10 Minuten nicht abgeschlossen (docker service ps $d)"
    done
  else
    echo "    keine neuen Instanzen nötig"
  fi
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
  bevorzugt_abbauen
  proxy_hinweis
  step "fertig: $CUR mit den Werten aus $ENV_FILE"
  exit 0
fi

if [[ $ROLLBACK == 1 ]]; then
  PREV="${TAG:-${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}}"
  [[ -n "$PREV" ]] || fail "kein NEWSLETTER_IMAGE_TAG_PREVIOUS in $ENV_FILE (noch kein Update mit festem Tag): Rückweg nur mit --rollback --tag sha-<alter SHA>"
  fest "$PREV" || fail "Rücksprungziel $PREV wandert (latest/edge/1.2): Rückweg nur mit --rollback --tag sha-<alter SHA> oder 1.2.3"
  step "Rollback: $IMAGE:${NEWSLETTER_IMAGE_TAG:-?} -> $IMAGE:$PREV (ohne Migration; expand/contract hält das Schema passend)"
  confirm "Zurück auf $PREV?"
  db_umstellen
  stack_dateien
  if [[ $DRY == 1 ]]; then trocken "prüfen: trennt $PREV die Kunden? Sonst nur bei genau einem Kunden"
  elif trennung_entfaellt "$IMAGE:$PREV" "$IMAGE:${NEWSLETTER_IMAGE_TAG:-}"; then
    migrieren "$NEWSLETTER_IMAGE_TAG" bericht
    kunden_sperre "$(kunden_aus_bericht <<<"$BERICHT")" "$PREV"
  fi
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "${NEWSLETTER_IMAGE_TAG:-}"
  set_env NEWSLETTER_IMAGE_TAG "$PREV"
  export NEWSLETTER_IMAGE_TAG="$PREV"
  deploy_stack
  step "fertig (rollback)"
  exit 0
fi

if [[ -z "$TAG" ]]; then
  step "Tag bestimmen: sha-<kurzer Commit-SHA> hinter $IMAGE:latest (Label org.opencontainers.image.revision)"
  if [[ $DRY == 1 ]]; then
    trocken "docker pull $IMAGE:latest und Label revision lesen"
    TAG="sha-<kurzer SHA hinter latest>"
  else
    TAG="$(neuester_tag "$IMAGE")"
  fi
fi
tag_schema "$TAG"
CUR="${NEWSLETTER_IMAGE_TAG:-}"
[[ $DRY == 1 && "$TAG" == "sha-<kurzer SHA hinter latest>" ]] || fest "$TAG" \
  || fail "Update braucht einen festen Tag (sha-<kurzer SHA> oder Release 1.2.3), nicht ${TAG:-leer}"
[[ "$TAG" == "$CUR" ]] && { echo "läuft bereits auf $TAG, nichts zu tun"; exit 0; }
if [[ -z "$CUR" ]]; then
  step "Installation: $IMAGE:$TAG"
  FRAGE="$IMAGE:$TAG installieren und starten?"
else
  step "Update $IMAGE:$CUR -> $IMAGE:$TAG"
  was_ist_neu "$IMAGE" "$TAG" "$CUR"
  FRAGE="Update $IMAGE:$CUR -> $TAG ausführen?"
fi

# Eine Bestätigung für das ganze Update; sie sagt, wie gesichert wird.
if [[ $SKIP_BACKUP == 1 && -z "$CUR" ]]; then SICHERUNG=""  # Erstinstallation: nichts zu sichern
elif [[ $SKIP_BACKUP == 1 ]]; then SICHERUNG="Sicherung: übersprungen (--skip-backup)."
elif [[ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]]; then SICHERUNG="Sicherung vorher: NEWSLETTER_BACKUP_COMMAND."
elif [[ -z "$CUR" ]]; then SICHERUNG="Erstinstallation: Liegen in der Datenbank schon Daten, vorher sichern."
else SICHERUNG="Kein NEWSLETTER_BACKUP_COMMAND eingetragen: die Datenbank muss von Hand gesichert vorliegen."
fi
[[ -z "$SICHERUNG" ]] || step "$SICHERUNG"
confirm "$FRAGE $SICHERUNG"
if [[ $SKIP_BACKUP == 0 && -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]]; then
  step "Backup der Datenbank vor dem Update"
  run bash -c "$NEWSLETTER_BACKUP_COMMAND"
fi
# Vor jeder Änderung an den Diensten: scheitert hier etwas, läuft alles wie zuvor.
db_umstellen
stack_dateien
schluessel_sicherstellen
ALT_PREVIOUS="${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}"
if fest "$CUR"; then set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$CUR"; RUECKWEG="Rückweg auf $CUR: $0 --rollback"
else
  [[ -z "$CUR" ]] || echo "    kein fester Vorgänger (bisher $CUR): Rückweg ist erst nach dem nächsten Update möglich"
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS ""
  if [[ -z "$CUR" ]]; then RUECKWEG="Installation"; else RUECKWEG="Rückweg erst nach dem nächsten Update, bisher $CUR"; fi
fi
set_env NEWSLETTER_IMAGE_TAG "$TAG"
export NEWSLETTER_IMAGE_TAG="$TAG"

if [[ $DRY == 0 ]] && ! dienst_da "${STACK}_migrate"; then
  # Erstinstallation: Dienste und Netz anlegen; die App meldet bis zur Migration nicht bereit.
  step "Erstinstallation: Stack $STACK anlegen"
  wiederholt docker stack deploy --detach=true --with-registry-auth "${STACK_DATEIEN[@]}" "$STACK" ||
    fail "Stack nicht angelegt (Meldung von Docker oben): beheben, dann erneut ausführen"
fi
# Scheitert die Migration, zeigt .env wieder den laufenden Stand: der nächste Lauf wiederholt das Update.
if ! (migrieren "$TAG"); then
  set_env NEWSLETTER_IMAGE_TAG "$CUR"
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$ALT_PREVIOUS"
  fail "Update abgebrochen, die App ist unverändert. Datenbank-Angaben ändern: deploy/swarm/settings.sh, dann erneut"
fi

step "Stack rollierend aktualisieren (start-first, Swarm rollt bei Fehler zurück)"
deploy_stack
step "fertig: $TAG ($RUECKWEG)"
