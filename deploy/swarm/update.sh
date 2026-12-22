#!/usr/bin/env bash
# Update des Newsletter-Stacks auf ein neues Abbild (Regelwerk für Server-Projekte, Vorlage server-projekt).
#
# Vor jedem Update sichert scripts/backup-db.sh die Datenbank nach backups/; NEWSLETTER_BACKUP_COMMAND ersetzt das.
#
# Ablauf: .env laden -> Tag bestimmen -> Änderungsliste zeigen -> Vorabprüfung mit dem neuen Abbild (auch im
# Trockenlauf; schlägt sie fehl, ändert sich nichts) -> Sicherung -> Migrationsjob mit neuem Abbild (hält die
# DB-Sperre) -> Stack rollierend -> /ready -> Tag in .env schreiben (alter Tag bleibt als NEWSLETTER_IMAGE_TAG_PREVIOUS).
# Bricht etwas davor ab, bleibt .env beim bisherigen Stand.
#
# Aufruf: deploy/swarm/update.sh [Optionen]
#   --tag TAG         sha-<kurzer Commit-SHA> oder Release 1.2.3 (Standard: der Build hinter latest)
#   --env-file DATEI  Stack-Variablen (Standard: .env im Projektordner, zwei Ebenen über diesem Skript)
#   --stack NAME      Stackname (Standard: STACK aus .env, sonst newsletter)
#   --dry-run         nur zeigen, was passieren würde: keine Änderung an Docker, keine Dateiänderung
#   --rollback        Rückweg: App auf NEWSLETTER_IMAGE_TAG_PREVIOUS zurück (ohne Migration, expand/contract)
#   --redeploy        gleichen Stand mit den Werten aus .env neu ausrollen (nach settings.sh; Migration nur bei neuer DB)
#   --force           auch ausrollen, wenn der Stand schon läuft (Sicherung, Migration, Stack)
#   --skip-backup     ohne Backup (nur wenn gerade gesichert; wird in der Ausgabe genannt)
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfragen als Zeile statt als Dialog
#   --no-color        ohne Farben (auch NO_COLOR=1)
#   --no-fetch        Betriebsdateien nicht holen, mit den vorhandenen arbeiten (GitHub nicht erreichbar)
# Ohne --rollback und --redeploy holt update.sh zuerst selbst die neuen Betriebsdateien (scripts/pull-deploy.sh).
# Genau eine Bestätigung vor dem Update; sie nennt auch, wie gesichert wird.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
ENV_FILE="$ROOT/.env"
TAG="" STACK_ARG="" DRY=0 ROLLBACK=0 REDEPLOY=0 SKIP_BACKUP=0 YES=0 FORCE=0 NO_FETCH=0
CHANGELOG_PFAD=/usr/share/newsletter/CHANGELOG.md
# shellcheck source=deploy/swarm/lib.sh
source "$SCRIPT_DIR/lib.sh"
# shellcheck source=deploy/swarm/lock.sh
source "$SCRIPT_DIR/lock.sh"
# shellcheck source=deploy/swarm/secrets.sh
source "$SCRIPT_DIR/secrets.sh"
# shellcheck source=scripts/swarm-deploy.sh
source "$ROOT/scripts/swarm-deploy.sh"

AUFRUF=("$@")
while [[ $# -gt 0 ]]; do
  case "$1" in
    --tag) TAG="${2:?Wert fehlt für --tag}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --stack) STACK_ARG="${2:?Wert fehlt für --stack}"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --rollback) ROLLBACK=1; shift ;;
    --redeploy) REDEPLOY=1; shift ;;
    --skip-backup) SKIP_BACKUP=1; shift ;;
    --force) FORCE=1; shift ;;
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-fetch) NO_FETCH=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,25p' "$0"; exit 0 ;;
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
echo "Projektordner: $ROOT"
echo "Env-Datei:     $ENV_FILE"
echo "Stack:         $STACK"

# Zuerst die neuen Betriebsdateien holen (einmal je Aufruf); geändert = mit dem neuen Skript neu starten.
AUS_KANAL="${TAG:-kanal}"
if [[ $ROLLBACK == 0 && $REDEPLOY == 0 && $NO_FETCH == 0 && -z "${NEWSLETTER_SKRIPTE_GEWECHSELT:-}" ]]; then
  CUR="${NEWSLETTER_IMAGE_TAG:-}"
  rc=0
  hinweis "git pull ist nicht nötig, update.sh holt alles selbst."
  if [[ "$(kanal)" != stable ]]; then
    step "Betriebsdateien holen"
    sync_operating_files "" || rc=$?
  else
    ref=""
    if [[ $AUS_KANAL == kanal ]]; then ziel_tag; [[ "$TAG" == "$CUR" ]] || ref="$TAG"; fi
    step "Betriebsdateien holen"
    if [[ $ref == "<"* ]]; then trocken "Betriebsdateien des neuesten Release holen"; TAG="" # release unknown (dry run)
    else sync_operating_files "$ref" || rc=$?; fi
  fi
  if [[ $rc == 10 ]]; then
    sperre_geben
    NEWSLETTER_SKRIPTE_GEWECHSELT=1 exec "$BASH" "$0" ${AUFRUF[@]+"${AUFRUF[@]}"}
  fi
  [[ $rc == 0 ]] || exit "$rc"
