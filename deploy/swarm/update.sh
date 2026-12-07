#!/usr/bin/env bash
# Update des Newsletter-Stacks auf ein neues Abbild (Regelwerk für Server-Projekte, Vorlage server-projekt).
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
#   --redeploy        gleichen Stand mit den aktuellen Werten aus .env neu ausrollen (nach settings.sh; ohne Migration)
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
    -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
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
IMAGE="${NEWSLETTER_IMAGE:?NEWSLETTER_IMAGE fehlt in $ENV_FILE}"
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

wait_ready() { # bis alle Repliken mit dem Ziel-Abbild laufen und gesund sind (Healthcheck prüft /ready)
  [[ $DRY == 1 ]] && { trocken "warten, bis ${STACK}_app alle Repliken mit dem neuen Abbild bereit meldet"; return; }
  local soll state tasks n bereit
  for _ in $(seq 1 120); do
    state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "${STACK}_app" 2>/dev/null || true)"
    case "$state" in
      rollback_*|paused) fail "${STACK}_app: Update $state (Swarm hat zurückgerollt oder angehalten)" ;;
    esac
    soll="$(docker service inspect --format '{{.Spec.Mode.Replicated.Replicas}}' "${STACK}_app")"
    # Ein Task gilt in Swarm erst als Running, wenn sein Healthcheck gesund meldet.
    tasks="$(docker service ps --filter desired-state=running --format '{{.Image}}|{{.CurrentState}}' "${STACK}_app")"
    n="$(grep -c . <<<"$tasks" || true)"
    bereit="$(grep -c "^$IMAGE:$NEWSLETTER_IMAGE_TAG\(@[^|]*\)\{0,1\}|Running" <<<"$tasks" || true)"
    if [[ "$state" != updating && $soll -gt 0 && $n == "$soll" && $bereit == "$soll" ]]; then
      echo "    bereit: $bereit/$soll Repliken auf $NEWSLETTER_IMAGE_TAG"
      return 0
    fi
    sleep 5
  done
  fail "${STACK}_app: nach 10 Minuten nicht bereit (docker service ps ${STACK}_app)"
}

# Schlüssel der Mailserver-Passwörter: fehlt beim Update vom Stand ohne Mailserver-Verwaltung; einmal erzeugen.
# Nie ersetzen: ein neuer Schlüssel macht die gespeicherten Passwörter unlesbar.
schluessel_sicherstellen() {
  local s="${STACK}_encryption_key"
  docker secret inspect "$s" >/dev/null 2>&1 && return 0
  step "Secret $s fehlt (Update vom alten Stand): wird einmal neu erzeugt (openssl rand -base64 32)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] docker secret create $s - (Wert über stdin)"; return; fi
  command -v openssl >/dev/null || fail "openssl fehlt (für das Secret $s)"
  openssl rand -base64 32 | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
}

# Compose-Dateien des Stacks. Solange das alte Secret <STACK>_smtp_pass existiert, wird es mit eingebunden: für die
# einmalige Übernahme des Postausgangs samt Passwort und für den Rückweg auf das Abbild davor.
stack_dateien() {
  STACK_DATEIEN=(-c "$SCRIPT_DIR/stack.yaml")
  if docker secret inspect "${STACK}_smtp_pass" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.smtp-pass.yaml")
  fi
  # Website-Schlüssel aus einer früheren Einrichtung: weiter einbinden (einmalige Übernahme und Rückweg).
  if docker secret inspect "${STACK}_website_key" >/dev/null 2>&1 && docker secret inspect "${STACK}_turnstile_secret" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.website.yaml")
  fi
  # Schlüsselwechsel: solange der alte Schlüssel als Secret daliegt, bekommt ihn das Programm mit.
  if docker secret inspect "${STACK}_encryption_key_old" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SCRIPT_DIR/stack.schluessel-alt.yaml")
  fi
}
stack_dateien

deploy_stack() {
  run docker stack deploy --detach=true --with-registry-auth --prune "${STACK_DATEIEN[@]}" "$STACK"
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
}

migrieren() { # Einmal-Job mit dem Abbild aus NEWSLETTER_IMAGE_TAG
  step "Migrationsjob ${STACK}_migrate mit $1 (DB-Sperre)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] ${STACK}_migrate einmal laufen lassen und auf Abschluss warten"; return; fi
  docker service scale --detach "${STACK}_migrate=0" >/dev/null
  docker service update --detach --force --image "$IMAGE:$1" --replicas 1 "${STACK}_migrate" >/dev/null
  local s=""
  for _ in $(seq 1 120); do
    s="$(docker service ps --filter desired-state=running --format '{{.CurrentState}}' "${STACK}_migrate" | head -1)"
    [[ -z "$s" ]] && s="$(docker service ps --format '{{.CurrentState}}' "${STACK}_migrate" | head -1)"
    case "$s" in
      Complete*) break ;;
      Failed*|Rejected*) docker service logs --tail 30 "${STACK}_migrate" >&2 || true; fail "Migration fehlgeschlagen ($s)" ;;
    esac
    sleep 5
  done
  [[ "$s" == Complete* ]] || fail "Migration nicht abgeschlossen ($s): docker service logs ${STACK}_migrate"
  docker service scale --detach "${STACK}_migrate=0" >/dev/null
  echo "    Migration abgeschlossen"
}

