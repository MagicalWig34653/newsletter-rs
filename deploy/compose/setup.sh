#!/usr/bin/env bash
# Erstinstallation mit Docker Compose (ein Server, eigene MariaDB im Compose-Projekt): legt .env (Modus 0600) mit
# erzeugten Datenbank-Passwörtern an, startet alles mit update.sh und legt auf Wunsch die erste Person mit Zugang an.
# Zwei Fragen (Terminal-Oberfläche wie im Swarm): Adresse, erste Person mit Zugang. Alles andere hat einen Standard.
# Postausgang und Absender richtet man nach der Anmeldung in der Verwaltung unter \"Mailserver\" ein; bis dahin gehen
# keine Mails hinaus. Weitere Werte: deploy/compose/settings.sh.
# Eine vorhandene .env wird nie überschrieben.
#
# Aufruf: deploy/compose/setup.sh [Optionen]
#   --domain NAME | --public-url URL   öffentliche Adresse (Pflicht; Name allein ergibt https://NAME)
#   --port PORT                lokaler Port für den TLS-Proxy (Standard 8080, nur 127.0.0.1)
#   --backup-command BEFEHL    Sicherung vor jedem Update (NEWSLETTER_BACKUP_COMMAND)
# Empfänger der Versandberichte, Prüfadressen und zusätzliche Proxys pflegt man nur in der Verwaltung.
#   --tag TAG                  Stand (sha-<kurz> oder 1.2.3; Standard: der Build hinter latest)
#   --admin-email ADRESSE --admin-name NAME   erste Person mit Zugang anlegen
#   --env-file DATEI           Ziel (Standard: .env im Projektordner)
#   --daily-backup            jede Nacht sichern (scripts/daily-backup.sh, braucht root; im Dialog Rückfrage)
#   --no-deploy                nur .env anlegen
#   --dry-run                  alles zeigen, nichts ändern
#   --yes                      nicht nachfragen (für CI und Skripte; Pflichtangaben als Optionen)
#   --no-tui                   Fragen als Zeile statt als Dialog
#   --no-color                 ohne Farben (auch NO_COLOR=1)
set -euo pipefail
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$BASE/../swarm/lib.sh"
export SETTINGS_MODE=compose
# shellcheck source=deploy/swarm/settings.sh
source "$BASE/../swarm/settings.sh"
ui_backtitle() { echo "Newsletter einrichten"; }
ROOT="$SETTINGS_ROOT"
TEMPLATE="$ROOT/.env.example"
declare -A WERT=()
ZIEL="$ROOT/.env" TAG="" DRY=0 YES=0 NO_DEPLOY=0 ADMIN_EMAIL="" ADMIN_NAME="" EINR_VON=2 DAILY_BACKUP=0
AUFRUF=("$@") # für den Trockenlauf aus der Übersicht
while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --report-to|--test-addresses|--trusted-proxies) option_entfallen "$1" ;;
    --port) WERT[NEWSLETTER_PORT]="$wert" ;;
    --backup-command) WERT[NEWSLETTER_BACKUP_COMMAND]="$wert" ;;
    --tag) TAG="$wert" ;;
    --admin-email) ADMIN_EMAIL="$wert" ;;
    --admin-name) ADMIN_NAME="$wert" ;;
    --env-file) ZIEL="$wert" ;;
    --daily-backup|--no-deploy|--dry-run|--yes|--no-tui|--no-color|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
    --daily-backup) DAILY_BACKUP=1; shift ;;
    --no-deploy) NO_DEPLOY=1; shift ;;
    --dry-run) DRY=1; shift ;;
    --yes) YES=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) [ $# -ge 2 ] || fail "Wert fehlt für $1"; shift 2 ;;
  esac
done
[[ $ZIEL == /* ]] || ZIEL="$PWD/$ZIEL"
if [ "$YES" = 0 ] && ! [ -t 0 ] && [ "${NEWSLETTER_UI:-auto}" = auto ]; then fail "ohne Terminal nur mit --yes (alle Pflichtangaben als Optionen)"; fi
command -v docker >/dev/null || fail "docker fehlt"
docker compose version >/dev/null 2>&1 || fail "docker compose fehlt (Docker Compose v2)"
[ -r "$TEMPLATE" ] || fail "Vorlage $TEMPLATE fehlt (Projektordner ist der Checkout des Branches deploy)"
[ ! -e "$ZIEL" ] || fail "$ZIEL gibt es schon; nichts überschrieben. Werte ändern: deploy/compose/settings.sh, ausrollen: deploy/compose/update.sh"
load_tables
[ "$DRY$NO_DEPLOY" != 00 ] || [ -n "$TAG" ] || release_before_setup "${WERT[NEWSLETTER_RELEASE_CHANNEL]-}"
TMPD="$(mktemp -d)"
trap 'cleanup; rm -rf "$TMPD"' EXIT
# ---------------------------------------------------------------- Angaben (zwei Fragen, siehe lib.sh)
if [ "$YES" = 0 ]; then
  ui_msg "Newsletter einrichten" "Zwei kurze Fragen: Adresse, erste Person mit Zugang."$'\n\n'"Die Datenbank richtet Compose selbst ein (Passwörter werden erzeugt). Postausgang und Absender richten Sie nach der Anmeldung in der Verwaltung unter \"Mailserver\" ein."
fi
einr_adresse
einr_flags_pruefen
einr_verwalter
trockenlauf_optionen() { # Aufruf von eben, die Angaben der Übersicht gelten (spätere Option gewinnt)
  TL=("$BASE/setup.sh" ${AUFRUF[@]+"${AUFRUF[@]}"} --public-url "${WERT[NEWSLETTER_PUBLIC_URL]}")
  [ -z "$ADMIN_EMAIL" ] || TL+=(--admin-email "$ADMIN_EMAIL" --admin-name "$ADMIN_NAME")
}
[ "$YES" = 1 ] || einr_uebersicht Adresse Zugang
zufall() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }

# ---------------------------------------------------------------- .env aus der Vorlage bauen und prüfen
ENV_FILE="$TMPD/env"
cp "$TEMPLATE" "$ENV_FILE"; chmod 600 "$ENV_FILE"
env_load
# Use the Docker server architecture when it differs from the template default.
case "$(docker version --format '{{.Server.Arch}}' 2>/dev/null || true)" in
  arm64|aarch64) WERT[NEWSLETTER_PLATFORM]=linux/arm64 ;;
esac
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi
# Compose kennt keine Docker-Secrets: die Geheimnisse stehen in der .env (Modus 0600), nie im Repo.
for i in "${!NEW_LINES[@]}"; do
  case "${NEW_LINES[$i]}" in
    MARIADB_PASSWORD=*|MARIADB_ROOT_PASSWORD=*|"# MARIADB_PASSWORD="|"# MARIADB_ROOT_PASSWORD=") k="${NEW_LINES[$i]#\# }" k="${k%%=*}"; [ "$DRY" = 1 ] && NEW_LINES[i]="$k=***" || NEW_LINES[i]="$k=$(zufall)" ;;
    NEWSLETTER_ENCRYPTION_KEY=*|"# NEWSLETTER_ENCRYPTION_KEY=") [ "$DRY" = 1 ] && NEW_LINES[i]="NEWSLETTER_ENCRYPTION_KEY=***" || NEW_LINES[i]="NEWSLETTER_ENCRYPTION_KEY=$(neuer_schluessel)" ;;
  esac
done

step "Erstinstallation Compose in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_PORT; do
  printf '    %-30s %s\n' "$k" "$(show_val "$k" "${WERT[$k]-${ENV_VAL[$k]-}}")"
done
echo "    Datenbank:   eigene MariaDB im Projekt, Passwörter werden erzeugt"
echo "    Schlüssel:   für die Geheimnisse in der Datenbank, wird erzeugt (NEWSLETTER_ENCRYPTION_KEY, nie ändern)"
UPDATE=("$BASE/update.sh")
if [ "$DRY" = 1 ]; then
  trocken "$ZIEL schreiben (Modus 0600)"
  [ "$DAILY_BACKUP" = 0 ] || trocken "tägliche Sicherung einrichten (scripts/daily-backup.sh --compose)"
  [ "$NO_DEPLOY" = 1 ] && { step "fertig (Trockenlauf, ohne Ausrollen)"; exit 0; }
  "${UPDATE[@]}" --env-file "$ENV_FILE" --dry-run --skip-backup ${TAG:+--tag "$TAG"}
  step "fertig (Trockenlauf): nichts angelegt"; exit 0
fi
if [ "$YES" = 0 ]; then
  if [ "$NO_DEPLOY" = 1 ]; then ui_yesno Anlegen ".env jetzt anlegen?" || abbruch
  else ui_yesno Anlegen ".env anlegen und gleich starten (update.sh)?" || abbruch; fi
fi
write_atomic "$ZIEL"
ok "$ZIEL angelegt (Modus 0600)"
schluessel_ablegen "$(dirname "$ZIEL")" NEWSLETTER_ENCRYPTION_KEY "$(env_wert NEWSLETTER_ENCRYPTION_KEY "$ZIEL")"
proxy_ziel() { # der Port steht in der erzeugten .env (auch wenn er aus der Umgebung kam), sonst gilt der Standard
  local port; port="$(env_wert NEWSLETTER_PORT "$ZIEL")"
  local public_url="${WERT[NEWSLETTER_PUBLIC_URL]}" config_path; config_path="$(dirname "$ZIEL")/proxy-nginx.conf"
  port="${port:-${WERT[NEWSLETTER_PORT]:-8080}}"
  hinweis "TLS-Proxy des Servers: auf http://127.0.0.1:$port leiten."
  if write_nginx_config "$config_path" "$public_url" "$port"; then hinweis "Fertige nginx-Datei: $config_path (Zertifikatspfade prüfen)."; fi
  print_zoraxy_settings "$public_url" "$port"
}
if [ "$NO_DEPLOY" = 1 ]; then
  step "fertig ohne Starten. Weiter mit: deploy/compose/update.sh --dry-run${TAG:+ --tag $TAG}, danach ohne --dry-run"
  offer_daily_backup "$ROOT" "$ZIEL" 1
  exit 0
fi
"${UPDATE[@]}" --env-file "$ZIEL" --skip-backup --yes ${TAG:+--tag "$TAG"}
if [ -n "$ADMIN_EMAIL" ]; then
  "$BASE/admin.sh" anlegen --email "$ADMIN_EMAIL" --name "$ADMIN_NAME" --env-file "$ZIEL"
  hinweis "Danach unter \"Mailserver\" den Postausgang mit Absender einrichten; bis dahin gehen keine Mails hinaus."
else
  echo "Nächster Schritt: erste Person mit Zugang anlegen: deploy/compose/admin.sh anlegen --email <adresse> --name \"<name>\""
fi
offer_daily_backup "$ROOT" "$ZIEL" 1
proxy_ziel
echo "Prüfen: deploy/compose/healthcheck.sh   Sichern: deploy/compose/backup.sh   Werte: deploy/compose/settings.sh"
