#!/usr/bin/env bash
# Erstinstallation mit Docker Compose (ein Server, eigene MariaDB im Compose-Projekt): legt .env (Modus 0600) mit
# erzeugten Datenbank-Passwörtern an, startet alles mit update.sh und legt auf Wunsch die erste Person mit Zugang an.
# Höchstens drei Fragen (Terminal-Oberfläche wie im Swarm): Adresse, Postausgang, erste Person mit Zugang. Alles andere hat einen
# Standard; der Absender wird nach der Anmeldung in der Verwaltung gepflegt, weitere Werte mit deploy/compose/settings.sh.
# Eine vorhandene .env wird nie überschrieben.
#
# Aufruf: deploy/compose/setup.sh [Optionen]
#   --domain NAME | --public-url URL   öffentliche Adresse (Pflicht; Name allein ergibt https://NAME)
#   --smtp-host HOST --smtp-port PORT --smtp-tls required|wrapper|none --smtp-user NAME
#                              Postausgang (ohne --smtp-host: noch nicht eingerichtet)
#   --smtp-password-file DATEI Passwort des Postausgangs (sonst verdeckte Abfrage)
#   --smtp-from ADRESSE        Absenderadresse (Standard newsletter@<Domain>)
#   --sender-name TEXT         Absendername (Standard der Vorlage; später in der Verwaltung änderbar)
#   --port PORT                lokaler Port für den TLS-Proxy (Standard 8080, nur 127.0.0.1)
#   --report-to / --test-addresses / --trusted-proxies / --backup-command   wie im Swarm (deploy/swarm/setup.sh --help)
#   --tag TAG                  Stand (sha-<kurz> oder 1.2.3; Standard: der Build hinter latest)
#   --admin-email ADRESSE --admin-name NAME   erste Person mit Zugang anlegen
#   --env-file DATEI           Ziel (Standard: .env im Projektordner)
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
EINR_SMTP_TIPP="Zum Ausprobieren: mailpit (fängt alle Mails ab, stellt nichts zu)."
ROOT="$SETTINGS_ROOT"
TEMPLATE="$ROOT/.env.example"
declare -A WERT=()
ZIEL="$ROOT/.env" TAG="" DRY=0 YES=0 NO_DEPLOY=0 SMTP_PW_FILE="" ADMIN_EMAIL="" ADMIN_NAME="" EINR_VON=3
while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --sender-name) WERT[NEWSLETTER_SENDER_NAME]="$wert" ;;
    --smtp-from) WERT[SMTP_FROM]="$wert" ;;
    --smtp-host) WERT[SMTP_HOST]="$wert" ;;
    --smtp-port) WERT[SMTP_PORT]="$wert" ;;
    --smtp-tls) WERT[SMTP_TLS]="$wert" ;;
    --smtp-user) WERT[SMTP_USER]="$wert" ;;
    --report-to) WERT[NEWSLETTER_REPORT_TO]="$wert" ;;
    --test-addresses) WERT[NEWSLETTER_MCP_TEST_ADDRESSES]="$wert" ;;
    --trusted-proxies) WERT[NEWSLETTER_TRUSTED_PROXIES]="$wert" ;;
    --port) WERT[NEWSLETTER_PORT]="$wert" ;;
    --backup-command) WERT[NEWSLETTER_BACKUP_COMMAND]="$wert" ;;
    --smtp-password-file) SMTP_PW_FILE="$wert" ;;
    --tag) TAG="$wert" ;;
    --admin-email) ADMIN_EMAIL="$wert" ;;
    --admin-name) ADMIN_NAME="$wert" ;;
    --env-file) ZIEL="$wert" ;;
    --no-deploy|--dry-run|--yes|--no-tui|--no-color|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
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
TMPD="$(mktemp -d)"
trap 'cleanup; rm -rf "$TMPD"' EXIT
T_DEF[NEWSLETTER_SENDER_NAME]="$(sed -n 's/^NEWSLETTER_SENDER_NAME=//p' "$TEMPLATE" | head -1)"

# ---------------------------------------------------------------- Angaben (höchstens drei Fragen, siehe lib.sh)
if [ "$YES" = 0 ]; then
  ui_msg "Newsletter einrichten" "Drei kurze Fragen: Adresse, Postausgang, erste Person mit Zugang."$'\n\n'"Die Datenbank richtet Compose selbst ein (Passwörter werden erzeugt). Den Absender pflegen Sie nach der Anmeldung in der Verwaltung."
