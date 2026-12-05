#!/usr/bin/env bash
# Erstinstallation des Newsletters auf einem Swarm-Manager: legt .env (Modus 0600) und die Docker-Secrets
# <STACK>_database_url, <STACK>_smtp_pass, <STACK>_website_key und <STACK>_turnstile_secret an, zeigt den Trockenlauf von update.sh und rollt dann mit update.sh aus.
# Fehlt das Overlay-Netz proxy des zentralen Proxys, legt es setup.sh mit an (overlay, attachable).
# Fehlende Angaben fragt das Skript ab (Passwörter verdeckt); mit --yes läuft es ohne Rückfrage, dann müssen alle
# Pflichtangaben als Option kommen. Eine vorhandene .env oder vorhandene Secrets werden nie überschrieben.
# Später ändern: deploy/swarm/settings.sh (Werte), deploy/swarm/update.sh (Update, Rückweg).
#
# Aufruf: deploy/swarm/setup.sh [Optionen]
#   --public-url URL           öffentliche Adresse, z. B. https://newsletter.example.test           (Pflicht)
#   --sender-name TEXT         Absendername (Standard: Wert der Vorlage)
#   --smtp-from ADRESSE        Absenderadresse                                                       (Pflicht)
#   --smtp-host HOST           Postausgang                                                           (Pflicht)
#   --smtp-port PORT           Standard 587
#   --smtp-tls MODUS           required (Standard), wrapper (Port 465) oder none (nur Mailpit, ohne Benutzer)
#   --smtp-user NAME           Benutzer am Postausgang (leer = ohne Anmeldung)
#   --smtp-password-file DATEI Passwort des Postausgangs (sonst verdeckte Abfrage; ohne Benutzer nicht nötig)
#   --report-to ADRESSEN       Empfänger der Versandberichte (kommagetrennt)
#   --test-addresses ADRESSEN  Prüfadressen für Test-Mails (kommagetrennt)
#   --trusted-proxies NETZE    Netz des Reverse-Proxys (CIDR, kommagetrennt), z. B. 10.0.0.0/8
#   --db-host HOST             MariaDB-Server                                                        (Pflicht)
#   --db-port PORT             Standard 3306
#   --db-name NAME             Standard newsletter
#   --db-user NAME             Standard newsletter
#   --db-password-file DATEI   Passwort des DB-Benutzers (sonst verdeckte Abfrage)
#   --db-tls an|aus            TLS zur Datenbank (Standard an: ?ssl-mode=required)
#   --website-key-file DATEI   Schlüssel der Website-Anbindung (PHP-Bibliothek, mind. 32 Zeichen; openssl rand -hex 32)
#   --turnstile-secret-file DATEI  geheimer Turnstile-Schlüssel der Website (nur zusammen mit --website-key-file;
#                              ohne beide ist die Website-Anbindung aus)
#   --backup-command BEFEHL    Sicherung vor jedem Update (NEWSLETTER_BACKUP_COMMAND)
#   --stack NAME               Stackname (Standard newsletter)
#   --tag TAG                  Stand für update.sh (sha-<kurz> oder 1.2.3; Standard: der Build hinter latest)
#   --admin-email ADRESSE      nach dem Ausrollen den ersten Verwalter anlegen (mit --admin-name)
#   --admin-name NAME
#   --env-file DATEI           Ziel der Env-Datei (Standard: .env im Projektordner)
#   --keep-secrets             vorhandene Secrets benutzen statt abzubrechen (z. B. nach einem abgebrochenen Lauf)
#   --no-deploy                nur .env und Secrets anlegen, nicht ausrollen
#   --dry-run                  alles zeigen, nichts ändern
#   --yes                      nicht nachfragen
set -euo pipefail
SETUP_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
# Prüfung, Quotierung und Schreiben der .env teilt sich setup.sh mit settings.sh (eine Tabelle, eine Prüfung).
# shellcheck source=deploy/swarm/settings.sh
source "$SETUP_DIR/settings.sh"
ROOT="$SETTINGS_ROOT"
TEMPLATE="$ROOT/.env.example"

fail() { echo "Fehler: $*" >&2; exit 1; }
step() { echo "==> $*"; }

