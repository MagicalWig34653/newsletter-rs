#!/usr/bin/env bash
# Frische Compose-Installation wie beim Betreiber, Maske für Maske als Bild (hell und dunkel) nach docs/bilder/deploy/.
# Ablauf: leerer Projektordner (nur die Dateien des Branches deploy) -> setup.sh in einem tmux-Fenster -> jede Maske wird
# als Text mit Farben gelesen und als PNG gerendert -> Anmeldung und Test-Mail mit e2e/verwaltung.mjs gegen die frische
# Instanz (Mailpit, erfundene Adressen) -> update.sh (Was ist neu, eine Bestätigung) -> settings.sh -> healthcheck,
# Sicherung -> alles wieder entfernen. Swarm-Masken: setup.sh --no-deploy mit Docker-Attrappe (kein Swarm nötig).
# Nur eigene Container und Projekte mit Präfix newsletter-rs-. Voraussetzung: tmux, whiptail, Docker, ABBILD (lokal gebaut).
#   ABBILD=newsletter-rs-lokal:abnahme scripts/bilder-setup.sh
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
ABBILD=${ABBILD:-newsletter-rs-lokal:abnahme}
IMG=${ABBILD%:*}
PROJEKT=newsletter-rs-abnahme
SESSION=newsletter-rs-bild
PORT=${PORT:-18080} UI_PORT=${UI_PORT:-18025}
OUT=${OUT:-$ROOT/docs/bilder/deploy}
TMP=$(mktemp -d /tmp/newsletter.XXXXXX)
P=$TMP/projekt
mkdir -p "$OUT" "$TMP/ans" "$P"
# shellcheck source=scripts/dienste.sh
source "$ROOT/scripts/dienste.sh"

