#!/usr/bin/env bash
# Erstinstallation des Newsletters auf einem Swarm-Manager: legt .env (Modus 0600) und die Docker-Secrets
# <STACK>_db_password, <STACK>_encryption_key, <STACK>_website_key und <STACK>_turnstile_secret an, zeigt den Trockenlauf von update.sh und rollt dann mit update.sh aus.
# Gefragt wird nur die Technik (Datenbank, Port, Adresse, Schlüssel, erster Verwalter). Mailserver und Absender richtet
# der erste Verwalter danach in der Verwaltung unter \"Mailserver\" ein; bis dahin gehen keine Mails hinaus.
# Kein vorhandenes Docker-Netz nötig (wie Todolino): der Stack bringt sein Netz mit und veröffentlicht die App auf
# einem Host-Port; der TLS-Proxy des Servers leitet auf http://127.0.0.1:<Port>.
# Fehlende Angaben fragt das Skript ab (Passwörter verdeckt); mit --yes läuft es ohne Rückfrage, dann müssen alle
# Pflichtangaben als Option kommen. Eine vorhandene .env bleibt ohne --reconfigure unangetastet, vorhandene Secrets immer.
# Vor dem Anlegen prüft es die Anmeldung an der Datenbank (select 1), wie die Einrichtung von Todolino.
# Später ändern: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update, Rückweg).
# Empfänger der Versandberichte, Prüfadressen und zusätzliche Proxys pflegt man nur in der Verwaltung.
#
# Aufruf: deploy/swarm/setup.sh [Optionen]
#   --public-url URL           öffentliche Adresse, z. B. https://newsletter.example.test           (Pflicht; auch --domain
#                              mit nur dem Namen, dann https://)
#   --port PORT                Host-Port für den TLS-Proxy des Servers (Standard 38090)
#   --preferred-node NODE      bevorzugter Swarm-Node (Name aus docker node ls; im Dialog zur Auswahl): dort läuft ein eigener
#                              Dienst mit eigenem Port, der allgemeine Dienst bleibt auf den übrigen Nodes als Ersatz.
#                              Im TLS-Proxy: bevorzugter Port zuerst, allgemeiner Port nur als Ersatz (backup). Standard: keiner
#   --replicas N               Zahl der Replikas des allgemeinen Dienstes (Standard 1)
#   --preferred-replicas N     Zahl der Replikas des bevorzugten Dienstes (Standard 1; nur mit --preferred-node)
#   --preferred-port PORT      Host-Port des bevorzugten Dienstes (Standard 38091; nur mit --preferred-node)
#   --db-host HOST             MariaDB-Server                                                        (Pflicht)
#   --db-port PORT             Standard 3306
#   --db-name NAME             Standard newsletter
#   --db-user NAME             Standard newsletter
#   --db-password-secret NAME  Name des Swarm-Secrets für das DB-Passwort (Standard <STACK>_db_password; ein vorhandenes
#                              Secret bleibt unverändert)
#   --db-password-file DATEI   Passwort des DB-Benutzers (sonst verdeckte Abfrage)
#   --db-admin-user NAME       Datenbank und Benutzer selbst anlegen, mit diesem Verwalter-Zugang (z. B. root); das
#   --db-admin-password-file DATEI  Passwort des Benutzers wird erzeugt, der Verwalter-Zugang nicht gespeichert
#   --firewall                 den Port nach außen sperren (deploy/swarm/firewall.sh, braucht root; im Dialog Rückfrage)
#   --skip-checks              die Datenbank vor dem Anlegen nicht prüfen
#   --encryption-key-file DATEI  Schlüssel für die Mailserver-Passwörter (Base64, 32 Byte); Standard: neu erzeugt mit
#                              openssl rand -base64 32. Nur angeben, um einen vorhandenen Schlüssel zu übernehmen.
#   --website-key-file DATEI   Schlüssel der Website-Anbindung (PHP-Bibliothek, mind. 32 Zeichen; openssl rand -hex 32)
#   --turnstile-secret-file DATEI  geheimer Turnstile-Schlüssel der Website (nur zusammen mit --website-key-file;
#                              ohne beide ist die Website-Anbindung aus). Ohne --website-key-file erzeugt setup.sh den
#                              Website-Schlüssel selbst und legt ihn in schluessel-sichern.txt (0600) ab
#   --backup-command BEFEHL    Sicherung vor jedem Update (NEWSLETTER_BACKUP_COMMAND)
#   --stack NAME               Stackname (Standard newsletter)
#   --tag TAG                  Stand für update.sh (sha-<kurz> oder 1.2.3; Standard: der Build hinter latest)
#   --admin-email ADRESSE      nach dem Ausrollen die erste Person mit Zugang anlegen (mit --admin-name)
#   --admin-name NAME
#   --env-file DATEI           Ziel der Env-Datei (Standard: .env im Projektordner)
#   --keep-secrets             vorhandene Secrets benutzen statt abzubrechen (z. B. nach einem abgebrochenen Lauf)
#   --no-deploy                nur .env und Secrets anlegen, nicht ausrollen
#   --dry-run                  alles zeigen, nichts ändern
#   --yes                      nicht nachfragen (für CI und Skripte)
#   --non-interactive          wie --yes: nie fragen; Angaben aus Optionen, --answers-file, SETUP_<KEY> und Standards
#   --answers-file DATEI       Zeilen KEY=WERT (Namen wie in .env, dazu DB_PASSWORD bzw. DB_PASSWORD_FILE,
#                              NEWSLETTER_ENCRYPTION_KEY, NEWSLETTER_WEBSITE_KEY, NEWSLETTER_TURNSTILE_SECRET, ADMIN_EMAIL,
#                              ADMIN_NAME); wird nur gelesen, nie ausgeführt. Rang: Option, Datei, SETUP_<KEY>, Standard
#   --reconfigure              vorhandene .env als Ausgangspunkt: genannte Werte ersetzen, Stand und Secrets bleiben,
#                              danach update.sh --redeploy
#   --swarm-init               ist kein Swarm aktiv: „docker swarm init“ ausführen
#   --no-tui                   Fragen als Zeile statt als Dialog (whiptail/dialog)
#   --no-color                 ohne Farben (auch NO_COLOR=1)
set -euo pipefail
SETUP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Prüfung, Quotierung und Schreiben der .env teilt sich setup.sh mit settings.sh (eine Tabelle, eine Prüfung).
# shellcheck source=deploy/swarm/lib.sh
source "$SETUP_DIR/lib.sh"
# shellcheck source=deploy/swarm/settings.sh
source "$SETUP_DIR/settings.sh"
ui_backtitle() { echo "Newsletter einrichten"; }
ROOT="$SETTINGS_ROOT"
TEMPLATE="$ROOT/.env.example"


