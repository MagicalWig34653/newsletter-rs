#!/usr/bin/env bash
# Erstinstallation des Newsletters auf einem Swarm-Manager: legt .env (Modus 0600) und die Docker-Secrets
# <STACK>_database_url und <STACK>_encryption_key an, zeigt den Trockenlauf von update.sh und rollt dann mit
# update.sh aus. Gefragt wird nur die Technik: Stack, Abbild, Port, Adresse, Proxy-Netze, Datenbank, Schlüssel, erste
# Person mit Zugang; Ressourcen und Protokoll nur unter „Erweitert“. Alles andere (Mailserver, Anmeldeseite, Versand,
# Adressen, Assistent, Website-Anbindung) stellt man nach der Anmeldung in der Verwaltung ein.
# Im Terminal mit whiptail/dialog: eine Übersicht aller Angaben, vor „Installieren“ wird nichts angelegt. Ohne:
# Zeilenfragen, Enter nimmt die Vorgabe. Mit --yes ohne Rückfrage, dann müssen die Pflichtangaben als Option kommen.
# Kein vorhandenes Docker-Netz nötig (wie Todolino): der Stack bringt sein Netz mit und veröffentlicht die App auf
# einem Host-Port; der TLS-Proxy des Servers leitet auf http://127.0.0.1:<Port>.
# Eine vorhandene .env oder vorhandene Secrets werden nie überschrieben.
# Später ändern: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update, Rückweg).
#
# Aufruf: deploy/swarm/setup.sh [Optionen]
#   --public-url URL           öffentliche Adresse, z. B. https://newsletter.example.test           (Pflicht; auch --domain
#                              mit nur dem Namen, dann https://)
#   --stack NAME               Stackname (Standard newsletter)
#   --image ABBILD             Abbild ohne Tag (Standard ghcr.io/magicalwig34653/newsletter-rs)
#   --port PORT                Host-Port für den TLS-Proxy des Servers (Standard 38090)
#   --trusted-proxies NETZE    Netz, aus dem der Proxy kommt (CIDR, kommagetrennt); im Swarm das Netz ingress
#   --db-host HOST             MariaDB-Server                                                        (Pflicht)
#   --db-port PORT             Standard 3306
#   --db-name NAME             Standard newsletter
#   --db-user NAME             Standard newsletter
#   --db-password-file DATEI   Passwort des DB-Benutzers (sonst verdeckte Abfrage)
#   --db-tls an|aus            TLS zur Datenbank (Standard an: ?ssl-mode=required)
#   --encryption-key-file DATEI  Schlüssel für die Mailserver-Passwörter (Base64, 32 Byte); Standard: neu erzeugt mit
#                              openssl rand -base64 32. Nur angeben, um einen vorhandenen Schlüssel zu übernehmen.
#   --backup-command BEFEHL    Sicherung vor jedem Update (NEWSLETTER_BACKUP_COMMAND)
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
DB_PW_VORAB="" DB_HOST="" DB_PORT="" DB_NAME="" DB_USER="" DB_TLS=an DB_PW_FILE="" ENC_FILE="" BESTAETIGT=""
ADMIN_EMAIL="" ADMIN_NAME=""

while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --report-to|--test-addresses|--website-key-file|--turnstile-secret-file)
      fail "$1 gibt es nicht mehr: das steht in der Verwaltung unter \"Einstellungen\"" ;;
    --image) WERT[NEWSLETTER_IMAGE]="$wert" ;;
    --trusted-proxies) WERT[NEWSLETTER_TRUSTED_PROXIES]="$wert" ;;
    --port) WERT[NEWSLETTER_SWARM_PORT]="$wert" ;;
    --backup-command) WERT[NEWSLETTER_BACKUP_COMMAND]="$wert" ;;
    --stack) STACK_NAME="$wert" ;;
    --encryption-key-file) ENC_FILE="$wert" ;;
    --db-host) DB_HOST="$wert" ;;
    --db-port) DB_PORT="$wert" ;;
    --db-name) DB_NAME="$wert" ;;
    --db-user) DB_USER="$wert" ;;
    --db-tls) DB_TLS="$wert" ;;
    --db-password-file) DB_PW_FILE="$wert" ;;
    --tag) TAG="$wert" ;;
    --admin-email) ADMIN_EMAIL="$wert" ;;
    --admin-name) ADMIN_NAME="$wert" ;;
    --env-file) ZIEL="$wert" ;;
    --keep-secrets|--no-deploy|--dry-run|--yes|--no-tui|--no-color|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
    --keep-secrets) KEEP=1; shift ;;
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

