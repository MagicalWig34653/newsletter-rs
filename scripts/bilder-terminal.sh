#!/usr/bin/env bash
# Masken der Terminal-Oberfläche von deploy/swarm/setup.sh und settings.sh als Bild (hell und dunkel) nach
# docs/bilder/terminal/. Echtes whiptail und echte Skripte in einem tmux-Fenster; nur docker ist eine Attrappe, damit
# nichts ausgerollt wird (den Ablauf gegen einen echten Swarm nimmt scripts/bilder-swarm.sh auf).
# Voraussetzung: tmux, whiptail, Bash 4.4+, Node mit Playwright (wie make bilder-verwaltung).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$PWD
SESSION=newsletter-rs-terminal
OUT=${OUT:-$ROOT/docs/bilder/terminal}
TMP=$(mktemp -d /tmp/newsletter.XXXXXX)
P=$TMP/projekt
mkdir -p "$OUT" "$TMP/ans" "$TMP/bin" "$P/deploy/swarm"
# shellcheck source=scripts/bilder-lib.sh
source "$ROOT/scripts/bilder-lib.sh"
# shellcheck source=scripts/dienste.sh
source "$ROOT/scripts/dienste.sh"
playwright_bereit
trap 'tmux kill-session -t "$SESSION" 2>/dev/null || true; rm -rf "$TMP"' EXIT
cp .env.example "$P/"
cp deploy/swarm/*.sh deploy/swarm/*.tsv "$P/deploy/swarm/"
cat > "$TMP/bin/docker" <<'STUB'
#!/usr/bin/env bash
case "$1 ${2:-}" in "info --format") echo true ;; "secret inspect") exit 1 ;; "secret create") cat >/dev/null ;; esac
STUB
chmod +x "$TMP/bin/docker"
UMGEBUNG="export PATH=$TMP/bin:\$PATH"

fenster 28 "$UMGEBUNG"
taste 'deploy/swarm/setup.sh --no-deploy' Enter
warte "Wählen und ändern"; schuss 01-uebersicht "deploy/swarm/setup.sh"
runter 9; warte "Noch nicht"; schuss 02-fehlt-noch "deploy/swarm/setup.sh"; taste Enter
warte "Wählen und ändern"; for _ in $(seq 6); do taste Up; sleep 0.15; done; taste Enter; warte "Anmeldeseite"; tippe newsletter.example.test; schuss 03-adresse "deploy/swarm/setup.sh"; taste Enter
warte "Wählen und ändern"; runter 2; warte "Vorhandene MariaDB"; taste Enter; warte "MariaDB-Server (Host)"; tippe db.example.test; taste Enter
warte "Vorhandene MariaDB"; runter 4; warte "wird nie angezeigt"; tippe beispiel-passwort; schuss 04-passwort "deploy/swarm/setup.sh"; taste Enter
warte "Vorhandene MariaDB"; schuss 12-datenbank "deploy/swarm/setup.sh"; zurueck
warte "Wählen und ändern"; runter 2; warte "ersten Person"; tippe chef@example.test; taste Enter
warte "Wählen und ändern"; runter 1; warte "Alle Werte haben eine Vorgabe"; schuss 05-erweitert "deploy/swarm/setup.sh"; zurueck
warte "Wählen und ändern"; schuss 06-uebersicht-ausgefuellt "deploy/swarm/setup.sh"
runter 1; warte "Jetzt anlegen"; schuss 07-bestaetigung "deploy/swarm/setup.sh"; taste Enter
warte "fertig ohne Ausrollen" 30; sleep 1; schuss 08-fertig "deploy/swarm/setup.sh" 40

fenster 28 "$UMGEBUNG"
taste 'deploy/swarm/settings.sh' Enter; warte "Nur Server-Werte" 30; schuss 09-einstellungen "deploy/swarm/settings.sh"
runter 2; warte "Enter: ändern"; schuss 10-einstellungen-erweitert "deploy/swarm/settings.sh"

fenster 28 "$UMGEBUNG"
taste 'deploy/swarm/setup.sh --env-file '"$TMP"'/zeile.env --no-deploy --no-tui' Enter
warte "erreichbar" 20; tippe newsletter.example.test; taste Enter
warte "Name des Stacks"; taste Enter; warte "Abbild"; taste Enter; warte "TLS-Proxy leitet"; taste Enter; warte "Netze des Proxys"; taste Enter
warte "MariaDB-Server"; tippe db.example.test; taste Enter; sleep 0.5; schuss 11-ohne-dialog "deploy/swarm/setup.sh --no-tui"
taste C-c

fenster 28 "$UMGEBUNG"
taste 'deploy/swarm/settings.sh --no-tui' Enter; warte "Nummer" 20; tippe 3; taste Enter; warte "Nummer: ändern"; sleep 0.5
schuss 13-einstellungen-ohne-dialog "deploy/swarm/settings.sh --no-tui"
taste C-c
rendern
