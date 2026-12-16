# shellcheck shell=bash
# Geheimnisse des Stacks (setup.sh, settings.sh, update.sh): Namen der Swarm-Secrets, Schlüssel erzeugen und Secrets
# ersetzen. Gesourct von settings.sh, update.sh, db-common.sh und compose/update.sh. Werte gehen nur per Pipe an docker, nie in Argumente, Dateien oder Ausgaben.
# secret_ersetzen und secret_* brauchen die Tabellen aus settings.sh (queue_set, eff_value).

neuer_schluessel() { head -c 32 /dev/urandom | base64 | tr -d '\n'; } # Schlüssel der Mailserver-Passwörter

secret_namen() { # Namen der Swarm-Secrets des Stacks (STACK): aus .env, sonst <STACK>_<Zweck>
  export DB_PASSWORD_SECRET="${DB_PASSWORD_SECRET:-${STACK}_db_password}"
  export ENCRYPTION_KEY_SECRET="${ENCRYPTION_KEY_SECRET:-${STACK}_encryption_key}"
  export WEBSITE_KEY_SECRET="${WEBSITE_KEY_SECRET:-${STACK}_website_key}"
  export TURNSTILE_SECRET_SECRET="${TURNSTILE_SECRET_SECRET:-${STACK}_turnstile_secret}"
}

# Schlüssel der Mailserver-Passwörter: fehlt beim Update vom Stand ohne Mailserver-Verwaltung; einmal erzeugen.
# Nie ersetzen: ein neuer Schlüssel macht die gespeicherten Passwörter unlesbar.
schluessel_sicherstellen() {
  local s="$ENCRYPTION_KEY_SECRET"
  docker secret inspect "$s" >/dev/null 2>&1 && return 0
  step "Secret $s fehlt (Update vom alten Stand): wird einmal neu erzeugt (openssl rand -base64 32)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] docker secret create $s - (Wert über stdin)"; return; fi
  command -v openssl >/dev/null || fail "openssl fehlt (für das Secret $s)"
  openssl rand -base64 32 | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
}

# ---------------------------------------------------------------- Geheimnisse (Swarm-Secrets)
# Ein Secret lässt sich nicht ändern: neuer Name, Eintrag in .env, danach ausrollen. Das alte bleibt liegen.
# Der Wert geht per Pipe an docker und steht nie in Argumenten, in der Datei oder in Ausgaben.
SECRET_KEYS=(DB_PASSWORD NEWSLETTER_ENCRYPTION_KEY)
GEHEIM_ERR=""
secret_ersetzen() { # KEY WERT -> neues Secret, Name zum Speichern vorgemerkt
  local ref basis stack name
  case "$1" in
    DB_PASSWORD) ref=DB_PASSWORD_SECRET basis=db_password ;;
    NEWSLETTER_ENCRYPTION_KEY) ref=ENCRYPTION_KEY_SECRET basis=encryption_key ;;
    *)
      GEHEIM_ERR="ersetzen lassen sich nur: ${SECRET_KEYS[*]}"
      ! nur_start "$1" || GEHEIM_ERR="$(start_hint "$1")"
      return 2 ;;
  esac
  [ "${SETTINGS_MODE:-swarm}" != compose ] || { GEHEIM_ERR="unter Compose steht das Passwort in der .env"; return 2; }
  [ -n "$2" ] || { GEHEIM_ERR="$1: leerer Wert"; return 3; }
  if [ "$1" = NEWSLETTER_ENCRYPTION_KEY ]; then
    [ "$(printf '%s' "$2" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" = 32 ] ||
      { GEHEIM_ERR="kein Base64-Schlüssel mit 32 Byte (openssl rand -base64 32)"; return 3; }
  fi
  stack="$(eff_value STACK)"; name="${stack:-newsletter}_${basis}_$(date +%y%m%d%H%M%S)"
  printf '%s' "$2" | docker secret create "$name" - >/dev/null || { GEHEIM_ERR="Secret $name nicht angelegt"; return 1; }
  queue_set "$ref" "$name"
  echo "$1: neues Secret $name (Wert wird nicht angezeigt)"
  [ "$1" != NEWSLETTER_ENCRYPTION_KEY ] ||
    echo "Achtung: gespeicherte Mailserver-Passwörter sind damit unlesbar; in der Verwaltung neu eingeben."
}
secret_aus_datei() { # KEY=PFAD
  local k="${1%%=*}" p="${1#*=}" wert
  [[ $1 == ?*=* ]] || { echo "Format: --secret-file KEY=PFAD" >&2; return 64; }
  [ -r "$p" ] || { echo "Datei $p nicht lesbar" >&2; return 3; }
  wert="$(tr -d '\r' < "$p")"
  secret_ersetzen "$k" "$wert" || { echo "$GEHEIM_ERR" >&2; return 3; }
}
secret_eingeben() { # KEY: Wert von stdin, am Terminal verdeckt mit Wiederholung (wie Todolino settings.sh --secret)
  local wert nochmal
  if [ -t 0 ]; then
    IFS= read -rsp "$1 (wird nicht angezeigt): " wert; echo >&2
    IFS= read -rsp "$1 noch einmal: " nochmal; echo >&2
    [ "$wert" = "$nochmal" ] || { echo "Die Eingaben stimmen nicht überein; nichts geändert." >&2; return 3; }
  else wert="$(tr -d '\r')"; fi
  secret_ersetzen "$1" "$wert" || { echo "$GEHEIM_ERR" >&2; return 3; }
}
secret_erzeugen() { # KEY: fehlt das Secret, mit einem Zufallswert anlegen; ein vorhandenes bleibt (wie Todolino --generate)
  [ "$1" = NEWSLETTER_ENCRYPTION_KEY ] || { echo "--generate kennt nur NEWSLETTER_ENCRYPTION_KEY" >&2; return 2; }
  [ "${SETTINGS_MODE:-swarm}" != compose ] || { echo "unter Compose erzeugt setup.sh den Schlüssel in der .env" >&2; return 2; }
  STACK="$(eff_value STACK)"; ENCRYPTION_KEY_SECRET="$(eff_value ENCRYPTION_KEY_SECRET)"
  STACK="${STACK:-newsletter}"; secret_namen
  if docker secret inspect "$ENCRYPTION_KEY_SECRET" >/dev/null 2>&1; then
    echo "Secret $ENCRYPTION_KEY_SECRET gibt es schon; es bleibt unverändert (ein neuer Schlüssel macht Passwörter unlesbar)."
  else
    DRY=0 schluessel_sicherstellen
  fi
}