# ---------------------------------------------------------------- Angaben
ENV_FILE="$TMPD/env"
cp "$TEMPLATE" "$ENV_FILE"; chmod 600 "$ENV_FILE"
env_load # Vorgaben der Vorlage
[ -z "$STACK_NAME" ] || WERT[STACK]="$STACK_NAME"

# Nur unter „Erweitert“: Variable:Bezeichnung (dieselben Namen wie in settings.sh)
ERWEITERT=()
for k in "${KEYS[@]}"; do [ "${T_GROUP[$k]}" != Erweitert ] || ERWEITERT+=("$k:${T_LABEL[$k]}"); done
vorgabe() { printf '%s' "${WERT[$1]-${ENV_VAL[$1]:-${T_DEF[$1]}}}"; }
db_port_ok() { if [[ $1 =~ ^[0-9]{1,5}$ ]] && [ "$1" -ge 1 ] && [ "$1" -le 65535 ]; then return 0; fi; V_ERR="Port 1 bis 65535"; return 1; }
db_user_ok() { [[ $1 =~ ^[A-Za-z][A-Za-z0-9_.-]{0,79}$ ]] || { V_ERR="Buchstaben, Ziffern, _ . -"; return 1; }; }
db_host_ok() { validate_text "$1" host; }
db_name_ok() { validate_text "$1" dbident; }

