#!/usr/bin/env bash
# Update-Probe: Eine Installation vom ältesten unterstützten Stand (v0.12.0: Betriebsdateien aus ALT_REF, veröffentlichtes
# Abbild ALT_ABBILD) bekommt Altdaten, wird auf das neue Abbild aktualisiert, zurückgesetzt und erneut aktualisiert.
# Mailserver, Einstellungen und Daten müssen dabei erhalten bleiben. Ältere Installationen gehen zuerst auf v0.16.0.
#   scripts/update-probe.sh compose|swarm [NEUES-ABBILD]     (Standard: newsletter-rs-update:neu)
#
# Eigene Container (Compose-Projekt bzw. Wegwerf-Swarm newsletter-rs-update*), nur Mailpit, nur example.test.
set -euo pipefail
cd "$(dirname "$0")/.."
REPO_DIR=$PWD
WEG=${1:?Aufruf: scripts/update-probe.sh compose|swarm [ABBILD]}
NEU_ABBILD=${2:-newsletter-rs-update:neu}
ALT_REF=${ALT_REF:-v0.12.0}
REPO=ghcr.io/magicalwig34653/newsletter-rs
TAG_ALT=sha-$(git rev-parse --short=7 "$ALT_REF^{commit}") # das Abbild eines Release-Tags trägt auch den Tag sha-<kurz>
TAG_NEU=sha-0000neu # nur lokaler Name für das neue Abbild, wird nie gepusht
ALT_ABBILD=${ALT_ABBILD:-$REPO:$TAG_ALT}
ARCH=$(docker version --format '{{.Server.Arch}}')
TMP=$(mktemp -d)
P=$TMP/srv/newsletter # Projektordner wie auf dem Server
CP=newsletter-rs-update
C=newsletter-rs-update-swarm
DBPW=nur-update-probe
APP_C="" DB_C=""

log() { printf '[%s] %s\n' "$(date +%H:%M:%S)" "$*"; }
fehler() {
  log "FEHLER: $*"
  [[ -n "$APP_C" ]] && docker logs --tail 15 "$APP_C" 2>&1 || true
  exit 1
}
aufraeumen() {
  if [[ $WEG == compose ]]; then
    # nur über den Projektnamen: so räumt es auch auf, wenn der Compose-Datei gerade ein Wert fehlt
    docker compose -p "$CP" down -v >/dev/null 2>&1 || true
  else
    unset DOCKER_HOST
    docker rm -fv "$C" >/dev/null 2>&1 || true
  fi
  docker image rm "$REPO:$TAG_NEU" >/dev/null 2>&1 || true
  rm -rf "$TMP"
}
trap aufraeumen EXIT

