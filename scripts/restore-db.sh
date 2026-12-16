#!/usr/bin/env bash
# Spielt eine Sicherung von scripts/backup-db.sh (Ordner; auch alte .sql.gz von deploy/compose/backup.sh) zurück.
# Ohne Zielnamen ERSETZT es die Datenbank: App anhalten, leeren, einspielen, Migration (nur Swarm), App starten.
# Mit restore_… entsteht daneben eine neue Datenbank, die App läuft weiter (der DB-Benutzer braucht das Recht dazu).
#
# Aufruf: scripts/restore-db.sh SICHERUNG [restore_NEUE_DATENBANK] [Optionen]
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfrage als Zeile statt als Dialog
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --stack NAME      Stackname (Standard: STACK aus .env)
#   --compose         MariaDB des Compose-Projekts
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$ROOT/deploy/swarm/lib.sh"
# shellcheck source=deploy/swarm/lock.sh
source "$ROOT/deploy/swarm/lock.sh"
# shellcheck source=scripts/db-common.sh
source "$ROOT/scripts/db-common.sh"
# shellcheck source=scripts/swarm-deploy.sh
source "$ROOT/scripts/swarm-deploy.sh"
QUELLE="" ZIEL="" YES=0 ENV_FILE="" STACK_ARG="" COMPOSE=0 DRY=0
while [ $# -gt 0 ]; do
  case "$1" in
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --stack) STACK_ARG="${2:?Wert fehlt für --stack}"; shift 2 ;;
    --compose) COMPOSE=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) fail "unbekannte Option $1 (--help)" ;;
    *) if [ -z "$QUELLE" ]; then QUELLE="$1"; elif [ -z "$ZIEL" ]; then ZIEL="$1"; else fail "zu viele Angaben (--help)"; fi; shift ;;
  esac
done
[[ -n "$QUELLE" ]] || fail "Sicherung fehlt (scripts/restore-db.sh backups/newsletter-…)"
[[ -z "$ZIEL" || "$ZIEL" =~ ^restore_[A-Za-z0-9_]+$ ]] || fail "Zieldatenbank muss restore_<Name> heißen (ohne Zielnamen wird die laufende ersetzt)"
declare -a DATEI=() DIENSTE_DA=()
if [[ -d "$QUELLE" ]]; then
  [[ -r "$QUELLE/SHA256SUMS" && -r "$QUELLE/database.sql" ]] || fail "$QUELLE ist keine Sicherung (database.sql, SHA256SUMS fehlen)"
  ORDNER="$(cd "$QUELLE" && pwd)"
else
  [[ -r "$QUELLE" ]] || fail "$QUELLE nicht lesbar"
  gzip -t "$QUELLE" 2>/dev/null || fail "$QUELLE ist weder ein Sicherungsordner noch eine gültige .sql.gz-Datei"
  ORDNER="$(cd "$(dirname "$QUELLE")" && pwd)"
  DATEI=("DATEI=$(basename "$QUELLE")")