# ------------------------------------------------ Terminal: eine Übersicht aller Angaben
sm_feld() { # KEY TITEL: einen Wert der .env ändern (leer = Vorgabe)
  local v
  v="$(vorgabe "$1")"
  [ "$1" != NEWSLETTER_PUBLIC_URL ] || v="${WERT[$1]-}" # die Adresse der Vorlage ist nur ein Beispiel
  while :; do
    ui_input "$2" "${T_SUM[$1]}" "$v" || return 0
    v="$UI_OUT"
    if [ -z "$v" ]; then unset "WERT[$1]"; return 0; fi
    [ "$1" != NEWSLETTER_PUBLIC_URL ] || v="$(url_normal "$v")"
    if validate "$1" "$v"; then WERT[$1]="$v"; return 0; fi
    ui_msg "Ungültiger Wert" "$V_ERR"
  done
}
sm_db() { # VARIABLE PRÜFUNG TITEL TEXT
  local v="${!1}"
  while :; do
    ui_input "$3" "$4" "$v" || return 0
    v="$UI_OUT"
    if [ -z "$v" ] || "$2" "$v"; then printf -v "$1" '%s' "$v"; return 0; fi
    ui_msg "Ungültiger Wert" "$V_ERR"
  done
}
sm_menue() { # TITEL ZURUECK TEXT TAG WERT …; Auswahl in UI_OUT
  local titel="$1" zurueck="$2" text="$3" sel="${SM_SEL:-}"
  shift 3
  ui_size
  wt --title "$titel" --cancel-button "$zurueck" ${sel:+--default-item "$sel"} --menu "$text" "$UI_H" "$UI_W" "$UI_LH" "$@"
}
sm_erweitert() {
  local p v items sel=""
  while :; do
    items=()
    for p in "${ERWEITERT[@]}"; do v="$(vorgabe "${p%%:*}")"; items+=("${p#*:}" "${v:-(leer)}"); done
    SM_SEL="$sel" sm_menue Erweitert Zurück "Alle Werte haben eine Vorgabe." "${items[@]}" || return 0
    sel="$UI_OUT"
    for p in "${ERWEITERT[@]}"; do [ "${p#*:}" != "$sel" ] || sm_feld "${p%%:*}" "$sel"; done
  done
}
sm_fehlt() { # was vor „Installieren“ noch fehlt
  [ -n "${WERT[NEWSLETTER_PUBLIC_URL]-}" ] || echo "• Adresse fehlt"
  [ -n "$DB_HOST" ] || echo "• DB-Server fehlt"
  if [ -z "$DB_PW_FILE$DB_PW_VORAB" ] && ! { [ "$KEEP" = 1 ] && docker secret inspect "$(vorgabe STACK)_database_url" >/dev/null 2>&1; }; then
    echo "• DB-Passwort fehlt"
  fi
}
sm_datenbank() { # Untermenü: so hat die Übersicht zehn Zeilen und passt in ein Terminal mit 24 Zeilen
  local sel="" pw
  while :; do
    pw="(fehlt)"; [ -z "$DB_PW_VORAB" ] || pw="gesetzt"; [ -z "$DB_PW_FILE" ] || pw="aus Datei"
    SM_SEL="$sel" sm_menue Datenbank Zurück "Vorhandene MariaDB, in die der Newsletter schreibt." \
      DB-Server "${DB_HOST:-(fehlt)}" \
      DB-Port "${DB_PORT:-3306}" \
      DB-Name "${DB_NAME:-newsletter}" \
      DB-Benutzer "${DB_USER:-newsletter}" \
      DB-Passwort "$pw" \
      DB-TLS "$DB_TLS" || return 0
    sel="$UI_OUT"
    case "$sel" in
      DB-Server) sm_db DB_HOST db_host_ok DB-Server "MariaDB-Server (Host)" ;;
      DB-Port) sm_db DB_PORT db_port_ok DB-Port "Port der Datenbank (leer = 3306)" ;;
      DB-Name) sm_db DB_NAME db_name_ok DB-Name "Name der Datenbank (leer = newsletter)" ;;
      DB-Benutzer) sm_db DB_USER db_user_ok DB-Benutzer "Benutzer der Datenbank (leer = newsletter)" ;;
      DB-Passwort)
        if ui_password DB-Passwort "Passwort des DB-Benutzers (wird nie angezeigt)" && [ -n "$UI_OUT" ]; then
          DB_PW_VORAB="$UI_OUT"; DB_PW_FILE=""
        fi ;;
      DB-TLS) if SM_SEL="$DB_TLS" sm_menue DB-TLS Zurück "TLS zur Datenbank" an "verschlüsselt" aus "ohne"; then DB_TLS="$UI_OUT"; fi ;;
    esac
  done
}
sm_db_kurz() { # eine Zeile für die Übersicht
  local f="" pw="$DB_PW_FILE$DB_PW_VORAB"
  [ -n "$DB_HOST" ] || f="Server"
  if [ -z "$pw" ] && sm_fehlt | grep -q Passwort; then f="${f:+$f, }Passwort"; fi
  if [ -n "$f" ]; then echo "(fehlt: $f)"; else echo "${DB_USER:-newsletter}@$DB_HOST:${DB_PORT:-3306}"; fi
}
uebersicht() {
  local sel="" fehlt db schluessel proxy tun="anlegen und ausrollen"
  [ "$NO_DEPLOY" != 1 ] || tun="anlegen (ohne Ausrollen)"
  while :; do
    db="$(sm_db_kurz)"
    schluessel="wird neu erzeugt"; [ -z "$ENC_FILE" ] || schluessel="aus $ENC_FILE"
    proxy="$(vorgabe NEWSLETTER_TRUSTED_PROXIES)"
    SM_SEL="$sel" sm_menue Einrichtung Abbrechen 'Wählen und ändern. Vor „Installieren“ wird nichts angelegt.' \
      Stack "$(vorgabe STACK)" \
      Abbild "$(vorgabe NEWSLETTER_IMAGE)" \
      Port "$(vorgabe NEWSLETTER_SWARM_PORT)" \
      Adresse "${WERT[NEWSLETTER_PUBLIC_URL]:-(fehlt)}" \
      Proxy-Netze "${proxy:-(leer)}" \
      Datenbank "$db" \
      Schlüssel "$schluessel" \
      Superadmin "${ADMIN_EMAIL:-(später anlegen)}" \
      Erweitert "Ressourcen, Protokoll, Sicherung" \
      Installieren "$tun" || fail "abgebrochen; nichts angelegt"
    sel="$UI_OUT"
    case "$sel" in
      Stack) sm_feld STACK Stack ;;
      Abbild) sm_feld NEWSLETTER_IMAGE Abbild ;;
      Port) sm_feld NEWSLETTER_SWARM_PORT Port ;;
      Adresse) sm_feld NEWSLETTER_PUBLIC_URL Adresse ;;
      Proxy-Netze) sm_feld NEWSLETTER_TRUSTED_PROXIES Proxy-Netze ;;
      Datenbank) sm_datenbank ;;
      Schlüssel) if ui_input Schlüssel "Datei mit einem vorhandenen Schlüssel (leer = neu erzeugen)" "$ENC_FILE"; then ENC_FILE="$UI_OUT"; fi ;;
      Superadmin)
        if ui_input Superadmin "E-Mail-Adresse der ersten Person mit Zugang (Einrichtungslink für den Passkey; leer = später)" "$ADMIN_EMAIL"; then
          if [ -z "$UI_OUT" ] || mailbox_ok "$UI_OUT"; then ADMIN_EMAIL="$UI_OUT"; ADMIN_NAME=""; else ui_msg "Ungültiger Wert" "E-Mail-Adresse erwartet"; fi
        fi ;;
      Erweitert) sm_erweitert ;;
      Installieren)
        fehlt="$(sm_fehlt)"
        if [ -n "$fehlt" ]; then ui_msg "Noch nicht vollständig" "$fehlt"
        elif ui_yesno Installieren "Stack $(vorgabe STACK), Port $(vorgabe NEWSLETTER_SWARM_PORT), ${WERT[NEWSLETTER_PUBLIC_URL]}"$'\n'"Datenbank ${DB_USER:-newsletter}@$DB_HOST"$'\n\n'"Jetzt $tun?"; then
          BESTAETIGT=1; return 0
        fi ;;
    esac
  done
}