fi
einr_adresse
einr_absenderadresse
einr_smtp
einr_flags_pruefen
einr_verwalter
SMTP_PW=""
if [ -n "${WERT[SMTP_USER]-}" ]; then
  if [ -n "$SMTP_PW_FILE" ]; then [ -r "$SMTP_PW_FILE" ] || fail "Passwortdatei $SMTP_PW_FILE nicht lesbar"; SMTP_PW="$(tr -d '\r\n' < "$SMTP_PW_FILE")"
  else
    [ "$YES" = 0 ] || fail "Passwort des Postausgangs: --smtp-password-file fehlt"
    SMTP_PW="$SMTP_PW_VORAB"
  fi
  [ -n "$SMTP_PW" ] || fail "Passwort des Postausgangs ist leer"
fi
zufall() { od -An -N24 -tx1 /dev/urandom | tr -d ' \n'; }

# ---------------------------------------------------------------- .env aus der Vorlage bauen und prüfen
ENV_FILE="$TMPD/env"
cp "$TEMPLATE" "$ENV_FILE"; chmod 600 "$ENV_FILE"
env_load
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi
# Compose kennt keine Docker-Secrets: die Geheimnisse stehen in der .env (Modus 0600), nie im Repo.
for i in "${!NEW_LINES[@]}"; do
  case "${NEW_LINES[$i]}" in
    MARIADB_PASSWORD=*|MARIADB_ROOT_PASSWORD=*) [ "$DRY" = 1 ] && NEW_LINES[i]="${NEW_LINES[$i]%%=*}=***" || NEW_LINES[i]="${NEW_LINES[$i]%%=*}=$(zufall)" ;;
    SMTP_PASS=*) [ -z "$SMTP_PW" ] || { [ "$DRY" = 1 ] && NEW_LINES[i]="SMTP_PASS=***" || NEW_LINES[i]="SMTP_PASS=$(quote_value "$SMTP_PW")"; } ;;
  esac
done

step "Erstinstallation Compose in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_SENDER_NAME SMTP_FROM SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USER NEWSLETTER_PORT; do
  printf '    %-30s %s\n' "$k" "$(show_val "$k" "${WERT[$k]-${ENV_VAL[$k]-}}")"
done
echo "    Datenbank:   eigene MariaDB im Projekt, Passwörter werden erzeugt"
UPDATE=("$BASE/update.sh")
if [ "$DRY" = 1 ]; then
  trocken "$ZIEL schreiben (Modus 0600)"
  [ "$NO_DEPLOY" = 1 ] && { step "fertig (Trockenlauf, ohne Ausrollen)"; exit 0; }
  "${UPDATE[@]}" --env-file "$ENV_FILE" --dry-run --skip-backup ${TAG:+--tag "$TAG"}
  step "fertig (Trockenlauf): nichts angelegt"; exit 0
fi
if [ "$YES" = 0 ]; then
  if [ "$NO_DEPLOY" = 1 ]; then ui_yesno Anlegen ".env jetzt anlegen?" || fail "abgebrochen"
  else ui_yesno Anlegen ".env anlegen und gleich starten (update.sh)?" || fail "abgebrochen"; fi
fi
write_atomic "$ZIEL"
ok "$ZIEL angelegt (Modus 0600)"
proxy_ziel() { # der Port steht in der erzeugten .env (auch wenn er aus der Umgebung kam), sonst gilt der Standard
  local port; port="$(sed -n 's/^NEWSLETTER_PORT=//p' "$ZIEL" | tail -1)"; port="${port//[\"\']/}"
  hinweis "TLS-Proxy des Servers: auf http://127.0.0.1:${port:-${WERT[NEWSLETTER_PORT]:-8080}} leiten (deploy/proxy/nginx.conf.example)."
}
if [ "$NO_DEPLOY" = 1 ]; then
  step "fertig ohne Starten. Weiter mit: deploy/compose/update.sh --dry-run${TAG:+ --tag $TAG}, danach ohne --dry-run"
  exit 0
fi
"${UPDATE[@]}" --env-file "$ZIEL" --skip-backup --yes ${TAG:+--tag "$TAG"}
if [ -n "$ADMIN_EMAIL" ]; then
  "$BASE/admin.sh" anlegen --email "$ADMIN_EMAIL" --name "$ADMIN_NAME" --env-file "$ZIEL"
else
  echo "Nächster Schritt: erste Person mit Zugang anlegen: deploy/compose/admin.sh anlegen --email <adresse> --name \"<name>\""
fi
proxy_ziel
echo "Prüfen: deploy/compose/healthcheck.sh   Sichern: deploy/compose/backup.sh   Werte: deploy/compose/settings.sh"
