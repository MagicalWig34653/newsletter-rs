#!/usr/bin/env bash
# Erstinstallation des Newsletters auf einem Swarm-Manager: legt .env (Modus 0600) und die Docker-Secrets
# <STACK>_db_password, <STACK>_encryption_key, <STACK>_website_key und <STACK>_turnstile_secret an, zeigt den Trockenlauf von update.sh und rollt dann mit update.sh aus.
# Gefragt wird nur die Technik (Datenbank, Port, Adresse, Schlüssel, erster Verwalter). Mailserver und Absender richtet
# der erste Verwalter danach in der Verwaltung unter \"Mailserver\" ein; bis dahin gehen keine Mails hinaus.
# Kein vorhandenes Docker-Netz nötig (wie Todolino): der Stack bringt sein Netz mit und veröffentlicht die App auf
# einem Host-Port; der TLS-Proxy des Servers leitet auf http://127.0.0.1:<Port>.
# Fehlende Angaben fragt das Skript ab (Passwörter verdeckt); mit --yes läuft es ohne Rückfrage, dann müssen alle
# Pflichtangaben als Option kommen. Eine vorhandene .env oder vorhandene Secrets werden nie überschrieben.
# Vor dem Anlegen prüft es die Anmeldung an der Datenbank (select 1), wie die Einrichtung von Todolino.
# Später ändern: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update, Rückweg).
#
# Aufruf: deploy/swarm/setup.sh [Optionen]
#   --public-url URL           öffentliche Adresse, z. B. https://newsletter.example.test           (Pflicht; auch --domain
#                              mit nur dem Namen, dann https://)
#   --report-to ADRESSEN       Empfänger der Versandberichte (kommagetrennt)
#   --test-addresses ADRESSEN  Prüfadressen für Test-Mails (kommagetrennt)
#   --port PORT                Host-Port für den TLS-Proxy des Servers (Standard 38090)
#   --trusted-proxies NETZE    Netz, aus dem der Proxy kommt (CIDR, kommagetrennt); im Swarm das Netz ingress
#   --preferred-node NODE      bevorzugter Swarm-Node (Name aus docker node ls; im Dialog zur Auswahl): dort läuft ein eigener
#                              Dienst mit eigenem Port, der allgemeine Dienst bleibt auf den übrigen Nodes als Ersatz.
#                              Im TLS-Proxy: bevorzugter Port zuerst, allgemeiner Port nur als Ersatz (backup). Standard: keiner
#   --replicas N               Zahl der Instanzen des allgemeinen Dienstes (Standard 1)
#   --preferred-replicas N     Zahl der Instanzen des bevorzugten Dienstes (Standard 1; nur mit --preferred-node)
#   --preferred-port PORT      Host-Port des bevorzugten Dienstes (Standard 38091; nur mit --preferred-node)
#   --db-host HOST             MariaDB-Server                                                        (Pflicht)
#   --db-port PORT             Standard 3306
#   --db-name NAME             Standard newsletter
#   --db-user NAME             Standard newsletter
#   --db-password-secret NAME  Name des Swarm-Secrets für das DB-Passwort (Standard <STACK>_db_password; ein vorhandenes
#                              Secret bleibt unverändert)
#   --db-password-file DATEI   Passwort des DB-Benutzers (sonst verdeckte Abfrage)
#   --skip-checks              die Datenbank vor dem Anlegen nicht prüfen
#   --encryption-key-file DATEI  Schlüssel für die Mailserver-Passwörter (Base64, 32 Byte); Standard: neu erzeugt mit
#                              openssl rand -base64 32. Nur angeben, um einen vorhandenen Schlüssel zu übernehmen.
#   --website-key-file DATEI   Schlüssel der Website-Anbindung (PHP-Bibliothek, mind. 32 Zeichen; openssl rand -hex 32)
#   --turnstile-secret-file DATEI  geheimer Turnstile-Schlüssel der Website (nur zusammen mit --website-key-file;
#                              ohne beide ist die Website-Anbindung aus)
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

