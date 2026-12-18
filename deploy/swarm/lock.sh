# shellcheck shell=bash
# shellcheck disable=SC2034  # SPERRE_MELDUNG liest der Aufrufer
# Deploy-Sperre: update.sh, settings.sh und restore-db.sh laufen nie gleichzeitig (wie bei Todolino, Swarm-Config <STACK>_deployment-lock).
# Gesourct von update.sh, settings.sh und restore-db.sh. sperre_nehmen gibt bei gehaltener Sperre 1 zurück und setzt SPERRE_MELDUNG.
# Die Sperre ist eine Swarm-Config: docker config create ist atomar und gilt auf allen Managern. Der Halter steht als
# Label holder an der Config (wer, wo, seit wann). Ohne Swarm-Manager (Compose, Entwicklung, Trockenlauf) gibt es keine Sperre.
# Ist Docker im Swarm-Betrieb nicht erreichbar, bricht der Lauf ab (wie bei Todolino): nie still ohne Sperre.
# Bleibt sie nach einem harten Abbruch (kill -9, Rechner aus) liegen, nennt die Meldung den Befehl zum Entfernen.
SPERRE_NAME="" SPERRE_PID="" SPERRE_MELDUNG=""

sperre_nehmen() { # STACK ZWECK; Rückgabe 1 = keine Sperre bekommen (SPERRE_MELDUNG nennt Halter bzw. Grund)
  local stack="$1" zweck="$2" halter
  [[ "${SETTINGS_MODE:-swarm}" != compose ]] || return 0
  command -v docker >/dev/null 2>&1 || return 0
  local aus
  # Erreichbarkeit über "docker version": "docker info --format" endet bei toter Verbindung bis CLI 28 mit 0
  if ! aus="$(docker version --format '{{.Server.Version}}' 2>&1)"; then
    SPERRE_MELDUNG="Docker ist nicht erreichbar, ohne Deploy-Sperre wird nichts geändert: $(printf '%s\n' "$aus" | tail -n 1)
Docker-Dienst starten bzw. als root oder mit Zugriff auf den Docker-Socket (Gruppe docker) ausführen."
    return 1
  fi
  [ "$(docker info --format '{{.Swarm.ControlAvailable}}' 2>/dev/null)" = true ] || return 0
  SPERRE_NAME="${stack}_deployment-lock"
  halter="$zweck von ${USER:-?}@$(hostname -s 2>/dev/null || echo ?) (PID $$) seit $(date '+%Y-%m-%d %H:%M')"
  if printf 'deployment in progress\n' | docker config create --label "holder=$halter" "$SPERRE_NAME" - >/dev/null 2>&1; then
    SPERRE_PID=$$; return 0
  fi
  local da
  da="$(docker config inspect --format '{{index .Spec.Labels "holder"}}' "$SPERRE_NAME" 2>/dev/null)" || {
    SPERRE_MELDUNG="Sperre $SPERRE_NAME nicht angelegt (Manager-Rechte? docker config create)."; SPERRE_NAME=""; return 1; }
  SPERRE_MELDUNG="Ein anderer Lauf von update.sh, settings.sh oder restore-db.sh hält die Deploy-Sperre: ${da:-Halter unbekannt}.
Erst warten, bis er fertig ist. Ist er sicher beendet (Rechner aus, Abbruch mit kill -9): docker config rm $SPERRE_NAME"
  SPERRE_NAME=""; return 1
}

sperre_geben() { # gibt nur eine Sperre frei, die dieser Prozess selbst genommen hat (Unterprozesse erben die Variablen)
  [[ -n "$SPERRE_NAME" && "$SPERRE_PID" == "$$" ]] || return 0
  docker config rm "$SPERRE_NAME" >/dev/null 2>&1 || true
  SPERRE_NAME="" SPERRE_PID=""
}