fi
# Erst prüfen, dann anhalten: eine beschädigte Sicherung fällt hier auf (und noch einmal im Container).
if [[ ${#DATEI[@]} == 0 ]]; then
  (cd "$ORDNER" && if command -v sha256sum >/dev/null; then sha256sum -c SHA256SUMS; else shasum -a 256 -c SHA256SUMS; fi) >/dev/null 2>&1 ||
    fail "$QUELLE: Prüfsummen stimmen nicht, nichts geändert"
fi
[[ $COMPOSE == 1 || -n "$ENV_FILE" ]] || ENV_FILE="$ROOT/.env"
db_zugang

einspielen() {
  # shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
  DB_JOB=zurueckspielen db_client "$ORDNER" 'if [ -n "${DATEI:-}" ]; then lesen() { gzip -dc "$DATEI"; }
else sha256sum -c SHA256SUMS >/dev/null || { echo "FEHLER Prüfsummen stimmen nicht, nichts geändert"; exit 1; }; lesen() { cat database.sql; }; fi
ziel=${ZIEL_DB:-$DB_N}
if [ "$ziel" = "$DB_N" ]; then
  set -- $(m -e "SELECT default_character_set_name, default_collation_name FROM information_schema.schemata WHERE schema_name = \"$DB_N\"")
  m -e "DROP DATABASE IF EXISTS \`$ziel\`; CREATE DATABASE \`$ziel\` CHARACTER SET ${1:-utf8mb4} COLLATE ${2:-utf8mb4_general_ci}"
else m -e "CREATE DATABASE \`$ziel\`"; fi
lesen | mariadb -h "$DB_H" -P "$DB_P" -u "$DB_U" "$ziel"
if [ -z "${DATEI:-}" ]; then
  while IFS="$(printf "\t")" read -r t soll; do
    ist=$(m "$ziel" -e "SELECT COUNT(*) FROM \`$t\`")
    [ "$ist" = "$soll" ] || echo "Hinweis: Tabelle $t hat $ist Zeilen, bei der Sicherung gezählt: $soll (Betrieb lief weiter)"
  done <counts.tsv
fi
echo FERTIG' ${DATEI[@]+"${DATEI[@]}"} ${ZIEL:+"ZIEL_DB=$ZIEL"}
}

if [[ -n "$ZIEL" ]]; then
  step "Sicherung $QUELLE in die neue Datenbank $ZIEL einspielen"
  einspielen || fail "Einspielen fehlgeschlagen (Meldung oben; Recht auf CREATE DATABASE $ZIEL?)"
  step "fertig: Datenbank $ZIEL (die App läuft unverändert weiter)"
  exit 0
fi
ui_yesno Zurückspielen "Die Datenbank wird durch $QUELLE ersetzt; alles seit dieser Sicherung geht verloren. Fortfahren?" --defaultno || fail "abgebrochen"
if [[ $COMPOSE == 1 ]]; then
  step "App anhalten"
  C stop app
  step "Datenbank leeren und Sicherung einspielen"
  einspielen || fail "Einspielen fehlgeschlagen (App bleibt angehalten: docker compose up -d app, sobald die Datenbank stimmt)"
  step "App starten"
  C up -d app
  compose_bereit
else
  trap sperre_geben EXIT
  sperre_nehmen "$STACK" "restore-db.sh" || fail "$SPERRE_MELDUNG"
  ! dienst_aktiv "${STACK}_sicherung" || fail "Gerade läuft eine Sicherung (${STACK}_sicherung): danach erneut, nichts geändert"
  ANHALTEN=() STARTEN=()
  for d in app app-bevorzugt; do
    dienst_da "${STACK}_$d" || continue
    ANHALTEN+=("${STACK}_$d=0")
    # Zahl aus .env, nicht die laufende: nach einem gescheiterten Versuch steht die App auf 0
    n="${NEWSLETTER_REPLICAS:-1}"; [[ $d == app ]] || n="${NEWSLETTER_BEVORZUGT_REPLICAS:-1}"
    STARTEN+=("${STACK}_$d=$n")
    DIENSTE_DA+=("$d")
  done
  [[ ${#ANHALTEN[@]} == 0 ]] || { step "App anhalten"; wiederholt docker service scale "${ANHALTEN[@]}" >/dev/null || fail "App nicht angehalten, nichts geändert"; }
  step "Datenbank leeren und Sicherung einspielen"
  einspielen || fail "Einspielen fehlgeschlagen. Die App bleibt angehalten, bis die Datenbank stimmt; dann: docker service scale ${STARTEN[*]}"
  # Stammt die Sicherung von vor einem Update, hebt die Migration das Schema auf den laufenden Stand.
  if fest "${NEWSLETTER_IMAGE_TAG:-}" && dienst_da "${STACK}_migrate"; then
    (migrieren "$NEWSLETTER_IMAGE_TAG") ||
      fail "Die Daten sind eingespielt, die Migration nicht. Die App bleibt angehalten; nach dem Beheben: docker service scale ${STARTEN[*]}"
  fi
  if [[ ${#STARTEN[@]} -gt 0 ]]; then
    step "App starten"
    wiederholt docker service scale --detach "${STARTEN[@]}" >/dev/null || fail "App nicht gestartet: docker service scale ${STARTEN[*]}"
    DIENSTE=("${DIENSTE_DA[@]}")
    wait_ready
  fi
fi
step "fertig: $QUELLE zurückgespielt"