if [[ $REDEPLOY == 1 ]]; then
  # Nach einer Änderung an .env (settings.sh): gleiches Abbild, neue Werte. Ohne Migration und Backup, denn das Schema
  # bleibt gleich; Swarm ersetzt die Repliken rollierend (start-first) und rollt bei Fehlern zurück.
  [[ $ROLLBACK == 0 && -z "$TAG" ]] || fail "--redeploy nimmt weder --tag noch --rollback (Update: update.sh --tag)"
  CUR="${NEWSLETTER_IMAGE_TAG:-}"
  fest "$CUR" || fail "kein fester NEWSLETTER_IMAGE_TAG in $ENV_FILE: erst installieren (setup.sh bzw. update.sh --tag)"
  step "Neu ausrollen: $IMAGE:$CUR mit den Werten aus $ENV_FILE (ohne Migration)"
  confirm "Stack $STACK mit den aktuellen Werten neu ausrollen?"
  schluessel_sicherstellen
  if [[ $DRY == 1 ]]; then deploy_stack; step "fertig (Trockenlauf)"; exit 0; fi
  dienst_da "${STACK}_app" || fail "${STACK}_app läuft nicht: erst installieren (setup.sh bzw. update.sh --tag)"
  alt_vorlage="$(docker service inspect --format '{{json .Spec.TaskTemplate}}' "${STACK}_app")"
  alt_tasks="$(docker service ps --filter desired-state=running -q "${STACK}_app" | sort)"
  run docker stack deploy --detach=true --with-registry-auth --prune "${STACK_DATEIEN[@]}" "$STACK"
  if [[ "$(docker service inspect --format '{{json .Spec.TaskTemplate}}' "${STACK}_app")" != "$alt_vorlage" ]]; then
    step "Warten, bis alle Repliken mit den neuen Werten laufen"
    for _ in $(seq 1 120); do
      state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "${STACK}_app" 2>/dev/null || true)"
      case "$state" in rollback_*|paused) fail "${STACK}_app: Update $state (Swarm hat zurückgerollt oder angehalten)" ;; esac
      laufend="$(docker service ps --filter desired-state=running -q "${STACK}_app" | sort)"
      [[ -n "$laufend" && -z "$(comm -12 <(echo "$alt_tasks") <(echo "$laufend"))" ]] && break
      sleep 5
    done
    [[ -z "$(comm -12 <(echo "$alt_tasks") <(docker service ps --filter desired-state=running -q "${STACK}_app" | sort))" ]] ||
      fail "${STACK}_app: nach 10 Minuten laufen noch Repliken mit den alten Werten (docker service ps ${STACK}_app)"
  else
    echo "    keine Änderung an den Diensten"
  fi
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
  step "fertig: $CUR mit den Werten aus $ENV_FILE"
  exit 0
fi

if [[ $ROLLBACK == 1 ]]; then
  PREV="${TAG:-${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}}"
  [[ -n "$PREV" ]] || fail "kein NEWSLETTER_IMAGE_TAG_PREVIOUS in $ENV_FILE (noch kein Update mit festem Tag): Rückweg nur mit --rollback --tag sha-<alter SHA>"
  fest "$PREV" || fail "Rücksprungziel $PREV wandert (latest/edge/1.2): Rückweg nur mit --rollback --tag sha-<alter SHA> oder 1.2.3"
  step "Rollback: $IMAGE:${NEWSLETTER_IMAGE_TAG:-?} -> $IMAGE:$PREV (ohne Migration; expand/contract hält das Schema passend)"
  confirm "Zurück auf $PREV?"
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
# Vor jeder Änderung an .env und Stack: scheitert das Anlegen, bleibt alles wie es war.
schluessel_sicherstellen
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
  docker stack deploy --detach=true --with-registry-auth "${STACK_DATEIEN[@]}" "$STACK"
fi
migrieren "$TAG"

step "Stack rollierend aktualisieren (start-first, Swarm rollt bei Fehler zurück)"
deploy_stack
step "fertig: $TAG ($RUECKWEG)"
