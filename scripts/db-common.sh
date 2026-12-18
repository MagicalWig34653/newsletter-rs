# shellcheck shell=bash
# Zugang zur Datenbank für backup-db.sh und restore-db.sh (wie Todolino db-common.sh, hier für die externe MariaDB).
# Ein mariadb-Client läuft im Container, der Sicherungsordner liegt darin unter /sicherung:
#   Swarm:   Einmal-Dienst auf diesem Manager mit dem Secret db_password, Verbindung wie in .env (DB_HOST …).
#   Compose: Wegwerf-Container des Dienstes db (MariaDB des Projekts), als root mit dessen Passwort.
# Nie ein Passwort in Argumenten oder Ausgaben. Braucht lib.sh.
# shellcheck source=deploy/swarm/secrets.sh
source "$(dirname "${BASH_SOURCE[0]}")/../deploy/swarm/secrets.sh"
CLIENT_IMAGE=$DB_CLIENT_IMAGE # aus deploy/swarm/lib.sh

# Anmeldung im Container: Compose bringt das Root-Passwort in der Umgebung mit, im Swarm liegt es im Secret.
# shellcheck disable=SC2016  # die Variablen löst die Shell im Container auf
DB_ANMELDEN='set -eu
umask 077
if [ -n "${MARIADB_ROOT_PASSWORD:-}" ]; then MYSQL_PWD=$MARIADB_ROOT_PASSWORD; else MYSQL_PWD=$(cat /run/secrets/db_password); fi
export MYSQL_PWD
DB_N=${DB_N:-${MARIADB_DATABASE:-}}
m() { mariadb -h "$DB_H" -P "$DB_P" -u "$DB_U" -N -B "$@"; }
cd /sicherung
'

db_zugang() { # .env laden; COMPOSE=1: MariaDB des Compose-Projekts, sonst die externe des Stacks
  if [[ $COMPOSE == 1 ]]; then compose_init "$ROOT/deploy/compose"; return; fi
  [[ -f "$ENV_FILE" ]] || fail "$ENV_FILE fehlt: erst deploy/swarm/setup.sh ausführen"
  set -a
  # shellcheck disable=SC1090
  . "$ENV_FILE"
  set +a
  STACK="${STACK_ARG:-${STACK:-newsletter}}"
  export STACK
  secret_namen
  [[ -n "${DB_HOST:-}" ]] || fail "DB_HOST fehlt in $ENV_FILE (deploy/swarm/settings.sh bzw. einmal deploy/swarm/update.sh)"
  [[ "${DB_NAME:-newsletter}" =~ ^[A-Za-z0-9_-]+$ ]] || fail "DB_NAME: nur Buchstaben, Ziffern, _ -"
}

# Im Swarm heißt der Dienst ${STACK}_${DB_JOB:-sicherung}: Sichern und Zurückspielen teilen sich keinen Namen.
db_client() { # ORDNER SKRIPT [KEY=WERT...]: SKRIPT im Client-Container; Erfolg nur, wenn es „FERTIG“ meldet
  local ordner="$1" skript="$DB_ANMELDEN$2" aus="" v dienst="${STACK:-}_${DB_JOB:-sicherung}"; shift 2
  local -a umgebung=()
  if [[ $COMPOSE == 1 ]]; then
    for v in DB_H=db DB_P=3306 DB_U=root "$@"; do umgebung+=(-e "$v"); done
    aus="$(C run --rm --no-deps -T --user "$(id -u):$(id -g)" -v "$ordner:/sicherung" "${umgebung[@]}" \
      --entrypoint sh db -c "$skript" 2>&1)" || true
  else
    for v in "DB_H=$DB_HOST" "DB_P=${DB_PORT:-3306}" "DB_U=${DB_USER:-newsletter}" "DB_N=${DB_NAME:-newsletter}" "$@"; do
      umgebung+=(--env "$v")
    done
    EINMAL_VERSUCHE=43200 einmal_dienst "$dienst" --user "$(id -u):$(id -g)" \
      --secret "source=$DB_PASSWORD_SECRET,target=db_password" --mount "type=bind,source=$ordner,target=/sicherung" \
      "${umgebung[@]}" "$CLIENT_IMAGE" sh -c "$skript" || fail "Einmal-Dienst $dienst nicht gestartet (Meldung oben)"
    aus="$DIENST_LOG"
    [[ "$DIENST_STAND" == Complete* ]] || aus="${aus/FERTIG/}"$'\n'"(${DIENST_STAND:-keine Antwort})"
  fi
  grep -v '^FERTIG$' <<<"$aus" | sed '/^$/d;s/^/    /' || true
  grep -q '^FERTIG' <<<"$aus"
}