AUFRUF=("$@") # für den Trockenlauf aus der Übersicht
while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --report-to) WERT[NEWSLETTER_REPORT_TO]="$wert" ;;
    --test-addresses) WERT[NEWSLETTER_MCP_TEST_ADDRESSES]="$wert" ;;
    --trusted-proxies) WERT[NEWSLETTER_TRUSTED_PROXIES]="$wert" ;;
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
    --website-key-file) WEB_KEY_FILE="$wert" ;;
    --turnstile-secret-file) TS_FILE="$wert" ;;
    --tag) TAG="$wert" ;;
    --admin-email) ADMIN_EMAIL="$wert" ;;
    --admin-name) ADMIN_NAME="$wert" ;;
    --env-file) ZIEL="$wert" ;;
    --keep-secrets|--skip-checks|--no-deploy|--dry-run|--yes|--no-tui|--no-color|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
    --keep-secrets) KEEP=1; shift ;;
    --skip-checks) SKIP_CHECKS=1; shift ;;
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

load_tables
TMPD="$(mktemp -d)"
cleanup_setup() { cleanup; rm -rf "$TMPD"; }
trap cleanup_setup EXIT

# ---------------------------------------------------------------- Vorprüfungen (lesend, auch im Trockenlauf)
command -v docker >/dev/null || fail "docker fehlt"
[ -r "$TEMPLATE" ] || fail "Vorlage $TEMPLATE fehlt (Projektordner ist der Checkout des Branches deploy)"
[ ! -e "$ZIEL" ] || fail "$ZIEL gibt es schon; nichts überschrieben. Werte ändern: deploy/swarm/settings.sh, ausrollen: deploy/swarm/update.sh"
[ "$(docker info --format '{{.Swarm.ControlAvailable}}' 2>/dev/null || true)" = true ] ||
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
db_angabe DB_HOST --db-host "" Server "MariaDB-Server (Host)"$'\n'"Datenbank und Benutzer müssen dort bereits angelegt sein."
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
if [ -n "$DB_PW_FILE" ]; then # bei vorhandenem Secret nur für die Prüfung: ein Secret ist nicht lesbar
  [ -r "$DB_PW_FILE" ] || fail "Passwortdatei $DB_PW_FILE nicht lesbar"
  DB_PW="$(tr -d '\r' < "$DB_PW_FILE")"
  [ -n "$DB_PW" ] || fail "--db-password-file $DB_PW_FILE ist leer"
elif [ "$DB_DA" = 0 ]; then
  [ "$YES" = 0 ] || fail "Passwort des DB-Benutzers $DB_USER: Passwortdatei fehlt (--db-password-file)"
  einr_unter "Passwort"; passwort_fragen "Passwort des DB-Benutzers $DB_USER"; DB_PW="$PW_NEU"
fi
einr_flags_pruefen
einr_verwalter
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
  if [ "$SKIP_CHECKS" = 1 ] || [ "$DRY" = 1 ]; then
    echo "    übersprungen ($([ "$DRY" = 1 ] && echo Trockenlauf || echo --skip-checks))."
    return 0
  fi
  if [ -z "$PRUEFEN" ]; then # nur einmal fragen, nach einer Korrektur wird gleich wieder geprüft
    PRUEFEN=1
    [ "$YES" = 1 ] || ui_yesno Verbindungsprüfung "Datenbank jetzt auf Erreichbarkeit prüfen?" --defaultyes || PRUEFEN=0
  fi
  [ "$PRUEFEN" = 1 ] || return 0
  if [ -z "$DB_PW" ]; then
    echo "    Datenbank: Passwort liegt nur im vorhandenen Secret vor, Anmeldetest übersprungen."
    return 0
  fi
  echo "    Datenbank: mariadb:12.3 Wegwerf-Container, 'select 1' gegen ${DB_HOST}:${DB_PORT}/${DB_NAME} ..."
  local meldung grund
  if meldung="$(MYSQL_PWD="$DB_PW" docker run --rm -e MYSQL_PWD mariadb:12.3 \
      mariadb -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USER" -N -e 'select 1' "$DB_NAME" 2>&1 >/dev/null)"; then
    echo "    Datenbank erreichbar, Anmeldung erfolgreich."
    return 0
  fi
  grund="$(printf '%s\n' "$meldung" | grep -m1 '^ERROR' || printf '%s\n' "$meldung" | tail -1)"
  warn "Datenbank nicht erreichbar oder Anmeldung fehlgeschlagen (Host, Port, Benutzer, Passwort, Datenbank, Firewall)."
  [ -z "$grund" ] || warn "$grund"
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
  wt --title "Datenbankprüfung fehlgeschlagen" --ok-button Wählen --cancel-button Abbrechen --default-item Ändern \
    --menu "$text" "$UI_HE" "$UI_W" 2 Ändern "Angaben korrigieren, dann neu prüfen" Trotzdem "Ohne erfolgreiche Prüfung anlegen" ||
    abbruch
  [ "$UI_OUT" = Trotzdem ]
}
while :; do
  if [ "$YES" = 0 ]; then
    einr_uebersicht Adresse DB-Host DB-Port Datenbank DB-Benutzer DB-Secret DB-Passwort Zugang Node Replikas
    if [ "$DB_DA" = 0 ] && [ -z "$DB_PW" ]; then ui_msg "Pflichtangabe" "Das Passwort des DB-Benutzers fehlt."; continue; fi
  fi
  ! db_pruefung || break
