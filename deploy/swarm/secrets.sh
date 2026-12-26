# shellcheck shell=bash
# Secrets of the stack (setup.sh, settings.sh, update.sh): names of the swarm secrets, generate keys and replace
# secrets. Sourced by settings.sh, update.sh, db-common.sh and compose/update.sh. Values reach docker only by pipe,
# never in arguments, files or output. secret_ersetzen and secret_* need the tables from settings.sh (queue_set,
# eff_value).

neuer_schluessel() { head -c 32 /dev/urandom | base64 | tr -d '\n'; } # key of the secrets in the database

# Self-generated keys needed for recovery or for the website are written once to this file
# (0600, next to .env, never in the repo): store it elsewhere, then delete it.
ABLAGE_NAME=schluessel-sichern.txt
schluessel_ablegen() { # FOLDER KEY VALUE
  local datei="$1/$ABLAGE_NAME"
  (
    umask 077
    [ -e "$datei" ] || printf '%s\n' "# Vom Einrichten erzeugte Schlüssel: in die Sicherung bzw. den Passwortspeicher übernehmen, dann diese Datei löschen." > "$datei"
    printf '%s=%s\n' "$2" "$3" >> "$datei"
  ) || { echo "Achtung: $datei nicht geschrieben" >&2; return 1; }
  chmod 600 "$datei"
  echo "    $2 zum Wegsichern in $datei (0600): übernehmen, dann die Datei löschen."
}

secret_namen() { # names of the stack's swarm secrets (STACK): from .env, else <STACK>_<purpose>
  export DB_PASSWORD_SECRET="${DB_PASSWORD_SECRET:-${STACK}_db_password}"
  export ENCRYPTION_KEY_SECRET="${ENCRYPTION_KEY_SECRET:-${STACK}_encryption_key}"
}

# Key of the secrets in the database: if the secret is missing (e.g. removed by hand), it is generated once.
# Never replace it: a new key makes the stored secrets unreadable.
schluessel_sicherstellen() {
  local s="$ENCRYPTION_KEY_SECRET"
  docker secret inspect "$s" >/dev/null 2>&1 && return 0
  step "Secret $s fehlt: wird einmal neu erzeugt (openssl rand -base64 32)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] docker secret create $s - (Wert über stdin)"; return; fi
  command -v openssl >/dev/null || fail "openssl fehlt (für das Secret $s)"
  local wert
  wert="$(openssl rand -base64 32)"
  printf '%s' "$wert" | docker secret create "$s" - >/dev/null || fail "Secret $s nicht angelegt"
  schluessel_ablegen "$(dirname "$ENV_FILE")" NEWSLETTER_ENCRYPTION_KEY "$wert"
}