# ------------------------------------------------ ohne Dialog: Zeilenfragen, Enter nimmt die Vorgabe
zeile_wert() { # KEY TEIL FRAGE
  [ -z "${WERT[$1]+x}" ] || return 0
  local vor
  vor="$(vorgabe "$1")"
  einr_unter "$2"
  while :; do
    frage "$vor" "$3"
    if [ -z "$REPLY" ] || [ "$REPLY" = "$vor" ]; then return 0; fi
    if validate "$1" "$REPLY"; then WERT[$1]="$REPLY"; return 0; fi
    ui_msg "Ungültiger Wert" "$V_ERR"
  done
}
zeile_db() { # VARIABLE VORGABE TEIL FRAGE
  [ -z "${!1}" ] || return 0
  einr_unter "$3"
  frage "$2" "$4"
  printf -v "$1" '%s' "$REPLY"
}
zeilenfragen() {
  local p
  EINR_VON=5
  ui_msg "Newsletter einrichten" "Nur der Server: Adresse, Stack, Datenbank, Schlüssel, erste Person mit Zugang. Enter nimmt die Vorgabe in [ ]."$'\n'"Alles andere stellen Sie nach der Anmeldung in der Verwaltung ein."
  einr_adresse
  einr_schritt
  zeile_wert STACK Stack "Name des Stacks"
  zeile_wert NEWSLETTER_IMAGE Abbild "Abbild"
  zeile_wert NEWSLETTER_SWARM_PORT Port "Port, auf den der TLS-Proxy leitet"
  zeile_wert NEWSLETTER_TRUSTED_PROXIES Proxy-Netze "Netze des Proxys (CIDR, leer = keine)"
  einr_schritt
  while [ -z "$DB_HOST" ]; do
    einr_unter "Server"
    frage "" "MariaDB-Server (Host); Datenbank und Benutzer müssen dort angelegt sein"
    DB_HOST="$REPLY"
  done
  zeile_db DB_PORT 3306 Port "Port der Datenbank"
  zeile_db DB_NAME newsletter Datenbank "Name der Datenbank"
  zeile_db DB_USER newsletter Benutzer "Benutzer der Datenbank"
  if [ -z "$DB_PW_FILE" ]; then einr_unter "Passwort"; passwort_fragen "Passwort des DB-Benutzers ${DB_USER:-newsletter}"; DB_PW_VORAB="$PW_NEU"; fi
  einr_schritt
  if [ -z "$ENC_FILE" ]; then frage "" "Datei mit einem vorhandenen Schlüssel (leer = neu erzeugen)"; ENC_FILE="$REPLY"; fi
  einr_verwalter
  if ui_yesno Erweitert "Erweiterte Werte ändern (Ressourcen, Protokoll, Sicherung)?"; then
    for p in "${ERWEITERT[@]}"; do zeile_wert "${p%%:*}" "${p#*:}" "${p#*:}"; done
  fi
  EINR_STILL=1
}

