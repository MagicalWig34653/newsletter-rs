# shellcheck shell=bash
# Ausrollen auf dem Swarm-Manager (wie Todolino scripts/swarm-deploy.sh): Stack-Dateien wählen, Migrationsjob,
# stack deploy, Bereitschaft. Gesourct von deploy/swarm/update.sh und scripts/restore-db.sh; braucht lib.sh, lock.sh
# und die geladene .env (STACK, ENV_FILE, NEWSLETTER_IMAGE_TAG, DRY).
# shellcheck disable=SC2154  # Werte aus der .env
SWARM_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")/../deploy/swarm" && pwd)"
IMAGE="ghcr.io/magicalwig34653/newsletter-rs"  # fest: das Abbild ist das Produkt
# shellcheck source=deploy/swarm/placement.sh
source "$SWARM_DIR/placement.sh"

run() { if [[ $DRY == 1 ]]; then trocken "$*"; else "$@"; fi; }
dienst_da() { docker service inspect "$1" >/dev/null 2>&1; }

# Swarm schreibt während eines laufenden Updates selbst am Dienst; trifft eine Änderung dazwischen, lehnt Docker sie mit
# „update out of sequence“ ab. Der Befehl liest den Dienst neu, ein neuer Versuch genügt.
wiederholt() { # docker-Befehl...
  local versuch aus
  [[ $DRY == 1 ]] && { trocken "$*"; return 0; }
  for versuch in 1 2 3 4 5; do
    if aus="$("$@" 2>&1)"; then [[ -z "$aus" ]] || printf '%s\n' "$aus"; return 0; fi
    [[ "$aus" == *"update out of sequence"* && $versuch -lt 5 ]] || break
    echo "    Swarm ändert den Dienst gerade selbst, neuer Versuch ($versuch/4) in ${versuch}0 Sekunden"
    sleep "${NEWSLETTER_WARTEN:-${versuch}0}"
  done
  printf '%s\n' "$aus" >&2
  return 1
}
ausrollen_fehlt() { # nach gescheitertem stack deploy: was gilt und was zu tun ist
  fail "Ausrollen nicht abgeschlossen (Meldung von Docker oben). Nicht geänderte Dienste laufen mit den bisherigen Werten weiter." \
    "In einer Minute erneut ausführen: ${WIEDERHOLEN:-$0 --redeploy}; bleibt es dabei: docker service ps ${STACK}_app"
}

# Dienste des Stacks, auf die gewartet wird: app, mit bevorzugtem Node auch app-bevorzugt (setzt node_einbinden).
DIENSTE=(app)
wait_ready() { # bis alle Replikas aller Dienste mit dem Ziel-Abbild laufen und gesund sind (Healthcheck prüft /ready)
  local d
  for d in "${DIENSTE[@]}"; do wait_dienst "$d"; done
}
wait_dienst() { # Dienstname ohne Stack-Präfix
  local dienst="${STACK}_$1"
  [[ $DRY == 1 ]] && { trocken "warten, bis $dienst alle Replikas mit dem neuen Abbild bereit meldet"; return; }
  local soll state tasks n bereit
  for _ in $(seq 1 120); do
    state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$dienst" 2>/dev/null || true)"
    case "$state" in
      rollback_*|paused) fail "$dienst: Update $state (Swarm hat zurückgerollt oder angehalten)${WIEDERHOLEN:+; erneut ausführen: $WIEDERHOLEN}" ;;
    esac
    soll="$(docker service inspect --format '{{.Spec.Mode.Replicated.Replicas}}' "$dienst")"
    # Ein Task gilt in Swarm erst als Running, wenn sein Healthcheck gesund meldet.
    tasks="$(docker service ps --filter desired-state=running --format '{{.Image}}|{{.CurrentState}}' "$dienst")"
    n="$(grep -c . <<<"$tasks" || true)"
    bereit="$(grep -c "^$IMAGE:$NEWSLETTER_IMAGE_TAG\(@[^|]*\)\{0,1\}|Running" <<<"$tasks" || true)"
    if [[ "$state" != updating && $soll -gt 0 && $n == "$soll" && $bereit == "$soll" ]]; then
      echo "    bereit ($1): $bereit/$soll Replikas auf $NEWSLETTER_IMAGE_TAG"
      return 0
    fi
    sleep 5
  done
  fail "$dienst: nach 10 Minuten nicht bereit (docker service ps $dienst)${WIEDERHOLEN:+; erneut ausführen: $WIEDERHOLEN}"
}

