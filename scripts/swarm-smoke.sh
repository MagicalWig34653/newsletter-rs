#!/usr/bin/env bash
# Smoke des Swarm-Stacks auf einem eigenen Wegwerf-Swarm (Docker in Docker, Container newsletter-rs-swarm-smoke):
#   scripts/swarm-smoke.sh [ABBILD]        (Standard: newsletter-rs:abnahme, Plattform des Hosts)
#   CONTAINER_PRAEFIX=newsletter-rs-…      eigene Container-Namen, wenn schon ein anderer Lauf läuft
#   SMOKE_PART=install|upgrade             only steps 1–6b or only 7–8, each on its own swarm (the CI runs both side
#                                          by side); empty: everything on one swarm
#
# Zwei Läufe: der Standardlauf (1–6) richtet nur mit den Pflichtangaben ein (--public-url, --db-host,
# --db-password-file; --tag setzt allein das Abbild unter Test ein), der zweite Lauf (6b) mit den Sonderwerten.
# Die Schritte 7 und 8 prüfen Bestand und zweiten Node.
#
# Der Projektordner wird wie ein Checkout des Branches deploy aufgebaut (deploy/branch/export.sh), dann laufen
# setup.sh, settings.sh und update.sh genau wie auf dem Server, nur mit DOCKER_HOST auf den Wegwerf-Swarm:
#   1. setup.sh --dry-run: zeigt alles, ändert nichts (keine .env, keine Secrets, kein Stack)
#   2. Erstinstallation nur mit Pflichtangaben auf einem Swarm ohne weitere Netze: .env (0600, außer den Pflichtangaben
#      wie die Vorlage), Secrets (DB-Passwort und Schlüssel für die Geheimnisse in der Datenbank, nur als Secret), Migrationsjob, Stack, erster
#      Verwalter wie von setup.sh genannt mit admin.sh (Einrichtungslink); kein Netz außer dem eigenen
#   3. Mailserver Mailpit eintragen (sonst in der Verwaltung), dann wie der TLS-Proxy des Servers über den
#      veröffentlichten Port 38090: Anmeldung bis zur Bestätigungs-Mail in
#      Mailpit (nie echte Adressen), gespeichert ist die Leser-IP aus X-Forwarded-For (Netz ingress gilt ohne Eintrag)
#   4. settings.sh --set (ein Wert des Programms), update.sh --redeploy: neue Werte kommen an; fremde Deploy-Sperre
#      und unerreichbarer Docker: beide Skripte brechen ab, .env unverändert
#   5. Update --tag sha-bbbbbbb (rollierend, start-first, vorher die eingebaute Sicherung), danach --rollback zurück auf
#      sha-aaaaaaa; 5b. backup-db.sh, eine Zeile ändern, restore-db.sh (auch in restore_probe): der alte Stand ist da
#   6. healthcheck.sh, admin.sh und Browser-E2E (erste Person über den Link aus Schritt 2, Einladung per Mail in Mailpit
#      bis zur ersten Anmeldung der eingeladenen Person, Sperre, Test-Mail an chef@example.test)
#   6b. Zweiter Lauf, neue Erstinstallation mit Sonderwerten: --port, --replicas,
#      --backup-command (läuft vor Installation und Update), --admin-email/--admin-name
#   6c. Schlüsselwechsel (gleich nach dem Browser-E2E, denn der legt verschlüsselte Geheimnisse an): settings.sh --rotate,
#      --redeploy (App verschlüsselt neu), Update und Rückweg danach
#   6a. daily-backup.sh on the manager, a real cron daemon creates a backup, healthcheck.sh --setup sees it
#   7. Bestand v0.12.0 (ältester unterstützter Stand): Einrichtung mit den Skripten und dem veröffentlichten Abbild von
#      ALT_REF, dann update.sh von heute; alte Zeilen der .env (Versandbericht, Prüfadressen, Proxy-Netz) werden nicht mehr
#      gelesen, settings.sh --check nennt sie, --cleanup räumt sie weg; Rückweg auf das alte Abbild, wieder vor, Datenbank
#      per settings.sh ändern (falsches und richtiges Passwort)
#   8. Zweiter Node: bevorzugter Node = eigener Dienst app-bevorzugt mit eigenem Port 38091 nur dort, allgemeiner Dienst
#      app (Port 38090) auf dem anderen Node; healthcheck.sh prüft beide; admin.sh auf einem Manager ohne lokale App
#      (Einmal-Dienst); Ausfall des Nodes: bevorzugter Port tot, allgemeiner antwortet (Ersatz); Rückkehr; Anzahl je
#      Dienst einstellbar; Rückweg ohne Node: app-bevorzugt verschwindet
# Keine Schalter, die Fehler umgehen.
# Entfernt am Ende nur den eigenen Container samt Volumes. Mit SMOKE_LOG=DATEI zusätzlich als Beleg in eine Datei.
set -euo pipefail
cd "$(dirname "$0")/.."

ABBILD=${1:-newsletter-rs:abnahme}
DIND_IMAGE=${DIND_IMAGE:-docker:29-dind}
C=${CONTAINER_PRAEFIX:-newsletter-rs}-swarm-smoke # eigener Präfix: zwei Läufe stören sich nicht
REPO=ghcr.io/magicalwig34653/newsletter-rs
TAG_A=sha-aaaaaaa
TAG_B=sha-bbbbbbb
ALT_REF=v0.12.0 # ältester unterstützter Stand; ältere Installationen gehen zuerst auf v0.16.0
ALT_SHA=$(git rev-parse --short=7 "$ALT_REF^{commit}") # Tag des veröffentlichten Abbilds: sha-<kurz>
HELFER=docker:29-cli
STACK=newsletter
ARCH=$(docker version --format '{{.Server.Arch}}')
# Unter $HOME, nicht in $TMPDIR: der Wegwerf-Swarm bindet den Ordner ein, und Docker in einer VM (colima auf dem Mac)
# sieht vom Host nur das Heimatverzeichnis.
mkdir -p "$HOME/.cache"
TMP=$(mktemp -d "$HOME/.cache/newsletter-rs-smoke.XXXXXX")

PART=${SMOKE_PART:-}
case "$PART" in
  '' | install | upgrade) ;;
  *) echo "unknown SMOKE_PART: $PART" >&2; exit 1 ;;