if [ "$YES" = 0 ]; then
  ui_mode
  if [ "$UI_MODE" = tui ]; then uebersicht; EINR_STILL=1; else zeilenfragen; fi
fi

STACK_NAME="$(vorgabe STACK)"
validate STACK "$STACK_NAME" || fail "--stack $STACK_NAME: $V_ERR"
WERT[STACK]="$STACK_NAME"
einr_adresse
DB_PORT="${DB_PORT:-3306}" DB_NAME="${DB_NAME:-newsletter}" DB_USER="${DB_USER:-newsletter}"
[ -n "$DB_HOST" ] || fail "--db-host fehlt (MariaDB-Server)"
validate_text "$DB_HOST" host || fail "--db-host $DB_HOST: $V_ERR"
db_port_ok "$DB_PORT" || fail "--db-port $DB_PORT: $V_ERR"
validate_text "$DB_NAME" dbident || fail "--db-name $DB_NAME: $V_ERR"
db_user_ok "$DB_USER" || fail "--db-user $DB_USER: $V_ERR"
case "$DB_TLS" in an) DB_QUERY="?ssl-mode=required" ;; aus) DB_QUERY="" ;; *) fail "--db-tls $DB_TLS: an oder aus" ;; esac
einr_flags_pruefen
einr_verwalter

# Schlüssel für die Mailserver-Passwörter: neu erzeugt oder aus einer Datei übernommen (Base64, genau 32 Byte).
ENC_KEY=""
if [ -n "$ENC_FILE" ]; then
  [ -r "$ENC_FILE" ] || fail "Schlüsseldatei $ENC_FILE nicht lesbar"
  ENC_KEY="$(tr -d '\r\n' < "$ENC_FILE")"
  [ "$(printf '%s' "$ENC_KEY" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" = 32 ] ||
    fail "--encryption-key-file: kein Base64-Schlüssel mit 32 Byte (erzeugen mit: openssl rand -base64 32)"
fi

# ---------------------------------------------------------------- .env aus der Vorlage bauen und prüfen
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi

