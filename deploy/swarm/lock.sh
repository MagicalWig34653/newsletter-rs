# shellcheck shell=bash
# shellcheck disable=SC2034  # the caller reads SPERRE_MELDUNG
# Deploy lock: update.sh, settings.sh and restore-db.sh never run at once (as in Todolino, swarm config
# <STACK>_deployment-lock).
# Sourced by update.sh, settings.sh and restore-db.sh. sperre_nehmen returns 1 if the lock is held and sets
# SPERRE_MELDUNG.
# The lock is a swarm config: docker config create is atomic and applies on all managers. The holder is stored as
# label holder on the config (who, where, since when). Without a swarm manager (Compose, development, dry run) no lock.
# If Docker is unreachable in swarm operation, the run aborts (as in Todolino): never silently without a lock.
# If it stays behind after a hard abort (kill -9, machine off), the message names the command to remove it.
SPERRE_NAME="" SPERRE_PID="" SPERRE_MELDUNG=""

sperre_nehmen() { # STACK PURPOSE; returns 1 = lock not obtained (SPERRE_MELDUNG names holder or reason)
  local stack="$1" zweck="$2" halter
  [[ "${SETTINGS_MODE:-swarm}" != compose ]] || return 0
  command -v docker >/dev/null 2>&1 || return 0
  local aus
  # Reachability via "docker version": "docker info --format" exits 0 on a dead connection up to CLI 28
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

sperre_geben() { # releases only a lock this process took itself (subprocesses inherit the variables)
  [[ -n "$SPERRE_NAME" && "$SPERRE_PID" == "$$" ]] || return 0
  docker config rm "$SPERRE_NAME" >/dev/null 2>&1 || true
  SPERRE_NAME="" SPERRE_PID=""
}
