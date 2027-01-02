# Shared helpers: start own MariaDB and Mailpit containers on free ports and remove them again.
# Loaded by the other scripts with `source`. Removes only containers with the given name.

MARIADB_IMAGE=${MARIADB_IMAGE:-mariadb:11}
MAILPIT_IMAGE=${MAILPIT_IMAGE:-axllent/mailpit}
DB_ROOT_PW=${DB_ROOT_PW:-testpw}

# Fixed key for the mail server passwords (tests and pictures only, never in production). The settings
# (mail server, sender, texts, limits) are put into the empty database by `newsletter e2e-seed`, the way the
# administration otherwise stores them; the program does not read them from the environment. With APP_SMTP_FROM=
# (empty) the database gets no mail server and the administration starts without one.
TEST_SCHLUESSEL=MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=

# mariadb_start NAME -> sets TEST_DATABASE_URL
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

# mailpit_start NAME [MAILPIT-OPTIONS …] -> sets E2E_SMTP_ADDR and E2E_MAILPIT_API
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
  # -v: also the anonymous data volume of the MariaDB image, otherwise every run fills the Docker disk.
  for n in "$@"; do docker rm -fv "$n" >/dev/null 2>&1 || true; done
}

# playwright_bereit: installs Playwright (without browser download) into scripts/node_modules.
# E2E_PLAYWRIGHT_READY: already done by scripts/e2e-side-by-side.sh.
playwright_bereit() {
  [[ -z "${E2E_PLAYWRIGHT_READY:-}" ]] || return 0
  PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm install --silent --no-save --no-package-lock --no-audit --no-fund \
    --prefix "$ROOT/scripts" "playwright@${PLAYWRIGHT_VERSION:-1.65.1}" >/dev/null
}

# app_seed BINARY [SEED-OPTIONS …] -> fills the empty database $APP_DB_URL once with the settings for the test:
# mail server on Mailpit (unless APP_SMTP_FROM= is empty), sender Beispielpraxis and whatever else the options name
# (options: `src/e2e_seed.rs`, E2E build only). A second call for the same database does nothing (neue_db resets it).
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

# app_start BINARY LOGFILE [VARIABLE=VALUE …] [-- SEED-OPTIONS …] -> sets APP_PID and BASE
# Needs an empty database in $APP_DB_URL. The variables go to the program (only test hooks like
# NEWSLETTER_TURNSTILE_VERIFY_URL); everything after -- goes to app_seed.
app_start() {
  local bin=$1 log=$2
  shift 2
  local -a vars=() seed=()
  while [[ $# -gt 0 && $1 != -- ]]; do vars+=("$1"); shift; done
  [[ $# -eq 0 ]] || { shift; seed=("$@"); }
  local port
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  # localhost instead of the IP: passkeys (WebAuthn) need a name.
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

# app_befehl BINARY ARGS… -> subcommand of the program with the same environment as app_start (after app_start).
# Example: app_befehl target/debug/newsletter benutzer anlegen --email chef@example.test --name Chef
app_befehl() {
  local bin=$1
  shift
  env -i PATH="$PATH" \
    DATABASE_URL="$APP_DB_URL" \
    NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" NEWSLETTER_MAILSERVER_INTERN=an \
    NEWSLETTER_PUBLIC_URL="$BASE" \
    "$bin" "$@"
}

# neue_db CONTAINER DBNAME -> creates an empty database in the own MariaDB and sets APP_DB_URL.
# Without a container (CI service) the database DBNAME created there beforehand is used.
neue_db() {
  if [[ -n "$1" ]]; then
    docker exec "$1" mariadb -uroot -p"$DB_ROOT_PW" -e "DROP DATABASE IF EXISTS $2; CREATE DATABASE $2" >/dev/null
  fi
  APP_SEEDED=0
  APP_DB_URL="$TEST_DATABASE_URL/$2"
}

# Frame of the picture scripts (run from the project directory, $ROOT set).

# bilder_rahmen PREFIX -> sets DB_NAME, MP_NAME, TMP, APP_PID; on exit program, containers and TMP are removed.
# Pictures newer than $TMP/beginn come from this run (see bild_neu).
bilder_rahmen() {
  DB_NAME=${BILDER_DB_NAME:-${CONTAINER_PRAEFIX:-$1}-mariadb}
  MP_NAME=${BILDER_MP_NAME:-${CONTAINER_PRAEFIX:-$1}-mailpit}
  run_tmp
  APP_PID=""
  trap 'servers_stop; container_weg "$DB_NAME" "$MP_NAME"; rm -rf "$TMP"' EXIT
  touch "$TMP/beginn"
  sleep 1
}

# bilder_dienste [MAILPIT-OPTIONS …] -> Playwright, own MariaDB and Mailpit, program built, empty database "bilder".
bilder_dienste() {
  playwright_bereit
  mariadb_start "$DB_NAME"
  mailpit_start "$MP_NAME" "$@"
  cargo build --features e2e ${CARGO_JOBS:+-j "$CARGO_JOBS"} # with the test hook for Mailpit in the own network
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

# verwalter_link E-MAIL -> creates the person and prints their setup link (after app_start).
verwalter_link() {
  app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email "$1" --name "Clara Chef"
}

# bild_neu FILE… -> every expected picture must have been written anew in this run; then bilder_vollstaendig.
FEHLT=0
bild_neu() {
  local f
  for f in "$@"; do [[ "$f" -nt "$TMP/beginn" ]] || { echo "fehlt: $f" >&2; FEHLT=1; }; done
}
bilder_vollstaendig() {
  [[ $FEHLT == 0 ]] || { echo "Bilder fehlen." >&2; exit 1; }
}