done
# Website-Anbindung (PHP-Bibliothek): Schlüssel und Turnstile-Geheimnis nur zusammen; ohne beide aus.
[ -n "$TS_FILE" ] || [ -z "$WEB_KEY_FILE" ] || fail "--website-key-file braucht auch --turnstile-secret-file (Turnstile der Website)"
[ -n "$WEB_KEY_FILE" ] || [ -z "$TS_FILE" ] || fail "--turnstile-secret-file braucht auch --website-key-file"
WEB_KEY=$'\n' TS_SECRET=$'\n' # eine Zeile ohne Inhalt: Website-Anbindung aus (Docker nimmt keine leeren Secrets)
if [ -n "$WEB_KEY_FILE" ]; then
  [ -r "$WEB_KEY_FILE" ] || fail "Schlüsseldatei $WEB_KEY_FILE nicht lesbar"
  [ -r "$TS_FILE" ] || fail "Turnstile-Datei $TS_FILE nicht lesbar"
  WEB_KEY="$(tr -d '\r\n' < "$WEB_KEY_FILE")" TS_SECRET="$(tr -d '\r\n' < "$TS_FILE")"
  [ "${#WEB_KEY}" -ge 32 ] || fail "--website-key-file: Schlüssel zu kurz (mindestens 32 Zeichen, openssl rand -hex 32)"
  [ -n "$TS_SECRET" ] || fail "--turnstile-secret-file: Datei ist leer"
fi

# Schlüssel für die Mailserver-Passwörter: neu erzeugt oder aus einer Datei übernommen (Base64, genau 32 Byte).
ENC_KEY=""
if [ -n "$ENC_FILE" ]; then
  [ -r "$ENC_FILE" ] || fail "Schlüsseldatei $ENC_FILE nicht lesbar"
  ENC_KEY="$(tr -d '\r\n' < "$ENC_FILE")"
  [ "$(printf '%s' "$ENC_KEY" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" = 32 ] ||
    fail "--encryption-key-file: kein Base64-Schlüssel mit 32 Byte (erzeugen mit: openssl rand -base64 32)"
fi

# ---------------------------------------------------------------- .env aus der Vorlage bauen und prüfen
ENV_FILE="$TMPD/env"
cp "$TEMPLATE" "$ENV_FILE"; chmod 600 "$ENV_FILE"
env_load
WERT[DB_HOST]="$DB_HOST" WERT[DB_PORT]="$DB_PORT" WERT[DB_NAME]="$DB_NAME" WERT[DB_USER]="$DB_USER"
WERT[DB_PASSWORD_SECRET]="$DB_SECRET"
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi

# ---------------------------------------------------------------- Secrets
ENC_SECRET="${STACK_NAME}_encryption_key"
WEB_SECRET="${STACK_NAME}_website_key" TS_SECRET_NAME="${STACK_NAME}_turnstile_secret"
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
fi