fi
# The script of the previous release made the switch: let the new one finish it (no second fetch).
if [[ -n "${NEWSLETTER_SKRIPTE_GEWECHSELT:-}" && "$(kanal)" == stable ]]; then
  sync_operating_files "" >/dev/null 2>&1 || true
fi

# Schlüsselwechsel abgeschlossen: die App ist bereit, also hat sie beim Start alles neu verschlüsselt.
wechsel_fertig() {
  [[ $DRY == 0 && -n "$(env_wert ENCRYPTION_KEY_OLD_SECRET "$ENV_FILE")" ]] || return 0
  set_env ENCRYPTION_KEY_OLD_SECRET ""
  echo "    Schlüsselwechsel fertig; das alte Secret $ENCRYPTION_KEY_OLD_SECRET bleibt liegen (docker secret rm, wenn kein Rückweg mehr nötig ist)."
}

confirm() { # eine Frage; mit --yes und im Trockenlauf ohne Rückfrage
  [[ $DRY == 1 ]] && return 0
  ui_yesno Bestätigen "$1" || fail "abgebrochen"
}

# Ohne DB_HOST gibt es nichts auszurollen; im Trockenlauf reicht der Hinweis später.
db_pruefen() {
  [[ -n "${DB_HOST:-}" ]] || [[ $DRY == 1 ]] || fail "DB_HOST fehlt in $ENV_FILE: deploy/swarm/settings.sh (Gruppe Datenbank)"
}

# Runner for preflight (lib.sh): a one-off service on this node, with the database password of the stack.
swarm_preflight() { # pull|run
  if [[ $1 == pull ]]; then # a fixed tag never moves; latest does
    [[ "$PREFLIGHT_REF" != *:latest ]] && docker image inspect "$PREFLIGHT_REF" >/dev/null 2>&1 && return 0
    docker pull -q "$PREFLIGHT_REF" >/dev/null
    return
  fi
  [[ -n "${DB_HOST:-}" ]] || { PREFLIGHT_LOG="DB_HOST fehlt in $ENV_FILE (deploy/swarm/settings.sh)"; return 1; }
  EINMAL_LOG_PATTERN='kann laufen|nichts zu klären|nicht bestanden|^Error' einmal_dienst "${STACK}_preflight" \
    --with-registry-auth --network "${STACK}_intern" --secret "source=$DB_PASSWORD_SECRET,target=db_password" \
    --env "DB_HOST=$DB_HOST" --env "DB_PORT=${DB_PORT:-3306}" --env "DB_NAME=${DB_NAME:-newsletter}" \
    --env "DB_USER=${DB_USER:-newsletter}" --env DB_PASSWORD_FILE=/run/secrets/db_password \
    "$PREFLIGHT_REF" access preflight ||
    { PREFLIGHT_LOG="Der Prüfdienst ${STACK}_preflight ließ sich nicht starten."; return 1; }
  PREFLIGHT_LOG="$DIENST_LOG"
  [[ "$DIENST_STAND" == Complete* ]] || { PREFLIGHT_LOG+="${PREFLIGHT_LOG:+$'\n'}$DIENST_STAND"; return 1; }
}

if [[ $REDEPLOY == 1 ]]; then
  # Nach einer Änderung an .env (settings.sh): gleiches Abbild, neue Werte. Ohne Migration und Backup, denn das Schema
  # bleibt gleich; Swarm ersetzt die Replikas rollierend (start-first) und rollt bei Fehlern zurück.
  [[ $ROLLBACK == 0 && -z "$TAG" ]] || fail "--redeploy nimmt weder --tag noch --rollback (Update: update.sh --tag)"
  CUR="${NEWSLETTER_IMAGE_TAG:-}"
  fest "$CUR" || fail "kein fester NEWSLETTER_IMAGE_TAG in $ENV_FILE: erst installieren (setup.sh bzw. update.sh --tag)"
  step "Neu ausrollen: $IMAGE:$CUR mit den Werten aus $ENV_FILE"
  confirm "Stack $STACK mit den aktuellen Werten neu ausrollen?"
  db_pruefen
  stack_dateien
  schluessel_sicherstellen
  if [[ $DRY == 1 ]]; then deploy_stack; step "fertig (Trockenlauf)"; exit 0; fi
  neu_ausrollen "$CUR"
  wechsel_fertig
  step "fertig: $CUR mit den Werten aus $ENV_FILE"
  exit 0
fi