dc() { (cd "$P" && docker compose -p "$CP" --env-file .env -f deploy/compose/compose.yaml "$@"); }
env_setzen() { # Schlüssel Wert
  grep -v "^$1=" "$P/.env" >"$P/.env.neu" || true
  echo "$1=$2" >>"$P/.env.neu"
  mv "$P/.env.neu" "$P/.env"
  chmod 600 "$P/.env"
}
auschecken() { # REF|arbeit: .env.example und deploy/ wie ein Checkout dieses Stands; .env bleibt
  rm -rf "$P/deploy"
  mkdir -p "$P"
  if [[ $1 == arbeit ]]; then
    cp -R "$REPO_DIR/deploy" "$REPO_DIR/.env.example" "$P/"
    # deploy/swarm/update.sh lädt Hilfen aus scripts/ (wie im Checkout auf dem Server).
    mkdir -p "$P/scripts" && cp "$REPO_DIR/scripts/swarm-deploy.sh" "$P/scripts/"
  else
    # v0.12.0 and newer: deploy/swarm/update.sh loads its helpers from scripts/swarm-deploy.sh.
    git -C "$REPO_DIR" archive "$1" .env.example deploy scripts/swarm-deploy.sh | tar -x -C "$P"
  fi
}
container() { # app|db -> ID des laufenden Containers
  if [[ $WEG == compose ]]; then dc ps -q "$1"
  else
    local d=newsletter_app
    [[ $1 == db ]] && d=newsletter-test_db
    docker ps -q -f "label=com.docker.swarm.service.name=$d" -f status=running | head -1
  fi
}
suchen() {
  APP_C=$(container app)
  DB_C=$(container db)
  [[ -n "$APP_C" && -n "$DB_C" ]] || fehler "App oder Datenbank läuft nicht"
}
sql() { docker exec "$DB_C" mariadb -N -unewsletter -p$DBPW newsletter -e "$1" 2>/dev/null; }
nl() { docker exec "$APP_C" /usr/local/bin/newsletter "$@"; }
bereit() {
  for _ in $(seq 1 90); do
    curl -fs "$APP/ready" >/dev/null 2>&1 && { suchen; return 0; }
    sleep 1
  done
  APP_C=$(container app)
  fehler "/ready antwortet nicht ($1)"
}
mails() { # Adresse [Betreff] -> Anzahl in Mailpit
  curl -fs -G "$MAILPIT/api/v1/search" --data-urlencode "query=to:\"$1\"${2:+ subject:\"$2\"}" |
    python3 -I -c 'import json,sys; print(json.load(sys.stdin)["messages_count"])'
}
warte() { # Beschreibung SQL Sollwert
  for _ in $(seq 1 90); do
    [[ "$(sql "$2")" == "$3" ]] && return 0
    sleep 1
  done
  fehler "$1: '$(sql "$2")' statt '$3'"
}
anmelden() { # Adresse: Anmeldung über die öffentliche Schnittstelle, Bestätigungs-Mail muss ankommen
  curl -fsS -X POST -H 'content-type: application/json' -H "origin: http://newsletter.example.test" \
    -d "{\"email\":\"$1\",\"einwilligung\":true}" "$APP/api/anmelden" >/dev/null || fehler "Anmeldung $1 abgelehnt"
  for _ in $(seq 1 60); do [[ "$(mails "$1")" -ge 1 ]] && return 0; sleep 1; done
  fehler "keine Bestätigungs-Mail an $1"
}
entwurf() { # Betreff -> ID
  printf 'Hallo aus der Update-Probe.\n' >"$TMP/text.txt"
  chmod 644 "$TMP/text.txt"
  docker cp "$TMP/text.txt" "$APP_C:/text.txt" >/dev/null
  nl campaign create --subject "$1" --text /text.txt 2>/dev/null | grep -Eo '[0-9]+' | head -1
}
code_aus_testmail() { # Betreff -> Freigabe-Code
  local mid
  for _ in $(seq 1 60); do [[ "$(mails pruefer@example.test "$1")" -ge 1 ]] && break; sleep 1; done
  mid=$(curl -fs -G "$MAILPIT/api/v1/search" --data-urlencode "query=to:\"pruefer@example.test\" subject:\"$1\"" |
    python3 -I -c 'import json,sys; print(json.load(sys.stdin)["messages"][0]["ID"])')
  curl -fs "$MAILPIT/api/v1/message/$mid" |
    python3 -I -c 'import json,re,sys; print(re.search(r"Freigabe-Code: (\S+)", json.load(sys.stdin)["Text"]).group(1))'
}
freigeben() { # ID Betreff
  nl campaign test "$1" pruefer@example.test >/dev/null 2>&1 || fehler "Test-Mail für $2 scheitert"
  nl campaign approve "$1" "$(code_aus_testmail "$2")" >/dev/null 2>&1 || fehler "Freigabe von $2 scheitert"
}
stand() { sql "SELECT CONCAT((SELECT COUNT(*) FROM contacts),' Kontakte, ',(SELECT COUNT(*) FROM campaigns),' Newsletter, ',
  (SELECT COUNT(*) FROM deliveries WHERE status='sent'),' versendet, ',(SELECT COUNT(*) FROM deliveries WHERE status='pending'),' offen')"; }

