#!/usr/bin/env bash
# Update des Compose-Betriebs auf ein neues Abbild (zweiter Weg ohne Swarm; Ablauf wie deploy/swarm/update.sh).
#
# Ablauf: .env laden -> Tag bestimmen -> „Was ist neu“ zeigen -> eine Bestätigung -> Sicherung (backup.sh oder
# NEWSLETTER_BACKUP_COMMAND) -> Tag in .env (alter Tag bleibt als NEWSLETTER_IMAGE_TAG_PREVIOUS) -> Abbild ziehen,
# App ersetzen (kurze Unterbrechung; das Programm spielt die Migrationen beim Start ein) -> warten, bis sie gesund meldet.
#
# Aufruf: deploy/compose/update.sh [Optionen]
#   --tag TAG         sha-<kurzer Commit-SHA> oder Release 1.2.3 (Standard: der Build hinter latest)
#   --env-file DATEI  .env (Standard: im Projektordner)
#   --dry-run         nur zeigen, was passieren würde
#   --rollback        Rückweg auf NEWSLETTER_IMAGE_TAG_PREVIOUS (das DB-Schema wird nicht zurückgesetzt)
#   --redeploy        gleichen Stand mit den aktuellen Werten aus .env neu starten (nach settings.sh)
#   --skip-backup     ohne Sicherung (nur wenn gerade gesichert)
#   --no-pull         Abbild nicht ziehen (lokal gebautes Abbild; auch NEWSLETTER_NO_PULL=1)
#   --yes             nicht nachfragen (für CI und Skripte)
#   --no-tui          Rückfrage als Zeile statt als Dialog
#   --no-color        ohne Farben (auch NO_COLOR=1)
set -euo pipefail
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$BASE/../swarm/lib.sh"
# shellcheck source=deploy/swarm/secrets.sh
source "$BASE/../swarm/secrets.sh"
TAG="" DRY=0 ROLLBACK=0 REDEPLOY=0 SKIP_BACKUP=0 YES=0 ENV_FILE="" NO_PULL="${NEWSLETTER_NO_PULL:-0}"
CHANGELOG_PFAD=/usr/share/newsletter/CHANGELOG.md
while [ $# -gt 0 ]; do
  case "$1" in
    --tag) TAG="${2:?Wert fehlt für --tag}"; shift 2 ;;
    --env-file) ENV_FILE="${2:?Wert fehlt für --env-file}"; shift 2 ;;
    --dry-run) DRY=1; shift ;;
    --rollback) ROLLBACK=1; shift ;;
    --redeploy) REDEPLOY=1; shift ;;
    --skip-backup) SKIP_BACKUP=1; shift ;;
    --no-pull) NO_PULL=1; shift ;;
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,18p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
compose_init "$BASE"
IMAGE="ghcr.io/magicalwig34653/newsletter-rs"  # fest: das Abbild ist das Produkt
CUR="${NEWSLETTER_IMAGE_TAG:-}"
echo "Projektordner: $ROOT"
echo "Env-Datei:     $ENV_FILE"
if command -v git >/dev/null && git -C "$ROOT" rev-parse --git-dir >/dev/null 2>&1 &&
  [ -n "$(git -C "$ROOT" status --porcelain --untracked-files=no)" ]; then
  fail "lokale Änderungen im deploy-Checkout: erst als PR zurückgeben (docs/deploy-anleitung.md)"
fi
run() { if [ "$DRY" = 1 ]; then trocken "$*"; else "$@"; fi; }
confirm() { [ "$DRY" = 1 ] || ui_yesno Bestätigen "$1" || fail "abgebrochen"; }
# Schlüssel der Mailserver-Passwörter: fehlt beim Update vom Stand ohne Mailserver-Verwaltung; einmal erzeugen.
# Nie ersetzen: ein neuer Schlüssel macht die gespeicherten Passwörter unlesbar.
schluessel_sicherstellen() {
  ! grep -q '^NEWSLETTER_ENCRYPTION_KEY=.' "$ENV_FILE" || return 0
  step "NEWSLETTER_ENCRYPTION_KEY fehlt in $ENV_FILE (Update vom alten Stand): wird einmal erzeugt"
  if [ "$DRY" = 1 ]; then trocken "Schlüssel erzeugen und eintragen"; return 0; fi
  set_env NEWSLETTER_ENCRYPTION_KEY "$(neuer_schluessel)"
}
migrationen_an() { # nach einem Rückweg stehen sie auf „aus“; ein Update braucht sie wieder
  ! grep -qx 'NEWSLETTER_MIGRATE_ON_START=aus' "$ENV_FILE" || { set_env NEWSLETTER_MIGRATE_ON_START an; export NEWSLETTER_MIGRATE_ON_START=an; }
}

if [ "$REDEPLOY" = 1 ]; then
  { [ "$ROLLBACK" = 0 ] && [ -z "$TAG" ]; } || fail "--redeploy nimmt weder --tag noch --rollback"
  fest "$CUR" || fail "kein fester NEWSLETTER_IMAGE_TAG in $ENV_FILE: erst installieren (setup.sh bzw. update.sh --tag)"
  step "Neu starten: $IMAGE:$CUR mit den Werten aus $ENV_FILE (ohne Migration, ohne Sicherung)"
  confirm "App mit den aktuellen Werten neu starten?"
  schluessel_sicherstellen
  run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d
  compose_bereit
  step "fertig: $CUR mit den Werten aus $ENV_FILE"
  exit 0