declare -A WERT=()
ZIEL="$ROOT/.env" STACK_NAME="" TAG="" DRY=0 YES=0 NO_DEPLOY=0 KEEP=0
DB_HOST="" DB_PORT=3306 DB_NAME=newsletter DB_USER=newsletter DB_TLS=an DB_PW_FILE="" SMTP_PW_FILE=""
WEB_KEY_FILE="" TS_FILE=""
ADMIN_EMAIL="" ADMIN_NAME=""

while [ $# -gt 0 ]; do
  wert="${2-}"
  case "$1" in
    --public-url) WERT[NEWSLETTER_PUBLIC_URL]="$wert" ;;
    --sender-name) WERT[NEWSLETTER_SENDER_NAME]="$wert" ;;
    --smtp-from) WERT[SMTP_FROM]="$wert" ;;
    --smtp-host) WERT[SMTP_HOST]="$wert" ;;
    --smtp-port) WERT[SMTP_PORT]="$wert" ;;
    --smtp-tls) WERT[SMTP_TLS]="$wert" ;;
    --smtp-user) WERT[SMTP_USER]="$wert" ;;
    --report-to) WERT[NEWSLETTER_REPORT_TO]="$wert" ;;
    --test-addresses) WERT[NEWSLETTER_MCP_TEST_ADDRESSES]="$wert" ;;
    --trusted-proxies) WERT[NEWSLETTER_TRUSTED_PROXIES]="$wert" ;;
    --backup-command) WERT[NEWSLETTER_BACKUP_COMMAND]="$wert" ;;
    --stack) STACK_NAME="$wert" ;;
    --smtp-password-file) SMTP_PW_FILE="$wert" ;;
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
    --keep-secrets|--no-deploy|--dry-run|--yes|-h|--help) ;;
    *) fail "unbekannte Option $1 (--help)" ;;
  esac
  case "$1" in
    --keep-secrets) KEEP=1; shift ;;
    --no-deploy) NO_DEPLOY=1; shift ;;
    --dry-run) DRY=1; shift ;;
    --yes) YES=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "$0" | sed 's/^# \{0,1\}//'; exit 0 ;;
    *) [ $# -ge 2 ] || fail "Wert fehlt für $1"; shift 2 ;;
  esac
done
[[ $ZIEL == /* ]] || ZIEL="$PWD/$ZIEL"
if [ "$YES" = 0 ] && ! [ -t 0 ]; then fail "ohne Terminal nur mit --yes (alle Pflichtangaben als Optionen)"; fi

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
# Overlay-Netz proxy: dort hängen der zentrale Proxy und der Dienst app (stack.yaml, external). Fehlt es, legt
# setup.sh es mit den Secrets an (wie das Formular-Backend sein Netz); ein anderes Netz gleichen Namens bricht ab.
PROXY_NETZ=proxy PROXY_NEU=0
proxy_art="$(docker network inspect "$PROXY_NETZ" --format '{{.Driver}}/{{.Scope}}' 2>/dev/null || true)"
case "$proxy_art" in
  overlay/swarm) ;;
  "") PROXY_NEU=1 ;;
  *) fail "Netz $PROXY_NETZ gibt es schon, aber als $proxy_art statt overlay/swarm; nichts angelegt.
  Der zentrale Proxy und der Newsletter brauchen ein Swarm-Overlay-Netz $PROXY_NETZ (Deploy-Anleitung, Abschnitt Swarm/Vorher).
  Prüfen: docker network inspect $PROXY_NETZ. Wird es nicht mehr gebraucht: docker network rm $PROXY_NETZ, dann setup.sh erneut;
  setup.sh legt es dann als Overlay-Netz an." ;;
esac

# ---------------------------------------------------------------- Angaben
frage() { # VARIABLE Frage [verdeckt] -> REPLY
  local def="$1" text="$2"
  if [ "${3:-}" = verdeckt ]; then read -r -s -p "$text: " REPLY; echo; return; fi
  read -r -p "$text${def:+ [$def]}: " REPLY
  REPLY="${REPLY:-$def}"
}
angabe() { # KEY Frage Pflicht(1/0) Option
  local k="$1" text="$2" pflicht="$3" opt="$4" def
  def="${T_DEF[$k]-}"
  if [ -n "${WERT[$k]+x}" ]; then
    validate "$k" "${WERT[$k]}" || fail "$opt ${WERT[$k]}: $V_ERR"
    return
  fi
  if [ "$YES" = 1 ]; then
    [ "$pflicht" = 0 ] || [ -n "$def" ] || fail "$opt fehlt ($text)"
    WERT[$k]="$def"; return
  fi
  while :; do
    frage "$def" "$text"
    if [ -z "$REPLY" ] && [ "$pflicht" = 1 ]; then echo "  Pflichtangabe."; continue; fi
    if validate "$k" "$REPLY"; then WERT[$k]="$REPLY"; return; fi
    echo "  $V_ERR"
  done
}
STACK_NAME="${STACK_NAME:-newsletter}"
validate STACK "$STACK_NAME" || fail "--stack $STACK_NAME: $V_ERR"
WERT[STACK]="$STACK_NAME"
# Standard für den Absender ist der Wert der Vorlage (Beispielpraxis), sonst gilt der Default der Tabelle.
T_DEF[NEWSLETTER_SENDER_NAME]="$(sed -n 's/^NEWSLETTER_SENDER_NAME=//p' "$TEMPLATE" | head -1)"
angabe NEWSLETTER_PUBLIC_URL "Öffentliche Adresse (https://…)" 1 --public-url
angabe NEWSLETTER_SENDER_NAME "Absendername" 1 --sender-name
angabe SMTP_FROM "Absenderadresse" 1 --smtp-from
angabe SMTP_HOST "Postausgang (Server)" 1 --smtp-host
angabe SMTP_PORT "Postausgang (Port)" 1 --smtp-port
angabe SMTP_TLS "Verschlüsselung (required, wrapper, none)" 1 --smtp-tls
angabe SMTP_USER "Benutzer am Postausgang (leer = ohne Anmeldung)" 0 --smtp-user
angabe NEWSLETTER_REPORT_TO "Empfänger der Versandberichte (kommagetrennt, leer = keiner)" 0 --report-to
angabe NEWSLETTER_MCP_TEST_ADDRESSES "Prüfadressen für Test-Mails (kommagetrennt)" 0 --test-addresses
angabe NEWSLETTER_TRUSTED_PROXIES "Netz des Reverse-Proxys (CIDR, z. B. 10.0.0.0/8)" 0 --trusted-proxies
angabe NEWSLETTER_BACKUP_COMMAND "Sicherungsbefehl vor jedem Update (leer = update.sh fragt nach)" 0 --backup-command

# Datenbank (nur für das Secret, nichts davon steht in der .env)
if [ -z "$DB_HOST" ]; then
  [ "$YES" = 0 ] || fail "--db-host fehlt (MariaDB-Server)"
  while [ -z "$DB_HOST" ]; do frage "" "MariaDB-Server (Host)"; DB_HOST="$REPLY"; done
  frage "$DB_PORT" "MariaDB-Port"; DB_PORT="$REPLY"
  frage "$DB_NAME" "Datenbank"; DB_NAME="$REPLY"
  frage "$DB_USER" "DB-Benutzer"; DB_USER="$REPLY"
  frage "$DB_TLS" "TLS zur Datenbank (an/aus)"; DB_TLS="$REPLY"
fi
validate_text "$DB_HOST" host || fail "--db-host $DB_HOST: $V_ERR"
if ! [[ $DB_PORT =~ ^[0-9]{1,5}$ ]] || [ "$DB_PORT" -lt 1 ] || [ "$DB_PORT" -gt 65535 ]; then fail "--db-port $DB_PORT: Port 1 bis 65535"; fi
validate_text "$DB_NAME" dbident || fail "--db-name $DB_NAME: $V_ERR"
[[ $DB_USER =~ ^[A-Za-z][A-Za-z0-9_.-]{0,79}$ ]] || fail "--db-user $DB_USER: Buchstaben, Ziffern, _ . -"
case "$DB_TLS" in an) DB_QUERY="?ssl-mode=required" ;; aus) DB_QUERY="" ;; *) fail "--db-tls $DB_TLS: an oder aus" ;; esac
if [ -n "$ADMIN_EMAIL" ]; then
  mailbox_ok "$ADMIN_EMAIL" || fail "--admin-email $ADMIN_EMAIL: E-Mail-Adresse erwartet"
  [ -n "$ADMIN_NAME" ] || fail "--admin-name fehlt (Name des ersten Verwalters)"
fi

# Website-Anbindung (PHP-Bibliothek): Schlüssel und Turnstile-Geheimnis nur zusammen; ohne beide aus.
if [ -z "$WEB_KEY_FILE$TS_FILE" ] && [ "$YES" = 0 ]; then
  frage "" "Datei mit dem Schlüssel der Website-Anbindung (leer = aus)"; WEB_KEY_FILE="$REPLY"
  [ -z "$WEB_KEY_FILE" ] || { frage "" "Datei mit dem geheimen Turnstile-Schlüssel der Website"; TS_FILE="$REPLY"; }
fi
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
DB_SECRET="${STACK_NAME}_database_url" SMTP_SECRET="${STACK_NAME}_smtp_pass"
WEB_SECRET="${STACK_NAME}_website_key" TS_SECRET_NAME="${STACK_NAME}_turnstile_secret"
ALLE_SECRETS=("$DB_SECRET" "$SMTP_SECRET" "$WEB_SECRET" "$TS_SECRET_NAME")
declare -A ANLEGEN=()
for s in "${ALLE_SECRETS[@]}"; do
  if docker secret inspect "$s" >/dev/null 2>&1; then
    [ "$KEEP" = 1 ] || fail "Secret $s gibt es schon; nichts überschrieben. Benutzen mit --keep-secrets, ersetzen: docs/BETRIEB.md (Secrets)"
  else ANLEGEN[$s]=1; fi
done
passwort() { # Datei Frage -> PW
  if [ -n "$1" ]; then
    [ -r "$1" ] || fail "Passwortdatei $1 nicht lesbar"
    PW="$(tr -d '\r' < "$1")"
  else
    [ "$YES" = 0 ] || fail "$2: Passwortdatei fehlt (--db-password-file bzw. --smtp-password-file)"
    frage "" "$2" verdeckt; PW="$REPLY"
    frage "" "$2 (wiederholen)" verdeckt; [ "$REPLY" = "$PW" ] || fail "die Eingaben stimmen nicht überein"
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
DB_URL="" SMTP_PW=""
if [ -n "${ANLEGEN[$DB_SECRET]+x}" ]; then
  passwort "$DB_PW_FILE" "Passwort des DB-Benutzers $DB_USER"
  DB_URL="mysql://$(urlenc "$DB_USER"):$(urlenc "$PW")@$DB_HOST:$DB_PORT/$DB_NAME$DB_QUERY"
fi
if [ -n "${ANLEGEN[$SMTP_SECRET]+x}" ]; then
  if [ -n "${WERT[SMTP_USER]}" ]; then passwort "$SMTP_PW_FILE" "Passwort von ${WERT[SMTP_USER]} am Postausgang"; SMTP_PW="$PW"
  else SMTP_PW="unbenutzt"; fi  # ohne Benutzer liest das Programm das Secret nicht; der Stack verlangt es trotzdem
fi
PW=""

# ---------------------------------------------------------------- Übersicht
step "Erstinstallation Stack $STACK_NAME in $ROOT"
echo "    .env:        $ZIEL (Modus 0600)"
for k in NEWSLETTER_PUBLIC_URL NEWSLETTER_SENDER_NAME SMTP_FROM SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USER \
         NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES NEWSLETTER_BACKUP_COMMAND; do
  printf '    %-30s %s\n' "$k" "$(show_val "$k" "${WERT[$k]}")"
done
for s in "${ALLE_SECRETS[@]}"; do
  if [ -n "${ANLEGEN[$s]+x}" ]; then echo "    Secret $s: wird angelegt"; else echo "    Secret $s: vorhanden, bleibt"; fi
done
if [ -n "$WEB_KEY_FILE" ]; then echo "    Website-Anbindung: an (Schlüssel und Turnstile)"; else echo "    Website-Anbindung: aus"; fi
if [ "$PROXY_NEU" = 1 ]; then echo "    Netz $PROXY_NETZ: fehlt, wird als Overlay-Netz angelegt"; else echo "    Netz $PROXY_NETZ: vorhanden"; fi
[ -z "${ANLEGEN[$DB_SECRET]+x}" ] || echo "    Datenbank:   mysql://$DB_USER:***@$DB_HOST:$DB_PORT/$DB_NAME$DB_QUERY"
print_check | grep -v '^Ergebnis' | sed 's/^/    /' || true
UPDATE=("$BASH" "$SETUP_DIR/update.sh")

PROXY_ANLEGEN=(docker network create --driver overlay --attachable "$PROXY_NETZ")
proxy_hinweis() {
  echo "    Der zentrale Proxy muss ebenfalls am Netz $PROXY_NETZ hängen und auf ${STACK_NAME}_app:8080 leiten, z. B."
  echo "      docker service update --network-add $PROXY_NETZ <Dienst des Proxys>"
}
if [ "$DRY" = 1 ]; then
  if [ "$PROXY_NEU" = 1 ]; then echo "    [trocken] ${PROXY_ANLEGEN[*]}"; proxy_hinweis; fi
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
  was=".env und Secrets"; [ "$PROXY_NEU" = 0 ] || was+=" und Netz $PROXY_NETZ"
  read -r -p "$was jetzt anlegen? [j/N] " a; [[ $a == [jJ] ]] || fail "abgebrochen"
fi

# ---------------------------------------------------------------- Anlegen
if [ "$PROXY_NEU" = 1 ]; then
  "${PROXY_ANLEGEN[@]}" >/dev/null || fail "Netz $PROXY_NETZ nicht angelegt (docker network create); nichts weiter angelegt"
  echo "    Netz $PROXY_NETZ angelegt (overlay, attachable)"
  proxy_hinweis
fi
for s in "${ALLE_SECRETS[@]}"; do
  [ -n "${ANLEGEN[$s]+x}" ] || continue
  case "$s" in
    "$DB_SECRET") wert="$DB_URL" ;;
    "$SMTP_SECRET") wert="$SMTP_PW" ;;
    "$WEB_SECRET") wert="$WEB_KEY" ;;
    *) wert="$TS_SECRET" ;;
  esac
  printf '%s' "$wert" | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
  echo "    Secret $s angelegt"
done
wert="" DB_URL="" SMTP_PW="" WEB_KEY="" TS_SECRET=""
[ ! -e "$ZIEL" ] || fail "$ZIEL ist inzwischen entstanden; nichts überschrieben (Secrets sind angelegt: erneut mit --keep-secrets)"
write_atomic "$ZIEL"
echo "    $ZIEL angelegt (Modus 0600)"

naechster_schritt() {
  echo
  echo "Nächster Schritt: ersten Verwalter anlegen (Einrichtungslink für einen Passkey, 60 Minuten gültig):"
  echo "  docker exec \$(docker ps -q -f label=com.docker.swarm.service.name=${STACK_NAME}_app | head -1) \\"
  echo "    /usr/local/bin/newsletter benutzer anlegen --email <adresse> --name \"<name>\""
  echo "Werte später ändern: deploy/swarm/settings.sh; Update: deploy/swarm/update.sh (Deploy-Anleitung, Abschnitt Swarm)."
}
if [ "$NO_DEPLOY" = 1 ]; then
  step "fertig ohne Ausrollen. Weiter mit: deploy/swarm/update.sh --dry-run${TAG:+ --tag $TAG}, danach ohne --dry-run"
  naechster_schritt
  exit 0
fi

step "Trockenlauf von update.sh"
"${UPDATE[@]}" --env-file "$ZIEL" --dry-run ${TAG:+--tag "$TAG"}
if [ "$YES" = 1 ]; then
  "${UPDATE[@]}" --env-file "$ZIEL" ${TAG:+--tag "$TAG"} --yes
else
  read -r -p "Jetzt ausrollen (update.sh)? [j/N] " a
  [[ $a == [jJ] ]] || { echo "Nicht ausgerollt. Später: deploy/swarm/update.sh${TAG:+ --tag $TAG}"; naechster_schritt; exit 0; }
  "${UPDATE[@]}" --env-file "$ZIEL" ${TAG:+--tag "$TAG"}
fi

if [ -n "$ADMIN_EMAIL" ]; then
  step "Ersten Verwalter $ADMIN_EMAIL anlegen"
  id="$(docker ps -q -f "label=com.docker.swarm.service.name=${STACK_NAME}_app" | head -1)"
  if [ -n "$id" ]; then
    docker exec "$id" /usr/local/bin/newsletter benutzer anlegen --email "$ADMIN_EMAIL" --name "$ADMIN_NAME" ||
      fail "Verwalter nicht angelegt (docker service logs ${STACK_NAME}_app)"
    echo "    Den Link oben an $ADMIN_EMAIL geben: damit richtet die Person ihren Passkey ein (60 Minuten gültig)."
    exit 0
  fi
  echo "    Keine Replik auf diesem Knoten; auf dem Knoten mit ${STACK_NAME}_app ausführen:"
fi
naechster_schritt