altdaten() {
  log "Altdaten: 3 angemeldete Empfänger, 1 abgemeldeter, 1 bereinigter, 1 unbestätigter, 1 fertiger Versand, 1 Versand an der Tagesgrenze, 1 Entwurf"
  { echo 'Email Address,First Name,OPTIN_TIME,CONFIRM_TIME'
    for i in 1 2 3; do echo "alt-$i@example.test,Alt$i,2024-07-01 12:00:00,2024-07-01 12:05:00"; done; } >"$TMP/an.csv"
  { echo 'Email Address,First Name,OPTIN_TIME,CONFIRM_TIME,UNSUB_TIME'
    echo "alt-abgemeldet@example.test,Weg,2024-07-01 12:00:00,2024-07-01 12:05:00,2025-02-01 09:00:00"; } >"$TMP/ab.csv"
  { echo 'Email Address,First Name,OPTIN_TIME,CONFIRM_TIME,CLEAN_TIME'
    echo "alt-bereinigt@example.test,Tot,2024-07-01 12:00:00,2024-07-01 12:05:00,2025-03-01 09:00:00"; } >"$TMP/be.csv"
  chmod 644 "$TMP"/*.csv
  for f in an ab be; do docker cp "$TMP/$f.csv" "$APP_C:/$f.csv" >/dev/null; done
  nl import mailchimp --angemeldet /an.csv --abgemeldet /ab.csv --bereinigt /be.csv --ausfuehren >/dev/null 2>&1 ||
    fehler "Import der Altdaten scheitert"
  anmelden alt-offen@example.test
  A=$(entwurf "Rundbrief Alt eins")
  freigeben "$A" "Rundbrief Alt eins"
  warte "erster Versand fertig" "SELECT status FROM campaigns WHERE id=$A" "done"
  B=$(entwurf "Rundbrief Alt zwei")
  freigeben "$B" "Rundbrief Alt zwei"
  warte "zweiter Versand hängt an der Tagesgrenze" \
    "SELECT COUNT(*) FROM deliveries WHERE campaign_id=$B AND status='sent'" 1
  E=$(entwurf "Entwurf Alt drei")
  # Ein Foto aus dem Chat im alten Stand: sein Link muss über „Medien“, Update und Rückweg weitergelten.
  FOTO=probe-foto-$(date +%s)-aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa
  FOTO=${FOTO:0:43}
  sql "INSERT INTO fotos (token, breite, hoehe, daten, created_at) VALUES ('$FOTO', 1, 1, UNHEX('FFD8FFD9'), UTC_TIMESTAMP(3))"
  VORHER=$(stand)
  KONTAKTE=$(sql "SELECT id,email,status FROM contacts ORDER BY id")
  log "Altstand: $VORHER"
  [[ "$VORHER" == "6 Kontakte, 3 Newsletter, 4 versendet, 2 offen" ]] || fehler "unerwarteter Altstand: $VORHER"
}

# Der alte Stand legt den Mailserver beim ersten Start aus SMTP_* in der Datenbank an, hier mit den Werten wie im
# Betrieb (STARTTLS, Benutzer, Passwort). Mailpit kann beides nicht: Für den Altbestand wird die Zeile auf Mailpit gestellt
# (das verschlüsselte Passwort bleibt gemerkt) und kurz vor dem Update wieder auf den Betriebsstand; ab dann gilt nur noch die
# Datenbank, die Werte in der .env sind belanglos.
postausgang_fuer_altdaten() {
  PW_BETRIEB=$(sql "SELECT passwort FROM mailserver")
  [[ "$PW_BETRIEB" == v1:* ]] || fehler "alter Stand hat das Postausgangs-Passwort nicht verschlüsselt abgelegt"
  sql "UPDATE mailserver SET tls='none', benutzer='', passwort=NULL"
  # Mailpit liegt im eigenen Netz: wie im Betrieb gibt der Betreiber es auf der Seite „Server“ frei (hier direkt in der
  # Datenbank; das Programm liest es nach höchstens 2 Sekunden).
  sql "INSERT INTO einstellungen (name, wert) VALUES ('interne_mailserver', 'an') ON DUPLICATE KEY UPDATE wert = 'an'"
  sleep 3
}
postausgang_wie_im_betrieb() {
  sql "UPDATE mailserver SET tls='required', benutzer='postausgang', passwort='$PW_BETRIEB'"
}

# Mehrfach-Newsletter Stufe B: Bestand verlustfrei als „Newsletter 1“, Prüfzahlen, alte Links gelten weiter.
newsletter_pruefen() {
  log "Newsletter 1: Prüfzahlen $1"
  [[ "$(sql "SELECT CONCAT(COUNT(*),'|',MIN(name),'|',MIN(standard)) FROM newsletters")" == "1|Newsletter 1|1" ]] ||
    fehler "Newsletter 1 fehlt oder ist nicht der einzige"
  [[ "$(sql "SELECT (SELECT COUNT(*) FROM contacts)-(SELECT COUNT(*) FROM abos)")" == 0 ]] || fehler "Abos und Kontakte weichen ab"
  # Status (bereinigt zählt als abgemeldet), Bestätigungs- und Abmelde-Token unverändert: versandte Links gelten weiter.
  [[ "$(sql "SELECT COUNT(*) FROM contacts c JOIN abos a ON a.contact_id=c.id WHERE a.status <> IF(c.status='cleaned','unsubscribed',c.status)
    OR NOT (a.confirm_token <=> c.confirm_token AND a.unsubscribe_token <=> c.unsubscribe_token)")" == 0 ]] ||
    fehler "Status oder Token im Abo weichen von der Person ab"
  [[ "$(sql "SELECT COUNT(*) FROM campaigns WHERE newsletter_id IS NULL")" == 0 ]] || fehler "Versand ohne Newsletter"
  [[ "$(sql "SELECT COUNT(*) FROM abos WHERE unsubscribe_token IS NOT NULL")" == "$(sql "SELECT COUNT(*) FROM contacts WHERE unsubscribe_token IS NOT NULL")" ]] ||
    fehler "Abmelde-Token fehlen im Abo"
  # Ein vor dem Update verschickter Abmeldelink (Token aus der Altdaten-Zeit) gilt auf dem neuen Stand weiter.
  local tok
  tok=$(sql "SELECT c.unsubscribe_token FROM contacts c WHERE c.email='alt-3@example.test'")
  [[ -n "$tok" ]] || fehler "alt-3 hat keinen Abmelde-Token"
  curl -fs "$APP/api/abmelden?token=$tok" >/dev/null || fehler "alter Abmeldelink gilt nicht mehr"
  # Ebenso der Bestätigungslink der noch unbestätigten Anmeldung (Mail vor dem Update verschickt).
  tok=$(sql "SELECT c.confirm_token FROM contacts c WHERE c.email='alt-offen@example.test'")
  [[ -n "$tok" ]] || fehler "alt-offen hat keinen Bestätigungs-Token"
  [[ "$(sql "SELECT a.confirm_token FROM abos a JOIN contacts c ON c.id=a.contact_id WHERE c.email='alt-offen@example.test'")" == "$tok" ]] ||
    fehler "Bestätigungs-Token im Abo weicht ab"
  curl -fs "$APP/api/bestaetigen?token=$tok" >/dev/null || fehler "alter Bestätigungslink gilt nicht mehr"
  # Stufe E: Bestehende Gruppen gelten weiter für alle Newsletter (Vorgabe), keine hat eine eingeschränkte Auswahl.
  [[ "$(sql "SELECT COUNT(*) FROM user_groups WHERE alle_newsletter <> 1")" == 0 ]] || fehler "Gruppe mit eingeschränkten Newsletter"
  [[ "$(sql "SELECT COUNT(*) FROM gruppe_newsletter")" == 0 ]] || fehler "Gruppe mit Newsletter-Auswahl nach dem Update"
  [[ "$(sql "SELECT COUNT(*) FROM user_groups WHERE name IN ('Verwaltung','Adresspflege') AND alle_newsletter = 1")" == 2 ]] ||
    fehler "Verwaltung oder Adresspflege sieht nicht mehr alle Newsletter"
}

# Das alte Foto: Link unverändert erreichbar, im neuen Stand als Medium geführt.
foto_pruefen() { # $1 = mit Medium?
  [[ "$(curl -s -o /dev/null -w '%{http_code}' "$APP/fotos/$FOTO.jpg")" == 200 ]] || fehler "Foto-Link $1 nicht erreichbar"
  if [[ "$1" == "nach dem Update" || "$1" == "nach erneutem Update" ]]; then
    warte "Foto als Medium übernommen" "SELECT COUNT(*) FROM media WHERE token='$FOTO'" 1
    warte "Media size stored (migration 0056)" "SELECT CONCAT(bytes,' ',LENGTH(data)) FROM media WHERE token='$FOTO'" "4 4"
    [[ "$(curl -s -o /dev/null -w '%{http_code}' "$APP/media/$FOTO/foto.jpg")" == 200 ]] || fehler "Medien-Link $1 nicht erreichbar"
  fi
}

pruefe_neu() {
  log "Prüfen: Daten, Mailserver, Anmeldung, Weiterversand"
  foto_pruefen "nach dem Update"
  [[ "$(stand)" == "$VORHER" ]] || fehler "Bestand verändert: $(stand) statt $VORHER"
  [[ "$(sql "SELECT id,email,status FROM contacts ORDER BY id")" == "$KONTAKTE" ]] || fehler "Empfänger verändert"
  # Mandanten Stufe 2: alles Alte gehört dem einen Kunden „Standard“, jede Person ist dort Mitglied.
  [[ "$(sql "SELECT CONCAT(COUNT(*),'|',MIN(name)) FROM mandanten")" == "1|Standard" ]] || fehler "Kunde Standard fehlt"
  [[ "$(sql "SELECT COUNT(*) FROM contacts WHERE mandant_id<>1")" == 0 ]] || fehler "Empfänger nicht beim Standard-Kunden"
  [[ "$(sql "SELECT (SELECT COUNT(*) FROM mandant_mitglieder)-(SELECT COUNT(*) FROM users)")" == 0 ]] || fehler "Mitglieder stimmen nicht"
  newsletter_pruefen "nach dem Update"
  local ms
  ms=$(sql "SELECT CONCAT_WS('|',host,port,tls,absender_name,absender_adresse,pro_minute,pro_stunde,pro_tag,standard,benutzer,
    IF(passwort LIKE 'v1:%','Passwort verschlüsselt','PASSWORT FEHLT')) FROM mailserver")
  log "Mailserver: $ms"
  [[ "$ms" == "$SOLL_MS" ]] || fehler "Mailserver verändert, erwartet $SOLL_MS"
  [[ "$(sql "SELECT passwort FROM mailserver")" == "$PW_BETRIEB" ]] || fehler "verschlüsseltes Passwort des Mailservers verändert"
  [[ "$(sql "SELECT COUNT(*) FROM campaigns WHERE mailserver_id IS NULL")" == 0 ]] || fehler "Newsletter ohne Mailserver"
  # Weiter über Mailpit (ohne Anmeldung), wie man es in der Verwaltung ändern würde; die Freigabe für Mailserver im
  # eigenen Netz blieb beim Update erhalten.
  [[ "$(sql "SELECT wert FROM einstellungen WHERE name='interne_mailserver'")" == an ]] || fehler "Einstellung der Verwaltung verloren"
  sql "UPDATE mailserver SET tls='none', benutzer='', passwort=NULL"
  sleep 3
  anmelden neu-1@example.test
  # Die Verwaltung würde die Grenze ändern; hier direkt: der alte Versand läuft dann ohne weiteres zu Ende.
  sql "UPDATE mailserver SET pro_tag=500"
  warte "alter Versand läuft auf dem neuen Stand zu Ende" "SELECT status FROM campaigns WHERE id=$B" "done"
  for i in 1 2 3; do
    [[ "$(mails "alt-$i@example.test" "Rundbrief Alt zwei")" == 1 ]] || fehler "alt-$i hat Newsletter zwei nicht genau einmal"
  done
  log "Neuer Stand läuft: $(stand)"
}

# Auf dem alten Abbild mit migrierter Datenbank läuft der Server (Verwaltung, Assistent über /mcp, öffentliche
# Seiten), nicht aber die Befehle campaign/benutzer/import: sie migrieren selbst und lehnen die neuere Datenbank ab.
# Der Versand geht darum hier über die Verwaltung. Die Anmeldung per Passkey ersetzt eine Sitzung in der Datenbank.
verwaltung() { # Pfad JSON -> Antwort
  curl -fsS -X POST -H 'content-type: application/json' -H 'origin: http://newsletter.example.test' -H 'x-mail-bestaetigt: ja' \
    -H "cookie: nl_verwaltung=probe-sitzung" -H "x-csrf-token: $CSRF" -d "$2" "$APP/verwaltung/api/$1"
}
sitzung_anlegen() {
  CSRF=0123456789012345678901234567890123456789012
  local hash
  hash=$(printf probe-sitzung | openssl dgst -sha256 | grep -Eo '[0-9a-f]{64}')
  sql "INSERT INTO users (email, name) VALUES ('pruefer@example.test', 'Prüfer');
    INSERT INTO mandant_mitglieder (mandant_id, user_id) SELECT 1, LAST_INSERT_ID();
    INSERT INTO user_group_members (user_id, group_id) SELECT u.id, g.id FROM users u, user_groups g
    WHERE u.email='pruefer@example.test' AND g.name='Verwaltung';
    INSERT INTO sessions (user_id, token_hash, csrf, created_at, last_seen, expires_at, confirmed_at)
    SELECT id, '$hash', '$CSRF', UTC_TIMESTAMP(3), UTC_TIMESTAMP(3), UTC_TIMESTAMP(3) + INTERVAL 1 HOUR, UTC_TIMESTAMP(3)
    FROM users WHERE email='pruefer@example.test'"
}
entwurf_verwaltung() { # Betreff -> ID
  verwaltung versaende "{\"betreff\":\"$1\",\"text\":\"Hallo vom alten Abbild.\"}" |
    python3 -I -c 'import json,sys; print(json.load(sys.stdin)["id"])'
}

pruefe_rueckweg() {
  log "Prüfen auf dem alten Abbild mit migrierter Datenbank: Anmeldung, neuer Versand über die Verwaltung"
  foto_pruefen "nach dem Rückweg"
  local letzte
  letzte=$(ls "migrations" | grep -Eo '^[0-9]+' | sort -n | tail -1 | sed 's/^0*//')
  [[ "$(sql "SELECT MAX(version) FROM _sqlx_migrations")" == "$letzte" ]] || fehler "Datenbank nicht auf Migration $letzte"
  anmelden rueck-1@example.test
  if nl campaign report "$A" >"$TMP/cli.out" 2>&1; then fehler "CLI läuft unerwartet: Anleitung anpassen"; fi
  log "Erwartet: Befehle im alten Abbild lehnen ab: $(tail -1 "$TMP/cli.out")"
  sitzung_anlegen
  D=$(entwurf_verwaltung "Rundbrief nach Rueckweg")
  verwaltung "versaende/$D/test" '{}' >/dev/null || fehler "Test-Mail über die Verwaltung"
  verwaltung "versaende/$D/freigeben" "{\"code\":\"$(code_aus_testmail "Rundbrief nach Rueckweg")\"}" >/dev/null ||
    fehler "Freigabe über die Verwaltung"
  warte "Versand mit dem alten Abbild" "SELECT status FROM campaigns WHERE id=$D" "done"
  [[ "$(mails alt-1@example.test "Rundbrief nach Rueckweg")" == 1 ]] || fehler "Mail vom alten Abbild fehlt"
  F=$(entwurf_verwaltung "Entwurf aus dem Rueckweg")
  # Eine Person, die das alte Abbild anlegt: sie muss nach dem erneuten Update vollständig dastehen.
  verwaltung benutzer '{"email":"rueck-person@example.test","name":"Neu im Rückweg","gruppen":["Adresspflege"]}' >/dev/null ||
    fehler "Einladen mit dem alten Abbild"
  [[ "$(sql "SELECT COUNT(*) FROM users u JOIN mandant_mitglieder k ON k.user_id=u.id WHERE u.email='rueck-person@example.test'")" == 1 ]] ||
    fehler "altes Abbild legt keine Kunden-Mitgliedschaft an"
  log "Rückweg läuft: $(stand)"
}

