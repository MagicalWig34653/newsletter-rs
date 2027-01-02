#!/usr/bin/env bash
# Click-through of the whole administration (e2e/ui-check/run.mjs) with its own MariaDB, Mailpit and program.
#   UI_CHECK_IMAGE=ghcr.io/…:1.0.0   test a published release image instead of the program built from this checkout
#   UI_CHECK_BINARY=<path>           test this program instead; build it with --features e2e, otherwise it refuses the
#                                    local test mail server and lists, sends and mails stay empty
#   OUT=<dir> BROWSERS=… WIDTHS=… SCHEMES=… ONLY=<page names>
#   SIDE_BY_SIDE="390 1920"          these widths at the same time instead of WIDTHS, each in a run of its own with its
#                                    own database, mail server and program; all write to OUT, every line names its width
# Browsers have to be installed (`npx playwright install chromium firefox webkit`). All of them run headless.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
PREFIX=${CONTAINER_PRAEFIX:-newsletter-rs-uicheck}
OUT=${OUT:-$ROOT/target/ui-check}
if [[ -n "${SIDE_BY_SIDE:-}" ]]; then
  playwright_bereit # once for all
  [[ -n "${UI_CHECK_IMAGE:-}${UI_CHECK_BINARY:-}" ]] || cargo build --features e2e
  pids=() failed=()
  read -ra widths <<<"$SIDE_BY_SIDE"
  for i in "${!widths[@]}"; do
    SIDE_BY_SIDE="" WIDTHS=${widths[i]} CONTAINER_PRAEFIX=$PREFIX-${widths[i]} SUBNET=$i E2E_PLAYWRIGHT_READY=1 OUT=$OUT \
      scripts/ui-check.sh 2>&1 | sed -u "s/^/${widths[i]}px | /" &
    pids+=($!)
  done
  # pipefail holds in the background too, so this is the result of the run, not of sed.
  for i in "${!widths[@]}"; do wait "${pids[i]}" || failed+=("${widths[i]}px"); done
  [[ ${#failed[@]} -eq 0 ]] || { echo "FAIL ${failed[*]}" >&2; exit 1; }
  exit 0
fi
NET=$PREFIX-net
APP=$PREFIX-app
run_tmp
APP_PID=""
cleanup() {
  servers_stop
  if [[ -n "${UI_CHECK_IMAGE:-}" ]]; then docker rm -fv "$APP" >/dev/null 2>&1 || true; fi
  container_weg "$PREFIX-mariadb" "$PREFIX-mailpit"
  docker network rm "$NET" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap cleanup EXIT

playwright_bereit
mariadb_start "$PREFIX-mariadb"
mailpit_start "$PREFIX-mailpit"
docker exec "$PREFIX-mariadb" mariadb -uroot -p"$DB_ROOT_PW" -e "CREATE DATABASE uicheck" >/dev/null

if [[ -n "${UI_CHECK_IMAGE:-}" ]]; then
  # A release image refuses mail servers in private networks. 198.18.0.0/15 is reserved for tests and counts as public.
  docker network create --subnet "198.18.${SUBNET:-$((RANDOM % 250))}.0/24" "$NET" >/dev/null
  docker network connect "$NET" "$PREFIX-mariadb"
  docker network connect "$NET" "$PREFIX-mailpit"
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  BASE=http://localhost:$port
  docker run -d --name "$APP" --network "$NET" -p "127.0.0.1:$port:$port" \
    -e NEWSLETTER_LISTEN="0.0.0.0:$port" -e NEWSLETTER_PUBLIC_URL="$BASE" \
    -e DATABASE_URL="mysql://root:$DB_ROOT_PW@$PREFIX-mariadb:3306/uicheck" \
    -e NEWSLETTER_ENCRYPTION_KEY="$TEST_SCHLUESSEL" -e NEWSLETTER_MAILSERVER_INTERN=an "$UI_CHECK_IMAGE" >/dev/null
  for _ in $(seq 1 600); do curl -fs "$BASE/healthz" >/dev/null && break; sleep 0.2; done
  curl -fs "$BASE/healthz" >/dev/null || { docker logs "$APP" >&2; exit 1; }
  LINK=$(docker exec "$APP" /usr/local/bin/newsletter benutzer anlegen --email chef@example.test --name "Clara Chef")
  SMTP_HOST=$PREFIX-mailpit
  SMTP_PORT=1025
else
  BINARY=${UI_CHECK_BINARY:-}
  if [[ -z "$BINARY" ]]; then
    cargo build --features e2e
    BINARY=${CARGO_TARGET_DIR:-$ROOT/target}/debug/newsletter
  fi
  APP_DB_URL="$TEST_DATABASE_URL/uicheck"
  # No e2e-seed: the click-through enters everything through the administration, as with a release image.
  APP_SEEDED=1
  # The check of an own domain connects to the program itself instead of the public address.
  app_start "$BINARY" "$TMP/app.log" NEWSLETTER_LINK_CHECK_LOCAL=on
  export STRICT=1 # missing test data or a step that could not run turns the run red
  LINK=$(app_befehl "$BINARY" benutzer anlegen --email chef@example.test --name "Clara Chef")
  SMTP_HOST=${E2E_SMTP_ADDR%:*}
  SMTP_PORT=${E2E_SMTP_ADDR##*:}
fi

BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_HOST=$SMTP_HOST SMTP_PORT=$SMTP_PORT ADMIN_LINK=$LINK OUT=$OUT \
  node "$ROOT/e2e/ui-check/run.mjs"
