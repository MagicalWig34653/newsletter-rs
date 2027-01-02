#!/usr/bin/env bash
# The CI runs scripts/e2e.sh in parts (E2E_PART). No test may drop out on the way: all parts together run exactly
# what the full run does, each test once, and a full run of ci.yml starts every part (PARTS in
# scripts/test_level.py). Runs the real e2e.sh and e2e-side-by-side.sh with stand-ins for
# cargo, node, docker and the services, so it needs neither Docker nor a build.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
WORK=$(mktemp -d)
trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/repo/scripts" "$WORK/bin"
cp "$ROOT/scripts/e2e.sh" "$ROOT/scripts/e2e-side-by-side.sh" "$ROOT/scripts/ui-check.sh" "$WORK/repo/scripts/"
# The confirmation suite copies the PHP page of the SDK into the stand-in website.
mkdir -p "$WORK/repo/sdk/php/examples"
: >"$WORK/repo/sdk/php/examples/newsletter.php"

cat >"$WORK/repo/scripts/dienste.sh" <<'EOF'
DB_ROOT_PW=testpw TEST_SCHLUESSEL=key
run_tmp() { TMP=$(mktemp -d); }
neue_db() { :; }
app_start() { APP_PID=""; BASE=http://127.0.0.1:1 APP_DB_URL=mysql://stand-in; }
app_befehl() { echo link; }
app_stopp() { :; }
servers_stop() { :; }
playwright_bereit() { :; }
mailpit_start() { E2E_MAILPIT_API=$1 E2E_SMTP_ADDR=host:25; }
mariadb_start() { TEST_DATABASE_URL=mysql://$1; }
container_weg() { echo "removed $*"; }
EOF
for tool in cargo node; do
  cat >"$WORK/bin/$tool" <<EOF
#!/usr/bin/env bash
case "$tool \$*" in
  "node -e"*) echo 1 ;;
  "cargo build"*) ;;
  "node "*/ui-check/run.mjs) echo "$tool \$WIDTHS \$MAILPIT_API" >>"\$CALLS"; [[ "\$WIDTHS" != "\${FAILING_WIDTH:-}" ]] ;;
  "node "*claude-mock.mjs*) echo 1 >"\$2" ;;
  "node "*"/\${FAILING_SUITE:-none}") exit 1 ;;
  *) args="\$*"; echo "$tool \${args//$WORK\/repo\//}" >>"\$CALLS" ;;