pruefe_erneut() {
  log "Prüfen nach erneutem Update: Mailserver unverändert, Entwurf aus dem Rückweg geht raus"
  foto_pruefen "nach erneutem Update"
  # Das vorige Abbild kennt abos nicht: Person und Versand aus dem Rückweg müssen nachgezogen sein.
  newsletter_pruefen "nach Rückweg und erneutem Update"
  [[ "$(sql "SELECT COUNT(*) FROM abos a JOIN contacts c ON c.id=a.contact_id WHERE c.email='rueck-1@example.test'")" == 1 ]] ||
    fehler "Person aus dem Rückweg fehlt in abos"
  [[ "$(sql "SELECT COUNT(*) FROM mailserver")" == 1 ]] || fehler "Mailserver doppelt"
  [[ "$(sql "SELECT GROUP_CONCAT(k.mandant_id) FROM users u JOIN mandant_mitglieder k ON k.user_id=u.id WHERE u.email='rueck-person@example.test'")" == 1 ]] ||
    fehler "Person aus dem Rückweg hat keine Kunden-Mitgliedschaft"
  [[ "$(sql "SELECT COUNT(*) FROM users u WHERE NOT EXISTS (SELECT 1 FROM mandant_mitglieder k WHERE k.user_id=u.id)")" == 0 ]] ||
    fehler "Benutzer ohne Kunden-Mitgliedschaft"
  freigeben "$F" "Entwurf aus dem Rueckweg"
  warte "Versand nach erneutem Update" "SELECT status FROM campaigns WHERE id=$F" "done"
  [[ "$(mails alt-1@example.test "Entwurf aus dem Rueckweg")" == 1 ]] || fehler "Mail nach erneutem Update fehlt"
  log "Erneut aktualisiert: $(stand)"
}