aufraeumen() {
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  [ ! -f "$P/.env" ] || docker compose -p "$PROJEKT" --env-file "$P/.env" -f "$P/deploy/compose/compose.yaml" down -v >/dev/null 2>&1 || true
  docker rmi "$IMG:sha-aaaaaaa" "$IMG:sha-bbbbbbb" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

# Projektordner wie der Branch deploy (feste Dateiliste aus .github/workflows/deploy-branch.yml)
mkdir -p "$P/deploy/swarm" "$P/deploy/compose" "$P/deploy/proxy"
cp .env.example CHANGELOG.md "$P/"
cp deploy/swarm/*.sh deploy/swarm/*.tsv deploy/swarm/stack.yaml "$P/deploy/swarm/"
cp deploy/compose/* "$P/deploy/compose/"
cp deploy/proxy/* "$P/deploy/proxy/"
# lokal gebautes Abbild statt ghcr.io, eigene Ports und Projektname
sed -i.bak -e "s#^NEWSLETTER_IMAGE=.*#NEWSLETTER_IMAGE=$IMG#" -e "s#^COMPOSE_PROJECT_NAME=.*#COMPOSE_PROJECT_NAME=$PROJEKT#" \
  -e "s#^NEWSLETTER_PORT=.*#NEWSLETTER_PORT=$PORT#" -e "s#^MAILPIT_UI_PORT=.*#MAILPIT_UI_PORT=$UI_PORT#" "$P/.env.example"
rm -f "$P/.env.example.bak"
# das lokal gebaute Abbild hat nur die Architektur dieses Rechners (das veröffentlichte hat beide)
sed -i.bak "s#^NEWSLETTER_PLATFORM=.*#NEWSLETTER_PLATFORM=linux/$(docker version --format '{{.Server.Arch}}')#" "$P/.env.example"
rm -f "$P/.env.example.bak"
docker tag "$ABBILD" "$IMG:sha-aaaaaaa"
docker tag "$ABBILD" "$IMG:sha-bbbbbbb"

fenster() { # ZEILEN: neues tmux-Fenster im Projektordner
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  tmux new-session -d -s "$SESSION" -x 100 -y "${1:-24}" -c "$P" "bash --norc"
  sleep 0.5
  tmux send-keys -t "$SESSION" 'PS1="$ "; export NEWSLETTER_NO_PULL=1 TERM=xterm-256color PATH=/opt/homebrew/bin:$PATH' Enter
  tmux send-keys -t "$SESSION" 'clear' Enter
}
tippe() { tmux send-keys -t "$SESSION" -l "$1"; }
taste() { tmux send-keys -t "$SESSION" "$@"; }
warte() { # TEXT [SEKUNDEN]: wartet, bis der Text im Fenster steht
  local i
  for ((i = 0; i < ${2:-60} * 4; i++)); do
    tmux capture-pane -p -t "$SESSION" | grep -qF -- "$1" && { sleep 0.4; return 0; }
    sleep 0.25
  done
  echo "Fenster zeigt '$1' nicht:" >&2; tmux capture-pane -p -t "$SESSION" >&2; return 1
}
schuss() { # NAME TITEL
  tmux capture-pane -e -N -p -t "$SESSION" | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' > "$TMP/ans/$1.ans"
  for m in hell dunkel; do
    python3 "$ROOT/scripts/ansi-zu-html.py" "$TMP/ans/$1.ans" "$TMP/ans/$1-$m.html" "$m" "${2:-Terminal}"
  done
  echo "$1"
}

echo "== Compose: setup.sh (drei Fragen)"
fenster 24
taste 'deploy/compose/setup.sh --tag sha-aaaaaaa' Enter
warte "Drei kurze Fragen"; schuss compose-01-willkommen "deploy/compose/setup.sh"; taste Enter
warte "1 von 3"; schuss compose-02-adresse "deploy/compose/setup.sh"; tippe "http://localhost:$PORT"; taste Enter
warte "2 von 3"; schuss compose-03-postausgang "deploy/compose/setup.sh"; tippe mailpit; taste Enter
warte "3 von 3"; schuss compose-04-verwalter "deploy/compose/setup.sh"; tippe chef@example.test; taste Enter
warte "Anlegen"; schuss compose-05-bestaetigung "deploy/compose/setup.sh"; taste Enter
warte "Verwalter" 300
warte "Passkey" 300 || true
sleep 3
tmux resize-window -t "$SESSION" -y 40 2>/dev/null || true
schuss compose-06-fertig "deploy/compose/setup.sh"
tmux capture-pane -p -J -S - -t "$SESSION" > "$TMP/setup.txt"
LINK=$(grep -Eo 'http://localhost:[0-9]+/[^ ]*token=[A-Za-z0-9_%-]+' "$TMP/setup.txt" | head -1)
[ -n "$LINK" ] || { echo "kein Einrichtungslink in der Ausgabe" >&2; cat "$TMP/setup.txt" >&2; exit 1; }

echo "== healthcheck.sh"
fenster 16
taste 'deploy/compose/healthcheck.sh' Enter; warte "ready"; schuss compose-07-healthcheck "deploy/compose/healthcheck.sh"

echo "== Anmeldung und Test-Mail (Browser-E2E gegen die frische Instanz)"
playwright_bereit
E2E_OHNE_MCP=1 BASE="http://localhost:$PORT" MAILPIT_API="http://localhost:$UI_PORT" VERWALTER_LINK="$LINK" node "$ROOT/e2e/verwaltung.mjs" >"$TMP/e2e.log" 2>&1 ||
  { cat "$TMP/e2e.log"; exit 1; }
echo "Browser-E2E gegen die frische Instanz: grün"

echo "== update.sh (Was ist neu, eine Bestätigung)"
fenster 28
taste 'deploy/compose/update.sh --tag sha-bbbbbbb' Enter
warte "[j/N]" 60 || warte "Bestätigen" 60
schuss compose-08-update-frage "deploy/compose/update.sh"
tippe "j"; taste Enter
warte "fertig: sha-bbbbbbb" 300; sleep 1
schuss compose-09-update-fertig "deploy/compose/update.sh"

echo "== backup.sh und settings.sh"
fenster 16
taste 'deploy/compose/backup.sh' Enter; warte "newsletter-" 120; sleep 1; schuss compose-10-backup "deploy/compose/backup.sh"
fenster 24
taste 'deploy/compose/settings.sh' Enter; warte "Gruppe" 30; schuss compose-11-einstellungen "deploy/compose/settings.sh"

echo "== Swarm: setup.sh (vier Fragen, nur .env, mit Docker-Attrappe)"
mkdir -p "$TMP/attrappe"
cat > "$TMP/attrappe/docker" <<'DOCKER'
#!/bin/sh
case "$1" in
  info) echo true ;;
  secret) [ "$2" = inspect ] && exit 1; exit 0 ;;
  *) exit 0 ;;
esac
DOCKER
chmod +x "$TMP/attrappe/docker"
fenster 24
taste "export PATH=$TMP/attrappe:\$PATH" Enter; taste clear Enter
taste "deploy/swarm/setup.sh --no-deploy --tag sha-aaaaaaa --env-file swarm.env" Enter
warte "Vier kurze Fragen"; schuss swarm-01-willkommen "deploy/swarm/setup.sh"; taste Enter
warte "1 von 4"; schuss swarm-02-adresse "deploy/swarm/setup.sh"; tippe newsletter.example.test; taste Enter
warte "2 von 4"; schuss swarm-03-datenbank-host "deploy/swarm/setup.sh"; tippe db.example.test; taste Enter
warte "Passwort"; schuss swarm-04-datenbank-passwort "deploy/swarm/setup.sh"; tippe beispiel-passwort; taste Enter
warte "wiederholen"; tippe beispiel-passwort; taste Enter
warte "3 von 4"; schuss swarm-05-postausgang "deploy/swarm/setup.sh"; taste Enter
warte "4 von 4"; schuss swarm-06-verwalter "deploy/swarm/setup.sh"; tippe chef@example.test; taste Enter
warte "Anlegen" 20; schuss swarm-07-bestaetigung "deploy/swarm/setup.sh"; taste Enter
warte "fertig" 30; sleep 1; schuss swarm-08-fertig "deploy/swarm/setup.sh"

echo "== Bilder rendern"
args=()
for f in "$TMP"/ans/*-hell.html "$TMP"/ans/*-dunkel.html; do
  n=$(basename "$f" .html); m=${n##*-}; b=${n%-*}
  args+=("$f" "$OUT/$b-$m.png")
done
node "$ROOT/scripts/html-zu-png.mjs" "${args[@]}"
cp "$TMP/setup.txt" "$OUT/setup-compose-mitschnitt.txt"
echo "fertig: $OUT"