fi

if [ "$ROLLBACK" = 1 ]; then
  PREV="${TAG:-${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}}"
  [ -n "$PREV" ] || fail "kein NEWSLETTER_IMAGE_TAG_PREVIOUS in $ENV_FILE: Rückweg nur mit --rollback --tag sha-<alter SHA>"
  fest "$PREV" || fail "Rücksprungziel $PREV wandert (latest/edge/1.2): Rückweg nur mit --tag sha-<alter SHA> oder 1.2.3"
  step "Rückweg: $IMAGE:${CUR:-?} -> $IMAGE:$PREV (das Datenbankschema wird nicht zurückgesetzt)"
  confirm "Zurück auf $PREV?"
  schluessel_sicherstellen
  if [ "$DRY" = 1 ]; then trocken "prüfen: trennt $PREV die Kunden? Sonst nur bei genau einem Kunden"
  elif trennung_entfaellt "$IMAGE:$PREV" "$IMAGE:$CUR"; then
    bericht="$(C run --rm -T -e RUST_LOG=info app migrate 2>&1)" || true  # die Zahl steht vor jeder Migration da
    kunden_sperre "$(kunden_aus_bericht <<<"$bericht")" "$PREV"
  fi
  # Das ältere Abbild kennt neuere Migrationen nicht und würde sonst nicht starten (docs/deploy-anleitung.md).
  set_env NEWSLETTER_MIGRATE_ON_START aus
  export NEWSLETTER_MIGRATE_ON_START=aus
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$CUR"
  set_env NEWSLETTER_IMAGE_TAG "$PREV"
  export NEWSLETTER_IMAGE_TAG="$PREV"
  run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d app
  compose_bereit
  step "fertig (Rückweg auf $PREV)"
  exit 0
fi

if [ -z "$TAG" ]; then
  step "Tag bestimmen: sha-<kurzer Commit-SHA> hinter $IMAGE:latest"
  if [ "$DRY" = 1 ]; then trocken "docker pull $IMAGE:latest und Label revision lesen"; TAG="sha-<kurzer SHA hinter latest>"
  else TAG="$(neuester_tag "$IMAGE")"; fi
fi
tag_schema "$TAG"
[ "$DRY" = 1 ] && [ "$TAG" = "sha-<kurzer SHA hinter latest>" ] || fest "$TAG" \
  || fail "Update braucht einen festen Tag (sha-<kurzer SHA> oder Release 1.2.3), nicht ${TAG:-leer}"
[ "$TAG" != "$CUR" ] || { echo "läuft bereits auf $TAG, nichts zu tun"; exit 0; }
if [ -z "$CUR" ]; then
  step "Installation: $IMAGE:$TAG"
  FRAGE="$IMAGE:$TAG installieren und starten?"
else
  step "Update $IMAGE:$CUR -> $IMAGE:$TAG"
  was_ist_neu "$IMAGE" "$TAG" "$CUR"
  FRAGE="Update $IMAGE:$CUR -> $TAG ausführen?"
fi

if [ "$SKIP_BACKUP" = 1 ] && [ -z "$CUR" ]; then SICHERUNG=""  # Erstinstallation: nichts zu sichern
elif [ "$SKIP_BACKUP" = 1 ]; then SICHERUNG="Sicherung: übersprungen (--skip-backup)."
elif [ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]; then SICHERUNG="Sicherung vorher: NEWSLETTER_BACKUP_COMMAND."
else SICHERUNG="Sicherung vorher: deploy/compose/backup.sh (nach backups/)."
fi
[ -z "$SICHERUNG" ] || step "$SICHERUNG"
confirm "$FRAGE $SICHERUNG"
# Vor der Sicherung: ohne den Schlüssel verweigert compose jeden Befehl.
schluessel_sicherstellen
if [ "$SKIP_BACKUP" = 0 ]; then
  step "Sicherung der Datenbank"
  if [ -n "${NEWSLETTER_BACKUP_COMMAND:-}" ]; then run bash -c "$NEWSLETTER_BACKUP_COMMAND"
  else run "$BASE/backup.sh" --env-file "$ENV_FILE"; fi
fi
if fest "$CUR"; then set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$CUR"; RUECKWEG="Rückweg auf $CUR: $0 --rollback"
else
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS ""
  if [ -z "$CUR" ]; then RUECKWEG="Installation"; else RUECKWEG="Rückweg erst nach dem nächsten Update, bisher $CUR"; fi
fi
set_env NEWSLETTER_IMAGE_TAG "$TAG"
export NEWSLETTER_IMAGE_TAG="$TAG"
migrationen_an
if [ -z "$CUR" ]; then step "Abbild ziehen und App starten"; else step "Abbild ziehen und App ersetzen (kurze Unterbrechung)"; fi
[ "$NO_PULL" = 1 ] || run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" pull app
run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d
compose_bereit
step "fertig: $TAG ($RUECKWEG)"
