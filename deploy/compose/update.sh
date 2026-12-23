#!/usr/bin/env bash
# Update des Compose-Betriebs auf ein neues Abbild (zweiter Weg ohne Swarm; Ablauf wie deploy/swarm/update.sh).
#
# Ablauf: .env laden -> Tag bestimmen -> „Was ist neu“ zeigen -> Vorabprüfung mit dem neuen Abbild (auch im
# Trockenlauf; schlägt sie fehl, ändert sich nichts) -> eine Bestätigung -> Sicherung (backup.sh oder
# NEWSLETTER_BACKUP_COMMAND) -> Abbild ziehen, App ersetzen (kurze Unterbrechung; das Programm spielt die Migrationen
# beim Start ein) -> Tag in .env (alter Tag bleibt als NEWSLETTER_IMAGE_TAG_PREVIOUS) -> warten, bis sie gesund meldet.
# Scheitert das Ziehen oder Ersetzen, bleibt .env beim bisherigen Stand.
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
#   --no-fetch        Betriebsdateien nicht holen, mit den vorhandenen arbeiten (GitHub nicht erreichbar)
# Ohne --rollback und --redeploy holt update.sh zuerst selbst die neuen Betriebsdateien (scripts/pull-deploy.sh).
set -euo pipefail
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$BASE/../swarm/lib.sh"
# shellcheck source=deploy/swarm/secrets.sh
source "$BASE/../swarm/secrets.sh"
TAG="" DRY=0 ROLLBACK=0 REDEPLOY=0 SKIP_BACKUP=0 YES=0 NO_FETCH=0 ENV_FILE="" NO_PULL="${NEWSLETTER_NO_PULL:-0}"
CHANGELOG_PFAD=/usr/share/newsletter/CHANGELOG.md
AUFRUF=("$@")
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
    --no-fetch) NO_FETCH=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,22p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
done
compose_init "$BASE"
IMAGE="ghcr.io/magicalwig34653/newsletter-rs"  # fest: das Abbild ist das Produkt
CUR="${NEWSLETTER_IMAGE_TAG:-}"
echo "Projektordner: $ROOT"
echo "Env-Datei:     $ENV_FILE"
# Zuerst die neuen Betriebsdateien holen (einmal je Aufruf); geändert = mit dem neuen Skript neu starten.
AUS_KANAL="${TAG:-kanal}"
if [ "$ROLLBACK" = 0 ] && [ "$REDEPLOY" = 0 ] && [ "$NO_FETCH" = 0 ] && [ -z "${NEWSLETTER_SKRIPTE_GEWECHSELT:-}" ]; then
  rc=0
  hinweis "git pull ist nicht nötig, update.sh holt alles selbst."
  if [ "$(kanal)" != stable ]; then
    step "Betriebsdateien holen"
    sync_operating_files "" || rc=$?
  else
    ref=""
    if [ "$AUS_KANAL" = kanal ]; then ziel_tag; [ "$TAG" = "$CUR" ] || ref="$TAG"; fi
    step "Betriebsdateien holen"
    if [[ "$ref" == "<"* ]]; then trocken "Betriebsdateien des neuesten Release holen"; TAG="" # release unknown (dry run)
    else sync_operating_files "$ref" || rc=$?; fi
  fi
  [ "$rc" != 10 ] || NEWSLETTER_SKRIPTE_GEWECHSELT=1 exec "$BASH" "$BASE/update.sh" ${AUFRUF[@]+"${AUFRUF[@]}"}
  [ "$rc" = 0 ] || exit "$rc"
fi
# The script of the previous release made the switch: let the new one finish it (no second fetch).
if [ -n "${NEWSLETTER_SKRIPTE_GEWECHSELT:-}" ] && [ "$(kanal)" = stable ]; then
  sync_operating_files "" >/dev/null 2>&1 || true
fi
run() { if [ "$DRY" = 1 ]; then trocken "$*"; else "$@"; fi; }
confirm() { [ "$DRY" = 1 ] || ui_yesno Bestätigen "$1" || fail "abgebrochen"; }
# Schlüssel der Mailserver-Passwörter: fehlt die Zeile in der .env, wird er einmal erzeugt.
# Nie ersetzen: ein neuer Schlüssel macht die gespeicherten Passwörter unlesbar.
schluessel_sicherstellen() {
  ! grep -q '^NEWSLETTER_ENCRYPTION_KEY=.' "$ENV_FILE" || return 0
  step "NEWSLETTER_ENCRYPTION_KEY fehlt in $ENV_FILE: wird einmal erzeugt"
  if [ "$DRY" = 1 ]; then trocken "Schlüssel erzeugen und eintragen"; return 0; fi
  local wert; wert="$(neuer_schluessel)"
  set_env NEWSLETTER_ENCRYPTION_KEY "$wert"
  schluessel_ablegen "$(dirname "$ENV_FILE")" NEWSLETTER_ENCRYPTION_KEY "$wert"
}
wechsel_fertig() { # die App ist bereit, hat also beim Start mit dem neuen Schlüssel neu verschlüsselt
  [ "$DRY" != 1 ] && grep -q '^NEWSLETTER_ENCRYPTION_KEY_OLD=.' "$ENV_FILE" || return 0
  set_env NEWSLETTER_ENCRYPTION_KEY_OLD ""
  echo "    Schlüsselwechsel fertig."
}
nicht_ausgerollt() { # nach gescheitertem pull oder up: an .env hat sich nichts am Stand geändert
  fail "Abgebrochen (Meldung von Docker oben). In $ENV_FILE steht weiter ${CUR:-kein Stand}: Ursache beheben, dann erneut ausführen."
}