compose_probe() {
  APP=http://127.0.0.1:38871
  MAILPIT=http://127.0.0.1:38872
  SOLL_MS="mailpit|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt"
  log "Compose: Installation Stand $ALT_REF ($ALT_ABBILD), Mailserver beim ersten Start aus SMTP_* angelegt"
  auschecken "$ALT_REF"
  cp "$P/.env.example" "$P/.env"
  for kv in COMPOSE_PROJECT_NAME=$CP NEWSLETTER_IMAGE_TAG=$TAG_ALT \
    NEWSLETTER_PLATFORM=linux/$ARCH NEWSLETTER_PORT=38871 MAILPIT_UI_PORT=38872 MARIADB_PASSWORD=$DBPW \
    MARIADB_ROOT_PASSWORD=$DBPW NEWSLETTER_PUBLIC_URL=http://newsletter.example.test SMTP_HOST=mailpit SMTP_PORT=1025 \
    SMTP_TLS=required SMTP_USER=postausgang SMTP_PASS=altes-postausgang-passwort SMTP_FROM=newsletter@example.test \
    NEWSLETTER_SEND_PER_MINUTE=100 NEWSLETTER_SEND_PER_HOUR=1000 NEWSLETTER_SEND_PER_DAY=4 NEWSLETTER_SEND_POLL_MS=300; do
    env_setzen "${kv%%=*}" "${kv#*=}"
  done
  env_setzen NEWSLETTER_ENCRYPTION_KEY "$(openssl rand -base64 32)"
  env_setzen NEWSLETTER_SENDER_NAME "'Praxis am Beispielweg'"
  docker compose -p "$CP" down -v >/dev/null 2>&1 || true
  dc up -d >"$TMP/alt.out" 2>&1 || { tail -15 "$TMP/alt.out"; fehler "alter Stand startet nicht"; }
  bereit "alter Stand"
  postausgang_fuer_altdaten
  altdaten

  log "Update: neuer Checkout und neues Abbild; die SMTP_*-Zeilen bleiben in der .env stehen und werden nicht mehr gelesen"
  auschecken arbeit
  env_setzen NEWSLETTER_IMAGE_TAG $TAG_NEU
  postausgang_wie_im_betrieb
  dc up -d >/dev/null 2>&1 || fehler "Update scheitert"
  bereit "neuer Stand"
  pruefe_neu

  log "Rückweg mit einem Kunden: update.sh --rollback --tag $TAG_ALT"
  "$P/deploy/compose/update.sh" --rollback --tag "$TAG_ALT" --yes || fehler "Rückweg scheitert"
  bereit "Rückweg"
  [[ "$(docker inspect -f '{{.Config.Image}}' "$APP_C")" == "$REPO:$TAG_ALT" ]] || fehler "App nicht auf $TAG_ALT"
  pruefe_rueckweg

  log "Erneutes Update"
  env_setzen NEWSLETTER_IMAGE_TAG $TAG_NEU
  env_setzen NEWSLETTER_MIGRATE_ON_START an
  dc up -d >/dev/null 2>&1 || fehler "erneutes Update scheitert"
  bereit "erneutes Update"
  pruefe_erneut
}

