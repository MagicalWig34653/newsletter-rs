#!/usr/bin/env bash
# Spielt eine Sicherung (backup.sh) in die Compose-Datenbank zurück, über scripts/restore-db.sh – derselbe Weg wie im
# Swarm. ERSETZT die aktuelle Datenbank vollständig (App angehalten, danach gestartet). Genau eine Bestätigung.
#
# Aufruf: deploy/compose/restore.sh SICHERUNG [Optionen]   (Ordner von backup.sh oder eine alte .sql.gz)
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfrage als Zeile statt als Dialog
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
case "${1:-}" in -h|--help) sed -n '2,10p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;; esac
exec "$BASH" "$(dirname "${BASH_SOURCE[0]}")/../../scripts/restore-db.sh" --compose "$@"