# ---------------------------------------------------------------- Übersicht
step "Erstinstallation Stack $STACK_NAME in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_SWARM_PORT NEWSLETTER_TRUSTED_PROXIES \
         NEWSLETTER_BACKUP_COMMAND NEWSLETTER_REPLICAS; do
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
if [ -n "$WEB_KEY_FILE" ]; then echo "    Website-Anbindung: an (Schlüssel und Turnstile)"; else echo "    Website-Anbindung: aus (nur nötig, wenn eine Website per PHP-Bibliothek anmeldet; später: docs/BETRIEB.md)"; fi
echo "    Datenbank:   $DB_USER@$DB_HOST:$DB_PORT/$DB_NAME"
print_check | grep -v '^Ergebnis' | sed 's/^/    /' || true
UPDATE=("$BASH" "$SETUP_DIR/update.sh")

if [ "$DRY" = 1 ]; then
  for s in "${!ANLEGEN[@]}"; do echo "    [trocken] docker secret create $s - (Wert über stdin)"; done
  echo "    [trocken] $ZIEL schreiben (Modus 0600):"
  for line in "${NEW_LINES[@]}"; do [[ $line =~ ^[A-Z] ]] && echo "      $(redact_line "$line")"; done
  [ "$NO_DEPLOY" = 1 ] && { step "fertig (Trockenlauf, ohne Ausrollen)"; exit 0; }
  step "Trockenlauf von update.sh mit dieser .env"
  "${UPDATE[@]}" --env-file "$ENV_FILE" --dry-run ${TAG:+--tag "$TAG"}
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
done
wert="" DB_PW="" ENC_KEY="" WEB_KEY="" TS_SECRET=""
[ ! -e "$ZIEL" ] || fail "$ZIEL ist inzwischen entstanden; nichts überschrieben (Secrets sind angelegt: erneut mit --keep-secrets)"
write_atomic "$ZIEL"
echo "    $ZIEL angelegt (Modus 0600)"

proxy_ziel() {
  echo
  if [ -n "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ]; then
    echo "TLS-Proxy des Servers: zuerst auf http://127.0.0.1:${WERT[NEWSLETTER_BEVORZUGT_PORT]:-38091} leiten (bevorzugter Dienst auf ${WERT[NEWSLETTER_BEVORZUGTER_NODE]}),"
    echo "http://127.0.0.1:${WERT[NEWSLETTER_SWARM_PORT]:-38090} nur als Ersatz (nginx: server ... backup), X-Forwarded-For setzen;"
    echo "Beispiel mit upstream und Ratelimit: deploy/proxy/nginx.conf.example. Beide Ports von außen sperren (docs/BETRIEB.md)."
    return 0
  fi
  echo "TLS-Proxy des Servers: auf http://127.0.0.1:${WERT[NEWSLETTER_SWARM_PORT]:-38090} leiten, X-Forwarded-For setzen"
  echo "(nginx: proxy_set_header X-Forwarded-For \$remote_addr). Den Port von außen sperren (docs/BETRIEB.md)."
}
naechster_schritt() {
  proxy_ziel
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
"${UPDATE[@]}" --env-file "$ZIEL" --dry-run ${TAG:+--tag "$TAG"}
"${UPDATE[@]}" --env-file "$ZIEL" ${TAG:+--tag "$TAG"} --yes

if [ -n "$ADMIN_EMAIL" ]; then
  step "Erste Person mit Zugang $ADMIN_EMAIL anlegen"
  verwalter_im_swarm "$STACK_NAME" "$ADMIN_EMAIL" "$ADMIN_NAME" ||
    fail "Zugang nicht angelegt (docker service logs ${STACK_NAME}_app); später: deploy/swarm/admin.sh anlegen --email $ADMIN_EMAIL --name \"$ADMIN_NAME\""
  echo "    Den Link oben an $ADMIN_EMAIL geben: damit richtet die Person ihren Passkey ein (60 Minuten gültig)."
  echo "    Danach unter \"Mailserver\" den Postausgang mit Absender einrichten; bis dahin gehen keine Mails hinaus."
  proxy_ziel
  exit 0
fi
naechster_schritt