# ---------------------------------------------------------------- Secrets
DB_SECRET="${STACK_NAME}_database_url" ENC_SECRET="${STACK_NAME}_encryption_key"
ALLE_SECRETS=("$DB_SECRET" "$ENC_SECRET")
declare -A ANLEGEN=()
for s in "${ALLE_SECRETS[@]}"; do
  if docker secret inspect "$s" >/dev/null 2>&1; then
    [ "$KEEP" = 1 ] || fail "Secret $s gibt es schon; nichts überschrieben. Benutzen mit --keep-secrets, ersetzen: docs/BETRIEB.md (Secrets)"
  else ANLEGEN[$s]=1; fi
done
passwort() { # Datei Frage Vorab -> PW
  if [ -z "$1" ] && [ -n "${3:-}" ]; then PW="$3"
  elif [ -n "$1" ]; then
    [ -r "$1" ] || fail "Passwortdatei $1 nicht lesbar"
    PW="$(tr -d '\r' < "$1")"
  else
    [ "$YES" = 0 ] || fail "$2: Passwortdatei fehlt (--db-password-file)"
    passwort_fragen "$2"; PW="$PW_NEU"
  fi
  [ -n "$PW" ] || fail "$2 ist leer"
}
urlenc() { # Prozent-Kodierung für Benutzer und Passwort in der Datenbank-URL
  local b out=""
  for b in $(printf '%s' "$1" | od -An -v -tx1); do
    case "$b" in 2d|2e|5f|7e|3[0-9]|4[1-9a-f]|5[0-9a]|6[1-9a-f]|7[0-9a]) out+="$(printf '%b' "\\x$b")" ;; *) out+="%${b^^}" ;; esac
  done
  printf '%s' "$out"
}
DB_URL=""
if [ -n "${ANLEGEN[$DB_SECRET]+x}" ]; then
  passwort "$DB_PW_FILE" "Passwort des DB-Benutzers $DB_USER" "$DB_PW_VORAB"
  DB_URL="mysql://$(urlenc "$DB_USER"):$(urlenc "$PW")@$DB_HOST:$DB_PORT/$DB_NAME$DB_QUERY"
fi
if [ -n "${ANLEGEN[$ENC_SECRET]+x}" ] && [ -z "$ENC_KEY" ] && [ "$DRY" = 0 ]; then
  command -v openssl >/dev/null || fail "openssl fehlt (für den Schlüssel der Mailserver-Passwörter)"
  ENC_KEY="$(openssl rand -base64 32)"
fi
PW=""

# ---------------------------------------------------------------- Übersicht
step "Erstinstallation Stack $STACK_NAME in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for p in NEWSLETTER_IMAGE:Abbild NEWSLETTER_PUBLIC_URL:Adresse NEWSLETTER_SWARM_PORT:Port \
         NEWSLETTER_TRUSTED_PROXIES:Proxy-Netze NEWSLETTER_BACKUP_COMMAND:Sicherung; do
  k="${p%%:*}"
  printf '    %-12s %s\n' "${p#*:}:" "$(show_val "$k" "$(vorgabe "$k")")"
done
secret_zweck() { # Secret -> Erklärung
  [ "$1" != "$ENC_SECRET" ] || printf ' (Schlüssel für die Mailserver-Passwörter, nie löschen)'
}
for s in "${ALLE_SECRETS[@]}"; do
  if [ -n "${ANLEGEN[$s]+x}" ]; then echo "    Secret $s: wird angelegt$(secret_zweck "$s")"; else echo "    Secret $s: vorhanden, bleibt"; fi
done
[ -z "${ANLEGEN[$DB_SECRET]+x}" ] || echo "    Datenbank:   mysql://$DB_USER:***@$DB_HOST:$DB_PORT/$DB_NAME$DB_QUERY"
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

if [ "$YES" = 0 ] && [ -z "$BESTAETIGT" ]; then
  if [ "$NO_DEPLOY" = 1 ]; then ui_yesno Anlegen ".env und Secrets jetzt anlegen?" || fail "abgebrochen"
  else ui_yesno Anlegen ".env und Secrets anlegen und gleich ausrollen (update.sh)?" || fail "abgebrochen"; fi
fi

