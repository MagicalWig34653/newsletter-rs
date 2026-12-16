#!/usr/bin/env bash
# Sicherung der Compose-Datenbank nach backups/newsletter-JJJJMMTT-HHMMSS (Dump, Zeilenzahlen, Prüfsummen), über
# scripts/backup-db.sh – derselbe Weg wie im Swarm. update.sh ruft dies vor jedem Update auf.
#
# Aufruf: deploy/compose/backup.sh [Optionen]
#   --keep N          die letzten N Sicherungen behalten (Standard 14), ältere löschen
#   --dir ORDNER      Zielordner (Standard: backups im Projektordner)
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;; esac
exec "$BASH" "$(dirname "${BASH_SOURCE[0]}")/../../scripts/backup-db.sh" --compose "$@"