esac
EOF
done
for tool in docker openssl; do printf '#!/bin/sh\nexit 0\n' >"$WORK/bin/$tool"; done
chmod +x "$WORK"/bin/*

run() { # PARTS [VARIABLE=VALUE]: prints the tests it runs, one per line, sorted
  local script=e2e.sh
  [[ -z "$1" ]] || script=e2e-side-by-side.sh
  : >"$WORK/calls"
  env -i PATH="$WORK/bin:/usr/bin:/bin" HOME="$HOME" TMPDIR="$WORK" CALLS="$WORK/calls" E2E_PART="$1" E2E_EXTERN=1 ${2:+"$2"} \
    TEST_DATABASE_URL=x E2E_SMTP_ADDR=x E2E_MAILPIT_API=x "$BASH" "$WORK/repo/scripts/$script" >"$WORK/out" 2>&1 ||
    { cat "$WORK/out" >&2; echo "FAIL $script with E2E_PART='$1'" >&2; return 1; }
  sort "$WORK/calls"
}
fail() { echo "FAIL $*" >&2; exit 1; }

full=$(run "")
[[ $(grep -c . <<<"$full") -gt 30 ]] || fail "the full run lists too little: $full"
# One line per job of a full run; the parts of a line run side by side.
parts=$(PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$ROOT/scripts" python3 -c 'import test_level; print(*test_level.PARTS, sep="\n")')
[[ -n "$parts" ]] || fail "test_level.py names no parts"
all=""
while read -r part; do
  one=$(run "$part")
  [[ -n "$one" ]] || fail "part $part runs nothing"
  echo "$part: $(grep -c . <<<"$one") test runs"
  all+="$one"$'\n'
done <<<"$parts"
diff <(echo "$full") <(printf %s "$all" | sort) || fail "the parts together differ from the full run (< full, > parts)"
if run no-such-part >/dev/null 2>&1; then fail "an unknown part must stop the script"; fi
echo "ok    the parts ${parts//$'\n'/, } together run exactly the full run"
pair=$(grep -m1 ' ' <<<"$parts") || fail "no two parts run side by side"
if run "$pair no-such-part" >/dev/null 2>&1; then fail "an unknown part among others must stop the script"; fi
run "$pair" >/dev/null
last=${pair##* }
grep -q "^removed newsletter-rs-e2e-mailpit-$last\$" "$WORK/out" || fail "the Mailpit of $last stays behind"
for part in $pair; do
  suite=$(run "$part" | grep -o '[a-z-]*\.mjs$' | head -1)
  if run "$pair" "FAILING_SUITE=$suite" >/dev/null 2>&1; then fail "$suite fails, but '$pair' is green"; fi
  grep -q "^FAIL $part\$" "$WORK/out" || fail "a failure in $suite must name the part $part"
done
echo "ok    parts side by side: each failure counts, the extra Mailpit goes away"
# The click-through (ui-check.yml): every browser sees all five widths, two at a time on one machine, each with its own mail server.
ui_check() { # WIDTHS [VARIABLE=VALUE]
  : >"$WORK/calls"
  env -i PATH="$WORK/bin:/usr/bin:/bin" HOME="$HOME" TMPDIR="$WORK" CALLS="$WORK/calls" UI_CHECK_BINARY=x OUT="$WORK/ui" \
    SIDE_BY_SIDE="$1" ${2:+"$2"} "$BASH" "$WORK/repo/scripts/ui-check.sh" >"$WORK/out" 2>&1
}
widths=$(grep -o "widths=\[[^]]*\]" "$ROOT/.github/workflows/ui-check.yml" | tail -1 | grep -o '"[^"]*"' | tr -d '"')
[[ "$(tr ' ' '\n' <<<"$widths" | sort -n | xargs)" == "390 768 1024 1440 1920" ]] || fail "ui-check.yml leaves out a width: $widths"
while read -r pair; do
  ui_check "$pair" || { cat "$WORK/out" >&2; fail "click-through at $pair"; }
  diff <(for w in $pair; do echo "node $w newsletter-rs-uicheck-$w-mailpit"; done | sort) <(sort "$WORK/calls") || fail "click-through at $pair"
  for w in $pair; do
    if ui_check "$pair" "FAILING_WIDTH=$w"; then fail "the click-through fails at $w, but '$pair' is green"; fi
    [[ $(grep -c . "$WORK/calls") -eq $(wc -w <<<"$pair") ]] || fail "a failure at $w must not stop the other width"
  done
done <<<"$widths"
echo "ok    click-through side by side: every width runs, each failure counts"
# A small run sets one switch of one area (scripts/test_level.py): its own browser suites run, no other one.
switches=$(PYTHONDONTWRITEBYTECODE=1 PYTHONPATH="$ROOT/scripts" python3 -c '
import test_level
for area in test_level.AREAS.values():
    if area.get("browser"):
        print(area["browser"], *(p for p in area["paths"] if p.startswith("e2e/")))')
while read -r switch suites; do
  one=$(run "" "$switch=1") || exit 1
  ran=$(grep '^node ' <<<"$one" | grep -v claude-mock)
  read -ra expected <<<"$suites"
  [[ $(grep -c . <<<"$ran") == "${#expected[@]}" ]] || fail "$switch must run only $suites, ran: $one"
  for suite in "${expected[@]}"; do grep -q "/$suite\$" <<<"$ran" || fail "$switch must run $suite, ran: $one"; done
done <<<"$switches"
echo "ok    each switch of a small run runs only its own suites"