# Compose-Dateien des Stacks. Solange das alte Secret <STACK>_smtp_pass existiert, wird es mit eingebunden: für die
# einmalige Übernahme des Postausgangs samt Passwort und für den Rückweg auf das Abbild davor.
stack_dateien() {
  STACK_DATEIEN=(-c "$SWARM_DIR/stack.yaml")
  [[ -z "${DATABASE_URL_SECRET:-}" ]] || STACK_DATEIEN+=(-c "$SWARM_DIR/stack.database-url.yaml")
  if docker secret inspect "${STACK}_smtp_pass" >/dev/null 2>&1; then
    STACK_DATEIEN+=(-c "$SWARM_DIR/stack.smtp-pass.yaml")
  fi
  # Schlüsselwechsel: solange der alte Schlüssel als Secret daliegt, bekommt ihn das Programm mit.
  if [[ -n "${ENCRYPTION_KEY_OLD_SECRET:-}" ]] || docker secret inspect "${STACK}_encryption_key_old" >/dev/null 2>&1; then
    export ENCRYPTION_KEY_OLD_SECRET="${ENCRYPTION_KEY_OLD_SECRET:-${STACK}_encryption_key_old}" # von Hand angelegt
    STACK_DATEIEN+=(-c "$SWARM_DIR/stack.schluessel-alt.yaml")
  fi
  node_einbinden
  waechter_aufraeumen
}

# Verbindung des Migrationsjobs wie in .env (der Job behält sonst die des letzten Ausrollens).
verbindung_args() {
  VERBINDUNG=(--env-add "DB_HOST=$DB_HOST" --env-add "DB_PORT=${DB_PORT:-3306}" --env-add "DB_NAME=${DB_NAME:-newsletter}"
    --env-add "DB_USER=${DB_USER:-newsletter}" --env-add DB_PASSWORD_FILE=/run/secrets/db_password)
  local name ziel
  while read -r name ziel; do
    case "$ziel" in db_password|database_url) VERBINDUNG+=(--secret-rm "$name") ;; esac
  done < <(docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{.SecretName}} {{.File.Name}}{{println}}{{end}}' "${STACK}_migrate")
  VERBINDUNG+=(--secret-add "source=$DB_PASSWORD_SECRET,target=db_password")
  if [[ -n "${DATABASE_URL_SECRET:-}" ]]; then
    VERBINDUNG+=(--secret-add "source=$DATABASE_URL_SECRET,target=database_url"
      --env-add DATABASE_URL_FILE=/run/secrets/database_url)
  else VERBINDUNG+=(--env-rm DATABASE_URL_FILE); fi
}

check_database_credentials() {
  local job="${STACK}_db_login"
  step "Anmeldung an der Datenbank aus dem Swarm prüfen"
  if [[ $DRY == 1 ]]; then trocken "Anmeldung an der Datenbank mit den neuen Zugangsdaten prüfen"; return; fi
  # The password stays in the task. Emit only the result of the SQL probe.
  # shellcheck disable=SC2016
  if ! EINMAL_LOG_PATTERN='^DB_LOGIN_(OK|FAILED)$' einmal_dienst "$job" --network "${STACK}_intern" \
    --secret "source=$DB_PASSWORD_SECRET,target=db_password" "$DB_CLIENT_IMAGE" \
    bash -c '
      set -e
      password=$(cat /run/secrets/db_password)
      printf -v cr "\r"
      printf -v lf "\n"
      while [[ $password == *"$cr" || $password == *"$lf" ]]; do password=${password%?}; done
      if MYSQL_PWD="$password" mariadb --protocol=tcp --skip-ssl-verify-server-cert --connect-timeout=5 \
        -h "$1" -P "$2" -u "$3" --database="$4" -e "SELECT 1" >/dev/null 2>&1; then
        echo DB_LOGIN_OK
      else
        echo DB_LOGIN_FAILED
        exit 1
      fi
    ' db-login "$DB_HOST" "${DB_PORT:-3306}" "${DB_USER:-newsletter}" "${DB_NAME:-newsletter}"; then
    fail "Datenbankprüfung konnte nicht gestartet werden. An den App-Diensten wurde nichts ausgerollt. Docker-Meldung oben prüfen und erneut ausführen."
  fi
  if grep -qx DB_LOGIN_FAILED <<<"$DIENST_LOG"; then
    fail "Anmeldung an der Datenbank fehlgeschlagen. Host, Port, Datenbank, Benutzer und Passwort prüfen; Passwort bei Bedarf mit deploy/swarm/settings.sh --secret DB_PASSWORD ändern und deploy/swarm/update.sh --redeploy erneut ausführen. An den App-Diensten wurde nichts ausgerollt."
  fi
  if [[ "$DIENST_STAND" != Complete* ]] || ! grep -qx DB_LOGIN_OK <<<"$DIENST_LOG"; then
    fail "Datenbankprüfung wurde nicht abgeschlossen. Swarm-Netz und Verfügbarkeit des MariaDB-Abbilds prüfen, dann deploy/swarm/update.sh --redeploy erneut ausführen. An den App-Diensten wurde nichts ausgerollt."
  fi
}