# Runner for preflight (lib.sh). Compose needs the key variable for every command; the check itself does not use it,
# and .env stays untouched.
compose_preflight() { # pull|run
  local tag="${PREFLIGHT_REF##*:}" key="${NEWSLETTER_ENCRYPTION_KEY:-preflight-only}"
  if [ "$1" = pull ]; then
    [ "$NO_PULL" != 1 ] || return 0
    local out # progress only matters when it fails
    out="$(NEWSLETTER_IMAGE_TAG="$tag" NEWSLETTER_ENCRYPTION_KEY="$key" C pull -q app 2>&1)" || { printf '%s\n' "$out" >&2; return 1; }
  else
    PREFLIGHT_LOG="$(NEWSLETTER_IMAGE_TAG="$tag" NEWSLETTER_ENCRYPTION_KEY="$key" C run --rm -T --no-deps app access preflight 2>&1)"
  fi
}

if [ "$REDEPLOY" = 1 ]; then
  { [ "$ROLLBACK" = 0 ] && [ -z "$TAG" ]; } || fail "--redeploy nimmt weder --tag noch --rollback"
  fest "$CUR" || fail "kein fester NEWSLETTER_IMAGE_TAG in $ENV_FILE: erst installieren (setup.sh bzw. update.sh --tag)"
  step "Neu starten: $IMAGE:$CUR mit den Werten aus $ENV_FILE (ohne Migration, ohne Sicherung)"
  confirm "App mit den aktuellen Werten neu starten?"
  schluessel_sicherstellen
  run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d
  compose_bereit
  wechsel_fertig
  step "fertig: $CUR mit den Werten aus $ENV_FILE"
  exit 0
fi

if [ "$ROLLBACK" = 1 ]; then
  rueckweg_ziel
  step "Rückweg: $IMAGE:${CUR:-?} -> $IMAGE:$PREV (das Datenbankschema wird nicht zurückgesetzt)"
  confirm "Zurück auf $PREV?"
  schluessel_sicherstellen
  if [ "$DRY" = 1 ]; then trocken "prüfen: trennt $PREV die Kunden? Sonst nur bei genau einem Kunden"
  elif trennung_entfaellt "$IMAGE:$PREV" "$IMAGE:$CUR"; then
    bericht="$(C run --rm -T -e RUST_LOG=info app migrate 2>&1)" || true  # die Zahl steht vor jeder Migration da
    kunden_sperre "$(kunden_aus_bericht <<<"$bericht")" "$PREV"
  fi
  # Das ältere Abbild kennt neuere Migrationen nicht und würde sonst nicht starten (docs/deploy-anleitung.md).
  export NEWSLETTER_MIGRATE_ON_START=aus NEWSLETTER_IMAGE_TAG="$PREV"
  run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d app || nicht_ausgerollt
  set_env NEWSLETTER_MIGRATE_ON_START aus
  stand_merken "$PREV" "$CUR"
  compose_bereit
  step "fertig (Rückweg auf $PREV)"
  exit 0
fi

ziel_tag
if [ "$TAG" = "$CUR" ]; then
  echo "läuft bereits auf $TAG, nichts zu tun"
  offer_cleanup "$ENV_FILE" "$BASE/settings.sh"
  exit 0
fi
if [ -z "$CUR" ]; then
  step "Installation: $IMAGE:$TAG"
  FRAGE="$IMAGE:$TAG installieren und starten?"
else
  step "Update $IMAGE:$CUR -> $IMAGE:$TAG"
  was_ist_neu "$IMAGE" "$TAG" "$CUR"
  FRAGE="Update $IMAGE:$CUR -> $TAG ausführen?"
fi
preflight compose_preflight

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
vorgaenger_bei_update "$TAG"
export NEWSLETTER_IMAGE_TAG="$TAG"
MIGRATIONEN_AN=0 # nach einem Rückweg stehen sie auf „aus“; ein Update braucht sie wieder
if grep -qx 'NEWSLETTER_MIGRATE_ON_START=aus' "$ENV_FILE"; then MIGRATIONEN_AN=1; export NEWSLETTER_MIGRATE_ON_START=an; fi
if [ -z "$CUR" ]; then step "Abbild ziehen und App starten"; else step "Abbild ziehen und App ersetzen (kurze Unterbrechung)"; fi
[ "$NO_PULL" = 1 ] || run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" pull app || nicht_ausgerollt
# Migrate while the old app still runs: a migration that refuses (e.g. the preflight before rights move to roles)
# leaves the installation on its old state.
[ -z "$CUR" ] || run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" run --rm -T app migrate || nicht_ausgerollt
run docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" up -d || nicht_ausgerollt
# Ab hier läuft der neue Container, auch wenn er nicht gesund meldet: --rollback führt auf den Vorgänger.
[ "$MIGRATIONEN_AN" = 0 ] || set_env NEWSLETTER_MIGRATE_ON_START an
stand_merken "$TAG" "$VORGAENGER"
compose_bereit
wechsel_fertig
step "fertig: $TAG ($RUECKWEG)"
offer_cleanup "$ENV_FILE" "$BASE/settings.sh"
