#!/usr/bin/env bash
# Sicherung der Datenbank: Dump, Zeilenzahlen und Prüfsummen in einen neuen Ordner (Modus 0700). Ein Weg für die externe
# MariaDB im Swarm und die MariaDB des Compose-Projekts (deploy/compose/backup.sh). update.sh ruft dies vor jedem Update
# auf; NEWSLETTER_BACKUP_COMMAND ersetzt es. Die Fotos liegen in der Datenbank und sind enthalten. Die Sicherung gehört
# zusätzlich auf einen anderen Rechner; zurückspielen: scripts/restore-db.sh.
#
# Aufruf: scripts/backup-db.sh [NEUER_ORDNER] [Optionen]
#   ohne Ordner       backups/newsletter-JJJJMMTT-HHMMSS im Projektordner
#   --dir ORDNER      wohin Sicherungen ohne eigenen Namen gehen (Standard: backups im Projektordner)
#   --keep N          davon die letzten N behalten (Standard: NEWSLETTER_BACKUP_KEEP aus .env, sonst 14)
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --stack NAME      Stackname (Standard: STACK aus .env)
#   --compose         MariaDB des Compose-Projekts
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$ROOT/deploy/swarm/lib.sh"
# shellcheck source=scripts/db-common.sh
source "$ROOT/scripts/db-common.sh"
ORDNER="" DIR="" KEEP="" ENV_FILE="" STACK_ARG="" COMPOSE=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dir) DIR="${2:?Wert fehlt für --dir}"; shift 2 ;;
    --keep) KEEP="${2:?Wert fehlt für --keep}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --stack) STACK_ARG="${2:?Wert fehlt für --stack}"; shift 2 ;;
    --compose) COMPOSE=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    -*) fail "unbekannte Option $1 (--help)" ;;
    *) [ -z "$ORDNER" ] || fail "nur ein Ordner"; ORDNER="$1"; shift ;;
  esac
done
[[ $COMPOSE == 1 || -n "$ENV_FILE" ]] || ENV_FILE="$ROOT/.env"
db_zugang
[[ -n "$KEEP" ]] || KEEP="$(env_wert NEWSLETTER_BACKUP_KEEP "$ENV_FILE")"
KEEP="${KEEP:-14}"
[[ $KEEP =~ ^[1-9][0-9]*$ ]] || fail "--keep bzw. NEWSLETTER_BACKUP_KEEP: Zahl ab 1"
[[ $COMPOSE == 1 ]] || ! dienst_aktiv "${STACK}_zurueckspielen" ||
  fail "Es wird gerade zurückgespielt (${STACK}_zurueckspielen): danach erneut sichern"

eigen=0
if [[ -z "$ORDNER" ]]; then
  eigen=1 DIR="${DIR:-$ROOT/backups}"
  mkdir -p "$DIR"; chmod 700 "$DIR"
  ORDNER="$DIR/newsletter-$(date +%Y%m%d-%H%M%S)"
  while [[ -e "$ORDNER" ]]; do sleep 1; ORDNER="$DIR/newsletter-$(date +%Y%m%d-%H%M%S)"; done
fi
[[ ! -e "$ORDNER" ]] || fail "$ORDNER gibt es schon; nichts überschrieben"
mkdir -p "$(dirname "$ORDNER")"
(umask 077; mkdir "$ORDNER") || fail "$ORDNER nicht angelegt"
ORDNER="$(cd "$ORDNER" && pwd)"
trap 'rm -rf "$ORDNER"' EXIT # nie eine halbe Sicherung liegen lassen
step "Sicherung der Datenbank nach $ORDNER"
# --single-transaction: konsistent ohne Sperre. Die Zeilenzahlen dienen beim Zurückspielen als Gegenprobe.
# shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
db_client "$ORDNER" 'mariadb-dump -h "$DB_H" -P "$DB_P" -u "$DB_U" --single-transaction --quick --hex-blob --routines --events --triggers --skip-add-locks "$DB_N" >database.sql
m "$DB_N" -e "SELECT table_name FROM information_schema.tables WHERE table_schema = DATABASE() AND table_type = \"BASE TABLE\" ORDER BY 1" >tabellen
while IFS= read -r t; do n=$(m "$DB_N" -e "SELECT COUNT(*) FROM \`$t\`"); printf "%s\t%s\n" "$t" "$n"; done <tabellen >counts.tsv
rm tabellen
printf "%s\n" "$DB_N" >source-database
sha256sum database.sql counts.tsv source-database >SHA256SUMS
echo FERTIG' || fail "Sicherung fehlgeschlagen (Datenbank erreichbar? Meldung oben)"
trap - EXIT
ok "fertig: $ORDNER ($(du -sh "$ORDNER" | cut -f1 | tr -d ' '))"
if [[ $eigen == 1 ]]; then # nur eigene Sicherungen nach dem Namensmuster entfernen, auch alte .sql.gz von backup.sh
  find "$DIR" -mindepth 1 -maxdepth 1 -name 'newsletter-????????-??????*' ! -name '*.tmp' | sort -r |
    tail -n +"$((KEEP + 1))" | while IFS= read -r alt; do rm -rf "$alt"; hinweis "alte Sicherung entfernt: ${alt##*/}"; done
fi
