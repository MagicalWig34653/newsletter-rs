# Gemeinsame Hilfen: eigene MariaDB- und Mailpit-Container auf freien Ports starten und wieder entfernen.
# Wird von den anderen Skripten mit `source` geladen. Entfernt nur Container mit dem übergebenen Namen.

MARIADB_IMAGE=${MARIADB_IMAGE:-mariadb:11}
MAILPIT_IMAGE=${MAILPIT_IMAGE:-axllent/mailpit}
DB_ROOT_PW=${DB_ROOT_PW:-testpw}

# Fester Schlüssel für die Mailserver-Passwörter (nur Tests und Bilder, nie im Betrieb). Die Einstellungen
# (Mailserver, Absender, Texte, Grenzen) legt `newsletter e2e-seed` in die leere Datenbank, wie sie sonst die
# Verwaltung speichert; das Programm liest sie nicht aus der Umgebung. Mit APP_SMTP_FROM= (leer) bekommt die
# Datenbank keinen Mailserver, die Verwaltung startet ohne.
TEST_SCHLUESSEL=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=

# mariadb_start NAME -> setzt TEST_DATABASE_URL
mariadb_start() {
  docker rm -fv "$1" >/dev/null 2>&1 || true
  docker run -d --name "$1" -e MARIADB_ROOT_PASSWORD="$DB_ROOT_PW" -p 127.0.0.1::3306 "$MARIADB_IMAGE" --innodb-flush-log-at-trx-commit=0 >/dev/null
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
  docker rm -fv "$1" >/dev/null 2>&1 || true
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

# app_seed BINARY [SEED-OPTIONEN …] -> füllt die leere Datenbank $APP_DB_URL einmal mit den Einstellungen für den Test:
# Mailserver auf Mailpit (außer APP_SMTP_FROM= ist leer), Absender Beispielpraxis und was die Optionen sonst nennen
# (Optionen: `src/e2e_seed.rs`, nur im E2E-Build). Ein zweiter Aufruf für dieselbe Datenbank tut nichts (neue_db setzt zurück).
app_seed() {
  local bin=$1
  shift
  [[ ${APP_SEEDED:-0} != 1 ]] || return 0
  local -a opts=()
  if [[ -n "${APP_SMTP_FROM-newsletter@example.test}" ]]; then
    opts+=(--smtp "$E2E_SMTP_ADDR" --sender-address "${APP_SMTP_FROM:-newsletter@example.test}")
  fi
  env -i PATH="$PATH" DATABASE_URL="$APP_DB_URL" NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" NEWSLETTER_PUBLIC_URL="$BASE" \
    "$bin" e2e-seed ${opts[@]+"${opts[@]}"} "$@" >/dev/null || return 1
  APP_SEEDED=1
}

# app_start BINARY LOGDATEI [VARIABLE=WERT …] [-- SEED-OPTIONEN …] -> setzt APP_PID und BASE
# Braucht eine leere Datenbank in $APP_DB_URL. Die Variablen gehen an das Programm (nur Testhaken wie
# NEWSLETTER_TURNSTILE_VERIFY_URL); alles hinter -- geht an app_seed.
app_start() {
  local bin=$1 log=$2
  shift 2
  local -a vars=() seed=()
  while [[ $# -gt 0 && $1 != -- ]]; do vars+=("$1"); shift; done
  [[ $# -eq 0 ]] || { shift; seed=("$@"); }
  local port
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  # localhost statt IP: Passkeys (WebAuthn) brauchen einen Namen.
  BASE=http://localhost:$port
  app_seed "$bin" ${seed[@]+"${seed[@]}"} || { echo "e2e-seed fehlgeschlagen" >&2; return 1; }
  env -i PATH="$PATH" ${vars[@]+"${vars[@]}"} \
    NEWSLETTER_LISTEN=127.0.0.1:$port \
    DATABASE_URL="$APP_DB_URL" \
    NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" NEWSLETTER_MAILSERVER_INTERN="${APP_INTERN:-an}" \
    NEWSLETTER_PUBLIC_URL="$BASE" NEWSLETTER_EXIT_WITH_PARENT=$$ \
    "$bin" >"$log" 2>&1 &
  APP_PID=$!
  # Up to five minutes: the migrations take long on a busy machine.
  for _ in $(seq 1 3000); do curl -fs "$BASE/healthz" >/dev/null && return 0; sleep 0.1; done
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
    "$bin" "$@"
}

# neue_db CONTAINER DBNAME -> legt in der eigenen MariaDB eine leere Datenbank an und setzt APP_DB_URL.
# Ohne Container (CI-Dienst) wird die dort vorab angelegte Datenbank DBNAME verwendet.
neue_db() {
  if [[ -n "$1" ]]; then
    docker exec "$1" mariadb -uroot -p"$DB_ROOT_PW" -e "DROP DATABASE IF EXISTS $2; CREATE DATABASE $2" >/dev/null
  fi
  APP_SEEDED=0
  APP_DB_URL="$TEST_DATABASE_URL/$2"
}

# Rahmen der Bild-Skripte (aus dem Projektverzeichnis, $ROOT gesetzt).

# bilder_rahmen PRAEFIX -> setzt DB_NAME, MP_NAME, TMP, APP_PID; beim Ende werden Programm, Container und TMP entfernt.
# Bilder, die neuer als $TMP/beginn sind, stammen aus diesem Lauf (siehe bild_neu).
bilder_rahmen() {
  DB_NAME=${BILDER_DB_NAME:-${CONTAINER_PRAEFIX:-$1}-mariadb}
  MP_NAME=${BILDER_MP_NAME:-${CONTAINER_PRAEFIX:-$1}-mailpit}
  run_tmp
  APP_PID=""
  trap 'servers_stop; container_weg "$DB_NAME" "$MP_NAME"; rm -rf "$TMP"' EXIT
  touch "$TMP/beginn"
  sleep 1
}

# bilder_dienste [MAILPIT-OPTIONEN …] -> Playwright, eigene MariaDB und Mailpit, Programm gebaut, leere Datenbank „bilder“.
bilder_dienste() {
  playwright_bereit
  mariadb_start "$DB_NAME"
  mailpit_start "$MP_NAME" "$@"
  cargo build --features e2e ${CARGO_JOBS:+-j "$CARGO_JOBS"} # mit dem Testhaken für Mailpit im eigenen Netz
  neue_db "$DB_NAME" bilder
}

app_stopp() {
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
}

# servers_stop -> ends every background process this script started (all program instances, also earlier ones whose
# APP_PID was overwritten, and fakes). `jobs -p` lists only own children.
servers_stop() {
  local p
  for p in $(jobs -p); do kill "$p" 2>/dev/null || true; wait "$p" 2>/dev/null || true; done
  APP_PID=""
}

# run_tmp -> sets TMP to a fresh folder named after this script's process, after removing the folders that killed
# scripts left behind (their process is gone).
run_tmp() {
  local base=${TMPDIR:-/tmp} d pid
  base=${base%/}
  for d in "$base"/newsletter-rs-run.*; do
    [[ -d $d ]] || continue
    pid=${d##*/newsletter-rs-run.}
    pid=${pid%%.*}
    [[ $pid =~ ^[0-9]+$ ]] || continue
    kill -0 "$pid" 2>/dev/null || rm -rf "$d"
  done
  TMP=$(mktemp -d "$base/newsletter-rs-run.$$.XXXXXX")
}

# verwalter_link E-MAIL -> legt die Person an und gibt ihren Einrichtungslink aus (nach app_start).
verwalter_link() {
  app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email "$1" --name "Clara Chef"
}

# bild_neu DATEI… -> jedes erwartete Bild muss in diesem Lauf neu geschrieben worden sein; danach bilder_vollstaendig.
FEHLT=0
bild_neu() {
  local f
  for f in "$@"; do [[ "$f" -nt "$TMP/beginn" ]] || { echo "fehlt: $f" >&2; FEHLT=1; }; done
}
bilder_vollstaendig() {
  [[ $FEHLT == 0 ]] || { echo "Bilder fehlen." >&2; exit 1; }
}
