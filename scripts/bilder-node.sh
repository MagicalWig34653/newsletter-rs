#!/usr/bin/env bash
# Bilder zum bevorzugten Node (Karte 538EB068): die echten Masken von settings.sh und setup.sh (whiptail im tmux-Fenster,
# hell und dunkel) nach docs/bilder/deploy/swarm-node-*.png. Ein Swarm mit mehreren Nodes ist hier nur eine Docker-Attrappe
# (drei erfundene Nodes); das echte Verhalten mit zwei Nodes prüft scripts/swarm-smoke.sh (Schritt 8).
#   scripts/bilder-node.sh
# Nur eigene Dateien im Wegwerf-Ordner; kein Docker, kein Netz. Voraussetzung: tmux, whiptail, Node.js, Playwright.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
SESSION=newsletter-rs-bild-node
OUT=${OUT:-$ROOT/docs/bilder/deploy}
TMP=$(mktemp -d /tmp/newsletter.XXXXXX)
P=$TMP/projekt
mkdir -p "$OUT" "$TMP/ans" "$P/deploy" "$TMP/bin"
# shellcheck source=scripts/dienste.sh
source "$ROOT/scripts/dienste.sh"
# shellcheck source=scripts/bilder-lib.sh
source "$ROOT/scripts/bilder-lib.sh"
aufraeumen() { tmux kill-session -t "$SESSION" 2>/dev/null || true; rm -rf "$TMP"; }
trap aufraeumen EXIT

cp -R deploy/swarm "$P/deploy/"
cp .env.example "$P/.env.example"
cp .env.example "$P/.env"; chmod 600 "$P/.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$P/.env"
printf 'nur-fuer-das-bild\n' > "$P/db-passwort"
cat > "$TMP/bin/docker" <<'DOCKER'
#!/usr/bin/env bash
# Attrappe: ein Swarm mit drei Nodes, nichts vorhanden, nichts wird angelegt.
case "$*" in
  "info --format {{.Swarm.ControlAvailable}}") echo true ;;
  "info --format {{.Swarm.LocalNodeState}}") echo active ;;
  "node ls --format {{.Hostname}}|{{.Status}}|{{.ManagerStatus}}") printf 'manager-1|Ready|Leader\nknoten-2|Ready|\nknoten-3|Ready|\n' ;;
  "node ls -q") printf 'a\nb\nc\n' ;;
  "secret inspect"*|"service inspect"*|"network inspect"*) exit 1 ;;
  *) exit 0 ;;
esac
DOCKER
chmod +x "$TMP/bin/docker"
playwright_bereit

fenster 30 "export PATH=$TMP/bin:\$PATH NEWSLETTER_UI=tui"

# 1. settings.sh: Menü mit der Auswahl der vorhandenen Nodes
taste "deploy/swarm/settings.sh" Enter
warte "Gruppe wählen"; taste Enter
warte "NEWSLETTER_BEVORZUGTER_NODE"; schuss swarm-node-01-einstellungen "deploy/swarm/settings.sh"
for _ in 1 2 3 4 5 6; do taste Down; sleep 0.2; done; taste Enter
warte "Welcher Node soll"; schuss swarm-node-02-auswahl "deploy/swarm/settings.sh"
taste Down; sleep 0.2; taste Down; sleep 0.2; taste Enter   # knoten-2
warte "NEWSLETTER_BEVORZUGTER_NODE"; sleep 0.5; schuss swarm-node-03-gewaehlt "deploy/swarm/settings.sh"
fenster 30 "export PATH=$TMP/bin:\$PATH NEWSLETTER_UI=tui"

# 2. setup.sh: Übersicht mit Node und Replikas, dann der Trockenlauf mit dem Hinweis für den Proxy (frischer Ordner ohne .env)
rm -f "$P/.env"
taste "deploy/swarm/setup.sh --dry-run --tag sha-aaaaaaa --preferred-node knoten-2 --db-password-file db-passwort" Enter
warte "Drei kurze Fragen" 15; taste Enter
warte "1 von 3"; tippe "https://newsletter.example.test"; taste Enter
warte "2 von 3) · Server"; tippe "db.example.test"; taste Enter
for teil in Port Datenbank Benutzer Secret; do
  warte "2 von 3) · $teil"; taste Enter
done
warte "3 von 3"; tippe "chef@example.test"; taste Enter
warte "Noch ist nichts angelegt"; schuss swarm-node-04-uebersicht "deploy/swarm/setup.sh"
taste Up; sleep 0.2; taste Enter   # Trockenlauf
warte "nichts wird angelegt" 60; schuss swarm-node-05-trockenlauf "deploy/swarm/setup.sh" 60
rendern
ls "$OUT"/swarm-node-*.png