esac
if [[ -n "${SMOKE_LOG:-}" ]]; then exec > >(tee "$SMOKE_LOG") 2>&1; fi
START=$(date +%s)
log() { printf '[%s +%3ss] %s\n' "$(date -u +%H:%M:%S)" "$(($(date +%s) - START))" "$*"; }
fehler() {
  log "FEHLER: $*"
  if [[ -n "${DOCKER_HOST:-}" ]]; then
    docker service ls 2>/dev/null || true
    docker service ps --no-trunc "${STACK}_app" "${STACK}_app-bevorzugt" "${STACK}_migrate" 2>/dev/null | head -20 || true
    docker service logs --tail 30 "${STACK}_app" 2>/dev/null || true
  fi
  exit 1
}
aufraeumen() {
  unset DOCKER_HOST
  docker rm -fv "$C" "$C-2" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

log "Swarm-Smoke, Abbild $ABBILD ($ARCH), Host $(uname -sm)"
docker image inspect "$ABBILD" >/dev/null 2>&1 || fehler "Abbild $ABBILD fehlt (erst scripts/image-lokal.sh bauen)"

# Wegwerf-Swarm: Docker-Daemon ohne TLS nur auf 127.0.0.1 des Hosts, Mailpit-Oberfläche ebenso.
aufraeumen
# $TMP liegt im Wegwerf-Swarm unter demselben Pfad: die Sicherung bindet ihren Ordner in einen Einmal-Dienst ein.
# Er muss vorher da sein (aufraeumen hat ihn eben entfernt), sonst legt Docker ihn auf Linux als root an.
mkdir -m 700 "$TMP"
docker run -d --privileged --name "$C" -e DOCKER_TLS_CERTDIR= -v "$TMP:$TMP" \
  -p 127.0.0.1::2375 -p 127.0.0.1::8025 -p 127.0.0.1::38090 -p 127.0.0.1::38091 -p 127.0.0.1::38092 "$DIND_IMAGE" >/dev/null
DOCKER_PORT=$(docker port "$C" 2375/tcp | head -1)
MAILPIT=http://$(docker port "$C" 8025/tcp | head -1)
# Der Port des Newsletters im Wegwerf-Swarm (Standard NEWSLETTER_SWARM_PORT), so wie ihn der TLS-Proxy erreicht.
APP=http://$(docker port "$C" 38090/tcp | head -1)
APP_BEVORZUGT=http://$(docker port "$C" 38091/tcp | head -1) # Port des bevorzugten Dienstes (Schritt 8)
APP_SONDER=http://$(docker port "$C" 38092/tcp | head -1)     # abweichender Port des zweiten Laufs (6b)
for _ in $(seq 1 120); do DOCKER_HOST=tcp://$DOCKER_PORT docker info >/dev/null 2>&1 && break; sleep 0.5; done
for bild in "$ABBILD" mariadb:11 mariadb:12.3 axllent/mailpit:latest "$HELFER" "$REPO:sha-$ALT_SHA"; do
  docker image inspect "$bild" >/dev/null 2>&1 || docker pull -q --platform "linux/$ARCH" "$bild" >/dev/null
  { docker save --platform "linux/$ARCH" "$bild" 2>/dev/null || docker save "$bild"; } |
    DOCKER_HOST=tcp://$DOCKER_PORT docker load -q >/dev/null ||
    fehler "$bild nicht in den Wegwerf-Swarm geladen"
done
export DOCKER_HOST=tcp://$DOCKER_PORT
docker swarm init >/dev/null 2>&1 || docker swarm init --advertise-addr eth0 >/dev/null
KNOTEN=$(docker info --format '{{.Swarm.NodeAddr}}')
INGRESS=$(docker network inspect ingress --format '{{(index .IPAM.Config 0).Subnet}}')
NETZE_VORHER=$(docker network ls --format '{{.Name}}' | sort)
log "Swarm bereit (Knoten $KNOTEN, Docker $(docker version --format '{{.Server.Version}}'))"
# Gleiches Abbild unter zwei festen Tags: genug für Update und Rückweg.
docker tag "$ABBILD" "$REPO:$TAG_A"
docker tag "$ABBILD" "$REPO:$TAG_B"

docker stack deploy -c scripts/swarm-smoke-dienste.yaml newsletter-test >/dev/null 2>&1
for _ in $(seq 1 120); do
  [[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] && break
  sleep 2
done
[[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] || { docker service ps --no-trunc newsletter-test_db; docker service logs --tail 20 newsletter-test_db; fehler "Test-MariaDB startet nicht"; }
for _ in $(seq 1 60); do curl -fs "$MAILPIT/api/v1/info" >/dev/null && break; sleep 1; done
curl -fs "$MAILPIT/api/v1/info" >/dev/null || fehler "Mailpit nicht erreichbar"
log "Test-MariaDB und Mailpit laufen (eigener Stack newsletter-test)"

# Projektordner wie auf dem Server: Checkout nur des Branches deploy, ohne Geschichte (update.sh prüft lokale Änderungen
# nur in einem Checkout).
ORIGIN=$TMP/deploy-origin
P=$TMP/srv/newsletter
deploy/branch/export.sh "$ORIGIN"
go() { git -C "$ORIGIN" -c user.name=smoke -c user.email=smoke@example.test "$@"; }
git init -q -b deploy "$ORIGIN"
go add -A && go commit -qm "deploy 1"
git clone -q --depth 1 --single-branch -b deploy "file://$ORIGIN" "$P"
PUB=http://localhost:${APP##*:} # so erreicht auch der Browser des E2E den Stack (WebAuthn bindet an den Namen localhost)
U=$P/deploy/swarm/update.sh
S=$P/deploy/swarm/settings.sh
# Passwort der Wegwerf-MariaDB aus scripts/swarm-smoke-dienste.yaml.
printf 'nur-smoke-test\n' >"$TMP/db-pw"
# Standardlauf: nur die Pflichtangaben. --tag gehört zum Testaufbau (das Abbild unter Test statt des Builds hinter latest).
SETUP=("$P/deploy/swarm/setup.sh" --yes --tag "$TAG_A"
  --public-url "$PUB" --db-host "$KNOTEN" --db-password-file "$TMP/db-pw")

DB_ID=$(docker ps -q -f label=com.docker.swarm.service.name=newsletter-test_db | head -1)
h() { curl -fsS "$@"; }
sql() { docker exec -i "$DB_ID" mariadb -uroot -pnur-smoke-root -N "$@"; }
stack_weg() { # Stack und seine Secrets weg, für die nächste Erstinstallation
  docker stack rm "$STACK" >/dev/null
  for _ in $(seq 1 60); do [[ -z "$(docker network ls -q -f name="${STACK}_intern")" ]] && break; sleep 2; done
  docker secret ls --format '{{.Name}}' | { grep "^${STACK}_" || true; } | xargs -r docker secret rm >/dev/null # none on a fresh swarm
}

if [[ "$PART" != upgrade ]]; then
log "1. Trockenlauf der Erstinstallation (setup.sh --dry-run)"
"${SETUP[@]}" --dry-run || fehler "Trockenlauf scheitert"
[[ ! -e "$P/.env" ]] || fehler "Trockenlauf hat .env angelegt"
[[ -z "$(docker secret ls -q)" ]] || fehler "Trockenlauf hat Secrets angelegt"
[[ -z "$(docker stack ls --format '{{.Name}}' | grep -x "$STACK" || true)" ]] || fehler "Trockenlauf hat den Stack angelegt"
log "Trockenlauf ändert nichts"

log "1b. Erstinstallation mit falschem DB-Passwort: die Verbindungsprüfung hält vor dem Anlegen an"
printf 'falsches-smoke-passwort\n' >"$TMP/db-pw-falsch"
FALSCH=("${SETUP[@]/%$TMP\/db-pw/$TMP\/db-pw-falsch}")
"${FALSCH[@]}" >"$TMP/setup-falsch.out" 2>&1 && fehler "setup.sh lief mit falschem Passwort durch"
cat "$TMP/setup-falsch.out"
grep -q 'Anmeldung fehlgeschlagen' "$TMP/setup-falsch.out" || fehler "keine Meldung zur Anmeldung"
! grep -q 'falsches-smoke-passwort' "$TMP/setup-falsch.out" || fehler "Passwort sichtbar"
[[ ! -e "$P/.env" && -z "$(docker secret ls -q)" ]] || fehler "trotz falschem Passwort etwas angelegt"
log "falsches Passwort: Abbruch, keine .env, keine Secrets"

log "2. Erstinstallation $TAG_A (setup.sh --yes)"
"${SETUP[@]}" | tee "$TMP/setup.out" || fehler "Erstinstallation scheitert"
# Außer dem eigenen Netz des Stacks (dem des Test-Stacks und docker_gwbridge, das Docker beim ersten Dienst selbst
# anlegt) entsteht keins; ein vorhandenes braucht es nicht.
neu=$(comm -13 <(echo "$NETZE_VORHER") <(docker network ls --format '{{.Name}}' | sort) |
  grep -v -x -e "${STACK}_intern" -e newsletter-test_default -e docker_gwbridge || true)
[[ -z "$neu" ]] || fehler "unerwartete Netze: $neu"
grep -q 'Anmeldung erfolgreich' "$TMP/setup.out" || fehler "setup.sh hat die Datenbank nicht geprüft"
grep -qF "127.0.0.1:38090" "$TMP/setup.out" || fehler "setup.sh nennt das Ziel des TLS-Proxys nicht"
[[ "$(stat -c %a "$P/.env" 2>/dev/null || stat -f %Lp "$P/.env")" == 600 ]] || fehler ".env nicht mit Modus 600 angelegt"
grep -qx "NEWSLETTER_IMAGE_TAG=$TAG_A" "$P/.env" || fehler ".env ohne NEWSLETTER_IMAGE_TAG=$TAG_A"
# Standardweg: außer den Pflichtangaben (und dem Stand) steht in .env, was die Vorlage vorgibt.
abweichend=$(comm -13 <(grep -E '^[A-Z_]+=' "$P/.env.example" | sort) <(grep -E '^[A-Z_]+=' "$P/.env" | sort) | cut -d= -f1 | tr '\n' ' ')
[[ "$abweichend" == "DB_HOST DB_PASSWORD_SECRET NEWSLETTER_IMAGE_TAG NEWSLETTER_IMAGE_TAG_PREVIOUS NEWSLETTER_PUBLIC_URL NEWSLETTER_RELEASE_CHANNEL " ]] ||
  fehler "Standardlauf ändert mehr als die Pflichtangaben: $abweichend"
! grep -q '^NEWSLETTER_ENCRYPTION_KEY=.' "$P/.env" || fehler "Schlüssel für die Geheimnisse in der Datenbank steht in .env"
! grep -q 'nur-smoke-test' "$P/.env" || fehler "DB-Passwort steht in .env"
for s in "${STACK}_db_password" "${STACK}_encryption_key"; do
  docker secret inspect "$s" >/dev/null || fehler "Secret $s fehlt"
done
[[ "$(docker secret ls --format '{{.Name}}' | grep -c "^${STACK}_")" == 2 ]] || fehler "mehr Secrets angelegt als DB-Passwort und Schlüssel"
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "1/1" ]] || fehler "nicht 1/1 Replikas bereit"
# Ohne --admin-email nennt setup.sh admin.sh als nächsten Schritt: genau so entsteht die erste Person.
grep -q 'deploy/swarm/admin.sh anlegen' "$TMP/setup.out" || fehler "setup.sh nennt den nächsten Schritt nicht"
"$P/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef >"$TMP/chef.out" 2>&1 ||
  { cat "$TMP/chef.out"; fehler "admin.sh für die erste Person scheitert"; }
grep -q "$PUB/admin/setup" "$TMP/chef.out" || { cat "$TMP/chef.out"; fehler "kein Einrichtungslink für den ersten Verwalter"; }
"${SETUP[@]}" >/dev/null 2>&1 && fehler "zweiter Lauf von setup.sh hat nicht abgebrochen"
log "Stack läuft: $(docker service ls --filter name=${STACK}_ --format '{{.Name}} {{.Replicas}} {{.Image}}' | tr '\n' ';')"

log "3. Über den veröffentlichten Port $APP: /ready, Anmeldung bis zur Bestätigungs-Mail, Leser-IP"
h "$APP/health" >/dev/null || fehler "/health antwortet nicht"
h "$APP/ready" >/dev/null || fehler "/ready antwortet nicht mit 200"
# Den Mailserver trägt sonst die Verwaltung in der Oberfläche ein (braucht einen Passkey); hier direkt in der
# Datenbank: Mailpit ohne Anmeldung, also ohne Passwort.
docker exec "$DB_ID" mariadb -unewsletter -pnur-smoke-test newsletter -e "INSERT INTO mailserver \
  (bezeichnung, host, port, tls, absender_name, absender_adresse, standard) \
  VALUES ('Mailpit', '$KNOTEN', 1025, 'none', 'Beispielpraxis', 'newsletter@example.test', 1)" 2>/dev/null ||
  fehler "Mailserver nicht eingetragen"
# The sender over that server, as the page „Absender“ stores it.
docker exec "$DB_ID" mariadb -unewsletter -pnur-smoke-test newsletter -e "INSERT INTO senders \
  (name, address, mail_server_id, is_default) SELECT absender_name, absender_adresse, id, 1 FROM mailserver" 2>/dev/null ||
  fehler "Absender nicht eingetragen"
# Mailpit liegt im eigenen Netz: wie im Betrieb gibt der Betreiber den Mailserver im eigenen Netz frei (Seite „Server“;
# hier direkt in der Datenbank; das Programm liest die Einstellung nach höchstens 2 Sekunden). Der Browser-Test
# schaltet den Schalter später selbst um und prüft die Sperre.
docker exec "$DB_ID" mariadb -unewsletter -pnur-smoke-test newsletter -e "INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'" 2>/dev/null ||
  fehler "Freigabe für Mailserver im eigenen Netz nicht eingetragen"
sleep 3
ADRESSE="swarm-smoke-$(date +%s)@example.test"
h -X POST -H 'content-type: application/json' -H "origin: $PUB" -H 'x-forwarded-for: 203.0.113.7' \
  -d "{\"email\":\"$ADRESSE\",\"einwilligung\":true}" "$APP/api/subscribe" >/dev/null ||
  fehler "Anmeldung abgelehnt"
gefunden=0
for _ in $(seq 1 60); do
  n=$(curl -fs "$MAILPIT/api/v1/search?query=to:%22$ADRESSE%22" | python3 -I -c 'import json,sys; print(json.load(sys.stdin)["messages_count"])')
  [[ "$n" -ge 1 ]] && { gefunden=1; break; }
  sleep 1
done
[[ $gefunden == 1 ]] || fehler "keine Bestätigungs-Mail an $ADRESSE in Mailpit"
log "Bestätigungs-Mail an $ADRESSE liegt in Mailpit"
# Der Proxy kommt über das Routing Mesh aus dem Netz ingress: dessen X-Forwarded-For zählt als Leser-IP.
ip=$(docker exec "$DB_ID" mariadb -N -unewsletter -pnur-smoke-test newsletter \
  -e "SELECT signup_ip FROM contacts WHERE email='$ADRESSE'" 2>/dev/null)
[[ "$ip" == 203.0.113.7 ]] || fehler "gespeicherte Anmelde-IP ist '$ip' statt der Leser-IP 203.0.113.7 (Netz ingress: $INGRESS)"
log "Leser-IP 203.0.113.7 gespeichert (Proxy-Netz ingress $INGRESS)"
# Ohne Schlüssel in der Datenbank ist die Website-Anbindung aus (404); an wäre 401 ohne Signatur.
website_code() { curl -s -o /dev/null -w '%{http_code}' -X POST -H 'content-type: application/json' -d '{}' "$1/api/website/subscribe"; }
code=$(website_code "$APP")
[[ "$code" == 404 ]] || fehler "Website-Anmeldung ohne Schlüssel: $code statt 404"
log "Website-Anbindung aus (Standard)"

log "4. Einstellungen ändern (settings.sh --set) und neu ausrollen (update.sh --redeploy)"
"$S" --set NEWSLETTER_MCP_IMPORT_DIR=/tmp ||
  fehler "settings.sh --set scheitert"
grep -qx 'NEWSLETTER_MCP_IMPORT_DIR=/tmp' "$P/.env" || fehler "neuer Wert nicht in .env"
compgen -G "$P/.env.bak.*" >/dev/null || fehler "settings.sh hat keine Sicherung angelegt"
"$S" --check || fehler "settings.sh --check meldet Fehler"
cp "$P/.env" "$TMP/env-vorher"
"$U" --redeploy --dry-run || fehler "Trockenlauf von --redeploy scheitert"
cmp -s "$P/.env" "$TMP/env-vorher" || fehler "Trockenlauf von --redeploy hat .env geändert"
"$U" --redeploy --yes || fehler "--redeploy scheitert"
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "1/1" ]] || fehler "nicht 1/1 Replikas nach --redeploy"
docker service inspect --format '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}' "${STACK}_app" |
  grep -qx 'NEWSLETTER_MCP_IMPORT_DIR=/tmp' || fehler "neuer Wert nicht an die App ausgerollt"
