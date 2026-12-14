#!/usr/bin/env bash
# Sicherung der Compose-Datenbank: komprimierter Dump nach backups/newsletter-JJJJMMTT-HHMMSS.sql.gz (Modus 0600).
# Das Passwort bleibt im Container (nie als Argument); Fotos liegen in der Datenbank und sind enthalten.
# update.sh ruft dieses Skript vor jedem Update auf. Die Sicherung gehört zusätzlich auf einen anderen Rechner.
#
# Aufruf: deploy/compose/backup.sh [Optionen]
#   --keep N          die letzten N Sicherungen behalten (Standard 14), ältere löschen
#   --dir ORDNER      Zielordner (Standard: backups im Projektordner)
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$BASE/../swarm/lib.sh"
KEEP=14 DIR="" ENV_FILE=""
while [ $# -gt 0 ]; do
  case "$1" in
    --keep) KEEP="${2:?Wert fehlt für --keep}"; shift 2 ;;
    --dir) DIR="${2:?Wert fehlt für --dir}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,11p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
[[ $KEEP =~ ^[1-9][0-9]*$ ]] || fail "--keep: Zahl ab 1"
compose_init "$BASE"
DIR="${DIR:-$ROOT/backups}"
mkdir -p "$DIR"; chmod 700 "$DIR"
ZIEL="$DIR/newsletter-$(date +%Y%m%d-%H%M%S).sql.gz"
step "Sicherung der Datenbank nach $ZIEL"
umask 077
# --single-transaction: konsistent ohne Sperre; das Passwort liest die Shell im Container aus seiner Umgebung.
# shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
if ! compose_exec db sh -c 'exec mariadb-dump --single-transaction --routines --events -uroot -p"$MARIADB_ROOT_PASSWORD" "$MARIADB_DATABASE"' | gzip > "$ZIEL.tmp"; then
  rm -f "$ZIEL.tmp"; fail "Sicherung fehlgeschlagen (läuft der Dienst db? docker compose ps)"
fi
mv "$ZIEL.tmp" "$ZIEL"; chmod 600 "$ZIEL"
ok "fertig: $ZIEL ($(wc -c < "$ZIEL" | tr -d ' ') Byte)"
# Alte Sicherungen entfernen (nur eigene Dateien nach dem Namensmuster).
# shellcheck disable=SC2012
ls -1 "$DIR"/newsletter-*.sql.gz | sort -r | tail -n +"$((KEEP + 1))" | while IFS= read -r alt; do rm -f "$alt"; hinweis "alte Sicherung entfernt: ${alt##*/}"; done