if [[ $ROLLBACK == 1 ]]; then
  rueckweg_ziel
  step "Rollback: $IMAGE:${NEWSLETTER_IMAGE_TAG:-?} -> $IMAGE:$PREV (ohne Migration; expand/contract hält das Schema passend)"
  confirm "Zurück auf $PREV?"
  db_pruefen
  stack_dateien
  if [[ $DRY == 1 ]]; then trocken "prüfen: trennt $PREV die Kunden? Sonst nur bei genau einem Kunden"
  elif trennung_entfaellt "$IMAGE:$PREV" "$IMAGE:${NEWSLETTER_IMAGE_TAG:-}"; then
    migrieren "$NEWSLETTER_IMAGE_TAG" bericht
    kunden_sperre "$(kunden_aus_bericht <<<"$BERICHT")" "$PREV"
  fi
  CUR="${NEWSLETTER_IMAGE_TAG:-}"
  export NEWSLETTER_IMAGE_TAG="$PREV"
  WIEDERHOLEN="$0 --rollback --tag $PREV"
  deploy_stack stand_merken "$PREV" "$CUR"
  step "fertig (rollback)"
  exit 0
fi

CUR="${NEWSLETTER_IMAGE_TAG:-}"
ziel_tag
if [[ "$TAG" == "$CUR" && $FORCE == 0 ]]; then
  echo "läuft bereits auf $TAG, nichts zu tun (--force rollt trotzdem aus)"
  offer_cleanup "$ENV_FILE" "$SCRIPT_DIR/settings.sh"
  exit 0
fi
if [[ -z "$CUR" ]]; then
  step "Installation: $IMAGE:$TAG"
  FRAGE="$IMAGE:$TAG installieren und starten?"
else
  step "Update $IMAGE:$CUR -> $IMAGE:$TAG"
  [[ "$TAG" == "$CUR" ]] || was_ist_neu "$IMAGE" "$TAG" "$CUR"
  FRAGE="Update $IMAGE:$CUR -> $TAG ausführen?"
fi
[[ -z "$CUR" ]] || db_pruefen
preflight swarm_preflight

# Eine Bestätigung für das ganze Update; sie sagt, wie gesichert wird.
if [[ $SKIP_BACKUP == 1 && -z "$CUR" ]]; then SICHERUNG=""  # Erstinstallation: nichts zu sichern
elif [[ $SKIP_BACKUP == 1 ]]; then SICHERUNG="Sicherung: übersprungen (--skip-backup)."
elif [[ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]]; then SICHERUNG="Sicherung vorher: NEWSLETTER_BACKUP_COMMAND."
elif [[ -z "$CUR" ]]; then SICHERUNG="Erstinstallation: Liegen in der Datenbank schon Daten, vorher sichern (scripts/backup-db.sh)."
else SICHERUNG="Sicherung vorher: scripts/backup-db.sh (nach backups/)."
fi
[[ -z "$SICHERUNG" ]] || step "$SICHERUNG"
confirm "$FRAGE $SICHERUNG"
# Vor jeder Änderung an den Diensten: scheitert hier etwas, läuft alles wie zuvor.
db_pruefen
if [[ $SKIP_BACKUP == 0 && ( -n "$CUR" || -n "${NEWSLETTER_BACKUP_COMMAND:-}" ) ]]; then
  step "Backup der Datenbank vor dem Update"
  if [[ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]]; then run bash -c "$NEWSLETTER_BACKUP_COMMAND"
  else run "$BASH" "$ROOT/scripts/backup-db.sh" --env-file "$ENV_FILE" --stack "$STACK"
  fi || fail "Sicherung fehlgeschlagen; an den Diensten ist nichts geändert (nur wenn gerade gesichert: --skip-backup)"
fi
stack_dateien
schluessel_sicherstellen
vorgaenger_bei_update "$TAG"
export NEWSLETTER_IMAGE_TAG="$TAG"
WIEDERHOLEN="$0 --tag $TAG"
[[ $FORCE == 0 ]] || WIEDERHOLEN+=" --force"

if [[ $DRY == 0 ]] && ! dienst_da "${STACK}_migrate"; then
  # Erstinstallation: Dienste und Netz anlegen; die App meldet bis zur Migration nicht bereit.
  step "Erstinstallation: Stack $STACK anlegen"
  wiederholt docker stack deploy --detach=true --with-registry-auth "${STACK_DATEIEN[@]}" "$STACK" ||
    fail "Stack nicht angelegt (Meldung von Docker oben): beheben, dann erneut ausführen"
fi
(migrieren "$TAG") ||
  fail "Update abgebrochen, die App ist unverändert. Datenbank-Angaben ändern: deploy/swarm/settings.sh, dann erneut"

step "Stack rollierend aktualisieren (start-first, Swarm rollt bei Fehler zurück)"
deploy_stack stand_merken "$TAG" "$VORGAENGER"
wechsel_fertig
step "fertig: $TAG ($RUECKWEG)"
offer_cleanup "$ENV_FILE" "$SCRIPT_DIR/settings.sh"