log "Neue Werte laufen (1 Replik, fest)"
# Deploy-Sperre im echten Swarm: fremde Sperre bzw. unerreichbarer Docker, nichts ändert sich
cp "$P/.env" "$TMP/env-vorher"
printf 'deployment in progress\n' | docker config create --label "holder=smoke-fremd" "${STACK}_deployment-lock" - >/dev/null
for lauf in "$S --set NEWSLETTER_REPLICAS=2" "$U --redeploy --yes"; do
  read -ra cmd <<<"$lauf"
  "${cmd[@]}" >"$TMP/sperre.out" 2>&1 && fehler "lief trotz fremder Sperre: $lauf"
  grep -q smoke-fremd "$TMP/sperre.out" || { cat "$TMP/sperre.out"; fehler "Halter nicht genannt: $lauf"; }
  DOCKER_HOST=tcp://127.0.0.1:1 "${cmd[@]}" >"$TMP/sperre.out" 2>&1 && fehler "lief ohne erreichbaren Docker: $lauf"
  grep -q "Docker ist nicht erreichbar" "$TMP/sperre.out" || { cat "$TMP/sperre.out"; fehler "Grund nicht genannt: $lauf"; }
done
cmp -s "$P/.env" "$TMP/env-vorher" || fehler ".env trotz Sperre geändert"
docker config rm "${STACK}_deployment-lock" >/dev/null || fehler "fremde Sperre wurde entfernt"
log "Sperre: zweiter Lauf und unerreichbarer Docker brechen ab, .env unverändert"

