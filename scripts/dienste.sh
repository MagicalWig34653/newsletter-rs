# Gemeinsame Hilfen: eigene MariaDB- und Mailpit-Container auf freien Ports starten und wieder entfernen.
# Wird von den anderen Skripten mit `source` geladen. Entfernt nur Container mit dem übergebenen Namen.

MARIADB_IMAGE=${MARIADB_IMAGE:-mariadb:11}
MAILPIT_IMAGE=${MAILPIT_IMAGE:-axllent/mailpit}
DB_ROOT_PW=${DB_ROOT_PW:-testpw}

# Fester Schlüssel für die Mailserver-Passwörter (nur Tests und Bilder, nie im Betrieb). SMTP_* unten sind nur
# noch die Quelle der einmaligen Übernahme: beim ersten Start entsteht daraus ein Mailserver. Mit APP_SMTP_FROM=
# (leer) gibt es keine Übernahme, die Verwaltung startet ohne Mailserver.
TEST_SCHLUESSEL=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=

# mariadb_start NAME -> setzt TEST_DATABASE_URL
mariadb_start() {
  docker rm -f "$1" >/dev/null 2>&1 || true
  docker run -d --name "$1" -e MARIADB_ROOT_PASSWORD="$DB_ROOT_PW" -p 127.0.0.1::3306 "$MARIADB_IMAGE" >/dev/null
  local port
  port=$(docker port "$1" 3306/tcp | head -1 | sed 's/.*://')
  for _ in $(seq 1 360); do
    docker exec "$1" healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 && break
    sleep 0.5
  done
  docker exec "$1" healthcheck.sh --connect --innodb_initialized >/dev/null || { echo "MariaDB startet nicht" >&2; return 1; }
  export TEST_DATABASE_URL="mysql://root:$DB_ROOT_PW@127.0.0.1:$port"
}

# mailpit_start NAME [MAILPIT-OPTIONEN …] -> setzt E2E_SMTP_ADDR und E2E_MAILPIT_API
mailpit_start() {
  docker rm -f "$1" >/dev/null 2>&1 || true
  docker run -d --name "$1" -p 127.0.0.1::1025 -p 127.0.0.1::8025 "$MAILPIT_IMAGE" "${@:2}" >/dev/null
  export E2E_SMTP_ADDR
  E2E_SMTP_ADDR=$(docker port "$1" 1025/tcp | head -1)
  export E2E_MAILPIT_API
  E2E_MAILPIT_API=http://$(docker port "$1" 8025/tcp | head -1)
  for _ in $(seq 1 50); do curl -fs "$E2E_MAILPIT_API/api/v1/info" >/dev/null && return 0; sleep 0.2; done
  echo "Mailpit nicht erreichbar" >&2
  return 1
}

container_weg() {
  # -v: auch das anonyme Datenvolume des MariaDB-Abbilds, sonst füllt jeder Lauf die Docker-Platte.
  for n in "$@"; do docker rm -fv "$n" >/dev/null 2>&1 || true; done
}

# playwright_bereit: installiert Playwright (ohne Browser-Download) nach scripts/node_modules.
playwright_bereit() {
  PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm install --silent --no-save --no-package-lock --no-audit --no-fund \
    --prefix "$ROOT/scripts" "playwright@${PLAYWRIGHT_VERSION:-1.65.1}" >/dev/null
}

# app_start BINARY LOGDATEI [ZUSÄTZLICHE VARIABLEN...] -> setzt APP_PID und BASE
# Braucht eine leere Datenbank in $APP_DB_URL.
app_start() {
  local bin=$1 log=$2
  shift 2
  local port
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  # localhost statt IP: Passkeys (WebAuthn) brauchen einen Namen.
  BASE=http://localhost:$port
  env -i PATH="$PATH" "$@" \
    NEWSLETTER_LISTEN=127.0.0.1:$port \
    DATABASE_URL="$APP_DB_URL" \
    NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" NEWSLETTER_MAILSERVER_INTERN="${APP_INTERN:-an}" \
    NEWSLETTER_PUBLIC_URL="$BASE" \
    NEWSLETTER_SENDER_NAME="${NEWSLETTER_SENDER_NAME:-Beispielpraxis}" \
    SMTP_HOST="${E2E_SMTP_ADDR%:*}" SMTP_PORT="${E2E_SMTP_ADDR##*:}" SMTP_TLS=none SMTP_FROM="${APP_SMTP_FROM-newsletter@example.test}" \
    "$bin" >"$log" 2>&1 &
  APP_PID=$!
  for _ in $(seq 1 600); do curl -fs "$BASE/healthz" >/dev/null && return 0; sleep 0.1; done
  cat "$log" >&2
  return 1
}

# app_befehl BINARY ARGS… -> Unterbefehl des Programms mit derselben Umgebung wie app_start (nach app_start).
# Beispiel: app_befehl target/debug/newsletter benutzer anlegen --email chef@example.test --name Chef
app_befehl() {
  local bin=$1
  shift
  env -i PATH="$PATH" \
    DATABASE_URL="$APP_DB_URL" \
    NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" NEWSLETTER_MAILSERVER_INTERN=an \
    NEWSLETTER_PUBLIC_URL="$BASE" \
    NEWSLETTER_SENDER_NAME="${NEWSLETTER_SENDER_NAME:-Beispielpraxis}" \
    SMTP_HOST="${E2E_SMTP_ADDR%:*}" SMTP_PORT="${E2E_SMTP_ADDR##*:}" SMTP_TLS=none SMTP_FROM="${APP_SMTP_FROM-newsletter@example.test}" \
    "$bin" "$@"
}

# neue_db CONTAINER DBNAME -> legt in der eigenen MariaDB eine leere Datenbank an und setzt APP_DB_URL.
# Ohne Container (CI-Dienst) wird die dort vorab angelegte Datenbank DBNAME verwendet.
neue_db() {
  if [[ -n "$1" ]]; then
    docker exec "$1" mariadb -uroot -p"$DB_ROOT_PW" -e "DROP DATABASE IF EXISTS $2; CREATE DATABASE $2" >/dev/null
  fi
  APP_DB_URL="$TEST_DATABASE_URL/$2"
}
