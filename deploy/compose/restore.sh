#!/usr/bin/env bash
# Spielt eine Sicherung (backup.sh) in die Compose-Datenbank zurück. ERSETZT die aktuelle Datenbank vollständig.
# Ablauf: App anhalten, Datenbank leeren, Dump einspielen, App starten und auf „gesund“ warten. Genau eine Bestätigung.
#
# Aufruf: deploy/compose/restore.sh DATEI.sql.gz [Optionen]
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfrage als Zeile statt als Dialog
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$BASE/../swarm/lib.sh"
DATEI="" YES=0 ENV_FILE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    -h|--help) sed -n '2,9p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) fail "unbekannte Option $1 (--help)" ;;
    *) [ -z "$DATEI" ] || fail "nur eine Datei"; DATEI="$1"; shift ;;
  esac
done
[ -n "$DATEI" ] || fail "Sicherungsdatei fehlt (deploy/compose/restore.sh backups/newsletter-….sql.gz)"
[ -r "$DATEI" ] || fail "$DATEI nicht lesbar"
gzip -t "$DATEI" 2>/dev/null || fail "$DATEI ist keine gültige .sql.gz-Datei"
compose_init "$BASE"
ui_yesno Zurückspielen "Die Datenbank wird durch $DATEI ersetzt; alles seit dieser Sicherung geht verloren. Fortfahren?" --defaultno || fail "abgebrochen"
step "App anhalten"
C stop app
step "Datenbank leeren und Sicherung einspielen"
# shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
compose_exec db sh -c 'exec mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" -e "DROP DATABASE IF EXISTS \`$MARIADB_DATABASE\`; CREATE DATABASE \`$MARIADB_DATABASE\`"'
# shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
gzip -dc "$DATEI" | C exec -T db sh -c 'exec mariadb -uroot -p"$MARIADB_ROOT_PASSWORD" "$MARIADB_DATABASE"' || fail "Einspielen fehlgeschlagen (App bleibt angehalten: docker compose up -d app, sobald die Datenbank stimmt)"
step "App starten"
C up -d app
compose_bereit
step "fertig: $DATEI zurückgespielt"