log "5. Update auf $TAG_B und Rückweg"
# update.sh fetches the newer operating files itself, restarts with them and keeps the operator's change (C8FE5D64).
"$S" --set NEWSLETTER_RELEASE_CHANNEL=rolling >/dev/null || fehler "Kanal rolling nicht setzbar"
sed 's/^set -euo pipefail$/set -euo pipefail\necho "smoke: new update.sh"/' "$ORIGIN/deploy/swarm/update.sh" >"$TMP/update.new"
cat "$TMP/update.new" >"$ORIGIN/deploy/swarm/update.sh"
go commit -qam "deploy 2"
echo "# smoke: operator" >>"$P/docs/BETRIEB.md"
"$U" --tag "$TAG_B" --yes 2>&1 | tee "$TMP/update.out" || fehler "Update scheitert"
[[ "$(git -C "$P" rev-parse HEAD)" == "$(go rev-parse HEAD)" ]] || fehler "update.sh hat den neuen deploy-Stand nicht geholt"
[[ "$(git -C "$P" rev-list --count HEAD)" == 1 ]] || fehler "update.sh: Geschichte geholt"
[[ "$(grep -c '^smoke: new update.sh' "$TMP/update.out")" == 1 ]] || fehler "kein einmaliger Neustart mit dem neuen update.sh"
grep -qx '# smoke: operator' "$P/docs/BETRIEB.md" || fehler "lokale Änderung verloren"
grep -q 'Lokale Änderungen bleiben: docs/BETRIEB.md' "$TMP/update.out" || fehler "lokale Änderung nicht genannt"
git -C "$P" checkout -q docs/BETRIEB.md
grep -q 'Vorabprüfung bestanden' "$TMP/update.out" || fehler "update.sh ohne Vorabprüfung des neuen Abbilds"
log "update.sh holte selbst: $(du -sh "$P/.git" | cut -f1 | tr -d ' ') in .git, lokale Änderung blieb"
grep -q 'Sicherung vorher: scripts/backup-db.sh' "$TMP/update.out" || fehler "update.sh nennt die eingebaute Sicherung nicht"
VOR_UPDATE=$(compgen -G "$P/backups/newsletter-*" | head -1 || true)
grep -qF "$ADRESSE" "$VOR_UPDATE/database.sql" 2>/dev/null || fehler "Update ohne Sicherung der Datenbank"
grep -qx "NEWSLETTER_IMAGE_TAG_PREVIOUS=$TAG_A" "$P/.env" || fehler "Vorgänger nicht gemerkt"
[[ "$(docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' ${STACK}_app)" == "$REPO:$TAG_B"* ]] ||
  fehler "App läuft nicht auf $TAG_B"
"$U" --rollback --yes || fehler "Rückweg scheitert"
[[ "$(docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' ${STACK}_app)" == "$REPO:$TAG_A"* ]] ||
  fehler "App nach dem Rückweg nicht auf $TAG_A"
grep -qx "NEWSLETTER_IMAGE_TAG=$TAG_A" "$P/.env" || fehler ".env nach dem Rückweg nicht auf $TAG_A"
h "$APP/ready" >/dev/null || fehler "/ready nach dem Rückweg nicht 200"
log "Update und Rückweg grün"

log "5b. Sichern, eine Zeile ändern, zurückspielen"
stand() { sql newsletter -e "SELECT signup_ip FROM contacts WHERE email='$ADRESSE'"; }
"$P/scripts/backup-db.sh" "$TMP/sicherung" || fehler "backup-db.sh scheitert"
(cd "$TMP/sicherung" && shasum -a 256 -c SHA256SUMS >/dev/null) || fehler "Prüfsummen der Sicherung stimmen nicht"
sql newsletter -e "UPDATE contacts SET signup_ip='192.0.2.99' WHERE email='$ADRESSE'" || fehler "Zeile nicht geändert"
[[ "$(stand)" == 192.0.2.99 ]] || fehler "Änderung nicht angekommen"
# Probe in eine neue Datenbank: die App läuft weiter, die laufende bleibt.
sql -e "GRANT ALL ON \`restore\\_%\`.* TO 'newsletter'@'%';" || fehler "Recht für restore_… nicht vergeben"
"$P/scripts/restore-db.sh" "$TMP/sicherung" restore_probe --yes || fehler "restore-db.sh in restore_probe scheitert"
[[ "$(sql restore_probe -e "SELECT signup_ip FROM contacts WHERE email='$ADRESSE'")" == 203.0.113.7 && "$(stand)" == 192.0.2.99 ]] ||
  fehler "restore_probe hat nicht den alten Stand (oder die laufende Datenbank wurde geändert)"