active_database_secret() {
  docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{if eq .File.Name "db_password"}}{{.SecretName}}{{end}}{{end}}' "${STACK}_app"
}

deploy_stack() { # [BEFEHL...]: läuft, sobald alle Dienste bereit sind
  wiederholt docker stack deploy --detach=true --with-registry-auth ${PRUNE:+"$PRUNE"} "${STACK_DATEIEN[@]}" "$STACK" || ausrollen_fehlt
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
  [[ $# == 0 ]] || "$@"
  bevorzugt_abbauen
  proxy_hinweis
}

migrieren() { # TAG [bericht]: Einmal-Job; mit „bericht“ steht die Ausgabe dieses Laufs in BERICHT, auch wenn er scheitert
  step "Migrationsjob ${STACK}_migrate mit $1 (DB-Sperre)"
  if [[ $DRY == 1 ]]; then echo "    [trocken] ${STACK}_migrate einmal laufen lassen und auf Abschluss warten"; return; fi
  wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || fail "Migrationsjob ${STACK}_migrate nicht angehalten, nichts migriert: erneut ausführen"
  local s="" task="" vorher VERBINDUNG
  vorher="$(docker service ps -q "${STACK}_migrate")"
  verbindung_args
  [[ -z "${2:-}" ]] || VERBINDUNG+=(--env-add RUST_LOG=info)
  wiederholt docker service update --detach --force --image "$IMAGE:$1" --replicas 1 "${VERBINDUNG[@]}" "${STACK}_migrate" >/dev/null ||
    fail "Migrationsjob ${STACK}_migrate nicht gestartet (Meldung von Docker oben), nichts migriert: erneut ausführen"
  for _ in $(seq 1 120); do
    # nur Tasks dieses Laufs: ein altes „Complete“ darf eine neue Verbindung nicht bestätigen
    s="$(docker service ps --format '{{.ID}} {{.CurrentState}}' "${STACK}_migrate" |
      while read -r id rest; do grep -qx "$id" <<<"$vorher" || echo "$id $rest"; done | sed -n 1p)" # kein head: SIGPIPE
    task="${s%% *}" s="${s#* }"
    case "$s" in
      Complete*) break ;;
      Failed*|Rejected*) [[ -z "${2:-}" ]] || break; docker service logs --tail 30 "${STACK}_migrate" >&2 || true; fail "Migration fehlgeschlagen ($s)" ;;
    esac
    sleep 5
  done
  if [[ -n "${2:-}" ]]; then
    BERICHT=""
    for _ in $(seq 1 15); do # das Protokoll kommt mit etwas Verzug an
      BERICHT="$(docker service logs --raw "$task" 2>&1 || true)"
      [[ -z "$task" || "$BERICHT" == *"Vor der Migration"* ]] && break
      sleep 1
    done
    wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || warn "${STACK}_migrate nicht auf 0 gesetzt"
    return 0
  fi
  [[ "$s" == Complete* ]] || fail "Migration nicht abgeschlossen ($s): docker service logs ${STACK}_migrate"
  wiederholt docker service scale --detach "${STACK}_migrate=0" >/dev/null || warn "${STACK}_migrate nicht auf 0 gesetzt (der Job ist fertig)"
  echo "    Migration abgeschlossen"
}

