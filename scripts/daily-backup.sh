#!/usr/bin/env bash
# Tägliche Sicherung: schreibt /etc/cron.d/newsletter-daily-backup (jede Nacht um 03:15). Gesichert wird wie vor einem
# Update: NEWSLETTER_BACKUP_COMMAND aus .env, sonst scripts/backup-db.sh bzw. deploy/compose/backup.sh.
# Abschalten: die Datei unter /etc/cron.d löschen. Meldungen der nächtlichen Läufe: backups/daily-backup.log.
#
# Aufruf: sudo scripts/daily-backup.sh [Optionen]
#   --compose         Compose-Projekt statt Swarm
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --run             jetzt sichern (ruft cron auf)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$ROOT/deploy/swarm/lib.sh"
ENV_FILE="$ROOT/.env" COMPOSE=0 RUN=0
while [ $# -gt 0 ]; do
  case "$1" in
    --compose) COMPOSE=1; shift ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --run) RUN=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
[ -r "$ENV_FILE" ] || fail "$ENV_FILE fehlt oder ist nicht lesbar (erst setup.sh)"
ENV_FILE="$(absolute_path "$ENV_FILE")"

if [ "$RUN" = 1 ]; then
  echo "== $(date '+%Y-%m-%d %H:%M:%S') tägliche Sicherung"
  set -a
  # shellcheck disable=SC1090
  . "$ENV_FILE"
  set +a
  cd "$ROOT"
  [ -z "${NEWSLETTER_BACKUP_COMMAND:-}" ] || exec "$BASH" -c "$NEWSLETTER_BACKUP_COMMAND"
  [ "$COMPOSE" = 0 ] || exec "$BASH" "$ROOT/deploy/compose/backup.sh" --env-file "$ENV_FILE"
  exec "$BASH" "$ROOT/scripts/backup-db.sh" --env-file "$ENV_FILE"
fi

cron_file="$(daily_backup_file)"
cron_dir="$(dirname "$cron_file")"
[ -d "$cron_dir" ] || fail "$cron_dir fehlt: auf diesem Server läuft kein cron (Paket cron bzw. cronie installieren)"
[ -w "$cron_dir" ] || fail "braucht root: sudo $(daily_backup_command "$ROOT" "$ENV_FILE" "$COMPOSE")"
[ ! -e "$cron_file" ] || daily_backup_installed "$ENV_FILE" ||
  fail "$cron_file sichert eine andere Installation; nichts überschrieben"
# Runs as the owner of .env: backups made by root would block the pruning done by that user's update.sh.
owner="$(stat -c %U "$ENV_FILE" 2>/dev/null || stat -f %Su "$ENV_FILE")"
id "$owner" >/dev/null 2>&1 || fail "der Besitzer von $ENV_FILE hat auf diesem Server kein Benutzerkonto"
case "$ROOT$ENV_FILE" in *[\'%]*) fail "Projektpfad mit ' oder % kann nicht in cron stehen" ;; esac
if [ ! -d "$ROOT/backups" ]; then
  mkdir "$ROOT/backups"
  chmod 700 "$ROOT/backups"
  [ "$(id -u)" != 0 ] || chown "$owner" "$ROOT/backups"
fi
flag=""; [ "$COMPOSE" = 0 ] || flag=" --compose"
(
  umask 022
  cat > "$cron_file" <<CRON
# Daily newsletter backup, written by scripts/daily-backup.sh. Delete this file to switch it off.
PATH=/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin
15 3 * * * $owner '$ROOT/scripts/daily-backup.sh' --run --env-file '$ENV_FILE'$flag >>'$ROOT/backups/daily-backup.log' 2>&1
CRON
)
chmod 644 "$cron_file"
ok "tägliche Sicherung eingerichtet: jede Nacht um 03:15 nach $([ -n "$(env_wert NEWSLETTER_BACKUP_COMMAND "$ENV_FILE")" ] && echo "eigenem Befehl" || echo "$ROOT/backups") ($cron_file)"