"$P/scripts/restore-db.sh" "$TMP/sicherung" --yes || fehler "restore-db.sh scheitert"
[[ "$(stand)" == 203.0.113.7 ]] || fehler "nach dem Zurückspielen nicht der alte Stand: $(stand)"
h "$APP/ready" >/dev/null || fehler "/ready nach dem Zurückspielen nicht 200"
[[ -z "$(docker service ls -q -f name="${STACK}_sicherung" -f name="${STACK}_zurueckspielen")" ]] || fehler "Einmal-Dienst für Sicherung oder Zurückspielen blieb liegen"
log "Zurückgespielt: alter Stand, /ready 200, Probe in restore_probe"

log "6. healthcheck.sh, Einladung bis zur ersten Anmeldung und Test-Mail (Browser-E2E), admin.sh"
"$P/deploy/swarm/healthcheck.sh" --url "$APP" | tee "$TMP/health.out" || fehler "healthcheck.sh scheitert"
grep -q "$TAG_A" "$TMP/health.out" || fehler "healthcheck.sh nennt den laufenden Stand nicht"
LINK=$(grep -Eo "$PUB/admin/setup[^ ]*token=[A-Za-z0-9_%-]+" "$TMP/chef.out" | head -1)
[[ -n "$LINK" ]] || fehler "kein Einrichtungslink der ersten Person in der Ausgabe von admin.sh"
# shellcheck source=scripts/dienste.sh
ROOT=$PWD
source scripts/dienste.sh
playwright_bereit
DB_ID=$(docker ps -q -f label=com.docker.swarm.service.name=newsletter-test_db | head -1)
E2E_OHNE_MCP=1 E2E_ZIELE_GESPERRT=1 BASE="$PUB" MAILPIT_API="$MAILPIT" VERWALTER_LINK="$LINK" \
  DB_CONTAINER="$DB_ID" DB_NAME=newsletter DB_ROOT_PW=nur-smoke-root node e2e/verwaltung.mjs >"$TMP/e2e.log" 2>&1 ||
  { cat "$TMP/e2e.log"; fehler "Browser-E2E gegen den Swarm scheitert"; }
tail -1 "$TMP/e2e.log"
# Erst nach der Browser-Prüfung: deren Einladungszähler soll die zweite Person nicht sehen.
"$P/deploy/swarm/admin.sh" anlegen --email zweite@example.test --name Zweite >"$TMP/admin.out" 2>&1 ||
  { cat "$TMP/admin.out"; fehler "admin.sh scheitert"; }
grep -q "admin/setup" "$TMP/admin.out" || fehler "admin.sh gibt keinen Einrichtungslink aus"
log "Von null: Einrichtungslink aus admin.sh, Passkey, Einladung per Mail, erste Anmeldung der eingeladenen Person, Test-Mail: grün"

log "6c. Schlüsselwechsel per settings.sh --rotate (die Datenbank hat durch das Browser-E2E verschlüsselte Geheimnisse), danach Update und Rückweg"
"$S" --rotate NEWSLETTER_ENCRYPTION_KEY >"$TMP/rotation.out" 2>&1 || { cat "$TMP/rotation.out"; fehler "--rotate scheitert"; }
grep -qx "ENCRYPTION_KEY_OLD_SECRET=${STACK}_encryption_key" "$P/.env" || fehler "alter Schlüssel nicht eingetragen"
grep -q '^NEWSLETTER_ENCRYPTION_KEY=' "$P/schluessel-sichern.txt" || fehler "neuer Schlüssel nicht zum Wegsichern abgelegt"
"$U" --redeploy --yes >"$TMP/rotation2.out" 2>&1 || { cat "$TMP/rotation2.out"; fehler "Ausrollen nach dem Wechsel scheitert"; }
docker service logs "${STACK}_app" >"$TMP/rotation.log" 2>&1 || true
grep -Eq 'Key rotation: [1-9][0-9]* secrets re-encrypted' "$TMP/rotation.log" ||
  { tail -20 "$TMP/rotation.log"; fehler "App hat nichts neu verschlüsselt"; }
grep -qx 'ENCRYPTION_KEY_OLD_SECRET=' "$P/.env" || fehler "alter Schlüssel nach dem Ausrollen noch eingetragen"
"$U" --redeploy --yes >/dev/null 2>&1 || fehler "Ausrollen ohne alten Schlüssel scheitert"
h "$APP/ready" >/dev/null || fehler "nach dem Schlüsselwechsel nicht bereit"
"$U" --tag "$TAG_B" --yes >/dev/null 2>&1 || fehler "Update nach dem Schlüsselwechsel scheitert"
"$U" --rollback --yes >/dev/null 2>&1 || fehler "Rückweg nach dem Schlüsselwechsel scheitert"
h "$APP/ready" >/dev/null || fehler "nach dem Rückweg nicht bereit"
rm -f "$P/schluessel-sichern.txt" # sonst bliebe die Datei für die folgenden Schritte liegen
log "Schlüsselwechsel: neu verschlüsselt, alter Schlüssel ausgehängt, Update und Rückweg bereit"

log "6a. Daily backup: installed on the manager, run by a real cron daemon"
# The manager is the throwaway container itself: the script and cron run there, not on this host.
auf_manager() { env -u DOCKER_HOST docker exec "$C" "$@"; }
auf_manager apk add -q bash cronie coreutils curl
auf_manager chown root "$P/.env" # cron needs a user name for the owner of .env; this host's uid has none there
auf_manager bash "$P/scripts/daily-backup.sh" || fehler "daily-backup.sh does not install the cron file"
auf_manager bash "$P/deploy/swarm/healthcheck.sh" --setup >"$TMP/daily.out" 2>&1 || { cat "$TMP/daily.out"; fehler "healthcheck.sh --setup fails"; }
grep -q "tägliche Sicherung eingerichtet" "$TMP/daily.out" || { cat "$TMP/daily.out"; fehler "healthcheck.sh does not see the daily backup"; }
auf_manager sh -c "ls -d '$P'/backups/newsletter-* 2>/dev/null || true" >"$TMP/daily.before"
auf_manager sed -i 's/^15 3 \* \* \*/* * * * */' /etc/cron.d/newsletter-daily-backup # every minute instead of 03:15
auf_manager crond
daily_neu() { # a finished backup folder that was not there before
  auf_manager sh -c "ls '$P'/backups/newsletter-*/SHA256SUMS" 2>/dev/null | sed 's,/SHA256SUMS$,,' | grep -vxFf "$TMP/daily.before" | head -1
}
NEU=""
for _ in $(seq 1 90); do NEU=$(daily_neu || true); [[ -z "$NEU" ]] || break; sleep 2; done
# shellcheck disable=SC2016 # expands on the manager
auf_manager sh -c 'kill "$(cat /var/run/crond.pid)"; rm /etc/cron.d/newsletter-daily-backup'
[[ -n "$NEU" ]] || { auf_manager cat "$P/backups/daily-backup.log" || true; fehler "cron did not create a backup"; }
auf_manager sh -c "cd '$NEU' && sha256sum -c SHA256SUMS" >/dev/null || fehler "checksums of the daily backup do not match"
auf_manager rm -rf "$NEU" "$P/backups/daily-backup.log" # written by root
auf_manager chown "$(id -u)" "$P/.env"
log "6b. Zweiter Lauf: Erstinstallation mit Sonderwerten"
stack_weg
sql -e "DROP DATABASE newsletter; CREATE DATABASE newsletter;" || fehler "Test-Datenbank nicht geleert"
P2=$TMP/srv/sonder
deploy/branch/export.sh "$P2"
SONDER=("$P2/deploy/swarm/setup.sh" --yes --tag "$TAG_A"
  --public-url "$PUB" --db-host "$KNOTEN" --db-password-file "$TMP/db-pw"
  --port 38092 --replicas 2
  --backup-command "echo sicherung >> $TMP/sicherungen" --admin-email chef@example.test --admin-name Chef)