# ---------------------------------------------------------------- Anlegen
for s in "${ALLE_SECRETS[@]}"; do
  [ -n "${ANLEGEN[$s]+x}" ] || continue
  case "$s" in
    "$DB_SECRET") wert="$DB_URL" ;;
    *) wert="$ENC_KEY" ;;
  esac
  printf '%s' "$wert" | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
  echo "    Secret $s angelegt$(secret_zweck "$s")"
done
wert="" DB_URL="" ENC_KEY=""
[ ! -e "$ZIEL" ] || fail "$ZIEL ist inzwischen entstanden; nichts überschrieben (Secrets sind angelegt: erneut mit --keep-secrets)"
write_atomic "$ZIEL"
echo "    $ZIEL angelegt (Modus 0600)"

proxy_ziel() {
  echo
  echo "TLS-Proxy des Servers: auf http://127.0.0.1:${WERT[NEWSLETTER_SWARM_PORT]:-38090} leiten, X-Forwarded-For setzen"
  echo "(nginx: proxy_set_header X-Forwarded-For \$remote_addr). Den Port von außen sperren (docs/BETRIEB.md)."
}
naechster_schritt() { # genau ein nächster Schritt, und zwar einer, der in diesem Zustand gelingt
  local datei="" anlegen
  [ "$ZIEL" = "$ROOT/.env" ] || datei=" --env-file $ZIEL"
  anlegen="deploy/swarm/admin.sh anlegen$datei --email <adresse> --name \"<name>\""
  echo
  if [ "$NO_DEPLOY" = 1 ]; then
    echo "NÄCHSTER SCHRITT: ausrollen (zeigt, was neu ist, und fragt vorher):"
    echo "  deploy/swarm/update.sh$datei${TAG:+ --tag $TAG}"
    echo "Wenn die App läuft, die erste Person mit Zugang anlegen (Einrichtungslink für einen Passkey, 60 Minuten gültig):"
  else
    echo "NÄCHSTER SCHRITT: erste Person mit Zugang anlegen (Einrichtungslink für einen Passkey, 60 Minuten gültig):"
  fi
  echo "  $anlegen"
  proxy_ziel
  echo "Nach der Anmeldung unter \"Mailserver\" den Postausgang mit Absender einrichten (Test-Mail)."
  echo "Das Secret ${STACK_NAME}_encryption_key nicht löschen (Schlüssel der Mailserver-Passwörter)."
  echo "Später: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update)."
}
if [ "$NO_DEPLOY" = 1 ]; then
  step "fertig ohne Ausrollen: Es läuft noch nichts."
  naechster_schritt
  exit 0
fi

step "Trockenlauf von update.sh"
"${UPDATE[@]}" --env-file "$ZIEL" --dry-run ${TAG:+--tag "$TAG"}
"${UPDATE[@]}" --env-file "$ZIEL" ${TAG:+--tag "$TAG"} --yes

if [ -n "$ADMIN_EMAIL" ]; then
  step "Erste Person mit Zugang $ADMIN_EMAIL anlegen"
  id="$(docker ps -q -f "label=com.docker.swarm.service.name=${STACK_NAME}_app" | head -1)"
  if [ -n "$id" ]; then
    docker exec "$id" /usr/local/bin/newsletter benutzer anlegen --email "$ADMIN_EMAIL" --name "$ADMIN_NAME" ||
      fail "Zugang nicht angelegt (docker service logs ${STACK_NAME}_app)"
    echo "    Den Link oben an $ADMIN_EMAIL geben: damit richtet die Person ihren Passkey ein (60 Minuten gültig)."
    echo "    Danach unter \"Mailserver\" den Postausgang mit Absender einrichten; bis dahin gehen keine Mails hinaus."
    proxy_ziel
    exit 0
  fi
  echo "    Keine Replik auf diesem Knoten; auf dem Knoten mit ${STACK_NAME}_app ausführen:"
fi
naechster_schritt
