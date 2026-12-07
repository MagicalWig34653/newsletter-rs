#!/usr/bin/env bash
# Erstinstallation des Newsletters auf einem Swarm-Manager: legt .env (Modus 0600) und die Docker-Secrets
# <STACK>_database_url, <STACK>_encryption_key, <STACK>_website_key und <STACK>_turnstile_secret an, zeigt den Trockenlauf von update.sh und rollt dann mit update.sh aus.
# Gefragt wird nur die Technik (Datenbank, Port, Adresse, Schlüssel, erster Verwalter). Mailserver und Absender richtet
# der erste Verwalter danach in der Verwaltung unter \"Mailserver\" ein; bis dahin gehen keine Mails hinaus.
# Kein vorhandenes Docker-Netz nötig (wie Todolino): der Stack bringt sein Netz mit und veröffentlicht die App auf
# einem Host-Port; der TLS-Proxy des Servers leitet auf http://127.0.0.1:<Port>.
# Fehlende Angaben fragt das Skript ab (Passwörter verdeckt); mit --yes läuft es ohne Rückfrage, dann müssen alle
# Pflichtangaben als Option kommen. Eine vorhandene .env oder vorhandene Secrets werden nie überschrieben.
# Später ändern: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update, Rückweg).
#
# Aufruf: deploy/swarm/setup.sh [Optionen]
#   --public-url URL           öffentliche Adresse, z. B. https://newsletter.example.test           (Pflicht; auch --domain
#                              mit nur dem Namen, dann https://)
#   --report-to ADRESSEN       Empfänger der Versandberichte (kommagetrennt)
#   --test-addresses ADRESSEN  Prüfadressen für Test-Mails (kommagetrennt)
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
DB_PW_VORAB="" DB_HOST="" DB_PORT=3306 DB_NAME=newsletter DB_USER=newsletter DB_TLS=an DB_PW_FILE="" ENC_FILE=""
WEB_KEY_FILE="" TS_FILE=""
ADMIN_EMAIL="" ADMIN_NAME=""

while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url|--domain) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --report-to) WERT[NEWSLETTER_REPORT_TO]="$wert" ;;
    --test-addresses) WERT[NEWSLETTER_MCP_TEST_ADDRESSES]="$wert" ;;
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
    --website-key-file) WEB_KEY_FILE="$wert" ;;
    --turnstile-secret-file) TS_FILE="$wert" ;;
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

# ---------------------------------------------------------------- Angaben (drei Fragen, siehe lib.sh)
STACK_NAME="${STACK_NAME:-newsletter}"
validate STACK "$STACK_NAME" || fail "--stack $STACK_NAME: $V_ERR"
WERT[STACK]="$STACK_NAME"
if [ "$YES" = 0 ]; then
  ui_msg "Newsletter einrichten" "Drei kurze Fragen: Adresse, Datenbank, erste Person mit Zugang."$'\n\n'"Alles andere bekommt einen Standard. Postausgang und Absender richten Sie nach der Anmeldung in der Verwaltung unter \"Mailserver\" ein; weitere Werte später mit deploy/swarm/settings.sh."
fi
einr_adresse
# Schritt Datenbank (nur der Server; Port, Name, Benutzer und TLS haben Standardwerte, Optionen --db-port usw.)
einr_schritt
if [ -z "$DB_HOST" ]; then
  [ "$YES" = 0 ] || fail "--db-host fehlt (MariaDB-Server)"
  while [ -z "$DB_HOST" ]; do
    einr_unter "Server"
    frage "" "MariaDB-Server (Host)"$'\n'"Datenbank und Benutzer \"$DB_NAME\" müssen dort bereits angelegt sein."
    DB_HOST="$REPLY"
  done
fi
if [ -z "$DB_PW_FILE" ] && [ "$YES" = 0 ]; then einr_unter "Passwort"; passwort_fragen "Passwort des DB-Benutzers $DB_USER"; DB_PW_VORAB="$PW_NEU"; fi
validate_text "$DB_HOST" host || fail "--db-host $DB_HOST: $V_ERR"
if ! [[ $DB_PORT =~ ^[0-9]{1,5}$ ]] || [ "$DB_PORT" -lt 1 ] || [ "$DB_PORT" -gt 65535 ]; then fail "--db-port $DB_PORT: Port 1 bis 65535"; fi
validate_text "$DB_NAME" dbident || fail "--db-name $DB_NAME: $V_ERR"
[[ $DB_USER =~ ^[A-Za-z][A-Za-z0-9_.-]{0,79}$ ]] || fail "--db-user $DB_USER: Buchstaben, Ziffern, _ . -"
case "$DB_TLS" in an) DB_QUERY="?ssl-mode=required" ;; aus) DB_QUERY="" ;; *) fail "--db-tls $DB_TLS: an oder aus" ;; esac
einr_flags_pruefen
einr_verwalter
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
for k in "${!WERT[@]}"; do queue_set "$k" "${WERT[$k]}"; done
build_new_lines
printf '%s\n' "${NEW_LINES[@]}" > "$ENV_FILE"
PEND_SET=(); env_load; check_all
if [ "${#CHK_ERR[@]}" -gt 0 ]; then print_check >&2 || true; fail "die Angaben ergäben eine ungültige .env; nichts angelegt"; fi

# ---------------------------------------------------------------- Secrets
DB_SECRET="${STACK_NAME}_database_url" ENC_SECRET="${STACK_NAME}_encryption_key"
WEB_SECRET="${STACK_NAME}_website_key" TS_SECRET_NAME="${STACK_NAME}_turnstile_secret"
ALLE_SECRETS=("$DB_SECRET" "$ENC_SECRET" "$WEB_SECRET" "$TS_SECRET_NAME")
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
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_SWARM_PORT NEWSLETTER_TRUSTED_PROXIES \
         NEWSLETTER_BACKUP_COMMAND; do
  printf '    %-30s %s\n' "$k" "$(show_val "$k" "${WERT[$k]-}")"
done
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

if [ "$YES" = 0 ]; then
  if [ "$NO_DEPLOY" = 1 ]; then ui_yesno Anlegen ".env und Secrets jetzt anlegen?" || fail "abgebrochen"
  else ui_yesno Anlegen ".env und Secrets anlegen und gleich ausrollen (update.sh)?" || fail "abgebrochen"; fi
fi

# ---------------------------------------------------------------- Anlegen
for s in "${ALLE_SECRETS[@]}"; do
  [ -n "${ANLEGEN[$s]+x}" ] || continue
  case "$s" in
    "$DB_SECRET") wert="$DB_URL" ;;
    "$ENC_SECRET") wert="$ENC_KEY" ;;
    "$WEB_SECRET") wert="$WEB_KEY" ;;
    *) wert="$TS_SECRET" ;;
  esac
  printf '%s' "$wert" | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
  echo "    Secret $s angelegt$(secret_zweck "$s")"
done
wert="" DB_URL="" ENC_KEY="" WEB_KEY="" TS_SECRET=""
[ ! -e "$ZIEL" ] || fail "$ZIEL ist inzwischen entstanden; nichts überschrieben (Secrets sind angelegt: erneut mit --keep-secrets)"
write_atomic "$ZIEL"
echo "    $ZIEL angelegt (Modus 0600)"

proxy_ziel() {
  echo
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