sicherungen() { [[ -e "$TMP/sicherungen" ]] && grep -c . "$TMP/sicherungen" || echo 0; }
"${SONDER[@]}" --dry-run >/dev/null || fehler "Trockenlauf mit Sonderwerten scheitert"
[[ ! -e "$P2/.env" && "$(sicherungen)" == 0 ]] || fehler "Trockenlauf mit Sonderwerten hat etwas geändert oder gesichert"
"${SONDER[@]}" | tee "$TMP/sonder.out" || fehler "Erstinstallation mit Sonderwerten scheitert"
grep -q "$PUB/admin/setup" "$TMP/sonder.out" || fehler "kein Einrichtungslink aus --admin-email"
for kv in NEWSLETTER_SWARM_PORT=38092 NEWSLETTER_REPLICAS=2; do
  grep -qx "$kv" "$P2/.env" || fehler ".env ohne $kv"
done
[[ "$(docker service ls --filter name=${STACK}_app --format '{{.Replicas}}')" == "2/2" ]] || fehler "nicht 2/2 Replikas bereit"
h "$APP_SONDER/ready" >/dev/null || fehler "/ready auf dem abweichenden Port antwortet nicht"
[[ "$(sicherungen)" == 1 ]] || fehler "Backup-Befehl lief bei der Installation nicht genau einmal"
"$P2/deploy/swarm/update.sh" --tag "$TAG_B" --yes || fehler "Update mit Sonderwerten scheitert"
[[ "$(sicherungen)" == 2 ]] || fehler "Update ohne Backup"
log "Sonderwerte: Port 38092, 2 Replikas, Sicherung vor Installation und Update, Einrichtungslink"

fi # steps 1–6b

if [[ "$PART" != install ]]; then
log "7. Bestand $ALT_REF: Einrichtung mit den alten Skripten, Update von heute, Rückweg"
stack_weg
# Passwort mit Sonderzeichen: Kodierung und Zerlegen müssen stimmen.
PW_ALT='Zx9 p@ss/w%rt?#:1'
sql -e "DROP DATABASE newsletter; CREATE DATABASE newsletter; ALTER USER 'newsletter'@'%' IDENTIFIED BY '$PW_ALT';" ||
  fehler "Test-Datenbank nicht vorbereitet"
printf '%s\n' "$PW_ALT" >"$TMP/db-pw-alt"
B2=$TMP/srv/bestand
mkdir -p "$B2"
git archive "$ALT_REF" .env.example CHANGELOG.md deploy/swarm scripts/swarm-deploy.sh | tar -x -C "$B2" || fehler "Stand $ALT_REF fehlt (git fetch --tags)"
ALT=("$B2/deploy/swarm/setup.sh" --yes --tag "sha-$ALT_SHA" --public-url "$PUB"
  --db-host "$KNOTEN" --db-password-file "$TMP/db-pw-alt" --backup-command true)
"${ALT[@]}" >"$TMP/alt.out" 2>&1 || { tail -20 "$TMP/alt.out"; fehler "alter Stand $ALT_REF lässt sich nicht einrichten"; }
# Alte Zeilen, die die Installation von früher in der .env hat: der neue Stand liest sie nicht mehr.
printf '%s\n' NEWSLETTER_REPORT_TO=pruefer@example.test NEWSLETTER_MCP_TEST_ADDRESSES=pruefer@example.test \
  "NEWSLETTER_TRUSTED_PROXIES=$INGRESS" SMTP_HOST=mailpit >>"$B2/.env"