declare -A WERT=()
ZIEL="$ROOT/.env" STACK_NAME="" TAG="" DRY=0 YES=0 NO_DEPLOY=0 KEEP=0
DB_HOST="" DB_PORT="" DB_NAME="" DB_USER="" DB_SECRET="" DB_PW_FILE="" SKIP_CHECKS=0 ENC_FILE=""
WEB_KEY_FILE="" TS_FILE=""
ADMIN_EMAIL="" ADMIN_NAME=""
DB_ADMIN="" DB_ADMIN_FILE="" DB_ADMIN_PW="" DB_PASSWORD_GENERATED="" FIREWALL=0
ANTWORTEN="" RECONFIGURE=0 SWARM_INIT=0 ANTW_PW="" ANTW_ENC="" ANTW_WEB="" ANTW_TS=""

AUFRUF=("$@") # für den Trockenlauf aus der Übersicht
while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --report-to|--test-addresses|--trusted-proxies) option_entfallen "$1" ;;
    --preferred-node) WERT[NEWSLETTER_BEVORZUGTER_NODE]="$wert" ;;
    --replicas) WERT[NEWSLETTER_REPLICAS]="$wert" ;;
    --preferred-replicas) WERT[NEWSLETTER_BEVORZUGT_REPLICAS]="$wert" ;;
    --preferred-port) WERT[NEWSLETTER_BEVORZUGT_PORT]="$wert" ;;
    --port) WERT[NEWSLETTER_SWARM_PORT]="$wert" ;;
    --backup-command) WERT[NEWSLETTER_BACKUP_COMMAND]="$wert" ;;
    --stack) STACK_NAME="$wert" ;;
    --encryption-key-file) ENC_FILE="$wert" ;;
    --db-host) DB_HOST="$wert" ;;
    --db-port) DB_PORT="$wert" ;;
    --db-name) DB_NAME="$wert" ;;
    --db-user) DB_USER="$wert" ;;
    --db-password-secret) DB_SECRET="$wert" ;;
    --db-password-file) DB_PW_FILE="$wert" ;;
    --db-admin-user) DB_ADMIN="$wert" ;;
    --db-admin-password-file) DB_ADMIN_FILE="$wert" ;;
    --website-key-file) WEB_KEY_FILE="$wert" ;;
    --turnstile-secret-file) TS_FILE="$wert" ;;
    --tag) TAG="$wert" ;;
    --admin-email) ADMIN_EMAIL="$wert" ;;
    --admin-name) ADMIN_NAME="$wert" ;;
    --env-file) ZIEL="$wert" ;;
    --answers-file) ANTWORTEN="$wert" ;;
    --keep-secrets|--firewall|--skip-checks|--no-deploy|--dry-run|--yes|--non-interactive|--reconfigure|--swarm-init|--no-tui|--no-color|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
    --keep-secrets) KEEP=1; shift ;;
    --firewall) FIREWALL=1; shift ;;
    --skip-checks) SKIP_CHECKS=1; shift ;;
    --no-deploy) NO_DEPLOY=1; shift ;;
    --dry-run) DRY=1; shift ;;
    --yes|--non-interactive) YES=1; shift ;;
    --reconfigure) RECONFIGURE=1; shift ;;
    --swarm-init) SWARM_INIT=1; shift ;;
    --no-tui) NO_TUI=1; shift ;;
    --no-color) NO_COLOR=1; lib_farben; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) [ $# -ge 2 ] || fail "Wert fehlt für $1"; shift 2 ;;
  esac
done
[[ $ZIEL == /* ]] || ZIEL="$PWD/$ZIEL"
if [ "$YES" = 0 ] && ! [ -t 0 ] && [ "${NEWSLETTER_UI:-auto}" = auto ]; then fail "ohne Terminal nur mit --non-interactive bzw. --yes (Angaben als Optionen oder --answers-file)"; fi

load_tables
TMPD="$(mktemp -d)"
cleanup_setup() { cleanup; rm -rf "$TMPD"; }
trap cleanup_setup EXIT

# ---------------------------------------------------------------- Antworten: Optionen vor Datei vor SETUP_<KEY>
antwort() { # KEY WERT QUELLE: setzt nur, was noch nicht gesetzt ist
  case "$1" in
    DB_HOST|DB_PORT|DB_NAME|DB_USER) [ -n "${!1}" ] || printf -v "$1" '%s' "$2" ;;
    DB_PASSWORD_SECRET) DB_SECRET="${DB_SECRET:-$2}" ;;
    DB_PASSWORD) ANTW_PW="${ANTW_PW:-$2}" ;;
    DB_PASSWORD_FILE) DB_PW_FILE="${DB_PW_FILE:-$2}" ;;
    NEWSLETTER_ENCRYPTION_KEY) ANTW_ENC="${ANTW_ENC:-$2}" ;;
    NEWSLETTER_WEBSITE_KEY) ANTW_WEB="${ANTW_WEB:-$2}" ;;
    NEWSLETTER_TURNSTILE_SECRET) ANTW_TS="${ANTW_TS:-$2}" ;;
    STACK) STACK_NAME="${STACK_NAME:-$2}" ;;
    NEWSLETTER_IMAGE_TAG) TAG="${TAG:-$2}" ;;
    ADMIN_EMAIL|ADMIN_NAME) [ -n "${!1}" ] || printf -v "$1" '%s' "$2" ;;
    *)
      if [ -n "${T_GROUP[$1]+x}" ] && ! is_secret "$1"; then [ -n "${WERT[$1]+x}" ] || WERT[$1]="$2"
      else warn "$3: $1 ist keine bekannte Angabe, übergangen"; fi ;;
  esac
}
# shellcheck disable=SC2094  # der Dateiname geht nur in Meldungen
antworten_lesen() { # DATEI: KEY=WERT, nur gelesen, nie ausgeführt
  local zeile wert n=0
  [ -r "$1" ] || fail "Antwortdatei $1 nicht lesbar"
  while IFS= read -r zeile || [ -n "$zeile" ]; do
    zeile="${zeile%$'\r'}" n=$((n + 1))
    [[ $zeile =~ ^[[:space:]]*(#.*)?$ ]] && continue
    [[ $zeile =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]] || fail "$1, Zeile $n: KEY=WERT erwartet"
    wert="${BASH_REMATCH[2]}"
    case "$wert" in \"*\"|\'*\') wert="${wert:1:${#wert}-2}" ;; esac
    [ -z "$wert" ] || antwort "${BASH_REMATCH[1]}" "$wert" "$1"
  done < "$1"
}
[ -z "$ANTWORTEN" ] || antworten_lesen "$ANTWORTEN"
for v in $(compgen -e | grep '^SETUP_[A-Z]' || true); do
  [ "$v" = SETUP_DIR ] || [ -z "${!v}" ] || antwort "${v#SETUP_}" "${!v}" "Umgebung $v"
done

# --reconfigure: die vorhandene .env ist der Ausgangspunkt und liefert die Vorgaben.
declare -A ALT=()
if [ "$RECONFIGURE" = 1 ]; then
  [ -f "$ZIEL" ] || fail "--reconfigure: $ZIEL fehlt (Erstinstallation ohne --reconfigure)"
  ENV_FILE="$ZIEL"; env_load
  for k in "${!ENV_VAL[@]}"; do ALT[$k]="${ENV_VAL[$k]}"; done
  STACK_NAME="${STACK_NAME:-${ALT[STACK]-}}"
  DB_HOST="${DB_HOST:-${ALT[DB_HOST]-}}" DB_PORT="${DB_PORT:-${ALT[DB_PORT]-}}" DB_NAME="${DB_NAME:-${ALT[DB_NAME]-}}"
  DB_USER="${DB_USER:-${ALT[DB_USER]-}}" DB_SECRET="${DB_SECRET:-${ALT[DB_PASSWORD_SECRET]-}}"
  for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_SWARM_PORT NEWSLETTER_BACKUP_COMMAND NEWSLETTER_BEVORZUGTER_NODE \
           NEWSLETTER_REPLICAS NEWSLETTER_BEVORZUGT_REPLICAS NEWSLETTER_BEVORZUGT_PORT; do
    [ -n "${WERT[$k]+x}" ] || [ -z "${ALT[$k]-}" ] || WERT[$k]="${ALT[$k]}"
  done
  KEEP=1
fi

# ---------------------------------------------------------------- Vorprüfungen (lesend, auch im Trockenlauf)
command -v docker >/dev/null || fail "docker fehlt"
[ -r "$TEMPLATE" ] || fail "Vorlage $TEMPLATE fehlt (Projektordner ist der Checkout des Branches deploy)"
[ "$RECONFIGURE" = 1 ] || [ ! -e "$ZIEL" ] ||
  fail "$ZIEL gibt es schon; nichts überschrieben. Neu einrichten: --reconfigure; einzelne Werte: deploy/swarm/settings.sh"
if [ "$(docker info --format '{{.Swarm.LocalNodeState}}' 2>/dev/null || true)" = inactive ]; then
  if [ "$DRY" = 1 ]; then trocken "docker swarm init (kein Swarm aktiv)"
  elif [ "$SWARM_INIT" = 1 ] || { [ "$YES" = 0 ] && ui_yesno Swarm "Kein Swarm aktiv. 'docker swarm init' ausführen (dieser Rechner wird Manager)?" --defaultno; }; then
    docker swarm init >/dev/null || fail "docker swarm init fehlgeschlagen (mehrere Netzwerkkarten? Von Hand: docker swarm init --advertise-addr <IP>)"
    echo "    Swarm eingerichtet (rückgängig: docker swarm leave --force)"
  else fail "kein aktiver Swarm: mit --swarm-init erlauben oder vorher 'docker swarm init' ausführen"; fi
fi
[ "$DRY" = 1 ] || [ "$(docker info --format '{{.Swarm.ControlAvailable}}' 2>/dev/null || true)" = true ] ||
  fail "dieser Rechner ist kein Swarm-Manager (docker swarm init bzw. auf dem Manager ausführen)"

# ---------------------------------------------------------------- Angaben (drei Fragen, siehe lib.sh)
STACK_NAME="${STACK_NAME:-newsletter}"
validate STACK "$STACK_NAME" || fail "--stack $STACK_NAME: $V_ERR"
WERT[STACK]="$STACK_NAME"
if [ "$YES" = 0 ]; then
  ui_msg "Newsletter einrichten" "Drei kurze Fragen: Adresse, Datenbank, erste Person mit Zugang."$'\n\n'"Alles andere bekommt einen Standard. Postausgang und Absender richten Sie nach der Anmeldung in der Verwaltung unter \"Mailserver\" ein; weitere Werte später mit deploy/swarm/settings.sh."
fi
einr_adresse
# Schritt Datenbank, wie Todolino: Host, Port, Name, Benutzer, Name des Secrets und Passwort. Was als Option kam, wird
# nicht gefragt.
db_ok() { # VAR WERT
  V_ERR="Pflichtangabe"
  [ -n "$2" ] || return 1
  case "$1" in
    DB_HOST) validate_text "$2" host ;;
    DB_PORT) V_ERR="Port 1 bis 65535"; [[ $2 =~ ^[0-9]{1,5}$ ]] && [ "$2" -ge 1 ] && [ "$2" -le 65535 ] ;;
    DB_NAME) validate_text "$2" dbident ;;
    DB_USER) V_ERR="Buchstaben, Ziffern, _ . -"; [[ $2 =~ ^[A-Za-z][A-Za-z0-9_.-]{0,79}$ ]] ;;
    DB_SECRET) validate_text "$2" secretname ;;
  esac
}
declare -A DB_FRAGE=()
db_angabe() { # VAR OPTION VORGABE Teil Frage
  local v="${!1}"
  DB_FRAGE[$1]="$5" # die Übersicht fragt beim Ändern mit demselben Wortlaut
  if [ -z "$v" ]; then
    if [ "$YES" = 0 ]; then
      while :; do
        einr_unter "$4"; frage "$3" "$5"; v="$REPLY"
        db_ok "$1" "$v" && break
        ui_msg "Ungültige Eingabe" "$V_ERR"
      done
    else v="$3"; [ -n "$v" ] || fail "$2 fehlt (MariaDB-Server)"; fi
  fi
  db_ok "$1" "$v" || fail "$2 $v: $V_ERR"
  printf -v "$1" '%s' "$v"
}
einr_schritt
db_angabe DB_HOST --db-host "" Server "MariaDB-Server (Host)"$'\n'"Gibt es Datenbank und Benutzer noch nicht, legt setup.sh sie auf Wunsch an."
db_angabe DB_PORT --db-port 3306 Port "Port der MariaDB"
db_angabe DB_NAME --db-name newsletter Datenbank "Name der Datenbank"
db_angabe DB_USER --db-user newsletter Benutzer "Datenbank-Benutzer"
db_angabe DB_SECRET --db-password-secret "${STACK_NAME}_db_password" Secret "Name des Swarm-Secrets für das DB-Passwort"
DB_DA=0 DB_PW=""
db_secret_stand() { # DB_DA: gibt es das Secret schon? Dann bleibt es (wie Todolino).
  DB_DA=0
  docker secret inspect "$DB_SECRET" >/dev/null 2>&1 || return 0
  DB_DA=1
  echo "    Secret $DB_SECRET (Datenbank-Passwort) existiert bereits und bleibt unverändert."
}
db_secret_stand
[ -n "$DB_PW_FILE" ] || [ "$DB_DA" = 1 ] || DB_PW="$ANTW_PW"
if [ -n "$DB_PW_FILE" ]; then # bei vorhandenem Secret nur für die Prüfung: ein Secret ist nicht lesbar
  [ -r "$DB_PW_FILE" ] || fail "Passwortdatei $DB_PW_FILE nicht lesbar"
  DB_PW="$(tr -d '\r' < "$DB_PW_FILE")"
  [ -n "$DB_PW" ] || fail "--db-password-file $DB_PW_FILE ist leer"
elif [ "$DB_DA" = 0 ] && [ -z "$DB_PW" ] && [ -z "$DB_ADMIN" ]; then
  [ "$YES" = 0 ] || fail "Passwort des DB-Benutzers $DB_USER fehlt (--db-password-file oder DB_PASSWORD in --answers-file)"
  einr_unter "Passwort"; passwort_fragen "Passwort des DB-Benutzers $DB_USER"; DB_PW="$PW_NEU"
fi
if [ -n "$DB_ADMIN" ]; then
  [ -r "$DB_ADMIN_FILE" ] || fail "--db-admin-user braucht --db-admin-password-file (lesbare Datei)"
  DB_ADMIN_PW="$(tr -d '\r\n' < "$DB_ADMIN_FILE")"
fi
# Create the database and user. An existing user keeps their password.
database_creation_sql() { # PASSWORD
  printf "CREATE DATABASE IF NOT EXISTS \`%s\`;\nCREATE USER IF NOT EXISTS '%s'@'%%' IDENTIFIED BY '%s';\nGRANT ALL PRIVILEGES ON \`%s\`.* TO '%s'@'%%';\n" \
    "$DB_NAME" "$DB_USER" "$1" "$DB_NAME" "$DB_USER"
}
create_database() {
  local password="$DB_PW" generated="" status=0
  if [ -z "$password" ]; then
    command -v openssl >/dev/null || fail "openssl fehlt (für das Datenbank-Passwort)"
    password="$(openssl rand -hex 24)" || fail "Datenbank-Passwort konnte nicht erzeugt werden"
    generated=1
  fi
  [[ $password != *[\'\\]* ]] || { warn "Das Passwort enthält ' oder \\: Benutzer bitte von Hand anlegen."; return 1; }
  echo "    Datenbank $DB_NAME und Benutzer $DB_USER anlegen (als $DB_ADMIN) ..."
  database_creation_sql "$password" | MYSQL_PWD="$DB_ADMIN_PW" docker run --rm -i -e MYSQL_PWD "$DB_CLIENT_IMAGE" \
    mariadb -h "$DB_HOST" -P "$DB_PORT" -u "$DB_ADMIN" >/dev/null 2>&1 || status=$?
  DB_ADMIN="" DB_ADMIN_PW=""
  [ "$status" = 0 ] || { warn "Datenbank konnte nicht angelegt werden. Prüfen Sie den Verwalter-Zugang und seine Rechte."; return 1; }
  DB_PW="$password" DB_PASSWORD_GENERATED="$generated"
  ok "Datenbank und Benutzer angelegt"
}
einr_flags_pruefen
if [ "$RECONFIGURE" = 0 ] || [ -n "$ADMIN_EMAIL" ]; then einr_verwalter; fi
# Übersicht im Dialog: die Datenbankfelder
declare -A DB_FELD=([DB-Host]=DB_HOST [DB-Port]=DB_PORT [Datenbank]=DB_NAME [DB-Benutzer]=DB_USER [DB-Secret]=DB_SECRET)
db_anzeige() { # FELD
  if [ "$1" != DB-Passwort ]; then local v="${DB_FELD[$1]}"; printf '%s' "${!v}"
  elif [ "$DB_DA" = 1 ]; then printf 'vorhandenes Secret bleibt'
  elif [ -n "$DB_PW_FILE" ]; then printf 'aus Datei'
  elif [ -n "$DB_PW" ]; then printf 'gesetzt'
  else printf 'fehlt'; fi
}
db_passwort_aendern() { # Abbrechen behält den bisherigen Stand
  if [ "$DB_DA" = 1 ]; then ui_msg "DB-Passwort" "Das Secret $DB_SECRET gibt es schon; es bleibt unverändert."; return 0; fi
  while ui_password "Übersicht · DB-Passwort" "Passwort des DB-Benutzers $DB_USER"; do
    if [ -n "$UI_OUT" ]; then DB_PW="$UI_OUT" DB_PW_FILE=""; return 0; fi
    ui_msg "Pflichtangabe" "Das Passwort darf nicht leer sein."
  done
}
db_aendern() { # FELD
  [ "$1" != DB-Passwort ] || { db_passwort_aendern; return 0; }
  local var="${DB_FELD[$1]}"
  while ui_input "Übersicht · $1" "${DB_FRAGE[$var]}" "${!var}"; do
    if ! db_ok "$var" "$UI_OUT"; then ui_msg "Ungültige Eingabe" "$V_ERR"; continue; fi
    printf -v "$var" '%s' "$UI_OUT"
    if [ "$var" = DB_SECRET ]; then
      db_secret_stand >/dev/null
      if [ "$DB_DA" = 1 ]; then [ -n "$DB_PW_FILE" ] || DB_PW="" # ein getipptes Passwort gehört nicht zu diesem Secret
      elif [ -z "$DB_PW" ]; then db_passwort_aendern; fi
    fi
    return 0
  done
}
trockenlauf_optionen() { # Aufruf von eben, die Angaben der Übersicht gelten (spätere Option gewinnt)
  TL=("$SETUP_DIR/setup.sh" ${AUFRUF[@]+"${AUFRUF[@]}"} --public-url "${WERT[NEWSLETTER_PUBLIC_URL]}" --db-host "$DB_HOST"
      --db-port "$DB_PORT" --db-name "$DB_NAME" --db-user "$DB_USER" --db-password-secret "$DB_SECRET")
  [ -z "$ADMIN_EMAIL" ] || TL+=(--admin-email "$ADMIN_EMAIL" --admin-name "$ADMIN_NAME")
  TL+=(--preferred-node "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" --replicas "${WERT[NEWSLETTER_REPLICAS]:-1}"
    --preferred-replicas "${WERT[NEWSLETTER_BEVORZUGT_REPLICAS]:-1}")
  if [ "$DB_DA" = 0 ] && [ -z "$DB_PW_FILE" ]; then # der Trockenlauf meldet sich nirgends an: Platzhalter statt Passwort
    echo platzhalter >"$TMPD/trockenlauf"; TL+=(--db-password-file "$TMPD/trockenlauf")
  fi
}
# Verbindungsprüfung (wie Todolino), vor dem Anlegen. Rückgabe 1 = zurück zur Übersicht (nur im Dialog).
PRUEFEN=""
db_pruefung() {
  step "Verbindungsprüfung"
  if [ "$SKIP_CHECKS" = 1 ] && [ "$DRY" = 0 ] && [ -n "$DB_ADMIN" ] && [ "$DB_DA" = 0 ]; then
    create_database || fail "Einrichtung der Datenbank abgebrochen, keine Newsletter-Konfiguration geschrieben"
  fi
  if [ "$SKIP_CHECKS" = 1 ] || [ "$DRY" = 1 ]; then
    echo "    übersprungen ($([ "$DRY" = 1 ] && echo Trockenlauf || echo --skip-checks))."
    return 0
  fi
  if [ -z "$PRUEFEN" ]; then # nur einmal fragen, nach einer Korrektur wird gleich wieder geprüft
    PRUEFEN=1
    [ "$YES" = 1 ] || ui_yesno Verbindungsprüfung "Datenbank jetzt auf Erreichbarkeit prüfen?" --defaultyes || PRUEFEN=0
  fi
  if [ -n "$DB_ADMIN" ] && [ "$DB_DA" = 0 ]; then
    create_database || { [ "$YES" = 0 ] || fail "Einrichtung der Datenbank abgebrochen, keine Newsletter-Konfiguration geschrieben"; DB_ADMIN=""; return 1; }
  fi
  [ "$PRUEFEN" = 1 ] || return 0
  if [ -z "$DB_PW" ]; then
    echo "    Datenbank: Passwort liegt nur im vorhandenen Secret vor, Anmeldetest übersprungen."
    return 0
  fi
  echo "    Datenbank: $DB_CLIENT_IMAGE Wegwerf-Container, 'select 1' gegen ${DB_HOST}:${DB_PORT}/${DB_NAME} ..."
  local meldung grund
  if meldung="$(MYSQL_PWD="$DB_PW" docker run --rm -e MYSQL_PWD "$DB_CLIENT_IMAGE" \
      mariadb -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USER" -N -e 'select 1' "$DB_NAME" 2>&1 >/dev/null)"; then
    echo "    Datenbank erreichbar, Anmeldung erfolgreich."
    return 0
  fi
  grund="$(printf '%s\n' "$meldung" | grep -m1 '^ERROR' || printf '%s\n' "$meldung" | tail -1)"
  warn "Datenbank nicht erreichbar oder Anmeldung fehlgeschlagen (Host, Port, Benutzer, Passwort, Datenbank, Firewall)."
  [ -z "$grund" ] || warn "$grund"
  if [ "$DB_DA" = 0 ]; then
    hinweis "Fehlen Datenbank und Benutzer: mit --db-admin-user und --db-admin-password-file legt setup.sh beide an, von Hand so:"
    database_creation_sql "<passwort>" | sed 's/^/      /'
  fi
  [ "$YES" = 0 ] || fail "Verbindungsprüfung fehlgeschlagen, nichts angelegt (mit --skip-checks überspringbar)"
  ui_mode
  if [ "$UI_MODE" != tui ]; then
    ui_yesno Verbindungsprüfung "Trotzdem fortfahren?" --defaultno || fail "abgebrochen, nichts angelegt"
    return 0
  fi
  local ursache="Die Anmeldung an der Datenbank ist fehlgeschlagen."
  case "$grund" in
    "ERROR 1045"*) ursache+=" Benutzer oder DB-Passwort werden abgelehnt." ;;
    "ERROR 1044"*) ursache+=" Der Benutzer darf nicht auf diese Datenbank zugreifen." ;;
    "ERROR 1049"*) ursache+=" Diese Datenbank gibt es auf dem Server nicht." ;;
    "ERROR 200"[235]*) ursache+=" Der Server ist nicht erreichbar." ;;
  esac
  local text="$ursache"$'\n\n'"Meldung: ${grund:-keine}"$'\n\n'"Prüfen Sie DB-Host, DB-Port, Datenbank, DB-Benutzer, DB-Passwort und die Firewall. Noch ist nichts angelegt."
  ui_hoehe "$text" 10
  local choices=(Ändern "Angaben korrigieren, dann neu prüfen" Trotzdem "Ohne erfolgreiche Prüfung anlegen")
  [ "$DB_DA" = 1 ] || choices+=(Anlegen "Datenbank und Benutzer mit einem Verwalter-Zugang anlegen")
  wt --title "Datenbankprüfung fehlgeschlagen" --ok-button Wählen --cancel-button Abbrechen --default-item Ändern \
    --menu "$text" "$UI_HE" "$UI_W" "$((${#choices[@]} / 2))" "${choices[@]}" ||
    abbruch
  if [ "$UI_OUT" = Anlegen ]; then
    ui_input "Datenbank anlegen" "Verwalter der MariaDB (z. B. root)" root || return 1
    DB_ADMIN="$UI_OUT"
    ui_password "Datenbank anlegen" "Passwort von $DB_ADMIN" || { DB_ADMIN=""; return 1; }
    local previous_password="$DB_PW"
    DB_ADMIN_PW="$UI_OUT" DB_PW="" UI_OUT=""
    if ! create_database; then
      DB_PW="$previous_password"
      ui_msg "Datenbank anlegen" "Das hat nicht geklappt (Meldung im Terminal)."
      return 1
    fi
    db_pruefung; return
  fi
  [ "$UI_OUT" = Trotzdem ]
}
while :; do
  if [ "$YES" = 0 ]; then
    einr_uebersicht Adresse DB-Host DB-Port Datenbank DB-Benutzer DB-Secret DB-Passwort Zugang Node Replikas
    if [ "$DB_DA" = 0 ] && [ -z "$DB_PW" ] && [ -z "$DB_ADMIN" ]; then ui_msg "Pflichtangabe" "Das Passwort des DB-Benutzers fehlt."; continue; fi
  fi
  ! db_pruefung || break
done
# Website-Anbindung (PHP-Bibliothek): Schlüssel und Turnstile-Geheimnis nur zusammen; ohne beide aus.
[ -n "$TS_FILE" ] || [ -z "$WEB_KEY_FILE" ] || fail "--website-key-file braucht auch --turnstile-secret-file (Turnstile der Website)"
WEB_KEY=$'\n' TS_SECRET=$'\n' # eine Zeile ohne Inhalt: Website-Anbindung aus (Docker nimmt keine leeren Secrets)
if [ -z "$WEB_KEY_FILE" ] && [ -z "$TS_FILE" ] && [ -n "$ANTW_WEB$ANTW_TS" ]; then
  [ -n "$ANTW_TS" ] || fail "NEWSLETTER_WEBSITE_KEY braucht auch NEWSLETTER_TURNSTILE_SECRET"
  TS_FILE="$TMPD/turnstile"; (umask 077; printf '%s' "$ANTW_TS" > "$TS_FILE")
  if [ -n "$ANTW_WEB" ]; then WEB_KEY_FILE="$TMPD/website"; (umask 077; printf '%s' "$ANTW_WEB" > "$WEB_KEY_FILE"); fi
fi
# Nur das Turnstile-Geheimnis kommt von außen (Cloudflare); der Schlüssel für die Website wird selbst erzeugt.
WEB_NEU=""
if [ -z "$WEB_KEY_FILE" ] && [ -n "$TS_FILE" ]; then
  command -v openssl >/dev/null || fail "openssl fehlt (für den Website-Schlüssel)"
  WEB_KEY_FILE="$TMPD/website" WEB_NEU=1; (umask 077; openssl rand -hex 32 > "$WEB_KEY_FILE")
fi
if [ -n "$WEB_KEY_FILE" ]; then
  [ -r "$WEB_KEY_FILE" ] || fail "Schlüsseldatei $WEB_KEY_FILE nicht lesbar"
  [ -r "$TS_FILE" ] || fail "Turnstile-Datei $TS_FILE nicht lesbar"
  WEB_KEY="$(tr -d '\r\n' < "$WEB_KEY_FILE")" TS_SECRET="$(tr -d '\r\n' < "$TS_FILE")"
  [ "${#WEB_KEY}" -ge 32 ] || fail "--website-key-file: Schlüssel zu kurz (mindestens 32 Zeichen, openssl rand -hex 32)"
  [ -n "$TS_SECRET" ] || fail "--turnstile-secret-file: Datei ist leer"
fi

# Schlüssel für die Mailserver-Passwörter: neu erzeugt oder aus einer Datei übernommen (Base64, genau 32 Byte).
ENC_KEY="" ENC_NEU=""
if [ -z "$ENC_FILE" ] && [ -n "$ANTW_ENC" ]; then
  ENC_FILE="$TMPD/schluessel"; (umask 077; printf '%s' "$ANTW_ENC" > "$ENC_FILE")
fi
if [ -n "$ENC_FILE" ]; then
  [ -r "$ENC_FILE" ] || fail "Schlüsseldatei $ENC_FILE nicht lesbar"
  ENC_KEY="$(tr -d '\r\n' < "$ENC_FILE")"
  [ "$(printf '%s' "$ENC_KEY" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" = 32 ] ||
    fail "--encryption-key-file: kein Base64-Schlüssel mit 32 Byte (erzeugen mit: openssl rand -base64 32)"
fi

# ---------------------------------------------------------------- .env aus der Vorlage bauen und prüfen
ENV_FILE="$TMPD/env"
if [ "$RECONFIGURE" = 1 ]; then cp "$ZIEL" "$ENV_FILE"; else cp "$TEMPLATE" "$ENV_FILE"; fi
chmod 600 "$ENV_FILE"
env_load
WERT[DB_HOST]="$DB_HOST" WERT[DB_PORT]="$DB_PORT" WERT[DB_NAME]="$DB_NAME" WERT[DB_USER]="$DB_USER"
WERT[DB_PASSWORD_SECRET]="$DB_SECRET"
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
# --reconfigure baut auf der vorhandenen .env auf: in der Übersicht Abgewähltes muss dort auch verschwinden.
for k in NEWSLETTER_BEVORZUGTER_NODE NEWSLETTER_REPLICAS NEWSLETTER_BEVORZUGT_REPLICAS NEWSLETTER_BEVORZUGT_PORT; do
  [ -z "${ALT[$k]-}" ] || [ -n "${WERT[$k]+x}" ] || queue_unset "$k"
done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=() PEND_UNSET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi

# ---------------------------------------------------------------- Secrets
ENC_SECRET="${ALT[ENCRYPTION_KEY_SECRET]:-${STACK_NAME}_encryption_key}"
WEB_SECRET="${ALT[WEBSITE_KEY_SECRET]:-${STACK_NAME}_website_key}"
TS_SECRET_NAME="${ALT[TURNSTILE_SECRET_SECRET]:-${STACK_NAME}_turnstile_secret}"
ALLE_SECRETS=("$DB_SECRET" "$ENC_SECRET" "$WEB_SECRET" "$TS_SECRET_NAME")
declare -A ANLEGEN=()
for s in "${ALLE_SECRETS[@]}"; do
  if docker secret inspect "$s" >/dev/null 2>&1; then
    [ "$s" != "$DB_SECRET" ] || continue # wie Todolino: das Datenbank-Secret bleibt, auch ohne --keep-secrets
    [ "$KEEP" = 1 ] || fail "Secret $s gibt es schon; nichts überschrieben. Benutzen mit --keep-secrets, ersetzen: docs/BETRIEB.md (Secrets)"
  else ANLEGEN[$s]=1; fi
done
if [ -n "${ANLEGEN[$ENC_SECRET]+x}" ] && [ -z "$ENC_KEY" ] && [ "$DRY" = 0 ]; then
  command -v openssl >/dev/null || fail "openssl fehlt (für den Schlüssel der Mailserver-Passwörter)"
  ENC_KEY="$(openssl rand -base64 32)"
  ENC_NEU=1
fi

# ---------------------------------------------------------------- Übersicht
step "$([ "$RECONFIGURE" = 1 ] && echo Neu einrichten: || echo Erstinstallation) Stack $STACK_NAME in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_SWARM_PORT NEWSLETTER_BACKUP_COMMAND NEWSLETTER_REPLICAS; do
  printf '    %-30s %s\n' "$k" "$(show_val "$k" "${WERT[$k]-}")"
done
if [ -n "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ]; then
  for k in NEWSLETTER_BEVORZUGTER_NODE NEWSLETTER_BEVORZUGT_REPLICAS NEWSLETTER_BEVORZUGT_PORT; do
    printf '    %-30s %s\n' "$k" "${WERT[$k]:-${T_DEF[$k]}}"
  done
  echo "    Bevorzugter Node: eigener Dienst mit eigenem Port auf ${WERT[NEWSLETTER_BEVORZUGTER_NODE]}; der allgemeine Dienst (Port ${WERT[NEWSLETTER_SWARM_PORT]:-38090}) läuft auf den übrigen Nodes als Ersatz."
else
  echo "    Bevorzugter Node: keiner, der Swarm verteilt frei (später: deploy/swarm/settings.sh)"
fi
secret_zweck() { # Secret -> Erklärung für leere Platzhalter
  case "$1" in
    "$WEB_SECRET"|"$TS_SECRET_NAME") [ -n "$WEB_KEY_FILE" ] || printf ' (leerer Platzhalter: Website-Anbindung aus, der Stack verlangt das Secret trotzdem)' ;;
    "$ENC_SECRET") printf ' (Schlüssel für die Mailserver-Passwörter, nie löschen)' ;;
  esac
}
for s in "${ALLE_SECRETS[@]}"; do
  if [ -n "${ANLEGEN[$s]+x}" ]; then echo "    Secret $s: wird angelegt$(secret_zweck "$s")"; else echo "    Secret $s: vorhanden, bleibt"; fi
done
ignoriert() { # SECRET ANGABE ERSETZEN: ein vorhandenes Secret wird nie überschrieben, das nicht still
  [ -n "${ANLEGEN[$1]+x}" ] || warn "$2 wird nicht gespeichert, Secret $1 bleibt. Ersetzen: $3"
}
[ -z "$DB_PW_FILE$ANTW_PW" ] || ignoriert "$DB_SECRET" "Das angegebene DB-Passwort" "deploy/swarm/settings.sh --secret DB_PASSWORD"
[ -z "$ENC_FILE" ] || ignoriert "$ENC_SECRET" "Der angegebene Schlüssel" "deploy/swarm/settings.sh --secret NEWSLETTER_ENCRYPTION_KEY"
[ -z "$WEB_KEY_FILE" ] || ignoriert "$WEB_SECRET" "Die Website-Anbindung" "docs/BETRIEB.md (Secrets)"
if [ -n "$WEB_KEY_FILE" ]; then echo "    Website-Anbindung: an (Schlüssel und Turnstile)"; else echo "    Website-Anbindung: aus (nur nötig, wenn eine Website per PHP-Bibliothek anmeldet; später: docs/BETRIEB.md)"; fi
echo "    Datenbank:   $DB_USER@$DB_HOST:$DB_PORT/$DB_NAME"
print_check | grep -v '^Ergebnis' | sed 's/^/    /' || true
UPDATE=("$BASH" "$SETUP_DIR/update.sh")
# Läuft schon ein Stand, rollt --reconfigure ihn mit den neuen Werten aus; ein anderer --tag ist ein Update.
STAND="${ALT[NEWSLETTER_IMAGE_TAG]-}"
if [ -n "$STAND" ] && { [ -z "$TAG" ] || [ "$TAG" = "$STAND" ]; }; then LAUF=(--redeploy); else LAUF=(${TAG:+--tag "$TAG"}); fi

if [ "$DRY" = 1 ]; then
  for s in "${!ANLEGEN[@]}"; do echo "    [trocken] docker secret create $s - (Wert über stdin)"; done
  echo "    [trocken] $ZIEL schreiben (Modus 0600):"
  for line in "${NEW_LINES[@]}"; do [[ $line =~ ^[A-Z] ]] && echo "      $(redact_line "$line")"; done
  [ "$NO_DEPLOY" = 1 ] && { step "fertig (Trockenlauf, ohne Ausrollen)"; exit 0; }
  step "Trockenlauf von update.sh mit dieser .env"
  "${UPDATE[@]}" --env-file "$ENV_FILE" --dry-run ${LAUF[@]+"${LAUF[@]}"}
  step "fertig (Trockenlauf): nichts angelegt"
  exit 0
fi

if [ "$YES" = 0 ]; then
  if [ "$NO_DEPLOY" = 1 ]; then ui_yesno Anlegen ".env und Secrets jetzt anlegen?" || abbruch
  else ui_yesno Anlegen ".env und Secrets anlegen und gleich ausrollen (update.sh)?" || abbruch; fi
fi

# ---------------------------------------------------------------- Anlegen
for s in "${ALLE_SECRETS[@]}"; do
  [ -n "${ANLEGEN[$s]+x}" ] || continue
  case "$s" in
    "$DB_SECRET") wert="$DB_PW" ;;
    "$ENC_SECRET") wert="$ENC_KEY" ;;
    "$WEB_SECRET") wert="$WEB_KEY" ;;
    *) wert="$TS_SECRET" ;;
  esac
  printf '%s' "$wert" | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
  echo "    Secret $s angelegt$(secret_zweck "$s")"
  # Selbst erzeugte Werte braucht man außerhalb von Docker (Sicherung, Website): einmal in eine 0600-Datei.
  if [ "$s" = "$ENC_SECRET" ] && [ -n "$ENC_NEU" ]; then schluessel_ablegen "$(dirname "$ZIEL")" NEWSLETTER_ENCRYPTION_KEY "$wert"
  elif [ "$s" = "$DB_SECRET" ] && [ -n "$DB_PASSWORD_GENERATED" ]; then schluessel_ablegen "$(dirname "$ZIEL")" DB_PASSWORD "$wert"
  elif [ "$s" = "$WEB_SECRET" ] && [ -n "$WEB_NEU" ]; then schluessel_ablegen "$(dirname "$ZIEL")" NEWSLETTER_WEBSITE_KEY "$wert"; fi
done
wert="" DB_PW="" ENC_KEY="" WEB_KEY="" TS_SECRET=""
if [ "$RECONFIGURE" = 1 ]; then
  sperre_nehmen "$STACK_NAME" "setup.sh" || fail "$SPERRE_MELDUNG"
  trap 'sperre_geben; cleanup_setup' EXIT
  (umask 077; cp "$ZIEL" "$ZIEL.bak.$(date +%Y%m%d-%H%M%S)")
  write_atomic "$ZIEL"
  sperre_geben # update.sh nimmt die Sperre selbst
  echo "    $ZIEL neu geschrieben (Modus 0600, bisheriger Stand daneben als .bak)"
else
  [ ! -e "$ZIEL" ] || fail "$ZIEL ist inzwischen entstanden; nichts überschrieben (Secrets sind angelegt: erneut mit --keep-secrets)"
  write_atomic "$ZIEL"
  echo "    $ZIEL angelegt (Modus 0600)"
fi

proxy_ziel() {
  local public_url="${WERT[NEWSLETTER_PUBLIC_URL]}" port="${WERT[NEWSLETTER_SWARM_PORT]:-38090}" preferred_port="" config_path
  config_path="$(dirname "$ZIEL")/proxy-nginx.conf"
  [ -z "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ] || preferred_port="${WERT[NEWSLETTER_BEVORZUGT_PORT]:-38091}"
  echo
  if [ -n "$preferred_port" ]; then
    echo "TLS-Proxy des Servers: zuerst auf http://127.0.0.1:$preferred_port leiten (bevorzugter Dienst auf ${WERT[NEWSLETTER_BEVORZUGTER_NODE]}),"
    echo "http://127.0.0.1:$port nur als Ersatz (nginx: server ... backup), X-Forwarded-For setzen."
  else
    echo "TLS-Proxy des Servers: auf http://127.0.0.1:$port leiten, X-Forwarded-For setzen."
  fi
  if write_nginx_config "$config_path" "$public_url" "$port" ${preferred_port:+"$preferred_port"}; then
    echo "    Fertige nginx-Datei: $config_path (Zertifikatspfade prüfen)."
  fi
  print_zoraxy_settings "$public_url" "${preferred_port:-$port}"
  offer_firewall "$port" ${preferred_port:+"$preferred_port"}
}
# Apply the firewall only when explicitly selected. Otherwise show the command.
PROXY_GUIDANCE_SHOWN=""
offer_firewall() { # PORT [PREFERRED_PORT]
  local args=() port command="deploy/swarm/firewall.sh block" root
  PROXY_GUIDANCE_SHOWN=1
  for port in "$@"; do args+=(--port "$port"); command+=" --port $port"; done
  root="${NEWSLETTER_FIREWALL_ROOT:-$([ "$(id -u)" = 0 ] && echo 1 || echo 0)}"
  if [ "$FIREWALL" = 1 ] || { [ "$YES" = 0 ] && [ "$root" = 1 ] &&
    ui_yesno Firewall "Port $* nach außen sperren? Sonst kann jemand die App am Proxy vorbei aufrufen und eine fremde Leser-IP vortäuschen. Die Regel bleibt nach einem Neustart." --defaultyes; }; then
    "$BASH" "$SETUP_DIR/firewall.sh" block "${args[@]}" || warn "Port nicht gesperrt; später: sudo $command"
  else
    echo "    Port nach außen sperren (dringend): sudo $command"
  fi
  [ -z "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ] || echo "    Auf jedem Node des Swarms ausführen."
}
naechster_schritt() {
  [ -n "$PROXY_GUIDANCE_SHOWN" ] || proxy_ziel
  echo "Nächster Schritt: erste Person mit Zugang anlegen (Einrichtungslink für einen Passkey, 60 Minuten gültig):"
  echo "  deploy/swarm/admin.sh anlegen --email <adresse> --name \"<name>\"   (oder: benutzer anlegen im Container)"
  echo "Danach meldet sich die Person an und richtet unter \"Mailserver\" den Postausgang mit Absender ein (Test-Mail)."
  echo "Der Schlüssel für die Mailserver-Passwörter liegt im Secret ${STACK_NAME}_encryption_key (nicht löschen)."
  echo "Werte später ändern: deploy/swarm/settings.sh; Update: deploy/swarm/update.sh (Deploy-Anleitung, Abschnitt Swarm)."
}
if [ "$NO_DEPLOY" = 1 ]; then
  step "fertig ohne Ausrollen. Weiter mit: deploy/swarm/update.sh --dry-run${TAG:+ --tag $TAG}, danach ohne --dry-run"
  naechster_schritt
  exit 0
fi

step "Trockenlauf von update.sh"
"${UPDATE[@]}" --env-file "$ZIEL" --dry-run ${LAUF[@]+"${LAUF[@]}"}
"${UPDATE[@]}" --env-file "$ZIEL" ${LAUF[@]+"${LAUF[@]}"} --yes
# Check the proxy and port before issuing a short-lived sign-in link.
proxy_ziel
"$BASH" "$SETUP_DIR/healthcheck.sh" --env-file "$ZIEL" --setup || warn "die App meldet sich noch nicht (deploy/swarm/healthcheck.sh)"
if [ -n "$ADMIN_EMAIL" ] && [ "$YES" = 0 ]; then
  ui_yesno "Zugang anlegen" "Der Einrichtungslink gilt nur 60 Minuten. Ist die öffentliche Adresse schon erreichbar? Wenn Sie den Proxy zuerst einrichten möchten, wählen Sie Nein." --defaultno || ADMIN_EMAIL=""
fi

if [ -n "$ADMIN_EMAIL" ]; then
  step "Erste Person mit Zugang $ADMIN_EMAIL anlegen"
  verwalter_im_swarm "$STACK_NAME" "$ADMIN_EMAIL" "$ADMIN_NAME" ||
    fail "Zugang nicht angelegt (docker service logs ${STACK_NAME}_app); später: deploy/swarm/admin.sh anlegen --email $ADMIN_EMAIL --name \"$ADMIN_NAME\""
  echo "    Den Link oben an $ADMIN_EMAIL geben: damit richtet die Person ihren Passkey ein (60 Minuten gültig)."
  echo "    Danach unter \"Mailserver\" den Postausgang mit Absender einrichten; bis dahin gehen keine Mails hinaus."
  exit 0
fi
if [ "$RECONFIGURE" = 1 ]; then exit 0; fi
naechster_schritt