# ---------------------------------------------------------------- secrets (swarm secrets)
# A secret cannot be changed: new name, entry in .env, then roll out. The old one stays behind.
# The value reaches docker by pipe and never appears in arguments, in the file or in output.
SECRET_KEYS=(DB_PASSWORD NEWSLETTER_ENCRYPTION_KEY)
GEHEIM_ERR=""
secret_ersetzen() { # KEY VALUE -> new secret, name queued for saving
  local ref basis stack name
  case "$1" in
    DB_PASSWORD) ref=DB_PASSWORD_SECRET basis=db_password ;;
    NEWSLETTER_ENCRYPTION_KEY) ref=ENCRYPTION_KEY_SECRET basis=encryption_key ;;
    *)
      GEHEIM_ERR="ersetzen lassen sich nur: ${SECRET_KEYS[*]}"
      return 2 ;;
  esac
  [ -n "$2" ] || { GEHEIM_ERR="$1: leerer Wert"; return 3; }
  if [ "$1" = NEWSLETTER_ENCRYPTION_KEY ]; then
    [ "$(printf '%s' "$2" | openssl base64 -d -A 2>/dev/null | wc -c | tr -d ' ')" = 32 ] ||
      { GEHEIM_ERR="kein Base64-Schlüssel mit 32 Byte (openssl rand -base64 32)"; return 3; }
  fi
  if [ "${SETTINGS_MODE:-swarm}" = compose ]; then
    [ "$1" = NEWSLETTER_ENCRYPTION_KEY ] || { GEHEIM_ERR="unter Compose steht das Passwort in der .env (neu: --rotate MARIADB_PASSWORD)"; return 2; }
    compose_schluessel "$2"; return
  fi
  stack="$(eff_value STACK)"; name="${stack:-newsletter}_${basis}_$(date +%y%m%d%H%M%S)"
  local alt=""
  if [ "$1" = DB_PASSWORD ]; then
    alt="$(eff_value DB_PASSWORD_SECRET)"
    alt="${alt:-${stack:-newsletter}_db_password}"
    docker secret inspect "$alt" >/dev/null 2>&1 || alt=""
  elif [ -z "$(eff_value ENCRYPTION_KEY_OLD_SECRET)" ]; then
    # The name under which the database is currently encrypted; a second change before the rollout does not alter it.
    alt="$(eff_value ENCRYPTION_KEY_SECRET)"; alt="${alt:-${stack:-newsletter}_encryption_key}"
    docker secret inspect "$alt" >/dev/null 2>&1 || alt=""
  fi
  printf '%s' "$2" | docker secret create "$name" - >/dev/null || { GEHEIM_ERR="Secret $name nicht angelegt"; return 1; }
  queue_set "$ref" "$name"
  echo "$1: neues Secret $name (Wert wird nicht angezeigt)"
  if [ "$1" = DB_PASSWORD ]; then
    if [ -n "$alt" ]; then
      echo "Das bisherige Datenbank-Secret $alt bleibt erhalten. Erst entfernen, wenn es kein Dienst und kein Rückweg mehr braucht."
    fi
    return 0
  fi
  [ -z "$alt" ] || queue_set ENCRYPTION_KEY_OLD_SECRET "$alt"
  echo "Die gespeicherten Geheimnisse bleiben lesbar: beim nächsten Ausrollen (update.sh --redeploy) bekommt das"
  echo "Programm beide Schlüssel und verschlüsselt alles neu."
}
# Compose: the secrets are in .env (0600); replaced there directly, under the deploy lock.
compose_env_setzen() { # KEY VALUE [KEY VALUE]
  local stack; stack="$(eff_value STACK)"
  sperre_nehmen "${stack:-newsletter}" "settings.sh" || { GEHEIM_ERR="$SPERRE_MELDUNG"; return 1; }
  (umask 077; cp "$ENV_FILE" "$ENV_FILE.bak.$(date +%Y%m%d-%H%M%S)")
  while [ $# -ge 2 ]; do set_env "$1" "$2"; shift 2; done
  chmod 600 "$ENV_FILE"
  sperre_geben
  env_load
}
compose_schluessel() { # VALUE
  local alt; alt="$(env_wert NEWSLETTER_ENCRYPTION_KEY_OLD)"
  [ -n "$alt" ] || alt="$(env_wert NEWSLETTER_ENCRYPTION_KEY)"
  compose_env_setzen NEWSLETTER_ENCRYPTION_KEY_OLD "$alt" NEWSLETTER_ENCRYPTION_KEY "$1" || return 1
  echo "NEWSLETTER_ENCRYPTION_KEY ersetzt (Wert wird nicht angezeigt). Die gespeicherten Geheimnisse bleiben lesbar:"
  echo "deploy/compose/update.sh --redeploy verschlüsselt alles neu."
}
compose_db_passwort() { # new random password: first in the database (value via stdin), then in .env
  local neu nutzer datei="$SETTINGS_ROOT/deploy/compose/compose.yaml"
  nutzer="$(env_wert MARIADB_USER)"; nutzer="${nutzer:-newsletter}"
  [[ $nutzer =~ ^[A-Za-z0-9_]+$ ]] || { GEHEIM_ERR="MARIADB_USER hat unerwartete Zeichen"; return 3; }
  neu="$(od -An -N24 -tx1 /dev/urandom | tr -d ' \n')"
  printf "ALTER USER '%s'@'%%' IDENTIFIED BY '%s';\n" "$nutzer" "$neu" |
    docker compose --env-file "$ENV_FILE" -f "$datei" exec -T db sh -c 'MYSQL_PWD="$MARIADB_ROOT_PASSWORD" mariadb -uroot' ||
    { GEHEIM_ERR="Datenbank nicht geändert (läuft der Dienst db?); .env unverändert"; return 1; }
  compose_env_setzen MARIADB_PASSWORD "$neu" || { GEHEIM_ERR+=" — die Datenbank hat schon das neue Passwort, erneut ausführen"; return 1; }
  echo "MARIADB_PASSWORD ersetzt (Wert wird nicht angezeigt). Jetzt: deploy/compose/update.sh --redeploy"
}
secret_rotieren() { # KEY: new random value (only for values nobody needs to know)
  local neu
  case "$1" in
    NEWSLETTER_ENCRYPTION_KEY)
      neu="$(neuer_schluessel)"
      secret_ersetzen "$1" "$neu" || { echo "$GEHEIM_ERR" >&2; return 3; }
      schluessel_ablegen "$(dirname "$ENV_FILE")" "$1" "$neu" ;;
    MARIADB_PASSWORD)
      [ "${SETTINGS_MODE:-swarm}" = compose ] || { echo "MARIADB_PASSWORD gibt es nur unter Compose" >&2; return 2; }
      compose_db_passwort || { echo "$GEHEIM_ERR" >&2; return 3; } ;;
    DB_PASSWORD)
      echo "Das DB-Passwort vergibt der Datenbankserver: dort ändern, dann settings.sh --secret DB_PASSWORD" >&2; return 2 ;;
    *) echo "--rotate kennt NEWSLETTER_ENCRYPTION_KEY und (Compose) MARIADB_PASSWORD" >&2; return 2 ;;
  esac
}
secret_aus_datei() { # KEY=PATH
  local k="${1%%=*}" p="${1#*=}" wert
  [[ $1 == ?*=* ]] || { echo "Format: --secret-file KEY=PFAD" >&2; return 64; }
  [ -r "$p" ] || { echo "Datei $p nicht lesbar" >&2; return 3; }
  wert="$(tr -d '\r' < "$p")"
  secret_ersetzen "$k" "$wert" || { echo "$GEHEIM_ERR" >&2; return 3; }
}
secret_eingeben() { # KEY: value from stdin, hidden on a terminal and repeated (as Todolino settings.sh --secret)
  local wert nochmal
  if [ -t 0 ]; then
    IFS= read -rsp "$1 (wird nicht angezeigt): " wert; echo >&2
    IFS= read -rsp "$1 noch einmal: " nochmal; echo >&2
    [ "$wert" = "$nochmal" ] || { echo "Die Eingaben stimmen nicht überein; nichts geändert." >&2; return 3; }
  else wert="$(tr -d '\r')"; fi
  secret_ersetzen "$1" "$wert" || { echo "$GEHEIM_ERR" >&2; return 3; }
}
secret_erzeugen() { # KEY: create a missing secret with a random value; an existing one stays (Todolino --generate)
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