neu_ausrollen() { # TAG: laufenden Stand mit den Werten aus .env ausrollen (update.sh --redeploy)
  local CUR="$1" vorlage vorlage_c geaendert i d state laufend alt_vorlage alt_container alt_tasks
  dienst_da "${STACK}_app" || fail "${STACK}_app läuft nicht: erst installieren (setup.sh bzw. update.sh --tag)"
  local active_env previous_secret
  active_env="$(docker service inspect --format '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}' "${STACK}_app")"
  previous_secret="$(active_database_secret)"
  # Only a new database may need schema changes. The active image can be older than the schema after a rollback.
  if ! grep -qxF -- "DB_HOST=$DB_HOST" <<<"$active_env" ||
    ! grep -qxF -- "DB_PORT=${DB_PORT:-3306}" <<<"$active_env" ||
    ! grep -qxF -- "DB_NAME=${DB_NAME:-newsletter}" <<<"$active_env"; then
    migrieren "$CUR"
  elif [[ "$previous_secret" != "$DB_PASSWORD_SECRET" ]] ||
    ! grep -qxF -- "DB_USER=${DB_USER:-newsletter}" <<<"$active_env"; then
    check_database_credentials
  fi
  # Dienste, deren Vorlage (Container, Grenzen, Netze, Platz) sich ändert, bekommen neue Instanzen; darauf wird gewartet.
  vorlage='{{json .Spec.TaskTemplate.ContainerSpec}} {{json .Spec.TaskTemplate.Resources}} {{json .Spec.TaskTemplate.Networks}} {{json .Spec.TaskTemplate.Placement}}'
  # Der Platz allein ersetzt keine Instanz, solange sie auf ihrem Node weiter erlaubt ist (Swarm lässt sie dann laufen):
  # nur wenn sich Container, Grenzen oder Netze ändern, ist auf neue Instanzen zu warten.
  vorlage_c='{{json .Spec.TaskTemplate.ContainerSpec}} {{json .Spec.TaskTemplate.Resources}} {{json .Spec.TaskTemplate.Networks}}'
  alt_vorlage=() alt_container=() alt_tasks=()  # nach der Stelle in DIENSTE; leer = Dienst gab es noch nicht
  for i in "${!DIENSTE[@]}"; do
    alt_vorlage[i]="" alt_container[i]="" alt_tasks[i]=""
    dienst_da "${STACK}_${DIENSTE[i]}" || continue
    alt_vorlage[i]="$(docker service inspect --format "$vorlage" "${STACK}_${DIENSTE[i]}")"
    alt_container[i]="$(docker service inspect --format "$vorlage_c" "${STACK}_${DIENSTE[i]}")"
    alt_tasks[i]="$(docker service ps --filter desired-state=running -q "${STACK}_${DIENSTE[i]}" | sort)"
  done
  wiederholt docker stack deploy --detach=true --with-registry-auth ${PRUNE:+"$PRUNE"} "${STACK_DATEIEN[@]}" "$STACK" || ausrollen_fehlt
  geaendert=0
  for i in "${!DIENSTE[@]}"; do
    [[ -z "${alt_vorlage[i]}" || "$(docker service inspect --format "$vorlage" "${STACK}_${DIENSTE[i]}")" == "${alt_vorlage[i]}" ]] || geaendert=1
  done
  if [[ $geaendert == 1 ]]; then
    step "Warten, bis alle Replikas mit den neuen Werten laufen"
    for i in "${!DIENSTE[@]}"; do
      d="${STACK}_${DIENSTE[i]}"
      [[ -n "${alt_vorlage[i]}" && "$(docker service inspect --format "$vorlage" "$d")" != "${alt_vorlage[i]}" ]] || continue
      if [[ "$(docker service inspect --format "$vorlage_c" "$d")" != "${alt_container[i]}" ]]; then
        for _ in $(seq 1 120); do
          state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$d" 2>/dev/null || true)"
          case "$state" in rollback_*|paused) fail "$d: Update $state (Swarm hat zurückgerollt oder angehalten)" ;; esac
          laufend="$(docker service ps --filter desired-state=running -q "$d" | sort)"
          [[ -n "$laufend" && -z "$(comm -12 <(echo "${alt_tasks[i]}") <(echo "$laufend"))" ]] && break
          sleep 5
        done
        [[ -z "$(comm -12 <(echo "${alt_tasks[i]}") <(docker service ps --filter desired-state=running -q "$d" | sort))" ]] ||
          fail "$d: nach 10 Minuten laufen noch Replikas mit den alten Werten (docker service ps $d)"
      fi
      # Auch bei neuem Platz: erst weiter, wenn Swarm das Update (samt Umzug nicht mehr erlaubter Instanzen) abgeschlossen hat.
      for _ in $(seq 1 120); do
        state="$(docker service inspect --format '{{if .UpdateStatus}}{{.UpdateStatus.State}}{{end}}' "$d" 2>/dev/null || true)"
        case "$state" in rollback_*|paused) fail "$d: Update $state (Swarm hat zurückgerollt oder angehalten)" ;; esac
        [[ "$state" == updating ]] || break
        sleep 5
      done
      [[ "$state" != updating ]] || fail "$d: Update nach 10 Minuten nicht abgeschlossen (docker service ps $d)"
    done
  else
    echo "    keine neuen Instanzen nötig"
  fi
  step "Bereitschaft prüfen (/ready über den Healthcheck)"
  wait_ready
  bevorzugt_abbauen
  if [[ $DRY == 0 && -n "$previous_secret" && "$previous_secret" != "$DB_PASSWORD_SECRET" ]]; then
    echo "    Das bisherige Datenbank-Secret $previous_secret bleibt für den Rückweg erhalten."
    echo "    Wenn kein Dienst und kein Rückweg es mehr braucht: docker secret rm $previous_secret"
  fi
  proxy_hinweis
}