# „git pull“ des Branches deploy: neue Skripte und Vorlage, .env bleibt.
deploy/branch/export.sh "$B2"
U2=$B2/deploy/swarm/update.sh S2=$B2/deploy/swarm/settings.sh
app_bild() { docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' "${STACK}_app"; }
bereit() { for _ in $(seq 1 60); do curl -fs "$APP/ready" >/dev/null && return 0; sleep 2; done; return 1; }
ohne_passwort() { ! grep -qF -e 'p@ss' -e 'p%40ss' "$@"; }
bereit || fehler "alter Stand $ALT_REF nicht bereit"
[[ "$(app_bild)" == "$REPO:sha-$ALT_SHA"* ]] || fehler "alter Stand läuft nicht auf sha-$ALT_SHA"
# A stock the new version cannot take over (two inner lists): --dry-run and update stop, the old version keeps running.
sql newsletter -e "INSERT INTO newsletters (mandant_id, kennung, name) SELECT id, 'extra', 'Zweite Liste' FROM mandanten LIMIT 1" ||
  fehler "zweite Liste nicht angelegt"
cp "$B2/.env" "$TMP/env-preflight"
spec_vorher=$(docker service inspect --format '{{.Version.Index}}' "${STACK}_app" "${STACK}_migrate")
for modus in --dry-run --yes; do
  if "$U2" --tag "$TAG_B" "$modus" >"$TMP/preflight.out" 2>&1; then cat "$TMP/preflight.out"; fehler "update.sh $modus übergeht die Vorabprüfung"; fi
  cat "$TMP/preflight.out"
  grep -q 'mehr als eine interne Adressliste' "$TMP/preflight.out" || fehler "Vorabprüfung $modus nennt den Grund nicht"
  grep -q 'läuft unverändert weiter. Nächster Schritt: diese Ausgabe an die Entwicklung' "$TMP/preflight.out" || fehler "Vorabprüfung $modus ohne nächsten Schritt"
  cmp -s "$B2/.env" "$TMP/env-preflight" || fehler "Vorabprüfung $modus hat die .env geändert"
  [[ "$(docker service inspect --format '{{.Version.Index}}' "${STACK}_app" "${STACK}_migrate")" == "$spec_vorher" ]] ||
    fehler "Vorabprüfung $modus hat die Dienste geändert"
  { [[ "$(app_bild)" == "$REPO:sha-$ALT_SHA"* ]] && bereit; } || fehler "alter Stand läuft nach der Vorabprüfung nicht weiter"
done
! docker service inspect "${STACK}_preflight" >/dev/null 2>&1 || fehler "Prüfdienst blieb liegen"
sql newsletter -e "DELETE FROM newsletters WHERE kennung = 'extra'" || fehler "zweite Liste nicht entfernt"
log "Vorabprüfung: --dry-run und Update brechen ab, alter Stand läuft unverändert"
"$U2" --tag "$TAG_B" --yes 2>&1 | tee "$TMP/umstellung.out" || fehler "update.sh aktualisiert den Bestand nicht"
bereit || fehler "nach dem Update nicht bereit"
grep -q 'Vorabprüfung bestanden' "$TMP/umstellung.out" || fehler "Bestand: update.sh ohne Vorabprüfung"
for kv in "DB_HOST=$KNOTEN" DB_PORT=3306 DB_NAME=newsletter DB_USER=newsletter "DB_PASSWORD_SECRET=${STACK}_db_password"; do
  grep -qx "$kv" "$B2/.env" || fehler ".env ohne $kv"
done
docker service logs "${STACK}_app" >"$TMP/app.log" 2>&1 || true
docker service logs "${STACK}_migrate" >"$TMP/migrate.log" 2>&1 || true
ohne_passwort "$TMP/umstellung.out" "$B2/.env" "$TMP/app.log" "$TMP/migrate.log" || fehler "Passwort sichtbar"
log "aktualisiert und bereit auf $(app_bild | sed 's/@.*//'); Passwort nirgends in Ausgabe, .env oder Logs"
for kv in NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES SMTP_HOST; do
  grep -q "^$kv=" "$B2/.env" || fehler "update.sh hat die alte Zeile $kv aus der .env genommen"
  ! docker service inspect --format '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}' "${STACK}_app" |
    grep -q "^$kv=" || fehler "App bekommt $kv nach dem Update noch"
done
"$S2" --check >"$TMP/check.out" 2>&1 || { cat "$TMP/check.out"; fehler "settings.sh --check wertet die alten Zeilen als Fehler"; }
grep -q '^WARNUNG  NEWSLETTER_REPORT_TO: wird nicht mehr gebraucht' "$TMP/check.out" ||
  { cat "$TMP/check.out"; fehler "settings.sh --check nennt die alten Zeilen nicht"; }
"$S2" --cleanup >/dev/null || fehler "settings.sh --cleanup scheitert"
for kv in NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES SMTP_HOST; do
  ! grep -q "^$kv=" "$B2/.env" || fehler "settings.sh --cleanup lässt $kv stehen"
done
"$S2" --check >/dev/null || fehler "settings.sh --check meldet nach dem Aufräumen Fehler"
log "Bestand: alte Zeilen bleiben stehen, kommen nicht in der App an, settings.sh --check nennt sie, --cleanup räumt sie weg"
"$U2" --rollback --yes || fehler "Rückweg scheitert"
[[ "$(app_bild)" == "$REPO:sha-$ALT_SHA"* ]] || fehler "App nach dem Rückweg nicht auf sha-$ALT_SHA"
bereit || fehler "altes Abbild nach dem Rückweg nicht bereit"
log "Rückweg: altes Abbild sha-$ALT_SHA läuft und ist bereit"
"$U2" --tag "$TAG_B" --yes || fehler "erneutes Update scheitert"
bereit || fehler "nach erneutem Update nicht bereit"

# Datenbank ändern: anderer Benutzer samt Passwort; erst mit falschem Passwort, die App bleibt dabei bedienbar.
sql -e "CREATE USER 'nl2'@'%' IDENTIFIED BY 'zweites nur-smoke'; GRANT ALL ON newsletter.* TO 'nl2'@'%';" ||
  fehler "zweiter Benutzer nicht angelegt"
printf 'falsch\n' >"$TMP/pw-falsch"
printf 'zweites nur-smoke\n' >"$TMP/pw-neu"
"$S2" --set DB_USER=nl2 --secret-file "DB_PASSWORD=$TMP/pw-falsch" || fehler "settings.sh speichert nicht"
"$U2" --redeploy --yes >"$TMP/falsch.out" 2>&1 && fehler "--redeploy mit falschem Passwort lief durch"
bereit || fehler "App nach falschem Passwort nicht mehr bereit"
log "falsches Passwort: Datenbankprüfung bricht ab, App läuft weiter"
sleep 1 # eigener Secret-Name je Sekunde
"$S2" --secret-file "DB_PASSWORD=$TMP/pw-neu" || fehler "settings.sh speichert nicht"
"$U2" --redeploy --yes || fehler "--redeploy mit neuem Benutzer scheitert"
bereit || fehler "mit neuem Benutzer nicht bereit"
docker service inspect --format '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}' "${STACK}_app" |
  grep -qx DB_USER=nl2 || fehler "App nutzt nicht den neuen Benutzer"
log "Datenbank per settings.sh geändert, App bereit"
for i in 1 2 3 4 5; do # DB-Änderung und Ausrollen direkt hintereinander (Abnahme: „update out of sequence“)
  sleep 1
  "$S2" --secret-file "DB_PASSWORD=$TMP/pw-neu" >/dev/null || fehler "settings.sh speichert nicht"
  "$U2" --redeploy --yes >"$TMP/mehrfach.out" 2>&1 || { cat "$TMP/mehrfach.out"; fehler "--redeploy Nr. $i scheitert"; }
  grep -h 'neuer Versuch' "$TMP/mehrfach.out" || true
  "$U2" --redeploy --yes >"$TMP/mehrfach.out" 2>&1 || { cat "$TMP/mehrfach.out"; fehler "--redeploy ohne Änderung Nr. $i scheitert"; }
done
bereit || fehler "nach wiederholtem Ausrollen nicht bereit"
log "5x DB-Änderung mit je zwei Ausrollen hintereinander: alle grün, App bereit"

log "8. Zweiter Node: eigener Dienst und eigener Port, Ausfall mit Ersatz, Rückkehr, Replikas, Rückweg"
MANAGER=$DOCKER_HOST
unset DOCKER_HOST
docker run -d --privileged --name "$C-2" --hostname smoke-zwei -e DOCKER_TLS_CERTDIR= -p 127.0.0.1::2375 "$DIND_IMAGE" >/dev/null
ZWEI=tcp://$(docker port "$C-2" 2375/tcp | head -1)
for _ in $(seq 1 120); do DOCKER_HOST=$ZWEI docker info >/dev/null 2>&1 && break; sleep 0.5; done
{ docker save --platform "linux/$ARCH" "$ABBILD" 2>/dev/null || docker save "$ABBILD"; } | DOCKER_HOST=$ZWEI docker load -q >/dev/null ||
  fehler "Abbild nicht auf den zweiten Node geladen"
DOCKER_HOST=$ZWEI docker tag "$ABBILD" "$REPO:$TAG_B"
DOCKER_HOST=$ZWEI docker swarm join --token "$(DOCKER_HOST=$MANAGER docker swarm join-token -q worker)" "$KNOTEN:2377" >/dev/null ||
  fehler "zweiter Node tritt nicht bei"
export DOCKER_HOST=$MANAGER
EINS=$(docker info --format '{{.Name}}')
laeuft_auf() { # DIENST: Namen der Nodes, auf denen eine Replik läuft, je Replik eine Zeile
  docker service ps --filter desired-state=running --format '{{.Node}} {{.CurrentState}}' "${STACK}_$1" |
    awk '$2 == "Running" { print $1 }'
}
warte_auf() { # Beschreibung Bedingung; bis zu 5 Minuten
  local was="$1"; shift
  for _ in $(seq 1 150); do "$@" && { log "$was: app [$(laeuft_auf app | sort | uniq -c | tr '\n' ' ')] app-bevorzugt [$(laeuft_auf app-bevorzugt 2>/dev/null | sort | uniq -c | tr '\n' ' ')]"; return 0; }; sleep 2; done
  docker node ls; docker service ls
  fehler "$was nicht erreicht: app [$(laeuft_auf app | tr '\n' ' ')] app-bevorzugt [$(laeuft_auf app-bevorzugt 2>/dev/null | tr '\n' ' ')]"
}
# nur_auf DIENST NODE ANZAHL: genau ANZAHL Replikas des Dienstes, alle auf NODE
nur_auf() { local l; l=$(laeuft_auf "$1"); [[ "$(grep -c . <<<"$l")" == "$3" && "$(sort -u <<<"$l")" == "$2" ]]; }
keiner() { [[ -z "$(laeuft_auf "$1" 2>/dev/null)" ]]; }
bereit_bevorzugt() { for _ in $(seq 1 60); do curl -fs --max-time 5 "$APP_BEVORZUGT/ready" >/dev/null && return 0; sleep 2; done; return 1; }
antwortet_nicht() { ! curl -fs --max-time 5 "$1/ready" >/dev/null; }

"$S2" --set NEWSLETTER_BEVORZUGTER_NODE=smoke-zwei || fehler "settings.sh speichert den Node nicht"
"$U2" --redeploy --yes || fehler "--redeploy mit bevorzugtem Node scheitert"
warte_auf "bevorzugter Dienst fest auf dem Node" nur_auf app-bevorzugt smoke-zwei 1
warte_auf "allgemeiner Dienst auf dem anderen Node" nur_auf app "$EINS" 1
bereit || fehler "allgemeiner Port nicht bereit"
bereit_bevorzugt || fehler "bevorzugter Port nicht bereit"
log "zwei Dienste: app-bevorzugt (Port 38091) auf smoke-zwei, app (Port 38090) auf $EINS, beide bereit"
"$B2/deploy/swarm/healthcheck.sh" --url "$APP" --preferred-url "$APP_BEVORZUGT" >"$TMP/health2.out" 2>&1 || { cat "$TMP/health2.out"; fehler "healthcheck.sh mit Node scheitert"; }
grep -q "smoke-zwei" "$TMP/health2.out" || { cat "$TMP/health2.out"; fehler "healthcheck.sh nennt den bevorzugten Node nicht"; }
log "healthcheck.sh prüft beide Dienste"

# admin.sh auf einem Manager ohne lokale App: der allgemeine Dienst ist kurz auf 0, die App läuft nur auf dem zweiten Node
# (der Manager darf nicht „drain“ sein: dort liegen die Test-MariaDB und Mailpit)
docker service scale "${STACK}_app=0" >/dev/null
warte_auf "Manager ohne App (nur der bevorzugte Dienst auf dem zweiten Node)" keiner app
"$B2/deploy/swarm/admin.sh" anlegen --email dritte@example.test --name Dritte >"$TMP/admin2.out" 2>&1 ||
  { cat "$TMP/admin2.out"; fehler "admin.sh auf dem Manager ohne lokale App scheitert"; }
grep -q "admin/setup" "$TMP/admin2.out" || { cat "$TMP/admin2.out"; fehler "admin.sh gibt ohne lokale App keinen Einrichtungslink aus"; }
[[ -z "$(docker service ls -q -f name="${STACK}_verwalter")" ]] || fehler "Einmal-Dienst für admin.sh bleibt stehen"
log "admin.sh vom Manager ohne lokale App: Einrichtungslink, Einmal-Dienst wieder entfernt"
docker service scale "${STACK}_app=1" >/dev/null
warte_auf "allgemeiner Dienst wieder auf dem anderen Node" nur_auf app "$EINS" 1
bereit || fehler "allgemeiner Port nach dem Zurückschalten nicht bereit"

# Ausfall des bevorzugten Nodes: der bevorzugte Port antwortet nicht mehr, der allgemeine Dienst ersetzt ihn
unset DOCKER_HOST; docker stop "$C-2" >/dev/null; export DOCKER_HOST=$MANAGER
warte_auf "Node ausgefallen, bevorzugter Dienst ohne Replik" keiner app-bevorzugt
bereit || fehler "allgemeiner Dienst (Ersatz) nach dem Ausfall nicht bereit"
antwortet_nicht "$APP_BEVORZUGT" || fehler "bevorzugter Port antwortet trotz Ausfall"
"$B2/deploy/swarm/healthcheck.sh" --url "$APP" --preferred-url "$APP_BEVORZUGT" >"$TMP/health3.out" 2>&1 && { cat "$TMP/health3.out"; fehler "healthcheck.sh meldet grün trotz Ausfall des bevorzugten Dienstes"; }
grep -qi "ersatz" "$TMP/health3.out" || { cat "$TMP/health3.out"; fehler "healthcheck.sh sagt nicht, dass der Ersatz arbeitet"; }
log "Ausfall: bevorzugter Port tot, allgemeiner Port antwortet (Ersatz), healthcheck.sh meldet es"
unset DOCKER_HOST; docker start "$C-2" >/dev/null; export DOCKER_HOST=$MANAGER
warte_auf "Node zurück, bevorzugter Dienst wieder dort" nur_auf app-bevorzugt smoke-zwei 1
bereit_bevorzugt || fehler "bevorzugter Port nach der Rückkehr nicht bereit"
bereit || fehler "allgemeiner Port nach der Rückkehr nicht bereit"

# Anzahl einstellbar
"$S2" --set NEWSLETTER_BEVORZUGT_REPLICAS=2 --set NEWSLETTER_REPLICAS=2 || fehler "settings.sh speichert die Replikas nicht"
"$U2" --redeploy --yes || fehler "--redeploy mit je zwei Replikas scheitert"
warte_auf "bevorzugter Dienst zweimal auf dem Node" nur_auf app-bevorzugt smoke-zwei 2
warte_auf "allgemeiner Dienst zweimal auf dem anderen Node" nur_auf app "$EINS" 2
bereit || fehler "mit je zwei Replikas nicht bereit"
bereit_bevorzugt || fehler "bevorzugter Port mit zwei Replikas nicht bereit"

# Rückweg: ohne Node verschwindet der bevorzugte Dienst, nichts bleibt zurück (keine Kennzeichen)
"$S2" --unset NEWSLETTER_BEVORZUGTER_NODE --unset NEWSLETTER_BEVORZUGT_REPLICAS --unset NEWSLETTER_REPLICAS ||
  fehler "settings.sh entfernt die Werte nicht"
"$U2" --redeploy --yes >"$TMP/rueck.out" 2>&1 || { cat "$TMP/rueck.out"; fehler "--redeploy ohne Node scheitert"; }
[[ -z "$(docker service ls -q -f name="${STACK}_app-bevorzugt")" ]] || fehler "app-bevorzugt läuft ohne bevorzugten Node weiter"
grep -q "38091" "$TMP/rueck.out" || { cat "$TMP/rueck.out"; fehler "update.sh weist nicht auf den Proxy-Port 38091 hin"; }
eine_replik() { [[ "$(laeuft_auf app | grep -c .)" == 1 ]]; }
warte_auf "wieder nur der allgemeine Dienst mit einer Replik" eine_replik
bereit || fehler "nach dem Rückweg nicht bereit"
warte_auf "Port 38091 antwortet nach dem Rückweg nicht mehr" antwortet_nicht "$APP_BEVORZUGT" # das Routing Mesh räumt kurz nach dem Dienst auf
fi # steps 7–8
log "SMOKE GRÜN ($ARCH${PART:+, $PART})"
