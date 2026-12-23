#!/usr/bin/env bash
# The scripts that start test servers leave nothing behind: every program instance ends with the script (also the
# earlier ones), its folder is removed, and after a kill -9 the next script removes the folder. No Docker needed; a
# stand-in plays the program. DIENSTE=<path> runs the same check against another version of dienste.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
DIENSTE=${DIENSTE:-$ROOT/scripts/dienste.sh}
WORK=$(mktemp -d)
trap 'for p in $(cut -d" " -f1 "$WORK/servers" 2>/dev/null); do kill "$p" 2>/dev/null || true; done; rm -rf "$WORK"' EXIT
export TMPDIR=$WORK

# The stand-in: notes its PID and the parent it was told to watch, then answers /healthz.
cat >"$WORK/program" <<EOF
#!/usr/bin/env bash
[[ \${1:-} != e2e-seed ]] || exit 0
echo "\$\$ \${NEWSLETTER_EXIT_WITH_PARENT:-none}" >>"$WORK/servers"
exec python3 -I -c '
import http.server, os
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(s): s.send_response(200); s.end_headers()
    def log_message(*a): pass
host, port = os.environ["NEWSLETTER_LISTEN"].split(":")
http.server.HTTPServer((host, int(port)), H).serve_forever()'
EOF
chmod +x "$WORK/program"

cat >"$WORK/script" <<EOF
set -euo pipefail
ROOT="$ROOT"
source "$DIENSTE"
CONTAINER_PRAEFIX=newsletter-rs-shelltest
bilder_rahmen test
echo "\$\$ \$TMP" >"$WORK/started"
APP_DB_URL=unused APP_SMTP_FROM='' app_start "$WORK/program" "\$TMP/one.log"
APP_DB_URL=unused APP_SMTP_FROM='' app_start "$WORK/program" "\$TMP/two.log"
touch "$WORK/ready"
[[ \${1:-} != hang ]] || sleep 60
EOF

fail() { echo "FAIL: $*" >&2; exit 1; }

bash "$WORK/script"
read -r script folder <"$WORK/started"
while read -r pid parent; do
  ! kill -0 "$pid" 2>/dev/null || fail "server $pid still runs after its script ended"
  [[ $parent == "$script" ]] || fail "server $pid watches '$parent', not its script $script"
done <"$WORK/servers"
[[ $(wc -l <"$WORK/servers") -eq 2 ]] || fail "expected two servers"
[[ ! -e $folder ]] || fail "$folder still exists"
echo "ok: a finished script leaves no server and no folder"

rm "$WORK/ready" "$WORK/servers"
bash "$WORK/script" hang &
for _ in $(seq 1 200); do [[ -e $WORK/ready ]] && break; sleep 0.1; done
[[ -e $WORK/ready ]] || fail "script did not start"
read -r script folder <"$WORK/started"
sleeper=$(pgrep -P "$script" sleep)
kill -9 "$script"
kill "$sleeper"
wait 2>/dev/null || true
[[ -e $folder ]] || fail "expected the folder of the killed script"
bash "$WORK/script"
[[ ! -e $folder ]] || fail "$folder of the killed script still exists"
echo "ok: the next script removes the folder of a killed one"