swarm_probe() {
  log "Swarm: Wegwerf-Swarm $C"
  docker rm -fv "$C" >/dev/null 2>&1 || true
  docker run -d --privileged --name "$C" -e DOCKER_TLS_CERTDIR= \
    -p 127.0.0.1::2375 -p 127.0.0.1::8025 -p 127.0.0.1::38090 "${DIND_IMAGE:-docker:29-dind}" >/dev/null
  local dp
  dp=$(docker port "$C" 2375/tcp | head -1)
  MAILPIT=http://$(docker port "$C" 8025/tcp | head -1)
  APP=http://$(docker port "$C" 38090/tcp | head -1)
  for _ in $(seq 1 120); do DOCKER_HOST=tcp://$dp docker info >/dev/null 2>&1 && break; sleep 0.5; done
  local bild
  for bild in "$ALT_ABBILD" "$REPO:$TAG_NEU" mariadb:11 axllent/mailpit:latest; do
    docker image inspect "$bild" >/dev/null 2>&1 || docker pull -q --platform "linux/$ARCH" "$bild" >/dev/null
    { docker save --platform "linux/$ARCH" "$bild" 2>/dev/null || docker save "$bild"; } |
      DOCKER_HOST=tcp://$dp docker load -q >/dev/null || fehler "$bild nicht geladen"
  done
  export DOCKER_HOST=tcp://$dp
  docker swarm init >/dev/null 2>&1 || docker swarm init --advertise-addr eth0 >/dev/null
  local knoten
  knoten=$(docker info --format '{{.Swarm.NodeAddr}}')
  sed "s/nur-smoke-test/$DBPW/" "$REPO_DIR/scripts/swarm-smoke-dienste.yaml" >"$TMP/dienste.yaml"
  docker stack deploy -c "$TMP/dienste.yaml" newsletter-test >/dev/null 2>&1
  for _ in $(seq 1 120); do
    [[ "$(docker service ls --filter name=newsletter-test_db --format '{{.Replicas}}')" == "1/1" ]] && break
    sleep 2
  done
  for _ in $(seq 1 60); do curl -fs "$MAILPIT/api/v1/info" >/dev/null && break; sleep 1; done
  SOLL_MS="$knoten|1025|required|Praxis am Beispielweg|newsletter@example.test|100|1000|4|1|postausgang|Passwort verschlüsselt"

  log "Installation Stand $ALT_REF mit dem alten setup.sh, Mailserver beim ersten Start aus SMTP_* angelegt"
  auschecken "$ALT_REF"
  printf '%s\n' "$DBPW" >"$TMP/db-pw"
  "$P/deploy/swarm/setup.sh" --yes --tag "$TAG_ALT" \
    --public-url http://newsletter.example.test \
    --db-host "$knoten" --db-password-file "$TMP/db-pw" \
    --backup-command "echo sicherung >> $TMP/sicherungen" >"$TMP/setup.out" 2>&1 ||
    { tail -20 "$TMP/setup.out"; fehler "altes setup.sh scheitert"; }
  # Der alte Stand liest Postausgang, Absender und Versandgrenzen beim ersten Start aus der Umgebung (Passwort als Secret).
  printf 'altes-postausgang-passwort\n' | docker secret create "newsletter_smtp_pass" - >/dev/null
  for kv in NEWSLETTER_SENDER_NAME="'Praxis am Beispielweg'" SMTP_HOST="$knoten" SMTP_PORT=1025 SMTP_TLS=required \
    SMTP_USER=postausgang SMTP_FROM=newsletter@example.test NEWSLETTER_SEND_PER_MINUTE=100 \
    NEWSLETTER_SEND_PER_HOUR=1000 NEWSLETTER_SEND_PER_DAY=4 NEWSLETTER_SEND_POLL_MS=300; do
    env_setzen "${kv%%=*}" "${kv#*=}"
  done
  # setup.sh already started the old image once (without SMTP_*), which counted as the one-time takeover: allow it again.
  suchen
  sql "UPDATE mandanten SET env_uebernommen = NULL"
  "$P/deploy/swarm/update.sh" --redeploy --yes >/dev/null 2>&1 || fehler "redeploy des alten Stands"
  bereit "alter Stand"
  postausgang_fuer_altdaten
  altdaten

  log "Update mit dem neuen Checkout: update.sh --dry-run, dann update.sh --tag $TAG_NEU --yes (keine Handarbeit)"
  auschecken arbeit
  postausgang_wie_im_betrieb
  cp "$P/.env" "$TMP/env-vorher"
  "$P/deploy/swarm/update.sh" --tag "$TAG_NEU" --dry-run >/dev/null || fehler "Trockenlauf scheitert"
  cmp -s "$P/.env" "$TMP/env-vorher" || fehler "Trockenlauf hat .env geändert"
  "$P/deploy/swarm/update.sh" --tag "$TAG_NEU" --yes || fehler "Update scheitert"
  ! docker service inspect --format '{{json .Spec.TaskTemplate.ContainerSpec}}' newsletter_app | grep -q smtp_pass ||
    fehler "App bindet das Secret smtp_pass noch ein"
  ! docker service inspect --format '{{json .Spec.TaskTemplate.ContainerSpec}}' newsletter_app | grep -Eq 'SMTP_|SENDER_NAME|SEND_PER_' ||
    fehler "App bekommt noch Werte, die nur die Datenbank kennt"
  bereit "neuer Stand"
  pruefe_neu

  log "Rückweg: update.sh --rollback"
  "$P/deploy/swarm/update.sh" --rollback --yes || fehler "Rückweg scheitert"
  bereit "Rückweg"
  [[ "$(docker inspect -f '{{.Config.Image}}' "$APP_C")" == "$REPO:$TAG_ALT"* ]] || fehler "App nicht auf $TAG_ALT"
  pruefe_rueckweg

  log "Erneutes Update"
  "$P/deploy/swarm/update.sh" --tag "$TAG_NEU" --yes >/dev/null 2>&1 || fehler "erneutes Update scheitert"
  bereit "erneutes Update"
  pruefe_erneut

  log "Aufräumen wie in der Anleitung: das nicht mehr eingebundene Secret smtp_pass entfernen, alte Zeilen aus der .env nehmen"
  docker secret rm newsletter_smtp_pass >/dev/null || fehler "altes Secret smtp_pass lässt sich nicht entfernen"
  for k in SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USER SMTP_FROM NEWSLETTER_SENDER_NAME NEWSLETTER_SEND_PER_MINUTE \
    NEWSLETTER_SEND_PER_HOUR NEWSLETTER_SEND_PER_DAY; do
    "$P/deploy/swarm/settings.sh" --unset "$k" >/dev/null || fehler "settings.sh --unset $k scheitert"
  done
  "$P/deploy/swarm/settings.sh" --check >/dev/null || fehler "settings.sh --check meldet nach dem Aufräumen Fehler"
  "$P/deploy/swarm/update.sh" --redeploy --yes >/dev/null 2>&1 || fehler "redeploy nach dem Aufräumen scheitert"
  bereit "nach dem Aufräumen"
  log "Nach dem Aufräumen läuft der Stack weiter: $(stand)"
}

log "Update-Probe $WEG: $ALT_ABBILD -> $NEU_ABBILD ($ARCH)"
docker image inspect "$NEU_ABBILD" >/dev/null 2>&1 || fehler "Abbild $NEU_ABBILD fehlt (docker build -t $NEU_ABBILD .)"
docker image inspect "$ALT_ABBILD" >/dev/null 2>&1 || docker pull -q "$ALT_ABBILD" >/dev/null
docker tag "$NEU_ABBILD" "$REPO:$TAG_NEU"
case "$WEG" in
  compose) compose_probe ;;
  swarm) swarm_probe ;;
  *) fehler "compose oder swarm" ;;
esac
log "UPDATE-PROBE GRÜN ($WEG)"
