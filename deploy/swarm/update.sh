#!/usr/bin/env bash
# Update des Newsletter-Stacks auf ein neues Abbild (Regelwerk für Server-Projekte, Vorlage server-projekt).
#
# Bestand mit dem alten Secret <STACK>_database_url (ganze Adresse) stellt jeder Lauf einmal selbst um: Host, Port,
# Name und Benutzer nach .env, das Passwort in das Secret <STACK>_db_password (nie angezeigt).
#
# Vor jedem Update sichert scripts/backup-db.sh die Datenbank nach backups/; NEWSLETTER_BACKUP_COMMAND ersetzt das.
#
# Ablauf: .env laden -> Tag bestimmen -> Änderungsliste zeigen -> Sicherung -> Tag in .env schreiben (alter Tag bleibt als
# NEWSLETTER_IMAGE_TAG_PREVIOUS) -> Migrationsjob mit neuem Abbild (hält die DB-Sperre) -> Stack rollierend -> /ready.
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
# Genau eine Bestätigung vor dem Update; sie nennt auch, wie gesichert wird.
set -euo pipefail

SCRIPT_DIR="$(cd "$(dirname "$0")" && pwd)"
ROOT="$(cd "$SCRIPT_DIR/../.." && pwd)"
ENV_FILE="$ROOT/.env"
TAG="" STACK_ARG="" DRY=0 ROLLBACK=0 REDEPLOY=0 SKIP_BACKUP=0 YES=0 FORCE=0
CHANGELOG_PFAD=/usr/share/newsletter/CHANGELOG.md
# shellcheck source=deploy/swarm/lib.sh
source "$SCRIPT_DIR/lib.sh"
# shellcheck source=deploy/swarm/lock.sh
source "$SCRIPT_DIR/lock.sh"
# shellcheck source=deploy/swarm/secrets.sh
source "$SCRIPT_DIR/secrets.sh"
# shellcheck source=scripts/swarm-deploy.sh
source "$ROOT/scripts/swarm-deploy.sh"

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
  local alt="${STACK}_database_url" job="${STACK}_db_umstellung" k v
  docker secret inspect "$alt" >/dev/null 2>&1 ||
    { [[ $DRY == 1 ]] && return 0; fail "DB_HOST fehlt in $ENV_FILE: deploy/swarm/settings.sh (Gruppe Datenbank)"; }
  step "Datenbank-Angaben umstellen: aus dem Secret $alt nach $ENV_FILE, das Passwort in das Secret $DB_PASSWORD_SECRET"
  if [[ $DRY == 1 ]]; then
    trocken "Einmal-Dienst $job liest $alt (ohne Ausgabe des Passworts)"
    export DB_HOST="<aus $alt>"
    return 0
  fi
  einmal_dienst "$job" --mount type=bind,source=/var/run/docker.sock,target=/var/run/docker.sock \
    --secret "source=$alt,target=url" --env "PW_SECRET=$DB_PASSWORD_SECRET" --env "ALT_SECRET=$alt" \
    --env "NEU_SECRET=${alt}_ohne_tls" "${NEWSLETTER_HELFER_IMAGE:-docker:29-cli}" sh -c "$UMSTELLEN_SKRIPT" ||
    fail "Umstellung nicht gestartet; an den Diensten ist nichts geändert"
  grep -q '^FERTIG' <<<"$DIENST_LOG" || fail "Umstellung abgebrochen ($(grep '^FEHLER' <<<"$DIENST_LOG" || echo "${DIENST_STAND:-keine Antwort}")); \
an den Diensten ist nichts geändert, erneut ausführen"
  # DB_HOST zuletzt: erst damit gilt die Umstellung als fertig.
  for k in DATABASE_URL_SECRET DB_PORT DB_NAME DB_USER DB_HOST; do
    v="$(sed -n "s/^WERT $k //p" <<<"$DIENST_LOG")"
    set_env "$k" "$v"
    export "$k=$v"
  done
  set_env DB_PASSWORD_SECRET "$DB_PASSWORD_SECRET"
  echo "    umgestellt: $DB_USER@$DB_HOST:$DB_PORT/$DB_NAME (Passwort im Secret $DB_PASSWORD_SECRET)"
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
  neu_ausrollen "$CUR"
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
[[ "$TAG" != "$CUR" || $FORCE == 1 ]] || { echo "läuft bereits auf $TAG, nichts zu tun (--force rollt trotzdem aus)"; exit 0; }
if [[ -z "$CUR" ]]; then
  step "Installation: $IMAGE:$TAG"
  FRAGE="$IMAGE:$TAG installieren und starten?"
else
  step "Update $IMAGE:$CUR -> $IMAGE:$TAG"
  [[ "$TAG" == "$CUR" ]] || was_ist_neu "$IMAGE" "$TAG" "$CUR"
  FRAGE="Update $IMAGE:$CUR -> $TAG ausführen?"
fi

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
db_umstellen
if [[ $SKIP_BACKUP == 0 && ( -n "$CUR" || -n "${NEWSLETTER_BACKUP_COMMAND:-}" ) ]]; then
  step "Backup der Datenbank vor dem Update"
  if [[ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]]; then run bash -c "$NEWSLETTER_BACKUP_COMMAND"
  else run "$BASH" "$ROOT/scripts/backup-db.sh" --env-file "$ENV_FILE" --stack "$STACK"
  fi || fail "Sicherung fehlgeschlagen; an den Diensten ist nichts geändert (nur wenn gerade gesichert: --skip-backup)"
fi
stack_dateien
schluessel_sicherstellen
ALT_PREVIOUS="${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}"
if [[ "$TAG" == "$CUR" ]]; then RUECKWEG="gleicher Stand erneut ausgerollt" # der Vorgänger bleibt das Rücksprungziel
elif fest "$CUR"; then set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$CUR"; RUECKWEG="Rückweg auf $CUR: $0 --rollback"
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
