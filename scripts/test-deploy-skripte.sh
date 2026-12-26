#!/usr/bin/env bash
# Test der Betriebsskripte deploy/swarm/setup.sh, settings.sh und update.sh --redeploy, ohne Docker und ohne Server:
# docker und whiptail sind Stubs auf PATH, der Projektordner ist ein Wegwerf-Ordner wie der Checkout von deploy.
#   scripts/test-deploy-skripte.sh        (braucht Bash 4.4+, auf macOS /opt/homebrew/bin/bash; make test wählt sie)
# Geprüft: --set gültig/ungültig, Grenzen, unbekannte Variablen, Quotierung (die .env wird wie in update.sh per Bash
# gelesen), --check, Sicherung, Modus 0600, Geheimnisse nie in Datei oder Ausgabe, Menü; setup.sh --dry-run ändert
# nichts, nicht-interaktiver Lauf legt .env und die Secrets an (Schlüssel für die Geheimnisse in der Datenbank erzeugt), fragt
# keinen Mailserver ab, nie still überschreiben; update.sh legt einen fehlenden Schlüssel einmal an.
# shellcheck disable=SC2016,SC2012,SC1111  # $ und Backticks in Testdaten sind Absicht; Sicherungen per ls gezählt
set -uo pipefail
QUELLE="$(cd "$(dirname "$0")/.." && pwd)"
B="${BASH:-bash}"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/bin"
unset NO_COLOR NEWSLETTER_FARBE NEWSLETTER_UI NO_TUI # die Prüfungen setzen sie selbst
export NEWSLETTER_CRON_DIR="$WORK/no-cron" # never depend on the cron of the host (Linux CI has /etc/cron.d)
export STUB_LOG="$WORK/stub.log" STUB_DIR="$WORK/stub"
mkdir -p "$STUB_DIR"

cat > "$WORK/bin/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "info --format") echo "${STUB_MANAGER:-true}" ;;
  "secret inspect") for s in ${STUB_SECRETS:-}; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") [ -z "${STUB_SECRET_FEHLER:-}" ] || exit 1; cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "ps -q") echo "${STUB_PS:-}" ;;
  "node ls") for n in ${STUB_NODES:-}; do case " ${STUB_NODES_DOWN:-} " in *" $n "*) echo "$n|Down|" ;; *) echo "$n|Ready|" ;; esac; done ;;
  "node inspect") for n in ${STUB_NODES:-}; do [ "$n" = "${@: -1}" ] && { echo "$n"; exit 0; }; done; exit 1 ;;
  "service inspect")
    case "$*" in
      *Image*) echo "ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa@sha256:abc" ;;
      *'.Env'*) printf 'DB_HOST=db.example.test\nDB_PASSWORD_FILE=/run/secrets/db_password\n' ;;
      *SecretName*) printf 'newsletter_db_password db_password\nnewsletter_encryption_key encryption_key\n' ;;
    esac ;;
  "service ps") echo "${STUB_JOB:-Complete 1 second ago}" ;;
  "service logs") printf '%s\n' "${STUB_JOB_LOG:-Einrichtungslink: https://newsletter.example.test/admin/setup?t=abc}" ;;
  *) exit 0 ;;
esac
EOF
cat > "$WORK/bin/whiptail" <<'EOF'
#!/usr/bin/env bash
n=$(cat "$STUB_DIR/wt.n" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$STUB_DIR/wt.n"
{ printf '#%s:' "$n"; printf ' [%s]' "$@"; echo; } >> "$STUB_LOG.wt"
prev=""; for a in "$@"; do [ "$prev" != --textbox ] || cp "$a" "$STUB_DIR/textbox.$n"; prev="$a"; done
zeile="$(sed -n "${n}p" "$STUB_DIR/wt.skript")"
[ -n "$zeile" ] || { echo "stub: Skript zu Ende bei Aufruf $n" >> "$STUB_LOG.wt"; exit 255; }
printf '%s' "${zeile#*|}" >&2
exit "${zeile%%|*}"
EOF
# GitHub stand-in: no test talks to the real API.
REAL_CURL="$(command -v curl)"; export REAL_CURL
cat > "$WORK/bin/curl" <<'EOF'
#!/usr/bin/env bash
case "${*: -1}" in
  https://api.github.com/*/releases/latest) [ -z "${STUB_CURL_FEHLER:-}" ] || exit 22
    printf '"tag_name": "v%s"\n' "${STUB_RELEASE:-1.2.0}" ;;
  https://api.github.com/*) [ -z "${STUB_CURL_FEHLER:-}" ] || exit 22; echo '"status": "ahead"' ;;
  *) exec "$REAL_CURL" "$@" ;;
esac
EOF
chmod +x "$WORK/bin/docker" "$WORK/bin/whiptail" "$WORK/bin/curl"
export PATH="$WORK/bin:$PATH"

fehler=0; anzahl=0
pruefe() { # Name Befehl...
  local name="$1"; shift
  anzahl=$((anzahl + 1))
  if "$@" >/dev/null 2>&1; then echo "ok    $name"; else echo "FEHLT $name"; fehler=$((fehler + 1)); fi
}
nicht() { ! "$@"; }
modus() { stat -c '%a' "$1" 2>/dev/null || stat -f '%Lp' "$1"; }
enthaelt() { grep -qF -- "$2" "$1"; }
gleich() { [ "$1" = "$2" ]; }
lies_wie_update() { # Datei Variable -> Wert, wie update.sh die .env liest; Fehler bei jeder Meldung auf stderr
  local err out
  out="$(env -i PATH="$PATH" "$B" -c 'set -eu; set -a; . "$1"; set +a; printf %s "${!2}"' _ "$1" "$2" 2>"$WORK/lies.err")" || return 1
  err="$(cat "$WORK/lies.err")"; [ -z "$err" ] || return 1
  printf '%s' "$out"
}
wert_ist() { [ "$(lies_wie_update "$1" "$2")" = "$3" ]; }
env_von() { sed -n "s/^$1=//p" "$2" | tail -n 1 | tr -d "'\""; } # KEY DATEI

# genau der Dateisatz des Branches deploy (deploy/branch/export.sh): fehlt dort eine Datei, fehlt sie auch hier
projekt() { "$B" "$QUELLE/deploy/branch/export.sh" "$1"; }

# ---------------------------------------------------------------- Takeover paths removed (card 6126F783)
# The program no longer takes over old .env values on first start; supported update source is v0.12.0 or newer.
echo "== Übernahmepfade entfernt"
TAKEOVER='NEWSLETTER_(SIGNUP_|TOPIC|ACCENT_COLOR|CONSENT_VERSION|TRUSTED_PROXIES|REPORT_TO|MCP_TEST_ADDRESSES|MCP_HTTP|FOTO_QUELLEN|SENDER_NAME|SEND_PER_|WEBSITE_KEY|TURNSTILE_SECRET)|SMTP_(HOST|PORT|TLS|USER|FROM|PASS)|WEBSITE_KEY_SECRET|TURNSTILE_SECRET_SECRET|DATABASE_URL_SECRET'
ohne_uebernahme() { # FILE...: no non-comment line mentions a takeover variable
  # no `grep -q` in a pipe: pipefail would count the early exit as failure
  # shellcheck disable=SC2143
  # the fixed list of retired names (lib.sh) only recognises old lines, it neither reads nor sets them
  [ -z "$(sed '/^RETIRED_[A-Z_]*=(/,/)$/d' "$@" | grep -vE '^[[:space:]]*#' | grep -E "$TAKEOVER")" ]
}
for f in stack.smtp-pass.yaml stack.database-url.yaml; do
  pruefe "deploy/swarm/$f ist weg" nicht test -e "$QUELLE/deploy/swarm/$f"
done
pruefe "config-registry.tsv: kein Wert apply=start" \
  awk -F'\t' '!/^#/ && NF && $9 == "start" { bad = 1 } END { exit bad }' "$QUELLE/deploy/swarm/config-registry.tsv" "$QUELLE/deploy/swarm/config-extra.tsv"
pruefe "config-registry.tsv und config-extra.tsv führen keine Übernahmevariable" \
  bash -c '[ -z "$(awk -F"\t" "!/^#/ && NF { print \$1 }" "$2"/deploy/swarm/config-{registry,extra}.tsv | grep -E "^($1)\$")" ]' _ "$TAKEOVER" "$QUELLE"
pruefe "stack.yaml, stack.node.yaml, compose.yaml und .env.example reichen keine Übernahmevariable durch" \
  ohne_uebernahme "$QUELLE/deploy/swarm/stack.yaml" "$QUELLE/deploy/swarm/stack.node.yaml" "$QUELLE/deploy/compose/compose.yaml" "$QUELLE/.env.example"
pruefe "Stacks binden keine Website-Secrets ein" \
  nicht grep -qE 'website_key|turnstile_secret' "$QUELLE/deploy/swarm/stack.yaml" "$QUELLE/deploy/swarm/stack.node.yaml"
pruefe "Deploy-Skripte kennen weder Wächter-Abbau noch Datenbank-Umstellung noch smtp_pass" \
  nicht grep -qE 'waechter_aufraeumen|db_umstellen|UMSTELLEN_SKRIPT|smtp_pass|stack\.database-url|stack\.smtp-pass' \
    "$QUELLE"/deploy/swarm/*.sh "$QUELLE"/deploy/compose/*.sh "$QUELLE/deploy/branch/export.sh" "$QUELLE/scripts/swarm-deploy.sh" "$QUELLE/scripts/bilder-swarm.sh"
pruefe "Deploy-Skripte setzen keine Übernahmevariable" \
  ohne_uebernahme "$QUELLE"/deploy/swarm/*.sh "$QUELLE"/deploy/compose/*.sh "$QUELLE/scripts/swarm-deploy.sh"
# test helpers name their own mail variables (APP_SMTP_FROM, SMTP_PORT of a fake server), so only app variables count
pruefe "Test-Dienste starten das Programm ohne Übernahmevariablen" \
  bash -c '[ -z "$(grep -vE "^[[:space:]]*#" "${@:2}" | grep -E "(^|[^A-Z_])(NEWSLETTER_(SIGNUP_|TOPIC|ACCENT_COLOR|CONSENT_VERSION|TRUSTED_PROXIES|REPORT_TO|MCP_TEST_ADDRESSES|MCP_HTTP|FOTO_QUELLEN|SENDER_NAME|SEND_PER_|WEBSITE_KEY|TURNSTILE_SECRET)|SMTP_(HOST|TLS|USER|PASS))")" ]' _ \
    "$QUELLE/scripts/dienste.sh" "$QUELLE/scripts/e2e.sh" "$QUELLE/scripts/smoke.sh"
pruefe "settings.sh kennt keinen Wert nur-beim-ersten-Start" \
  nicht grep -qE 'nur_start|start_hint|apply.*start' "$QUELLE/deploy/swarm/settings.sh" "$QUELLE/deploy/swarm/secrets.sh"

# ---------------------------------------------------------------- Branch deploy
echo "== Branch deploy: jedes Skript startet aus dem ausgelieferten Dateisatz"
D="$WORK/deploy-branch"; projekt "$D"
for s in "$QUELLE"/deploy/swarm/*.sh "$QUELLE"/deploy/compose/*.sh "$QUELLE"/scripts/{backup,restore}-db.sh; do
  s="${s#"$QUELLE"/}"
  case "${s##*/}" in lib.sh|lock.sh|changes.sh|placement.sh|secrets.sh) continue ;; esac # nur eingebunden
  pruefe "$s --help" bash -c 'out="$(timeout 60 "$1" "$2" --help 2>&1)" || { echo "$out"; exit 1; }' _ "$B" "$D/$s"
done

# ---------------------------------------------------------------- settings.sh
P="$WORK/einstellungen"; projekt "$P"
S="$P/deploy/swarm/settings.sh"; E="$P/.env"
neu() { rm -f "$E" "$E".bak.*; cp "$P/.env.example" "$E"; chmod 600 "$E"; : > "$STUB_LOG"; }
st() { timeout 60 "$B" "$S" "$@"; }

echo "== Tabellen"
pruefe "jede Variable der Vorlage steht in config-registry.tsv oder config-extra.tsv" \
  bash -c 'for k in $(grep -oE "^[A-Z][A-Z0-9_]*=" "$1/.env.example" | tr -d =); do
             awk -F"\t" -v k="$k" "\$1 == k { f = 1 } END { exit !f }" "$1"/deploy/swarm/config-{registry,extra}.tsv || { echo "$k"; exit 1; }
           done' _ "$P"
pruefe "jede Zeile der Tabellen hat 11 Spalten" \
  awk -F'\t' '!/^#/ && NF && NF != 11 { bad = 1 } END { exit bad }' "$P"/deploy/swarm/config-{registry,extra}.tsv
pruefe "keine Variable steht in beiden Tabellen oder doppelt" \
  awk -F'\t' '!/^#/ && NF && n[$1]++ { print $1; bad = 1 } END { exit bad }' "$P"/deploy/swarm/config-{registry,extra}.tsv
pruefe "Tabelle kennt nur Variablen der Vorlage und der Stacks (außer Geheimnisse und Zustand von update.sh)" \
  bash -c 'for k in $(awk -F"\t" "!/^#/ && NF { print \$1 }" "$1"/deploy/swarm/config-{registry,extra}.tsv); do
             [ "$k" = DATABASE_URL ] || [ "$k" = DB_PASSWORD ] || [ "$k" = NEWSLETTER_IMAGE_TAG_PREVIOUS ] || [ "$k" = ENCRYPTION_KEY_OLD_SECRET ] || [ "$k" = NEWSLETTER_RELEASE_CHANNEL ] || [ "$k" = NEWSLETTER_BACKUP_KEEP ] || grep -q "^$k=" "$1/.env.example" || grep -qw "$k" "$1/deploy/swarm/stack.yaml" "$1/deploy/swarm/stack.node.yaml" "$1/deploy/compose/compose.yaml" || { echo "$k"; exit 1; }
           done' _ "$P"

echo "== settings.sh --set"
neu
pruefe "--check: frische Kopie der Vorlage ist in Ordnung" st --env "$E" --check
pruefe "--set gültiger Wert" st --env "$E" --set NEWSLETTER_SWARM_PORT=38100
pruefe "  steht in der Datei" grep -qx 'NEWSLETTER_SWARM_PORT=38100' "$E"
pruefe "  Sicherung .env.bak.JJJJMMTT-HHMMSS angelegt" bash -c 'ls "$1".bak.* | grep -qE "\.bak\.[0-9]{8}-[0-9]{6}$"' _ "$E"
pruefe "  Sicherung ist der alte Stand" bash -c 'cmp -s "$(ls "$1".bak.* | head -1)" "$2"' _ "$E" "$P/.env.example"
pruefe "  Modus .env 600" gleich "$(modus "$E")" 600
pruefe "  Modus Sicherung 600" gleich "$(modus "$(ls "$E".bak.* | head -1)")" 600
pruefe "  --get liefert den Wert" gleich "$(st --env "$E" --get NEWSLETTER_SWARM_PORT)" 38100
pruefe "  --set rollt nicht aus (nur die Sperre ruft docker, nie stack, service oder secret)" bash -c '! grep -vE "^docker (info --format|version --format|config (create|inspect|rm) )" "$1" | grep -q .' _ "$STUB_LOG"
cp "$E" "$WORK/vorher"
pruefe "--set keine Zahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SWARM_PORT=abc; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set außerhalb der Grenzen: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SWARM_PORT=70000; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set falsche Auswahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_PLATFORM=linux/sparc; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set unbekannte Variable: Exit 2" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_GIBT_ES_NICHT=1; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set Tag von update.sh: abgelehnt" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_IMAGE_TAG=sha-1234567; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set \$( ) in einem Text: abgelehnt" bash -c '"$1" "$2" --env "$3" --set "NEWSLETTER_PUBLIC_URL=\$(touch $4/boese)"; [ $? = 3 ]' _ "$B" "$S" "$E" "$WORK"
pruefe "  abgelehnte Werte ändern die Datei nicht" cmp -s "$E" "$WORK/vorher"
pruefe "  und legen keine Sicherung an" gleich "$(ls "$E".bak.* | wc -l | tr -d ' ')" 1

echo "== Quotierung"
neu
pruefe "--set Text mit Leerzeichen" st --env "$E" --set "NEWSLETTER_BACKUP_COMMAND=echo Sicherung der Praxis"
pruefe "  Bash liest ihn wie update.sh" wert_ist "$E" NEWSLETTER_BACKUP_COMMAND "echo Sicherung der Praxis"
pruefe "--set Text mit Apostroph" st --env "$E" --set "NEWSLETTER_BACKUP_COMMAND=echo Praxis' Sicherung – fertig"
pruefe "  Bash liest ihn wie update.sh" wert_ist "$E" NEWSLETTER_BACKUP_COMMAND "echo Praxis' Sicherung – fertig"
pruefe "--set Backup-Befehl mit \$( ) bleibt wörtlich" \
  st --env "$E" --set 'NEWSLETTER_BACKUP_COMMAND=mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  Bash liest ihn ohne Ausführung" \
  wert_ist "$E" NEWSLETTER_BACKUP_COMMAND 'mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  --get liefert denselben Text" \
  gleich "$(st --env "$E" --get NEWSLETTER_BACKUP_COMMAND)" 'mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  Adresse der Vorlage unverändert lesbar" \
  wert_ist "$E" NEWSLETTER_PUBLIC_URL "https://newsletter.example.test"
pruefe "  keine Inhalte (Überschrift, Farbe, Texte) in der Vorlage" nicht grep -qE '^(NEWSLETTER_SIGNUP_|NEWSLETTER_ACCENT_COLOR|NEWSLETTER_CONSENT_VERSION|NEWSLETTER_TOPIC)' "$E"
pruefe "--check nach allen Änderungen in Ordnung" st --env "$E" --check
pruefe "kein Befehl aus einem Wert ausgeführt" nicht test -e "$WORK/boese"
pruefe "--unset kommentiert die Zeile aus" st --env "$E" --unset NEWSLETTER_PASSKEY_RP_ID
pruefe "  Zeile auskommentiert" grep -q '^# NEWSLETTER_PASSKEY_RP_ID=' "$E"
pruefe "  Bash liest die Datei" lies_wie_update "$E" STACK

echo "== Geheimnisse"
neu
pruefe "--set DB_PASSWORD: Exit 2" bash -c '"$1" "$2" --env "$3" --set DB_PASSWORD=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set DATABASE_URL: Exit 2" bash -c '"$1" "$2" --env "$3" --set DATABASE_URL=mysql://u:streng-geheim@db/n; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set MARIADB_PASSWORD: Exit 2" bash -c '"$1" "$2" --env "$3" --set MARIADB_PASSWORD=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "  nichts davon in der Datei" nicht grep -q streng-geheim "$E"
echo 'DB_PASSWORD=streng-geheim' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "--check: Geheimnis in der Datei ist ein Fehler" gleich "$rc" 1
pruefe "  Meldung nennt DB_PASSWORD" enthaelt "$WORK/check.out" DB_PASSWORD
pruefe "  aber nie den Wert" nicht enthaelt "$WORK/check.out" streng-geheim
st --env "$E" --list > "$WORK/list.out" 2>&1
pruefe "--list zeigt den Wert nicht" nicht enthaelt "$WORK/list.out" streng-geheim
pruefe "--get DB_PASSWORD verweigert" bash -c '"$1" "$2" --env "$3" --get DB_PASSWORD; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set an anderer Stelle schreibt das Geheimnis nicht weiter" st --env "$E" --unset DB_PASSWORD
pruefe "  --unset löscht die Zeile mit dem Geheimnis (nicht auskommentiert)" nicht grep -q streng-geheim "$E"

echo "== --check"
neu
echo 'NEWSLETTER_UNBEKANNT=1' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "unbekannte Variable: Exit 1" gleich "$rc" 1
pruefe "  Meldung nennt sie" enthaelt "$WORK/check.out" NEWSLETTER_UNBEKANNT
neu
echo 'NEWSLETTER_REPLICAS=viele' >> "$E"
pruefe "ungültiger Wert in der Datei: Exit 1" bash -c '"$1" "$2" --env "$3" --check; [ $? = 1 ]' _ "$B" "$S" "$E"
neu
echo 'NEWSLETTER_BACKUP_COMMAND=zwei Wörter' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "Leerzeichen ohne Anführungszeichen: Exit 1 (update.sh könnte die Datei nicht lesen)" gleich "$rc" 1
pruefe "  Meldung nennt update.sh" enthaelt "$WORK/check.out" update.sh
neu; chmod 644 "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1
pruefe "Modus 644: Warnung" enthaelt "$WORK/check.out" 600
pruefe "Speichern setzt 0600" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SWARM_PORT=38101 && [ "$(stat -c %a "$3" 2>/dev/null || stat -f %Lp "$3")" = 600 ]' _ "$B" "$S" "$E"
pruefe "--info erklärt eine Variable" bash -c '"$1" "$2" --env "$3" --info NEWSLETTER_BACKUP_KEEP | grep -q "Zahl der Sicherungen"' _ "$B" "$S" "$E"
pruefe "fehlende .env: --set verweigert" bash -c '"$1" "$2" --env "$3/fehlt.env" --set NEWSLETTER_SWARM_PORT=38101; [ $? != 0 ] && [ ! -e "$3/fehlt.env" ]' _ "$B" "$S" "$WORK"

echo "== Menü (whiptail-Stub)"
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
# 1 Hauptmenü -> Gruppe Abbild und Stack, 2 Gruppe -> Port, 3 Eingabe, 4 Gruppe -> Zurück,
# 5 Hauptmenü -> Speichern, 6 Übersicht, 7 Ja, 8 Gespeichert, 9 Hauptmenü -> Beenden
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_SWARM_PORT' '0|38107' '1|' \
  '0|Speichern' '0|' '0|' '0|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/menu.out" 2>&1 </dev/null
pruefe "Menü: Wert gesetzt und gespeichert" wert_ist "$E" NEWSLETTER_SWARM_PORT 38107
pruefe "Menü: Übersicht zeigt die Änderung" bash -c 'grep -q "NEWSLETTER_SWARM_PORT=38107" "$1"/textbox.* 2>/dev/null || grep -q "NEWSLETTER_SWARM_PORT=38107" "$2"' _ "$STUB_DIR" "$STUB_LOG.wt"
pruefe "Menü: keine Werte der entfernten Übernahme" \
  nicht grep -q 'NEWSLETTER_SIGNUP\|Übernahme vom alten Stand' "$STUB_LOG.wt"
pruefe "Menü: ein Wert, der ein Ausrollen braucht, sagt das weiterhin" enthaelt "$STUB_LOG.wt" "wirksam nach Anwenden (update.sh --redeploy)"
pruefe "Menü: nichts ausgerollt" nicht grep -q 'update.sh\|stack deploy' "$STUB_LOG"

echo "== Entfernte Übernahmevariablen (Karte 6126F783): nicht mehr angeboten, alte Zeilen lassen sich entfernen"
ENTFERNT=(NEWSLETTER_SIGNUP_HEADING NEWSLETTER_SIGNUP_INTRO NEWSLETTER_SIGNUP_BUTTON NEWSLETTER_TOPIC
  NEWSLETTER_ACCENT_COLOR NEWSLETTER_CONSENT_VERSION NEWSLETTER_TRUSTED_PROXIES NEWSLETTER_REPORT_TO
  NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_MCP_HTTP NEWSLETTER_FOTO_QUELLEN NEWSLETTER_SENDER_NAME SMTP_HOST SMTP_PORT
  SMTP_TLS SMTP_USER SMTP_FROM NEWSLETTER_SEND_PER_MINUTE NEWSLETTER_SEND_PER_HOUR NEWSLETTER_SEND_PER_DAY
  WEBSITE_KEY_SECRET TURNSTILE_SECRET_SECRET DATABASE_URL_SECRET)
neu; cp "$E" "$WORK/vorher"
st --env "$E" --list > "$WORK/list.out" 2>&1
for k in "${ENTFERNT[@]}" SMTP_PASS NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET; do
  pruefe "--list ohne $k" nicht grep -q "^$k " "$WORK/list.out"
done
for k in "${ENTFERNT[@]}"; do
  st --env "$E" --set "$k=x" > "$WORK/nur.out" 2>&1; rc=$?
  pruefe "--set $k: abgelehnt (unbekannte Variable)" gleich "$rc" 2
done
for k in NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET; do
  st --env "$E" --secret-file "$k=$WORK/vorher" > "$WORK/nur.out" 2>&1; rc=$?
  pruefe "--secret-file $k: abgelehnt" nicht gleich "$rc" 0
done
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
pruefe "  Datei unverändert" cmp -s "$E" "$WORK/vorher"
echo 'NEWSLETTER_SIGNUP_HEADING=Alt' >> "$E"
st --env "$E" --check > "$WORK/alt.out" 2>&1; rc=$?
pruefe "--check: an old line is a note, not an error (card EA751D25)" bash -c '[ "$1" = 0 ] && grep -q "^WARNUNG  NEWSLETTER_SIGNUP_HEADING: wird nicht mehr gebraucht, steht jetzt in der Verwaltung" "$2"' _ "$rc" "$WORK/alt.out"
pruefe "--unset räumt einen alten Eintrag weg" st --env "$E" --unset NEWSLETTER_SIGNUP_HEADING
pruefe "  Zeile auskommentiert" grep -q '^# NEWSLETTER_SIGNUP_HEADING=' "$E"
pruefe "  danach ist --check wieder in Ordnung" st --env "$E" --check
printf 'SMTP_PASS=streng-geheim\nSMTP_HOST=smtp.example.test\n' >> "$E"
st --env "$E" --unset SMTP_PASS > "$WORK/unset.out" 2>&1
pruefe "--unset eines alten Geheimnisses löscht die Zeile ganz" bash -c '! grep -q streng-geheim "$1"' _ "$E"
pruefe "  und zeigt den Wert nie" nicht enthaelt "$WORK/unset.out" streng-geheim

echo "== Früher mitgelieferte, jetzt feste Werte in einer älteren .env"
FEST=(NEWSLETTER_IMAGE=ghcr.io/magicalwig34653/newsletter-rs NEWSLETTER_CPU_LIMIT=1.0
  NEWSLETTER_MEMORY_LIMIT=256M NEWSLETTER_SEND_MAX_ATTEMPTS=4 NEWSLETTER_SEND_POLL_MS=5000
  NEWSLETTER_TURNSTILE_VERIFY_URL=https://challenges.cloudflare.com/turnstile/v0/siteverify RUST_LOG=info)
neu; printf '%s\n' "${FEST[@]}" >> "$E"
st --env "$E" --check > "$WORK/fest.out" 2>&1; rc=$?
pruefe "--check: Exit 0, kein Fehler" gleich "$rc" 0
pruefe "  nicht als Tippfehler dargestellt" nicht grep -q 'Tippfehler\|unbekannt' "$WORK/fest.out"
for z in "${FEST[@]}"; do
  k=${z%%=*}
  pruefe "  Hinweis zu $k: fest, entfernen mit --unset" grep -q "^WARNUNG  $k: .*fest.*--unset $k" "$WORK/fest.out"
done
for z in "${FEST[@]}"; do
  k=${z%%=*}
  pruefe "--unset $k räumt die Zeile weg" st --env "$E" --unset "$k"
done
pruefe "  danach ohne Hinweis" bash -c '"$1" "$2" --env "$3" --check > "$4" 2>&1 && ! grep -q "fest" "$4"' _ "$B" "$S" "$E" "$WORK/fest.out"
st --env "$E" --set NEWSLETTER_CPU_LIMIT=2.0 > "$WORK/fest.out" 2>&1; rc=$?
pruefe "--set auf festen Wert: abgelehnt mit Erklärung" bash -c '[ "$1" = 2 ] && grep -q "fest" "$2"' _ "$rc" "$WORK/fest.out"

echo "== Replikas und bevorzugter Node"
neu
pruefe "--set Replikas und Node: angenommen" st --env "$E" --set NEWSLETTER_REPLICAS=3 --set NEWSLETTER_BEVORZUGTER_NODE=knoten-2
pruefe "  gespeichert" bash -c 'grep -qx NEWSLETTER_REPLICAS=3 "$1" && grep -qx NEWSLETTER_BEVORZUGTER_NODE=knoten-2 "$1"' _ "$E"
for w in 0 11 zwei; do
  pruefe "--set NEWSLETTER_REPLICAS=$w: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_REPLICAS=$w"
done
pruefe "--set Node mit Leerzeichen: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_BEVORZUGTER_NODE=a b"
# Eigener Dienst mit eigenem Port auf dem bevorzugten Node (Abnahme f-74f4b880, Vorbild Todolino placement.sh)
pruefe "--set Replikas und Port des bevorzugten Dienstes: angenommen" st --env "$E" --set NEWSLETTER_BEVORZUGT_REPLICAS=2 --set NEWSLETTER_BEVORZUGT_PORT=38095
pruefe "  gespeichert" bash -c 'grep -qx NEWSLETTER_BEVORZUGT_REPLICAS=2 "$1" && grep -qx NEWSLETTER_BEVORZUGT_PORT=38095 "$1"' _ "$E"
for w in 0 11 zwei; do
  pruefe "--set NEWSLETTER_BEVORZUGT_REPLICAS=$w: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_BEVORZUGT_REPLICAS=$w"
done
for w in 0 70000 acht; do
  pruefe "--set NEWSLETTER_BEVORZUGT_PORT=$w: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_BEVORZUGT_PORT=$w"
done
neu
pruefe "--set mit demselben Port für beide Dienste: abgelehnt (nichts gespeichert)" nicht st --env "$E" --set NEWSLETTER_BEVORZUGTER_NODE=knoten-2 --set NEWSLETTER_BEVORZUGT_PORT=38090
printf '%s\n' NEWSLETTER_BEVORZUGTER_NODE=knoten-2 NEWSLETTER_BEVORZUGT_PORT=38090 >> "$E" # von Hand eingetragen: --check findet es
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "--check: bevorzugter Port gleich allgemeiner Port: Fehler" bash -c '[ "$1" = 1 ] && grep -q "FEHLER.*NEWSLETTER_BEVORZUGT_PORT.*NEWSLETTER_SWARM_PORT" "$2"' _ "$rc" "$WORK/check.out"
neu
st --env "$E" --set NEWSLETTER_BEVORZUGT_REPLICAS=2 > /dev/null 2>&1
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "--check: Replikas des bevorzugten Dienstes ohne Node: Hinweis, kein Fehler" bash -c '[ "$1" = 0 ] && grep -q "WARNUNG.*NEWSLETTER_BEVORZUGT_REPLICAS.*NEWSLETTER_BEVORZUGTER_NODE" "$2"' _ "$rc" "$WORK/check.out"
neu
st --env "$E" --set NEWSLETTER_BEVORZUGTER_NODE=knoten-9 > /dev/null 2>&1
STUB_NODES="knoten-1 knoten-2" st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "--check: Node, den es im Swarm nicht gibt: Fehler mit den vorhandenen Namen" bash -c '[ "$1" = 1 ] && grep -q "FEHLER.*knoten-9.*knoten-1" "$2"' _ "$rc" "$WORK/check.out"
for k in NEWSLETTER_BEVORZUGTER_NODE NEWSLETTER_BEVORZUGT_REPLICAS NEWSLETTER_BEVORZUGT_PORT; do
  pruefe "--info $k: nennt den Proxy (bevorzugter Port zuerst, allgemeiner als backup)" bash -c '"$1" "$2" --env "$3" --info "$4" | grep -q "backup"' _ "$B" "$S" "$E" "$k"
done
# Menü: die vorhandenen Nodes stehen zur Auswahl (Abnahme f-74f4b880, Heuristik 6)
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_BEVORZUGTER_NODE' '0|knoten-2' '1|' '1|' '0|' > "$STUB_DIR/wt.skript"
STUB_NODES="knoten-1 knoten-2" SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/node-menu.out" 2>&1 </dev/null
pruefe "Menü: Node aus der Liste gewählt, Auswahl gespeichert vorgemerkt" bash -c 'tr "\n" " " < "$1" | grep -F "[--menu]" | grep -F "[knoten-1]" | grep -qF "[knoten-2]"' _ "$STUB_LOG.wt"
pruefe "  Auswahl nennt auch 'keiner' (freie Verteilung)" bash -c 'tr "\n" " " < "$1" | grep -F "[--menu]" | grep -qF "[keiner]"' _ "$STUB_LOG.wt"
pruefe "  Hinweis zum Proxy steht im Dialog (bevorzugter Port zuerst, allgemeiner als backup)" bash -c 'grep -q "backup" "$1"' _ "$STUB_LOG.wt"
# Nit 4 der Abnahme: ein ausgefallener Node heißt in der Auswahl nicht mehr wie ein gesunder
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_BEVORZUGTER_NODE' '0|knoten-2' '1|' '1|' '0|' > "$STUB_DIR/wt.skript"
STUB_NODES="knoten-1 knoten-2" STUB_NODES_DOWN="knoten-1" SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/node-menu-down.out" 2>&1 </dev/null
pruefe "Menü: ausgefallener Node ist in der Auswahl gekennzeichnet (Status Down), der gesunde nicht" bash -c 'm="$(tr "\n" " " < "$1" | grep -F "[--menu]")"; grep -qF "[knoten-1] [Node nicht erreichbar (Status Down)]" <<<"$m" && grep -qF "[knoten-2] [Node im Swarm]" <<<"$m"' _ "$STUB_LOG.wt"
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_BEVORZUGTER_NODE' '0|knoten-2' '1|' '0|Speichern' '0|' '0|' '0|' '1|' > "$STUB_DIR/wt.skript"
STUB_NODES="knoten-1 knoten-2" SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/node-menu2.out" 2>&1 </dev/null
pruefe "Menü: gewählter Node steht nach dem Speichern in der .env" wert_ist "$E" NEWSLETTER_BEVORZUGTER_NODE knoten-2
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_BEVORZUGTER_NODE' '0|knoten-7' '1|' '1|' '0|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/node-menu3.out" 2>&1 </dev/null
pruefe "Menü ohne lesbaren Swarm: Eingabefeld statt Liste" bash -c 'grep -F "[--inputbox]" "$1" | grep -q NEWSLETTER_BEVORZUGTER_NODE' _ "$STUB_LOG.wt"

# ---------------------------------------------------------------- setup.sh
echo "== setup.sh"
EINGABE=(--public-url https://newsletter.example.test
  --db-host db.example.test --db-user newsletter --db-name newsletter
  --db-password-file "$WORK/db-pw" --backup-command 'echo sicherung >> /srv/newsletter/backups/log'
  --port 38091 --tag sha-aaaaaaa --yes)
printf 'MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\n' > "$WORK/enc-key"
printf 'zu-kurz\n' > "$WORK/enc-key-kurz"
zweiunddreissig() { [ "$(openssl base64 -d -A < "$1" 2>/dev/null | wc -c | tr -d ' ')" = 32 ]; }
printf 'p@ss wort/1\n' > "$WORK/db-pw"

H="$WORK/hilfe"; projekt "$H"
pruefe "--help zeigt alle Optionen bis --yes" bash -c '"$1" "$2" --help | grep -qE -- "^ +--yes +nicht nachfragen"' _ "$B" "$H/deploy/swarm/setup.sh"
pruefe "  und den Host-Port" bash -c '"$1" "$2" --help | grep -qE -- "^ +--port PORT"' _ "$B" "$H/deploy/swarm/setup.sh"
T="$WORK/trocken"; projekt "$T"; : > "$STUB_LOG"; find "$T" | sort > "$WORK/trocken.vorher"
"$B" "$T/deploy/swarm/setup.sh" --dry-run "${EINGABE[@]}" > "$WORK/trocken.out" 2>&1; rc=$?
pruefe "--dry-run: Exit 0" gleich "$rc" 0
pruefe "  keine .env angelegt" nicht test -e "$T/.env"
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
pruefe "  nichts ausgerollt (nur lesende service-Aufrufe)" nicht grep -qE 'stack deploy|service (rm|create|update|scale)|node update' "$STUB_LOG"
pruefe "  zeigt den Trockenlauf von update.sh" enthaelt "$WORK/trocken.out" "[trocken]"
pruefe "  zeigt die Werte der .env" enthaelt "$WORK/trocken.out" "https://newsletter.example.test"
pruefe "  nennt das Secret für den Schlüssel" enthaelt "$WORK/trocken.out" "newsletter_encryption_key"
pruefe "  zeigt nie ein Passwort" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$WORK/trocken.out"
pruefe "  keine Reste im Projektordner" bash -c 'find "$1" | sort | cmp -s - "$2"' _ "$T" "$WORK/trocken.vorher"

I="$WORK/install"; projekt "$I"; : > "$STUB_LOG"
# update.sh nur als Stub: das echte Ausrollen prüft der Swarm-Smoke (scripts/swarm-smoke.sh).
cat > "$I/deploy/swarm/update.sh" <<'EOF'
#!/usr/bin/env bash
printf 'update.sh %s\n' "$*" >> "$STUB_LOG"
EOF
chmod +x "$I/deploy/swarm/update.sh"
"$B" "$I/deploy/swarm/setup.sh" "${EINGABE[@]}" > "$WORK/install.out" 2>&1; rc=$?
pruefe "nicht-interaktiv: Exit 0" gleich "$rc" 0
pruefe "  .env angelegt, Modus 600" gleich "$(modus "$I/.env" 2>/dev/null)" 600
pruefe "  .env lässt sich per Bash lesen (set -a; . .env)" lies_wie_update "$I/.env" STACK
pruefe "  öffentliche Adresse" wert_ist "$I/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  fragt keinen Absender und keinen Postausgang ab (Mailserver in der Verwaltung)" nicht grep -qE '^(NEWSLETTER_SENDER_NAME|SMTP_)' "$I/.env"
pruefe "  Backup-Befehl" wert_ist "$I/.env" NEWSLETTER_BACKUP_COMMAND 'echo sicherung >> /srv/newsletter/backups/log'
pruefe "  keine Inhalte in der .env (Texte stehen in der Verwaltung)" nicht grep -qE '^(NEWSLETTER_SIGNUP_|NEWSLETTER_ACCENT_COLOR|NEWSLETTER_TOPIC)' "$I/.env"
pruefe "  kein Passwort in der .env" bash -c '! grep -q "p@ss\|p%40ss\|mysql://" "$1"' _ "$I/.env"
pruefe "  kein Passwort in der Ausgabe" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$WORK/install.out"
pruefe "  settings.sh --check: neue .env in Ordnung" "$B" "$I/deploy/swarm/settings.sh" --env "$I/.env" --check
pruefe "  Secret newsletter_db_password: nur das Passwort" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" 'p@ss wort/1'
pruefe "  kein Secret mit der ganzen Datenbank-Adresse" nicht test -e "$STUB_DIR/secret.newsletter_database_url"
for kv in DB_HOST=db.example.test DB_PORT=3306 DB_NAME=newsletter DB_USER=newsletter; do
  pruefe "  .env: $kv" wert_ist "$I/.env" "${kv%%=*}" "${kv#*=}"
done
pruefe "  Secret newsletter_encryption_key: neu erzeugt, 32 Byte Base64" zweiunddreissig "$STUB_DIR/secret.newsletter_encryption_key"
pruefe "  Schlüssel nie in .env oder Ausgabe" bash -c 'k="$(cat "$1")"; ! grep -qF -- "$k" "$2" "$3" "$4"' _ "$STUB_DIR/secret.newsletter_encryption_key" "$I/.env" "$WORK/install.out" "$STUB_LOG"
pruefe "  kein Secret newsletter_smtp_pass mehr" nicht test -e "$STUB_DIR/secret.newsletter_smtp_pass"
pruefe "  Passwörter nie als Argument an docker" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$STUB_LOG"
pruefe "  keine Website-Secrets (Schlüssel und Turnstile stehen in der Verwaltung)" bash -c '[ ! -e "$1/secret.newsletter_website_key" ] && [ ! -e "$1/secret.newsletter_turnstile_secret" ]' _ "$STUB_DIR"
pruefe "  update.sh erst als Trockenlauf" bash -c 'grep "^update.sh" "$1" | head -1 | grep -q -- "--dry-run.*--tag sha-aaaaaaa"' _ "$STUB_LOG"
pruefe "  dann ausgerollt" bash -c 'grep "^update.sh" "$1" | sed -n 2p | grep -- "--tag sha-aaaaaaa" | grep -q -- "--yes"' _ "$STUB_LOG"
pruefe "  nennt den nächsten Schritt (erster Verwalter)" enthaelt "$WORK/install.out" "benutzer anlegen"
pruefe "  und danach den Mailserver in der Verwaltung" enthaelt "$WORK/install.out" '"Mailserver"'
pruefe "  Host-Port für den TLS-Proxy" wert_ist "$I/.env" NEWSLETTER_SWARM_PORT 38091
pruefe "  braucht kein Docker-Netz (fragt keins ab, legt keins an)" nicht grep -q 'docker network' "$STUB_LOG"
pruefe "  nennt das Ziel des TLS-Proxys" enthaelt "$WORK/install.out" "127.0.0.1:38091"

cp "$I/.env" "$WORK/env-install"; : > "$STUB_LOG"
"$B" "$I/deploy/swarm/setup.sh" "${EINGABE[@]}" > "$WORK/nochmal.out" 2>&1; rc=$?
pruefe "zweiter Lauf: bricht ab (.env vorhanden)" nicht gleich "$rc" 0
pruefe "  .env unverändert" cmp -s "$I/.env" "$WORK/env-install"
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
pruefe "  nennt settings.sh" enthaelt "$WORK/nochmal.out" settings.sh

V="$WORK/secret-da"; projekt "$V"; : > "$STUB_LOG"
STUB_SECRETS=newsletter_encryption_key "$B" "$V/deploy/swarm/setup.sh" "${EINGABE[@]}" > "$WORK/secret.out" 2>&1; rc=$?
pruefe "Secret vorhanden (Schlüssel): bricht ab" nicht gleich "$rc" 0
pruefe "  keine .env angelegt" nicht test -e "$V/.env"
pruefe "  kein Secret überschrieben" nicht grep -q 'secret create' "$STUB_LOG"

M="$WORK/fehlt"; projekt "$M"; : > "$STUB_LOG"
"$B" "$M/deploy/swarm/setup.sh" --yes \
  --db-host db.example.test --db-password-file "$WORK/db-pw" > "$WORK/fehlt.out" 2>&1 </dev/null; rc=$?
pruefe "--yes ohne öffentliche Adresse: bricht ab" nicht gleich "$rc" 0
pruefe "  Meldung nennt --public-url" enthaelt "$WORK/fehlt.out" "--public-url"
pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1/.env" ] && ! grep -q "secret create" "$2"' _ "$M" "$STUB_LOG"
"$B" "$M/deploy/swarm/setup.sh" "${EINGABE[@]}" --smtp-host smtp.example.test > "$WORK/falsch.out" 2>&1 </dev/null; rc=$?
pruefe "alte Option --smtp-host: bricht ab (Mailserver nur in der Verwaltung)" nicht gleich "$rc" 0
pruefe "  Meldung nennt die Option" enthaelt "$WORK/falsch.out" "--smtp-host"
pruefe "  keine .env" nicht test -e "$M/.env"
"$B" "$M/deploy/swarm/setup.sh" "${EINGABE[@]}" --encryption-key-file "$WORK/enc-key-kurz" > "$WORK/enc-kurz.out" 2>&1 </dev/null; rc=$?
pruefe "Schlüsseldatei ohne 32 Byte: bricht ab" nicht gleich "$rc" 0
pruefe "  Meldung nennt openssl rand -base64 32" enthaelt "$WORK/enc-kurz.out" "openssl rand -base64 32"
pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1/.env" ] && ! grep -q "secret create" "$2"' _ "$M" "$STUB_LOG"
STUB_MANAGER=false "$B" "$M/deploy/swarm/setup.sh" "${EINGABE[@]}" > "$WORK/manager.out" 2>&1 </dev/null; rc=$?
pruefe "kein Swarm-Manager: bricht ab" nicht gleich "$rc" 0

A="$WORK/verwalter"; projekt "$A"; cp "$I/deploy/swarm/update.sh" "$A/deploy/swarm/update.sh"; : > "$STUB_LOG"
STUB_PS=c0ffee "$B" "$A/deploy/swarm/setup.sh" "${EINGABE[@]}" --admin-email verwalter@example.test --admin-name "Verwalter Beispiel" \
  > "$WORK/verwalter.out" 2>&1 </dev/null; rc=$?
pruefe "mit erstem Verwalter: Exit 0" gleich "$rc" 0
pruefe "  legt ihn im Container an" grep -q 'docker exec c0ffee /usr/local/bin/newsletter benutzer anlegen --email verwalter@example.test' "$STUB_LOG"
pruefe "  nennt auch dann das Ziel des TLS-Proxys" enthaelt "$WORK/verwalter.out" "127.0.0.1:38091"

# Host-Port (wie Todolino: der TLS-Proxy auf dem Host leitet dorthin): Grenzen, Standard der Tabelle.
X=("${EINGABE[@]}"); for i in "${!X[@]}"; do [ "${X[$i]}" != 38091 ] || X[i]=70000; done
"$B" "$M/deploy/swarm/setup.sh" "${X[@]}" > "$WORK/port.out" 2>&1 </dev/null; rc=$?
pruefe "Host-Port 70000: bricht ab" nicht gleich "$rc" 0
pruefe "  Meldung nennt --port" enthaelt "$WORK/port.out" "--port"
pruefe "  keine .env" nicht test -e "$M/.env"

# Nur Pflichtangaben; vorhandener Schlüssel aus einer Datei (z. B. Umzug auf einen neuen Swarm).
O="$WORK/minimal"; projekt "$O"; cp "$I/deploy/swarm/update.sh" "$O/deploy/swarm/update.sh"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
"$B" "$O/deploy/swarm/setup.sh" --yes --public-url http://newsletter.example.test --db-host db.example.test \
  --db-password-file "$WORK/db-pw" --encryption-key-file "$WORK/enc-key" --no-deploy > "$WORK/ohne.out" 2>&1 </dev/null; rc=$?
pruefe "nur Pflichtangaben, --no-deploy: Exit 0" gleich "$rc" 0
pruefe "  Schlüssel aus der Datei übernommen" gleich "$(cat "$STUB_DIR/secret.newsletter_encryption_key" 2>/dev/null)" 'MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY='
pruefe "  Passwort-Secret aus der Datei" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" 'p@ss wort/1'
pruefe "  nicht ausgerollt" nicht grep -q '^update.sh' "$STUB_LOG"
pruefe "  ohne --port: Standard-Port 38090" wert_ist "$O/.env" NEWSLETTER_SWARM_PORT 38090

W="$WORK/website"; projekt "$W"; : > "$STUB_LOG"
for o in --website-key-file --turnstile-secret-file; do
  "$B" "$W/deploy/swarm/setup.sh" "${EINGABE[@]}" "$o" "$WORK/db-pw" > "$WORK/alteoption.out" 2>&1 </dev/null; rc=$?
  pruefe "alte Option $o: bricht ab (Website-Anbindung nur in der Verwaltung)" nicht gleich "$rc" 0
  pruefe "  Meldung nennt die Option" enthaelt "$WORK/alteoption.out" "$o"
  pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1/.env" ] && ! grep -q "secret create" "$2"' _ "$W" "$STUB_LOG"
done
pruefe "  .env lesbar" wert_ist "$O/.env" STACK newsletter

# ---------------------------------------------------------------- stack.yaml
echo "== stack.yaml"
SY="$QUELLE/deploy/swarm/stack.yaml"
# Ein Fehler im YAML zeigt sich sonst erst beim docker stack deploy (Swarm-Smoke); Ruby ist auf macOS und den
# GitHub-Runnern vorhanden.
pruefe "gültiges YAML" ruby -ryaml -e 'YAML.parse_file(ARGV[0])' "$SY"
pruefe "kein externes Netz (setup.sh braucht kein vorhandenes Netz)" bash -c '! sed -n "/^networks:/,/^[a-z]/p" "$1" | grep -q external' _ "$SY"
pruefe "bindet den Schlüssel ein, das alte Postausgangs-Passwort nicht mehr" \
  bash -c 'grep -q "source: encryption_key" "$1" && ! grep -q "smtp_pass" "$1"' _ "$SY"
pruefe "App veröffentlicht 8080 auf NEWSLETTER_SWARM_PORT (Standard 38090)" \
  bash -c 'grep -A1 -- "- target: 8080" "$1" | grep -qF "published: \${NEWSLETTER_SWARM_PORT:-38090}"' _ "$SY"

# ---------------------------------------------------------------- update.sh --redeploy
echo "== update.sh --redeploy"
R="$WORK/neu-ausrollen"; projekt "$R"; cp "$WORK/env-install" "$R/.env"
echo 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa' >> "$R/.env"
cp "$R/.env" "$WORK/env-r"; : > "$STUB_LOG"
"$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy.out" 2>&1; rc=$?
pruefe "--redeploy --dry-run: Exit 0" gleich "$rc" 0
pruefe "  .env unverändert" cmp -s "$R/.env" "$WORK/env-r"
pruefe "  kein docker-Aufruf mit Wirkung" nicht grep -q 'stack deploy\|service update\|service scale' "$STUB_LOG"
pruefe "  zeigt stack deploy" enthaelt "$WORK/redeploy.out" "stack deploy"
pruefe "  ohne Migration" nicht enthaelt "$WORK/redeploy.out" "Migrationsjob"
pruefe "  fehlender Schlüssel würde einmal angelegt" enthaelt "$WORK/redeploy.out" "[trocken] docker secret create newsletter_encryption_key"
STUB_SECRETS=newsletter_encryption_key "$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy2.out" 2>&1
pruefe "  vorhandener Schlüssel bleibt (kein secret create)" nicht enthaelt "$WORK/redeploy2.out" "secret create"
STUB_SECRETS="newsletter_encryption_key newsletter_smtp_pass" "$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy3.out" 2>&1
pruefe "  ein altes Secret smtp_pass auf dem Server wird nicht mehr eingebunden" nicht enthaelt "$WORK/redeploy3.out" "smtp"

echo "== update.sh: Schlüssel vor jeder Änderung"
K="$WORK/schluessel"; projekt "$K"; cp "$WORK/env-install" "$K/.env"
echo 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa' >> "$K/.env"; cp "$K/.env" "$WORK/env-k"; : > "$STUB_LOG"
STUB_SECRET_FEHLER=1 "$B" "$K/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes --skip-backup > "$WORK/schluessel.out" 2>&1; rc=$?
pruefe "Schlüssel lässt sich nicht anlegen: Abbruch" nicht gleich "$rc" 0
pruefe "  .env unverändert" cmp -s "$K/.env" "$WORK/env-k"
pruefe "  nichts ausgerollt, nichts migriert" nicht grep -q 'stack deploy\|service update\|service scale' "$STUB_LOG"
pruefe "  Meldung nennt das Secret" enthaelt "$WORK/schluessel.out" "newsletter_encryption_key"

pruefe "--redeploy ohne festen Tag: bricht ab" bash -c 'sed -i.x "/^NEWSLETTER_IMAGE_TAG=sha/d" "$2" && rm -f "$2.x" && ! "$1" "$3" --redeploy --dry-run' _ "$B" "$R/.env" "$R/deploy/swarm/update.sh"

# ---------------------------------------------------------------- lib.sh (Terminal-Oberfläche, Farben)
echo "== lib.sh"
LIB="$QUELLE/deploy/swarm/lib.sh"
pruefe "lib.sh vorhanden" test -f "$LIB"
for f in setup settings update; do
  pruefe "  $f.sh nutzt lib.sh" grep -q 'lib.sh' "$QUELLE/deploy/swarm/$f.sh"
done
lib() { "$B" -c 'source "$1"; shift; eval "$@"' _ "$LIB" "$@"; }
pruefe "Farben aus ohne Terminal" bash -c '[ -z "$("$1" -c '"'"'source "$2"; lib_farben; printf %s "$C_ROT"'"'"' _ "$1" "$2")" ]' _ "$B" "$LIB"
pruefe "Farben an mit NEWSLETTER_FARBE=an" bash -c '[ -n "$(NEWSLETTER_FARBE=an "$1" -c '"'"'source "$2"; lib_farben; printf %s "$C_ROT"'"'"' _ "$1" "$2")" ]' _ "$B" "$LIB"
pruefe "NO_COLOR gewinnt" bash -c '[ -z "$(NO_COLOR=1 NEWSLETTER_FARBE=an "$1" -c '"'"'source "$2"; lib_farben; printf %s "$C_ROT"'"'"' _ "$1" "$2")" ]' _ "$B" "$LIB"
pruefe "ui_yesno Zeile: j" bash -c 'echo j | NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_yesno T "Frage?"'"'"' _ "$1" "$2"' _ "$B" "$LIB"
pruefe "ui_yesno Zeile: n" bash -c '! { echo n | NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_yesno T "Frage?"'"'"' _ "$1" "$2"; }' _ "$B" "$LIB"
pruefe "ui_yesno mit YES=1 ohne Eingabe" bash -c 'NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; YES=1; ui_yesno T "Frage?"'"'"' _ "$1" "$2" </dev/null' _ "$B" "$LIB"
pruefe "ui_yesno ohne Eingabe: Fehler statt Hängen" bash -c '! NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_yesno T "Frage?"'"'"' _ "$1" "$2" </dev/null' _ "$B" "$LIB"
pruefe "ui_input Zeile: Vorgabe bei leerer Eingabe" \
  bash -c '[ "$(echo | NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_input T "Name" vorgabe 2>/dev/null; printf %s "$UI_OUT"'"'"' _ "$1" "$2")" = vorgabe ]' _ "$B" "$LIB"
pruefe "ui_input Zeile: Eingabe" \
  bash -c '[ "$(echo neu | NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_input T "Name" vorgabe 2>/dev/null; printf %s "$UI_OUT"'"'"' _ "$1" "$2")" = neu ]' _ "$B" "$LIB"
pruefe "ui_password Zeile liest ohne Echo-Fehler" \
  bash -c '[ "$(echo geheim | NEWSLETTER_UI=zeile "$1" -c '"'"'source "$2"; ui_password T "Passwort" 2>/dev/null; printf %s "$UI_OUT"'"'"' _ "$1" "$2")" = geheim ]' _ "$B" "$LIB"
pruefe "--no-tui schaltet auf Zeile (kein whiptail-Aufruf)" \
  bash -c 'rm -f "$1.wt"; echo j | NEWSLETTER_UI=tui "$2" -c '"'"'source "$1"; NO_TUI=1; ui_yesno T "Frage?"'"'"' _ "$3" 2>/dev/null; [ ! -e "$1.wt" ]' _ "$STUB_LOG" "$B" "$LIB"

# ---------------------------------------------------------------- update.sh: Was ist neu, eine Bestätigung
echo "== update.sh (Was ist neu, genau eine Bestätigung)"
BIN2="$WORK/bin2"; mkdir -p "$BIN2" "$STUB_DIR/cl"
mkdir -p "$STUB_DIR/cl-alt"
printf '## [Unveröffentlicht]\n### Breaking\n- Das Mail-Format ändert sich, Vorlagen müssen angepasst werden, sonst\n  gehen Mails mit leerem Text hinaus.\n### Handgriffe\n- Vor dem Update einmal `NEWSLETTER_BEISPIEL` setzen.\n### Neu\n- Beispieländerung für die Prüfung\n\n## [0.1.0]\n### Neu\n- Schon Laufendes aus der alten Fassung\n' > "$STUB_DIR/cl/CHANGELOG.md"
printf '## [0.1.0]\n### Neu\n- Schon Laufendes aus der alten Fassung\n' > "$STUB_DIR/cl-alt/CHANGELOG.md"
cat > "$BIN2/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "info --format") echo true ;;
  "secret inspect") [ -n "${STUB_SECRETS:-}" ] || exit 0; for s in $STUB_SECRETS; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3" ;;
  "service logs") case "$*" in *_preflight*) if [ "${STUB_PREFLIGHT:-}" = fail ]; then echo "  Beispielpraxis: 2 innere Listen, 0 nur vorgemerkt"; echo "Die Umstellung läuft nicht, es wurde nichts geändert."; echo "  - Beispielpraxis: die inneren Listen zu einer zusammenlegen."; echo 'Error: "Die Vorprüfung ist nicht bestanden."'; else echo "Die Umstellung kann laufen."; fi ;; *_sicherung*) echo FERTIG ;; *t-neu*) [ -z "${STUB_KUNDEN:-}" ] || echo "INFO Vor der Migration: $STUB_KUNDEN Kunden, Kontakte je Status: keine" ;; *) ;; esac ;;
  "image inspect") exit 0 ;;
  "node inspect") case "$*" in *knoten-2) echo knoten-2 ;; *) exit 1 ;; esac ;;
  "node ls") if [ -n "${STUB_EIN_NODE:-}" ]; then printf 'nid2\n'; else printf 'nid2\nnid9\n'; fi ;;
  "service rm") case "$*" in *app-bevorzugt) rm -f "$STUB_DIR/pinned" ;; esac ;;
  "stack deploy"|"service update")
    n=$(cat "$STUB_DIR/seq.$2" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$STUB_DIR/seq.$2"
    case "$*" in *stack.node.yaml*) touch "$STUB_DIR/pinned" ;; esac
    if [ "$2" = "${STUB_SEQ_BEI:-}" ] && [ "$n" -le "${STUB_SEQ:-0}" ]; then
      echo "failed to update service newsletter_app: Error response from daemon: rpc error: code = Unknown desc = ${STUB_SEQ_TEXT:-update out of sequence}" >&2; exit 1
    fi ;;
  "create "*) case "$2" in *sha-aaaaaaa) echo cid-alt ;; *sha-0000alt) echo cid-0000alt ;; *) echo cid ;; esac ;;
  "cp cid:"*CHANGELOG*) tar -c -f - -C "$STUB_DIR/cl" CHANGELOG.md ;;
  "cp cid-alt:"*CHANGELOG*) tar -c -f - -C "$STUB_DIR/cl-alt" CHANGELOG.md ;;
  "rm cid"*) ;;
  "cp cid"*)
    case "$2" in *:/usr/local/bin/newsletter)
      if [ "${2%%:*}" = "${STUB_OHNE_CID:-keins}" ]; then echo alt > "$3"; else echo "x mandant_mitglieder x" > "$3"; fi
      [ -z "${STUB_PREFLIGHT:-}" ] || [ "${2%%:*}" != cid ] || echo "Die Vorprüfung ist nicht bestanden" >> "$3" ;;
    esac ;;
  "service inspect")
    case "$*" in
      *app-bevorzugt*) [ -e "$STUB_DIR/pinned" ] || [ -n "${STUB_BEVORZUGT_DA:-}" ] || exit 1 ;;
      *_migrate*) [ -z "${STUB_ERST:-}" ] || exit 1 ;;
    esac
    case "$*" in
      *UpdateStatus*) echo "${STUB_UPDATE:-completed}" ;;
      *Replicas*) echo 1 ;;
      *) exit 0 ;;
    esac ;;
  "service ps")
    case "$*" in
      *Image*) echo "ghcr.io/magicalwig34653/newsletter-rs:${STUB_TAG:-sha-bbbbbbb}|Running 2 seconds ago" ;;
      *" -q "*) echo t-alt ;;
      *'{{.ID}}'*) echo "t-neu ${STUB_MIGRATION:-Complete 1 second ago}" ;;
      *_preflight*) if [ "${STUB_PREFLIGHT:-}" = fail ]; then echo "Failed 1 second ago"; else echo "Complete 1 second ago"; fi ;;
      *) echo "Complete 1 second ago" ;;
    esac ;;
esac
exit 0
EOF
chmod +x "$BIN2/docker"
U="$WORK/update"; projekt "$U"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
sed -i.x '/^NEWSLETTER_BACKUP_COMMAND=/d' "$U/.env"; rm -f "$U/.env.x"
: > "$STUB_LOG"
printf 'j\n' | PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/update.out" 2>&1; rc=$?
pruefe "update ohne Backup-Befehl, eine Bestätigung: Exit 0" gleich "$rc" 0
pruefe "  zeigt den Abschnitt Was ist neu" enthaelt "$WORK/update.out" "Was ist neu"
pruefe "  zeigt den Text der Änderungsliste" enthaelt "$WORK/update.out" "Beispieländerung für die Prüfung"
pruefe "  fragt genau einmal" gleich "$(grep -c '\[j/N\]' "$WORK/update.out")" 1
pruefe "  zeigt den Breaking-Eintrag samt Folgezeile" bash -c 'grep -q "Das Mail-Format" "$1" && grep -q "gehen Mails mit leerem Text" "$1"' _ "$WORK/update.out"
pruefe "  zeigt nicht, was schon läuft" nicht enthaelt "$WORK/update.out" "Schon Laufendes"
pruefe "  bricht keine Wörter mitten im Wort um" bash -c '! grep -E "^ +[a-z]{1,2}$" "$1" | grep -q .' _ "$WORK/update.out"
pruefe "  Tag in .env gesetzt" wert_ist "$U/.env" NEWSLETTER_IMAGE_TAG sha-bbbbbbb
pruefe "  Vorgänger gemerkt" wert_ist "$U/.env" NEWSLETTER_IMAGE_TAG_PREVIOUS sha-aaaaaaa
pruefe "  keine Farbcodes ohne Terminal" bash -c '! grep -q "$(printf "\033")" "$1"' _ "$WORK/update.out"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
printf 'j\n' | NEWSLETTER_FARBE=an PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/update-farbe.out" 2>&1
pruefe "  mit NEWSLETTER_FARBE=an Farbcodes" bash -c 'grep -q "$(printf "\033\[")" "$1"' _ "$WORK/update-farbe.out"
pruefe "  Breaking rot" bash -c 'grep -q "$(printf "\033\[31m\033\[1m")    *\|$(printf "\033\[31m")" "$1" && grep "Das Mail-Format" "$1" | grep -q "$(printf "\033\[31m")"' _ "$WORK/update-farbe.out"
pruefe "  Handgriffe gelb" bash -c 'grep "NEWSLETTER_BEISPIEL" "$1" | grep -q "$(printf "\033\[33m")"' _ "$WORK/update-farbe.out"
pruefe "  Neues grün" bash -c 'grep "Beispieländerung" "$1" | grep -q "$(printf "\033\[32m")"' _ "$WORK/update-farbe.out"

echo "== update.sh: Ausrollen bei 'update out of sequence'"
seq_lauf() { # Befehlsteil Anzahl Datei Argumente... ; Stand sha-aaaaaaa, Datenbank geändert (Migrationsjob läuft mit)
  local bei="$1" n="$2" aus="$3"; shift 3
  cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
  rm -f "$STUB_DIR"/seq.*; : > "$STUB_LOG"
  STUB_SEQ_BEI="$bei" STUB_SEQ="$n" NEWSLETTER_WARTEN=0 PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" "$@" --yes > "$aus" 2>&1 </dev/null
}
STUB_TAG=sha-aaaaaaa seq_lauf deploy 2 "$WORK/seq.out" --redeploy; rc=$?
pruefe "--redeploy: zweimal 'out of sequence', dritter Versuch geht durch" gleich "$rc" 0
pruefe "  dreimal stack deploy" gleich "$(grep -c '^docker stack deploy' "$STUB_LOG")" 3
pruefe "  sagt, dass es wiederholt" enthaelt "$WORK/seq.out" "neuer Versuch"
STUB_TAG=sha-aaaaaaa seq_lauf update 1 "$WORK/seq-mig.out" --redeploy; rc=$?
pruefe "--redeploy: auch der Migrationsjob wird wiederholt" gleich "$rc" 0
STUB_TAG=sha-aaaaaaa seq_lauf deploy 99 "$WORK/seq-immer.out" --redeploy; rc=$?
pruefe "--redeploy: bleibt es dabei, Abbruch" nicht gleich "$rc" 0
pruefe "  sagt, was gilt und was zu tun ist" bash -c 'grep -q "bisherigen Werten" "$1" && grep -q "update.sh --redeploy" "$1"' _ "$WORK/seq-immer.out"
pruefe "  höchstens fünf Versuche" gleich "$(grep -c '^docker stack deploy' "$STUB_LOG")" 5
STUB_SEQ_TEXT="secret not found" STUB_TAG=sha-aaaaaaa seq_lauf deploy 99 "$WORK/seq-anders.out" --redeploy; rc=$?
pruefe "--redeploy: anderer Fehler wird nicht wiederholt, aber erklärt" bash -c '[ "$1" != 0 ] && grep -q "secret not found" "$2" && grep -q "update.sh --redeploy" "$2" && [ "$(grep -c "^docker stack deploy" "$3")" = 1 ]' _ "$rc" "$WORK/seq-anders.out" "$STUB_LOG"
seq_lauf deploy 99 "$WORK/seq-up.out" --tag sha-bbbbbbb --skip-backup; rc=$?
pruefe "Update: scheitert das Ausrollen nach der Migration, nennt es denselben Update-Befehl" bash -c '[ "$1" != 0 ] && grep -q "update.sh --tag sha-bbbbbbb" "$2" && ! grep -q -- "--redeploy" "$2"' _ "$rc" "$WORK/seq-up.out"

echo "== update.sh: der gemerkte Stand ändert sich erst nach Erfolg (Swarm)"
stand() { grep -E '^NEWSLETTER_(IMAGE_TAG|IMAGE_TAG_PREVIOUS|MIGRATE_ON_START)=.' "$1" | sort; }
stand_ist() { gleich "$(stand "$1")" "$(cat "$WORK/stand.vorher")"; }
ausgang() { # IMAGE_TAG [VORGAENGER]: Stand vor dem Lauf
  cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=%s\n' "$1" >> "$U/.env"
  [ -z "${2:-}" ] || printf 'NEWSLETTER_IMAGE_TAG_PREVIOUS=%s\n' "$2" >> "$U/.env"
  stand "$U/.env" > "$WORK/stand.vorher"; rm -f "$STUB_DIR"/seq.*; : > "$STUB_LOG"
}
swarm_up() { # Ausgabedatei Argumente...
  local aus="$1"; shift
  NEWSLETTER_WARTEN=0 PATH="$BIN2:$PATH" timeout 60 "$B" "$U/deploy/swarm/update.sh" "$@" --skip-backup --yes > "$aus" 2>&1 </dev/null
}
stack_kaputt() { STUB_SEQ_BEI=deploy STUB_SEQ=99 STUB_SEQ_TEXT="secret not found" swarm_up "$@"; }
echo "== update.sh: preflight of the new image before anything changes (Swarm)"
ausgang sha-aaaaaaa; cp "$U/.env" "$WORK/env-preflight"
STUB_PREFLIGHT=fail swarm_up "$WORK/pf.out" --tag sha-bbbbbbb; rc=$?
pruefe "preflight fails: update stops" nicht gleich "$rc" 0
pruefe "  nothing migrated or rolled out" nicht grep -q "stack deploy\|service update\|service scale" "$STUB_LOG"
pruefe "  .env unchanged" cmp -s "$U/.env" "$WORK/env-preflight"
pruefe "  shows the reason, that the old version keeps running and the next step" bash -c 'grep -q "Beispielpraxis: mehr als eine interne Adressliste" "$1" && grep -q "läuft unverändert weiter" "$1" && grep -q "Nächster Schritt" "$1"' _ "$WORK/pf.out"
ausgang sha-aaaaaaa; STUB_PREFLIGHT=fail swarm_up "$WORK/pf-dry.out" --tag sha-bbbbbbb --dry-run; rc=$?
pruefe "  --dry-run runs the preflight and fails too" bash -c '[ "$1" != 0 ] && grep -q "service create.*newsletter_preflight.*access preflight" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  and changes nothing" bash -c '! grep -q "stack deploy\|service update\|service scale" "$1" && cmp -s "$2" "$3"' _ "$STUB_LOG" "$U/.env" "$WORK/env-preflight"
ausgang sha-aaaaaaa; STUB_PREFLIGHT=ok swarm_up "$WORK/pf-ok.out" --tag sha-bbbbbbb; rc=$?
pruefe "preflight passes: update runs" gleich "$rc" 0
pruefe "  preflight comes before the migration job" bash -c '[ "$(grep -n "newsletter_preflight\|newsletter_migrate=0" "$1" | head -1 | grep -c preflight)" = 1 ]' _ "$STUB_LOG"
ausgang sha-aaaaaaa sha-9999999
stack_kaputt "$WORK/st-deploy.out" --tag sha-bbbbbbb; rc=$?
pruefe "stack deploy scheitert: Abbruch" nicht gleich "$rc" 0
pruefe "  .env nennt weiter den bisherigen Stand und Vorgänger" stand_ist "$U/.env"
swarm_up "$WORK/st-deploy2.out" --tag sha-bbbbbbb; rc=$?
pruefe "  zweiter Lauf holt das Update nach" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-bbbbbbb "$2" && grep -qx NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa "$2"' _ "$rc" "$U/.env"
ausgang sha-aaaaaaa
STUB_UPDATE=rollback_completed swarm_up "$WORK/st-rollt.out" --tag sha-bbbbbbb; rc=$?
pruefe "Swarm rollt das neue Abbild zurück: Abbruch, .env bleibt" bash -c '[ "$1" != 0 ] && grep -q "zurückgerollt" "$2"' _ "$rc" "$WORK/st-rollt.out"
pruefe "  .env nennt weiter den bisherigen Stand" stand_ist "$U/.env"
pruefe "  nennt den Befehl zum Wiederholen" enthaelt "$WORK/st-rollt.out" "update.sh --tag sha-bbbbbbb"
ausgang sha-aaaaaaa
STUB_MIGRATION="Failed 1 second ago" swarm_up "$WORK/st-mig.out" --tag sha-bbbbbbb; rc=$?
pruefe "Migration scheitert: Abbruch, .env nennt weiter den bisherigen Stand" bash -c '[ "$1" != 0 ]' _ "$rc"
pruefe "  Stand unverändert" stand_ist "$U/.env"
ausgang ""
STUB_ERST=1 stack_kaputt "$WORK/st-erst.out" --tag sha-bbbbbbb; rc=$?
pruefe "erste Einrichtung, stack deploy scheitert: Abbruch" bash -c '[ "$1" != 0 ] && grep -q "Stack nicht angelegt" "$2"' _ "$rc" "$WORK/st-erst.out"
pruefe "  .env merkt sich keinen Stand" stand_ist "$U/.env"
STUB_ERST=1 swarm_up "$WORK/st-erst2.out" --tag sha-bbbbbbb; rc=$?
pruefe "  zweiter Lauf installiert" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-bbbbbbb "$2" && grep -q "^docker stack deploy" "$3"' _ "$rc" "$U/.env" "$STUB_LOG"
ausgang sha-bbbbbbb sha-aaaaaaa
STUB_TAG=sha-aaaaaaa stack_kaputt "$WORK/st-zurueck.out" --rollback; rc=$?
pruefe "Rückweg, stack deploy scheitert: Abbruch" nicht gleich "$rc" 0
pruefe "  .env nennt weiter Stand und Rücksprungziel" stand_ist "$U/.env"
pruefe "  nennt den Befehl zum Wiederholen" enthaelt "$WORK/st-zurueck.out" "update.sh --rollback --tag sha-aaaaaaa"
STUB_TAG=sha-aaaaaaa swarm_up "$WORK/st-zurueck2.out" --rollback; rc=$?
pruefe "  zweiter Lauf geht zurück" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-aaaaaaa "$2" && grep -qx NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-bbbbbbb "$2"' _ "$rc" "$U/.env"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
# Dialog: die Liste steht im selben (einzigen) Bestätigungsdialog, nicht davor
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '0|\n' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=16 SETTINGS_COLS=80 PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup > "$WORK/update-tui.out" 2>&1 </dev/null; rc=$?
pruefe "update im Dialog: Exit 0" gleich "$rc" 0
pruefe "  genau ein Dialog" gleich "$(grep -c '^#[0-9]*:' "$STUB_LOG.wt")" 1
pruefe "  der Dialog enthält die Liste (Breaking) und die Frage" bash -c 'grep -q "Das Mail-Format" "$1" && grep -q "Update ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa -> sha-bbbbbbb" "$1"' _ "$STUB_LOG.wt"
pruefe "  Liste blätterbar (--scrolltext), wenn sie nicht passt" enthaelt "$STUB_LOG.wt" "--scrolltext"
pruefe "  nichts Schon-Laufendes im Dialog" nicht enthaelt "$STUB_LOG.wt" "Schon Laufendes"
# Erstinstallation: Installationswortlaut, kein Entwickler-Changelog, kein Rückweg
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup --yes > "$WORK/update-erst.out" 2>&1 </dev/null; rc=$?
pruefe "Erstinstallation über update.sh: Exit 0" gleich "$rc" 0
pruefe "  spricht von Installation" enthaelt "$WORK/update-erst.out" "Installation"
pruefe "  kein Update-Wortlaut mit Fragezeichen-Tag" bash -c '! grep -q "Update .*:?" "$1"' _ "$WORK/update-erst.out"
pruefe "  kein Rückweg-Wortlaut" nicht enthaelt "$WORK/update-erst.out" "kein Rückweg"
pruefe "  keine Entwickler-Änderungsliste" nicht enthaelt "$WORK/update-erst.out" "Beispieländerung"
pruefe "  nichts von Sicherung (es gibt noch nichts zu sichern)" nicht enthaelt "$WORK/update-erst.out" "--skip-backup"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=\n' >> "$U/.env"
echo "NEWSLETTER_BACKUP_COMMAND=" >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/update-erst2.out" 2>&1 </dev/null; rc=$?
pruefe "Erstinstallation ohne Backup-Befehl (wie aus setup.sh): Exit 0" gleich "$rc" 0
pruefe "  Hinweis passt zur neuen Datenbank" bash -c 'grep -q "Liegen in der Datenbank schon Daten, vorher sichern" "$1" && ! grep -q "von Hand gesichert vorliegen" "$1"' _ "$WORK/update-erst2.out"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/update-nein.out" 2>&1 </dev/null; rc=$?
pruefe "update ohne Eingabe und ohne --yes: bricht ab, ändert nichts" bash -c '[ "$1" != 0 ] && ! grep -q "^NEWSLETTER_IMAGE_TAG=sha-bbbbbbb" "$2"' _ "$rc" "$U/.env"
printf 'NEWSLETTER_BACKUP_COMMAND='"'"'echo gesichert'"'"'\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/update-yes.out" 2>&1 </dev/null; rc=$?
pruefe "update --yes mit Backup-Befehl ohne Eingabe: Exit 0" gleich "$rc" 0
pruefe "  Backup-Befehl lief" enthaelt "$WORK/update-yes.out" "gesichert"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-bbbbbbb\nNEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa\n' >> "$U/.env"; : > "$STUB_LOG"
sed -i.x '/^NEWSLETTER_BACKUP_COMMAND=/d' "$U/.env"; rm -f "$U/.env.x"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/update-gleich.out" 2>&1 </dev/null; rc=$?
pruefe "gleicher Stand ohne --force: nichts zu tun" bash -c '[ "$1" = 0 ] && grep -q -- "--force" "$2" && ! grep -q "stack deploy" "$3"' _ "$rc" "$WORK/update-gleich.out" "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --force --yes > "$WORK/update-force.out" 2>&1 </dev/null; rc=$?
pruefe "  --force: sichert, migriert und rollt trotzdem aus" bash -c '[ "$1" = 0 ] && grep -q newsletter_sicherung "$2" && grep -q "service update .*newsletter_migrate" "$2" && grep -q "stack deploy" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  Rücksprungziel bleibt der Vorgänger" wert_ist "$U/.env" NEWSLETTER_IMAGE_TAG_PREVIOUS sha-aaaaaaa

echo "== update.sh: bevorzugter Node (eigener Dienst, eigener Port)"
# Echter Swarm (Smoke, Schritt 8): ändert sich nur der Platz, bleibt eine erlaubte Instanz stehen; darauf darf --redeploy
# nicht als „neue Instanz“ warten, sondern nur das Ende des Updates abwarten.
pruefe "  --redeploy wartet nur bei Container/Grenzen/Netzen auf neue Instanzen, bei reinem Platz auf das Update-Ende" bash -c '
  f="$1/scripts/swarm-deploy.sh"
  grep -q "^  vorlage_c=.*ContainerSpec.*Resources.*Networks" "$f" && ! grep "^  vorlage_c=" "$f" | grep -q Placement &&
  grep -q "Auch bei neuem Platz: erst weiter, wenn Swarm das Update" "$f"' _ "$U"
node_lauf() { # Datei Zeilen für .env...
  local aus="$1"; shift
  cp "$WORK/env-install" "$U/.env"; printf '%s\n' NEWSLETTER_IMAGE_TAG=sha-aaaaaaa NEWSLETTER_SWARM_PORT=38090 "$@" >> "$U/.env"
  rm -f "$STUB_DIR/pinned"
  : > "$STUB_LOG"
  STUB_TAG=sha-aaaaaaa PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --redeploy --yes > "$aus" 2>&1 </dev/null
}
node_lauf "$WORK/node.out" NEWSLETTER_BEVORZUGTER_NODE=knoten-2; rc=$?
pruefe "mit Node: Exit 0" gleich "$rc" 0
pruefe "  Stack mit dem Zusatz stack.node.yaml (eigener Dienst app-bevorzugt)" grep -q 'stack deploy.*stack.node.yaml' "$STUB_LOG"
pruefe "  keine Kennzeichen an Nodes (keine Vorliebe, feste Bindung)" nicht grep -q 'node update' "$STUB_LOG"
pruefe "  wartet auf beide Dienste, bevor es fertig meldet" bash -c '
  d="$(grep -n "^docker stack deploy" "$1" | tail -1 | cut -d: -f1)"
  tail -n +"$d" "$1" | grep -q "service ps.*newsletter_app-bevorzugt" && tail -n +"$d" "$1" | grep -q "service ps.*newsletter_app$"' _ "$STUB_LOG"
pruefe "  meldet fertig erst danach und nennt beide Ports für den Proxy" bash -c 'grep -q "bereit.*bevorzugt" "$1" && grep -q "38091" "$1" && grep -q "backup" "$1"' _ "$WORK/node.out"
node_lauf "$WORK/node-ohne.out"; rc=$?
pruefe "ohne Node: Exit 0, kein Zusatz, kein zweiter Dienst" bash -c '[ "$1" = 0 ] && ! grep -v "service inspect" "$2" | grep -q "stack.node.yaml\|node update\|app-bevorzugt"' _ "$rc" "$STUB_LOG"
node_lauf "$WORK/node-falsch.out" NEWSLETTER_BEVORZUGTER_NODE=gibtsnicht; rc=$?
pruefe "unbekannter Node: Abbruch mit Erklärung" bash -c '[ "$1" != 0 ] && grep -q "gibtsnicht" "$2" && grep -q "docker node ls" "$2"' _ "$rc" "$WORK/node-falsch.out"
pruefe "  nichts ausgerollt" nicht grep -q 'stack deploy\|service update\|node update' "$STUB_LOG"
node_lauf "$WORK/node-port.out" NEWSLETTER_BEVORZUGTER_NODE=knoten-2 NEWSLETTER_BEVORZUGT_PORT=38090; rc=$?
pruefe "bevorzugter Port gleich allgemeiner Port: Abbruch mit Erklärung" bash -c '[ "$1" != 0 ] && grep -q "NEWSLETTER_BEVORZUGT_PORT" "$2" && grep -q "NEWSLETTER_SWARM_PORT" "$2" && ! grep -q "stack deploy" "$3"' _ "$rc" "$WORK/node-port.out" "$STUB_LOG"
STUB_EIN_NODE=1 node_lauf "$WORK/node-ein.out" NEWSLETTER_BEVORZUGTER_NODE=knoten-2; rc=$?
pruefe "Swarm mit nur einem Node: Abbruch, denn der Ersatz hätte keinen Platz" bash -c '[ "$1" != 0 ] && grep -qi "anderen Node" "$2" && ! grep -q "stack deploy" "$3"' _ "$rc" "$WORK/node-ein.out" "$STUB_LOG"
node_lauf "$WORK/node-trocken.out" NEWSLETTER_BEVORZUGTER_NODE=knoten-2
: > "$STUB_LOG"
STUB_TAG=sha-aaaaaaa PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/node-dry.out" 2>&1 </dev/null; rc=$?
pruefe "--dry-run mit Node: Exit 0, ändert nichts, nennt den Dienst" bash -c '[ "$1" = 0 ] && ! grep -q "^docker stack deploy\|^docker service rm\|node update" "$2" && grep -q "app-bevorzugt" "$3"' _ "$rc" "$STUB_LOG" "$WORK/node-dry.out"
# Rückweg: Node entfernt, der bevorzugte Dienst läuft noch
STUB_BEVORZUGT_DA=1 node_lauf "$WORK/node-zurueck.out"; rc=$?
pruefe "Node entfernt, bevorzugter Dienst vorhanden: Exit 0" gleich "$rc" 0
pruefe "  erst ausrollen ohne --prune, damit der Ersatz bereit ist" bash -c 'z="$(grep "^docker stack deploy" "$1" | head -1)"; [ -n "$z" ] && [[ $z != *--prune* ]]' _ "$STUB_LOG"
pruefe "  dann den bevorzugten Dienst entfernen" bash -c 'a="$(grep -n "^docker stack deploy" "$1" | head -1 | cut -d: -f1)"; r="$(grep -n "^docker service rm newsletter_app-bevorzugt" "$1" | head -1 | cut -d: -f1)"; [ -n "$r" ] && [ "$r" -gt "$a" ]' _ "$STUB_LOG"
pruefe "  sagt, dass der Port aus dem Proxy muss" bash -c 'grep -q "Proxy" "$1" && grep -q "38091" "$1"' _ "$WORK/node-zurueck.out"

# ---------------------------------------------------------------- Datenbank-Angaben
echo "== update.sh: Datenbank-Angaben in der .env"
grep -v '^DB_HOST=' "$WORK/env-install" > "$U/.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"; : > "$STUB_LOG"
STUB_SECRETS="newsletter_database_url newsletter_encryption_key" PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup --yes </dev/null > "$WORK/ohne-host.out" 2>&1; rc=$?
pruefe "ohne DB_HOST: bricht ab und nennt settings.sh" bash -c '[ "$1" != 0 ] && grep -q "DB_HOST fehlt" "$2" && grep -q "settings.sh" "$2"' _ "$rc" "$WORK/ohne-host.out"
pruefe "  auch mit einem alten Secret database_url wird nichts umgestellt, nichts ausgerollt" nicht grep -q 'stack deploy\|service create\|service update\|secret create' "$STUB_LOG"
pruefe "  .env unverändert beim Tag, ohne DB_HOST" bash -c 'grep -qx "NEWSLETTER_IMAGE_TAG=sha-aaaaaaa" "$1" && ! grep -q "^DB_HOST=." "$1"' _ "$U/.env"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-bbbbbbb\nNEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa\n' >> "$U/.env"

# Rückweg-Sperre (Karte C7A6E12A): die Kundenzahl kommt aus dem Migrationsjob mit dem laufenden Abbild
ssperre() { # Kunden Ausgabe
  : > "$STUB_LOG"; cp "$U/.env" "$WORK/ssperre.env"
  STUB_TAG=sha-0000alt STUB_KUNDEN="$1" STUB_OHNE_CID=cid-0000alt STUB_SECRETS="newsletter_encryption_key" PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --rollback --tag sha-0000alt --yes > "$2" 2>&1 </dev/null
}
ssperre 3 "$WORK/ssperre3.out"; rc=$?
pruefe "Swarm Rückweg ohne Kundentrennung bei 3 Kunden: bricht ab" nicht gleich "$rc" 0
pruefe "  nennt Grund und Kundenzahl" bash -c 'grep -q "3 Kunden" "$1" && grep -q "trennt keine Kunden" "$1"' _ "$WORK/ssperre3.out"
pruefe "  nicht ausgerollt, .env unverändert" bash -c '! grep -q "stack deploy" "$1" && cmp -s "$2" "$3"' _ "$STUB_LOG" "$U/.env" "$WORK/ssperre.env"
pruefe "  gezählt mit dem laufenden Abbild" grep -q 'service update.*--image ghcr.io/magicalwig34653/newsletter-rs:sha-bbbbbbb.*newsletter_migrate' "$STUB_LOG"
ssperre "" "$WORK/ssperre0.out"; rc=$?
pruefe "  Kundenzahl nicht feststellbar: bricht ab" bash -c '[ "$1" != 0 ] && grep -q "nicht feststellbar" "$2" && ! grep -q "stack deploy" "$3"' _ "$rc" "$WORK/ssperre0.out" "$STUB_LOG"
ssperre 1 "$WORK/ssperre1.out"; rc=$?
pruefe "Swarm Rückweg ohne Kundentrennung bei 1 Kunden: läuft" bash -c '[ "$1" = 0 ] && grep -q "stack deploy" "$2" && grep -qx "NEWSLETTER_IMAGE_TAG=sha-0000alt" "$3"' _ "$rc" "$STUB_LOG" "$U/.env"
cp "$WORK/ssperre.env" "$U/.env"

# ---------------------------------------------------------------- settings.sh: Datenbank und Geheimnisse
echo "== settings.sh: Datenbank und Geheimnisse"
sett() { PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/settings.sh" --env "$U/.env" "$@" </dev/null; }
rm -f "$STUB_DIR"/secret.*
: > "$STUB_LOG"
sett --set DB_HOST=db2.example.test --set DB_PORT=3310 --set DB_NAME=news2 --set DB_USER=nl2 > "$WORK/set-db.out" 2>&1; rc=$?
pruefe "--set Host, Port, Name, Benutzer: Exit 0" gleich "$rc" 0
pruefe "  gespeichert" bash -c 'grep -qx DB_HOST=db2.example.test "$1" && grep -qx DB_PORT=3310 "$1" && grep -qx DB_NAME=news2 "$1" && grep -qx DB_USER=nl2 "$1"' _ "$U/.env"
printf 'neu geheim/1\n' > "$WORK/neues-pw"
sett --secret-file "DB_PASSWORD=$WORK/neues-pw" > "$WORK/set-pw.out" 2>&1; rc=$?
neu_name="$(sed -n 's/^DB_PASSWORD_SECRET=//p' "$U/.env")"
pruefe "--secret-file DB_PASSWORD: Exit 0, neues Secret in .env" bash -c '[ "$1" = 0 ] && [[ $2 == newsletter_db_password_* ]]' _ "$rc" "$neu_name"
pruefe "  Wert im Secret" gleich "$(cat "$STUB_DIR/secret.$neu_name" 2>/dev/null)" 'neu geheim/1'
pruefe "  Wert nie in Ausgabe, .env oder docker-Argumenten" nicht grep -q 'neu geheim' "$WORK/set-pw.out" "$U/.env" "$STUB_LOG"
sett --secret-file "NEWSLETTER_ENCRYPTION_KEY=$WORK/enc-key-kurz" > "$WORK/set-enc.out" 2>&1; rc=$?
pruefe "  zu kurzer Schlüssel wird abgelehnt" nicht gleich "$rc" 0
pruefe "--set DB_PASSWORD bleibt verboten" bash -c '! "$1" "$2" --env "$3" --set DB_PASSWORD=x >/dev/null 2>&1' _ "$B" "$U/deploy/swarm/settings.sh" "$U/.env"

# ---------------------------------------------------------------- Compose
echo "== Compose-Skripte"
for f in setup settings update admin healthcheck backup restore; do
  pruefe "deploy/compose/$f.sh vorhanden und ausführbar" test -x "$QUELLE/deploy/compose/$f.sh"
done
pruefe "deploy/swarm/admin.sh und healthcheck.sh vorhanden" bash -c 'test -x "$1/deploy/swarm/admin.sh" && test -x "$1/deploy/swarm/healthcheck.sh"' _ "$QUELLE"
pruefe "Proxy-Beispiel vorhanden" test -f "$QUELLE/deploy/proxy/nginx.conf.example"
cat > "$BIN2/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
for a in "$@"; do case "$a" in *:/sicherung) o="${a%:/sicherung}"; case "$*" in *mariadb-dump*) echo "-- MariaDB dump (Stub)" > "$o/database.sql"; (cd "$o" && { sha256sum database.sql 2>/dev/null || shasum -a 256 database.sql; } > SHA256SUMS) ;; esac; echo FERTIG ;; esac; done
case "$*" in
  "info --format"*) echo true ;;
  "compose version"*) echo "Docker Compose version v2" ;;
  *"ps --format"*|*"ps -q"*) echo cid ;;
  *"inspect --format"*) echo "${STUB_GESUND:-healthy}" ;;
  *"image inspect"*) exit 0 ;;
  "create "*) echo "cid-${2##*:}" ;;
  "cp cid-"*":/usr/local/bin/newsletter"*) case "$2" in cid-"${STUB_OHNE_TRENNUNG:-keins}":*) echo alt > "$3" ;; *) echo "x mandant_mitglieder x" > "$3" ;; esac
    tag="${2#cid-}"; case " ${STUB_PREFLIGHT_IMAGES:-} " in *" ${tag%%:*} "*) echo "Die Vorprüfung ist nicht bestanden" >> "$3" ;; esac ;;
  *" run --rm "*"app migrate") [ -z "${STUB_KUNDEN:-}" ] || echo "INFO Vor der Migration: $STUB_KUNDEN Kunden, Kontakte je Status: keine" ;;
esac
if [ "$1" = compose ]; then
  printf 'compose-env tag=%s migrate=%s\n' "${NEWSLETTER_IMAGE_TAG:-}" "${NEWSLETTER_MIGRATE_ON_START:-}" >> "$STUB_LOG"
  case "$*" in
    *" pull "*) echo " Image probe Pulling " >&2; [ "${STUB_COMPOSE_FEHLER:-}" != pull ] || { echo "Netz weg" >&2; exit 1; } ;;
    *" run --rm "*"app access preflight")
      case "${STUB_PREFLIGHT:-ok}" in
        fail) echo " Container probe-app-run-1 Creating " >&2; echo "  Beispielpraxis: 2 innere Listen, 0 nur vorgemerkt"
          echo "Die Umstellung läuft nicht, es wurde nichts geändert."; echo "  - Beispielpraxis: die inneren Listen zu einer zusammenlegen."
          printf '\033[2m2026-01-01T00:00:00Z\033[0m ERROR newsletter: Aborted: Die Vorprüfung ist nicht bestanden.\n' >&2; exit 1 ;;
        vorgemerkt) echo "  - Beispielpraxis: die 3 Vorgemerkten bestätigen lassen oder löschen."
          echo "  - Beispielverein: die eine vorgemerkte Person bestätigen lassen oder löschen."
          echo 'Abbruch: Die Vorprüfung ist nicht bestanden.' >&2; exit 1 ;;
        error) echo "connection refused" >&2; exit 1 ;;
        *) echo "Die Umstellung kann laufen." ;;
      esac ;;
    *" run --rm "*"app migrate") [ "${STUB_COMPOSE_FEHLER:-}" != migrate ] || { echo "preflight failed" >&2; exit 1; } ;;
    *" up -d"*) [ "${STUB_COMPOSE_FEHLER:-}" != up ] || { echo "Port belegt" >&2; exit 1; } ;;
  esac
fi
exit 0
EOF
chmod +x "$BIN2/docker"
CP="$WORK/compose"; projekt "$CP"
cp "$QUELLE/.env.example" "$CP/.env"; chmod 600 "$CP/.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$CP/.env"; sed -i.x '/^NEWSLETTER_IMAGE_TAG=$/d;s/^MARIADB_PASSWORD=.*/MARIADB_PASSWORD=pw1/;s/^MARIADB_ROOT_PASSWORD=.*/MARIADB_ROOT_PASSWORD=pw2/' "$CP/.env"; rm -f "$CP/.env.x"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" --keep 2 > "$WORK/backup.out" 2>&1 </dev/null; rc=$?
pruefe "backup.sh: Exit 0" gleich "$rc" 0
pruefe "  Ordner backups/newsletter-*/ mit database.sql" bash -c 'ls "$1"/backups/newsletter-*/database.sql >/dev/null' _ "$CP"
pruefe "  Modus 700" bash -c 'd=$(ls -d "$1"/backups/newsletter-*/ | head -1); [ "$(stat -c %a "$d" 2>/dev/null || stat -f %Lp "$d")" = 700 ]' _ "$CP"
pruefe "  Passwort nie als Argument an docker" bash -c '! grep -q "pw1\|pw2" "$1"' _ "$STUB_LOG"
for i in 1 2 3; do mkdir "$CP/backups/newsletter-20200101-00000$i"; done
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" --keep 2 > /dev/null 2>&1 </dev/null
pruefe "  --keep 2 räumt ältere weg" gleich "$(ls -d "$CP"/backups/newsletter-* | wc -l | tr -d ' ')" 2
pruefe ".env.example leaves the retention to its default" nicht grep -q 'NEWSLETTER_BACKUP_KEEP' "$QUELLE/.env.example"
# An .env from before that change still carries the line and keeps working.
cp "$CP/.env" "$WORK/env.before-keep"; echo NEWSLETTER_BACKUP_KEEP=1 >> "$CP/.env"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" > /dev/null 2>&1 </dev/null
pruefe "NEWSLETTER_BACKUP_KEEP from .env limits the backups" gleich "$(ls -d "$CP"/backups/newsletter-* | wc -l | tr -d ' ')" 1
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" --keep 2 > /dev/null 2>&1 </dev/null
pruefe "  --keep wins over .env" gleich "$(ls -d "$CP"/backups/newsletter-* | wc -l | tr -d ' ')" 2
pruefe "  settings.sh stores it" "$B" "$CP/deploy/swarm/settings.sh" --env "$CP/.env" --set NEWSLETTER_BACKUP_KEEP=5
pruefe "  settings.sh rejects 0" nicht "$B" "$CP/deploy/swarm/settings.sh" --env "$CP/.env" --set NEWSLETTER_BACKUP_KEEP=0
cp "$WORK/env.before-keep" "$CP/.env"
pruefe "  settings.sh adds it to an .env without the line" "$B" "$CP/deploy/swarm/settings.sh" --env "$CP/.env" --set NEWSLETTER_BACKUP_KEEP=7
pruefe "  and the line is there" grep -qx 'NEWSLETTER_BACKUP_KEEP=7' "$CP/.env"
for i in $(seq -w 1 15); do mkdir -p "$CP/backups/newsletter-20200102-0000$i"; done
cp "$WORK/env.before-keep" "$CP/.env"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" > /dev/null 2>&1 </dev/null
pruefe "without the line 14 backups stay" gleich "$(ls -d "$CP"/backups/newsletter-* | wc -l | tr -d ' ')" 14
BK="$(ls -d "$CP"/backups/newsletter-* | tail -1)"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/restore.sh" "$BK" > "$WORK/restore.out" 2>&1 </dev/null; rc=$?
pruefe "restore.sh ohne Bestätigung und ohne Terminal: bricht ab" nicht gleich "$rc" 0
pruefe "  rührt die Datenbank nicht an" nicht grep -q '/sicherung' "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/restore.sh" "$BK" --yes > "$WORK/restore2.out" 2>&1 </dev/null; rc=$?
pruefe "restore.sh --yes: Exit 0" gleich "$rc" 0
pruefe "  spielt in db ein" grep -q '/sicherung' "$STUB_LOG"
pruefe "  hält die App vorher an" grep -q 'stop app' "$STUB_LOG"
pruefe "  und startet sie danach" grep -q 'up -d app\|start app' "$STUB_LOG"
pruefe "  fehlende Datei: Fehler" bash -c '! PATH="$1:$PATH" "$2" "$3" "$4/gibt-es-nicht.sql.gz" --yes' _ "$BIN2" "$B" "$CP/deploy/compose/restore.sh" "$WORK"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --tag sha-bbbbbbb --dry-run > "$WORK/cupdate.out" 2>&1; rc=$?
pruefe "compose update.sh --dry-run: Exit 0" gleich "$rc" 0
pruefe "  .env unverändert (Tag)" wert_ist "$CP/.env" NEWSLETTER_IMAGE_TAG sha-aaaaaaa
pruefe "  kein docker up im Trockenlauf" nicht grep -q 'up -d' "$STUB_LOG"
: > "$STUB_LOG"
printf 'j\n' | PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --tag sha-bbbbbbb --skip-backup > "$WORK/cupdate2.out" 2>&1; rc=$?
pruefe "compose update.sh mit einer Bestätigung: Exit 0" gleich "$rc" 0
pruefe "  Tag gesetzt, Vorgänger gemerkt" bash -c 'grep -qx "NEWSLETTER_IMAGE_TAG=sha-bbbbbbb" "$1" && grep -qx "NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa" "$1"' _ "$CP/.env"
pruefe "  zieht das Abbild und startet" bash -c 'grep -q "pull" "$1" && grep -q "up -d" "$1"' _ "$STUB_LOG"
pruefe "  genau eine Frage" gleich "$(grep -c '\[j/N\]' "$WORK/cupdate2.out")" 1
pruefe "  migrates before it replaces the app" bash -c '[ "$(grep -n "app migrate\| up -d" "$1" | head -1 | grep -c "app migrate")" = 1 ]' _ "$STUB_LOG"
cp "$CP/.env" "$WORK/env-before-migrate"; : > "$STUB_LOG"
STUB_COMPOSE_FEHLER=migrate PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --tag sha-ddddddd --skip-backup --yes > "$WORK/cmigrate.out" 2>&1; rc=$?
pruefe "failed migration: update stops" nicht gleich "$rc" 0
pruefe "  the running app is not replaced" nicht grep -q ' up -d' "$STUB_LOG"
pruefe "  .env keeps the running tag" cmp -s "$CP/.env" "$WORK/env-before-migrate"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --rollback --yes --skip-backup > "$WORK/crollback.out" 2>&1; rc=$?
pruefe "compose update.sh --rollback: Exit 0, Tag zurück" bash -c '[ "$1" = 0 ] && grep -qx "NEWSLETTER_IMAGE_TAG=sha-aaaaaaa" "$2"' _ "$rc" "$CP/.env"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --tag sha-ccccccc --skip-backup --yes --no-pull > "$WORK/cnopull.out" 2>&1; rc=$?
pruefe "compose update.sh --no-pull (lokales Abbild): Exit 0" gleich "$rc" 0
pruefe "  zieht nicht, startet aber" bash -c '! grep -q "pull" "$1" && grep -q "up -d" "$1"' _ "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --rollback --yes --skip-backup --no-pull > /dev/null 2>&1
# Rückweg-Sperre (Karte C7A6E12A): Abbild ohne Kundentrennung nur bei genau einem Kunden
csperre() { # Kunden Ziel-ohne-Trennung Ausgabe
  : > "$STUB_LOG"; cp "$CP/.env" "$WORK/csperre.env"
  STUB_KUNDEN="$1" STUB_OHNE_TRENNUNG="$2" PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --rollback --tag sha-0000alt --yes > "$3" 2>&1 </dev/null
}
csperre 2 sha-0000alt "$WORK/csperre2.out"; rc=$?
pruefe "compose Rückweg ohne Kundentrennung bei 2 Kunden: bricht ab" nicht gleich "$rc" 0
pruefe "  nennt Grund und Kundenzahl" bash -c 'grep -q "2 Kunden" "$1" && grep -q "trennt keine Kunden" "$1"' _ "$WORK/csperre2.out"
pruefe "  nichts geändert" bash -c 'cmp -s "$1" "$2" && ! grep -q "up -d" "$3"' _ "$CP/.env" "$WORK/csperre.env" "$STUB_LOG"
csperre "" sha-0000alt "$WORK/csperre0.out"; rc=$?
pruefe "  Kundenzahl nicht feststellbar: bricht ab" bash -c '[ "$1" != 0 ] && grep -q "nicht feststellbar" "$2" && cmp -s "$3" "$4"' _ "$rc" "$WORK/csperre0.out" "$CP/.env" "$WORK/csperre.env"
csperre 1 sha-0000alt "$WORK/csperre1.out"; rc=$?
pruefe "compose Rückweg ohne Kundentrennung bei 1 Kunden: läuft" bash -c '[ "$1" = 0 ] && grep -qx "NEWSLETTER_IMAGE_TAG=sha-0000alt" "$2"' _ "$rc" "$CP/.env"
cp "$WORK/csperre.env" "$CP/.env"
csperre 2 keins "$WORK/csperre-neu.out"; rc=$?
pruefe "compose Rückweg auf Abbild mit Kundentrennung: läuft ohne zu zählen" bash -c '[ "$1" = 0 ] && ! grep -q "app migrate" "$2"' _ "$rc" "$STUB_LOG"
cp "$WORK/csperre.env" "$CP/.env"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/admin.sh" anlegen --email verwalter@example.test --name "Verwalter Beispiel" > "$WORK/cadmin.out" 2>&1; rc=$?
pruefe "compose admin.sh anlegen: Exit 0" gleich "$rc" 0
pruefe "  ruft benutzer anlegen im App-Container" grep -q 'exec.* app .*newsletter benutzer anlegen --email verwalter@example.test' "$STUB_LOG"
pruefe "admin.sh ohne Adresse: Fehler" bash -c '! PATH="$1:$PATH" "$2" "$3" anlegen' _ "$BIN2" "$B" "$CP/deploy/compose/admin.sh"
pruefe "compose settings.sh --check" "$B" "$CP/deploy/compose/settings.sh" --env "$CP/.env" --check
pruefe "compose settings.sh --set" "$B" "$CP/deploy/compose/settings.sh" --env "$CP/.env" --set NEWSLETTER_SWARM_PORT=38102

# Gesundheitsprüfung mit Version gegen einen kleinen Testserver
PORT="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
python3 -I - "$PORT" > /dev/null 2>&1 <<'PY' &
import http.server, socketserver, sys
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        ok = self.path in ("/health", "/ready")
        self.send_response(200 if ok else 404); self.send_header("Content-Type", "application/json"); self.end_headers()
        self.wfile.write(b'{"status":"ok","version":"9.8.7"}' if ok else b"{}")
    def log_message(self, *a): pass
class S(http.server.HTTPServer):
    def server_bind(self): socketserver.TCPServer.server_bind(self)  # ohne Namensauflösung: die dauert auf manchen Rechnern länger als der sleep
S(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
SERVER=$!; sleep 1
"$B" "$CP/deploy/compose/healthcheck.sh" --url "http://127.0.0.1:$PORT" > "$WORK/health.out" 2>&1; rc=$?
pruefe "healthcheck.sh: Exit 0 bei gesunder App" gleich "$rc" 0
pruefe "  nennt die Version" enthaelt "$WORK/health.out" "9.8.7"
"$B" "$CP/deploy/compose/healthcheck.sh" --url "http://127.0.0.1:1" > "$WORK/health2.out" 2>&1; rc=$?
pruefe "healthcheck.sh: Exit 1 ohne Antwort" gleich "$rc" 1
kill "$SERVER" 2>/dev/null; wait "$SERVER" 2>/dev/null

echo "== update.sh: preflight of the new image before anything changes (Compose)"
cp "$CP/.env" "$WORK/env-compose-before-preflight"
cpf() { # output file, arguments...
  local aus="$1"; shift
  cp "$WORK/env-compose-before-preflight" "$CP/.env"; : > "$STUB_LOG"
  STUB_PREFLIGHT_IMAGES="sha-eeeeeee latest" PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" "$@" > "$aus" 2>&1 </dev/null
}
unveraendert() { nicht grep -q "up -d\|app migrate\|mariadb-dump" "$STUB_LOG" && cmp -s "$CP/.env" "$WORK/env-compose-before-preflight"; }
STUB_PREFLIGHT=fail cpf "$WORK/cpf.out" --tag sha-eeeeeee --yes; rc=$?
pruefe "preflight fails: update stops" nicht gleich "$rc" 0
pruefe "  no backup, no migration, app not replaced, .env unchanged" unveraendert
pruefe "  runs with the new image" grep -A1 -q "run --rm .*app access preflight" "$STUB_LOG"
pruefe "  shows the reason, that the old version keeps running and the next step" bash -c 'grep -q "Beispielpraxis: mehr als eine interne Adressliste" "$1" && grep -q "läuft unverändert weiter" "$1" && grep -q "Nächster Schritt" "$1"' _ "$WORK/cpf.out"
pruefe "  without docker progress or log lines" nicht grep -q "Container probe\|Image probe\|Abbruch: Die" "$WORK/cpf.out"
pruefe "  says what the administration cannot do and whom to ask, no program jargon" bash -c 'grep -q "In der Verwaltung lässt sich das nicht ändern" "$1" && grep -q "Nächster Schritt: diese Ausgabe an die Entwicklung weitergeben" "$1" && ! grep -q "innere\|zusammenlegen\|in der Verwaltung klären" "$1"' _ "$WORK/cpf.out"
pruefe "  does not claim that nothing at all changed" bash -c 'grep -q "Am laufenden System wurde nichts geändert" "$1" && ! grep -q "Nichts geändert\|es wurde nichts geändert" "$1"' _ "$WORK/cpf.out"
STUB_PREFLIGHT=vorgemerkt cpf "$WORK/cpf-pre.out" --tag sha-eeeeeee --yes; rc=$?
pruefe "preregistered people: update stops and says where to find them" bash -c '[ "$1" != 0 ] && grep -q "Beispielpraxis: 3 vorgemerkte Personen" "$2" && grep -q "Beispielverein: 1 vorgemerkte Person " "$2" && grep -q "Seite „Empfänger“, Filter „Status: Kein Newsletter“" "$2"' _ "$rc" "$WORK/cpf-pre.out"
pruefe "  next step is to clear them, not to ask for help" bash -c 'grep -q "Nächster Schritt: die vorgemerkten Personen bestätigen lassen oder löschen" "$1" && ! grep -q "Entwicklung" "$1"' _ "$WORK/cpf-pre.out"
pruefe "  nothing changed" unveraendert
STUB_PREFLIGHT=fail cpf "$WORK/cpf-dry.out" --tag sha-eeeeeee --dry-run; rc=$?
pruefe "  --dry-run runs the preflight and fails too" bash -c '[ "$1" != 0 ] && grep -q "app access preflight" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  and changes nothing" unveraendert
STUB_PREFLIGHT=ok cpf "$WORK/cpf-dry-ok.out" --tag sha-eeeeeee --dry-run; rc=$?
pruefe "--dry-run with a passing preflight: Exit 0, nothing changed" bash -c '[ "$1" = 0 ] && grep -q "Die Umstellung kann laufen" "$2"' _ "$rc" "$WORK/cpf-dry-ok.out"
pruefe "  and changes nothing" unveraendert
STUB_PREFLIGHT=fail cpf "$WORK/cpf-latest.out" --dry-run; rc=$?
pruefe "--dry-run without --tag checks the image behind latest" bash -c '[ "$1" != 0 ] && grep -q "compose-env tag=latest" "$2"' _ "$rc" "$STUB_LOG"
STUB_PREFLIGHT=error cpf "$WORK/cpf-error.out" --tag sha-eeeeeee --yes; rc=$?
pruefe "preflight cannot run (database down): update stops" bash -c '[ "$1" != 0 ] && grep -q "connection refused" "$2" && grep -q "ließ sich nicht ausführen" "$2"' _ "$rc" "$WORK/cpf-error.out"
pruefe "  nothing changed" unveraendert
STUB_PREFLIGHT=ok cpf "$WORK/cpf-ok.out" --tag sha-eeeeeee --yes --skip-backup; rc=$?
pruefe "preflight passes: update runs" gleich "$rc" 0
pruefe "  preflight comes before migration and start" bash -c '[ "$(grep -n "access preflight\|app migrate\| up -d" "$1" | head -1 | grep -c "access preflight")" = 1 ]' _ "$STUB_LOG"
echo "NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-eeeeeee" >> "$WORK/env-compose-before-preflight"
STUB_PREFLIGHT=fail cpf "$WORK/cpf-again.out" --tag sha-eeeeeee --yes --skip-backup; rc=$?
pruefe "back to a version that already ran here (after a rollback): no preflight" bash -c '[ "$1" = 0 ] && ! grep -q "access preflight" "$2"' _ "$rc" "$STUB_LOG"

# ---------------------------------------------------------------- Einrichtung: wenige Fragen, ohne Absender
echo "== setup.sh: Fragen"
FQ="$WORK/fragen"; projekt "$FQ"
cat > "$WORK/bin/docker" <<'EOF2'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "info --format") echo true ;;
  "secret inspect") exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "compose version") echo v2 ;;
esac
exit 0
EOF2
rm -f "$STUB_DIR"/secret.*; : > "$STUB_LOG"
printf 'newsletter.example.test\ndb.example.test\n\n\n\ndbpw\n\nj\nj\n' | NEWSLETTER_UI=zeile "$B" "$FQ/deploy/swarm/setup.sh" --no-deploy > "$WORK/fragen.out" 2>&1; rc=$?
pruefe "Fragen im Zeilenmodus (3 Themen, Verwalter leer): Exit 0" gleich "$rc" 0
pruefe "  fragt weder Absender noch Postausgang" nicht grep -qi 'Absendername\|Absenderadresse\|Postausgang (SMTP' "$WORK/fragen.out"
pruefe "  Adresse bekommt https://" wert_ist "$FQ/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  Datenbank-Secret mit dem Passwort" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" dbpw
pruefe "  Schlüssel-Secret angelegt (32 Byte), kein SMTP-Secret" bash -c '[ "$(openssl base64 -d -A < "$1/secret.newsletter_encryption_key" | wc -c | tr -d " ")" = 32 ] && [ ! -e "$1/secret.newsletter_smtp_pass" ]' _ "$STUB_DIR"
# The database dialog asks for port, schema and user; vor dem Anlegen 'select 1'.
cat > "$WORK/bin/docker" <<'EOF2'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "info --format") echo true ;;
  "secret inspect") for s in ${STUB_SECRETS:-}; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "run --rm") if [ -n "${STUB_DB_FEHLER:-}" ] || [ "${MYSQL_PWD:-}" = falsch ]; then echo "ERROR 1045 (28000): Access denied for user 'newsletter'" >&2; exit 1; fi; printf '%s' "${MYSQL_PWD:-}" > "$STUB_DIR/mysql_pwd" ;;
  "ps -q") echo "${STUB_PS:-}" ;;
  "node ls") for n in ${STUB_NODES:-}; do case " ${STUB_NODES_DOWN:-} " in *" $n "*) echo "$n|Down|" ;; *) echo "$n|Ready|" ;; esac; done ;;
  "node inspect") for n in ${STUB_NODES:-}; do [ "$n" = "${@: -1}" ] && { echo "$n"; exit 0; }; done; exit 1 ;;
  "service inspect")
    case "$*" in
      *Image*) echo "ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa@sha256:abc" ;;
      *'.Env'*) printf 'DB_HOST=db.example.test\nDB_PASSWORD_FILE=/run/secrets/db_password\n' ;;
      *SecretName*) printf 'newsletter_db_password db_password\nnewsletter_encryption_key encryption_key\n' ;;
    esac ;;
  "service ps") echo "${STUB_JOB:-Complete 1 second ago}" ;;
  "service logs") printf '%s\n' "${STUB_JOB_LOG:-Einrichtungslink: https://newsletter.example.test/admin/setup?t=abc}" ;;
  "compose version") echo v2 ;;
esac
exit 0
EOF2
db_lauf() { # Name -> neuer Projektordner DB, Log und Secrets leer
  DB="$WORK/db-$1"; projekt "$DB"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/mysql_pwd"; : > "$STUB_LOG"
}
db_setup() { "$B" "$DB/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --no-deploy "$@" </dev/null; }

db_lauf fragen
printf 'newsletter.example.test\ndb.example.test\n3307\nnl_db\nnl_user\ndbpw\n\nj\nj\n' |
  NEWSLETTER_UI=zeile "$B" "$DB/deploy/swarm/setup.sh" --no-deploy > "$WORK/db-fragen.out" 2>&1; rc=$?
pruefe "Datenbank abgefragt (Port, Name, Benutzer): Exit 0" gleich "$rc" 0
for kv in DB_PORT=3307 DB_NAME=nl_db DB_USER=nl_user DB_PASSWORD_SECRET=newsletter_db_password; do
  pruefe "  .env: $kv" wert_ist "$DB/.env" "${kv%%=*}" "${kv#*=}"
done
pruefe "  Passwort im automatisch benannten Secret" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" dbpw
pruefe "  'select 1' im Wegwerf-Container mit diesen Angaben" \
  grep -qE 'docker run --rm .*mariadb:12\.3 mariadb .*-h db\.example\.test -P 3307 -u nl_user -N -e select 1 nl_db' "$STUB_LOG"
pruefe "  Passwort an die Prüfung über MYSQL_PWD, nie als Argument" bash -c '[ "$(cat "$1")" = dbpw ] && ! grep -q dbpw "$2"' _ "$STUB_DIR/mysql_pwd" "$STUB_LOG"
pruefe "  Prüfung vor dem ersten Anlegen" bash -c '[ "$(grep -nm1 "^docker run" "$1" | cut -d: -f1)" -lt "$(grep -nm1 "secret create" "$1" | cut -d: -f1)" ]' _ "$STUB_LOG"
pruefe "  meldet die Anmeldung" enthaelt "$WORK/db-fragen.out" "Anmeldung erfolgreich"

db_lauf falsch
STUB_DB_FEHLER=1 db_setup --db-password-file "$WORK/db-pw" > "$WORK/db-falsch.out" 2>&1; rc=$?
pruefe "falsches Passwort mit --yes: bricht ab" nicht gleich "$rc" 0
pruefe "  nennt die Ursachen und --skip-checks" bash -c 'grep -q "Anmeldung fehlgeschlagen" "$1" && grep -q -- "--skip-checks" "$1"' _ "$WORK/db-falsch.out"
pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1" ] && ! grep -q "secret create" "$2"' _ "$DB/.env" "$STUB_LOG"

db_lauf ueberspringen
STUB_DB_FEHLER=1 db_setup --db-password-file "$WORK/db-pw" --skip-checks > "$WORK/db-skip.out" 2>&1; rc=$?
pruefe "--skip-checks: Exit 0 ohne Prüf-Container" bash -c '[ "$1" = 0 ] && ! grep -q "^docker run" "$2"' _ "$rc" "$STUB_LOG"

db_lauf trotzdem
printf 'newsletter.example.test\ndb.example.test\n\n\n\ndbpw\n\nj\nn\n' |
  STUB_DB_FEHLER=1 NEWSLETTER_UI=zeile "$B" "$DB/deploy/swarm/setup.sh" --no-deploy > "$WORK/db-nein.out" 2>&1; rc=$?
pruefe "falsches Passwort im Dialog: 'Trotzdem fortfahren?' nein bricht ab" \
  bash -c '[ "$1" != 0 ] && grep -q "Trotzdem fortfahren" "$2" && [ ! -e "$3" ]' _ "$rc" "$WORK/db-nein.out" "$DB/.env"

db_lauf vorhanden
STUB_SECRETS=newsletter_db_password db_setup > "$WORK/db-da.out" 2>&1; rc=$?
pruefe "vorhandenes DB-Secret bleibt (wie Todolino): Exit 0" gleich "$rc" 0
pruefe "  sagt es und überspringt den Anmeldetest ohne Passwort" bash -c 'grep -q "bleibt unverändert" "$1" && grep -q "Anmeldetest übersprungen" "$1" && ! grep -q "secret create newsletter_db_password" "$2"' _ "$WORK/db-da.out" "$STUB_LOG"

db_lauf name
db_setup --db-password-file "$WORK/db-pw" --db-password-secret eigenes_secret > "$WORK/db-name.out" 2>&1; rc=$?
pruefe "--db-password-secret: Secret und .env" bash -c '[ "$1" = 0 ] && [ -e "$2/secret.eigenes_secret" ] && grep -qx DB_PASSWORD_SECRET=eigenes_secret "$3"' _ "$rc" "$STUB_DIR" "$DB/.env"

pruefe "setup.sh: der Datenbank-Schritt erwähnt kein TLS" \
  bash -c 'grep -q "^db_angabe DB_HOST" "$1" && ! sed -n "/^db_angabe DB_HOST/,/^db_secret_stand$/p" "$1" | grep -q TLS' _ "$QUELLE/deploy/swarm/setup.sh"

# Übersicht wie im Formular-Backend: vor dem Anlegen alle Angaben auf einen Blick, Auswahl ändert eine (Karte EF49591A).
tui_setup() { # Projektordner-Name, Skript (swarm|compose), Antworten wie "Code|Eingabe"...
  local name="$1" art="$2" pfad="$PATH"; shift 2
  UE="$WORK/ue-$name"; projekt "$UE"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/wt.n" "$STUB_LOG.wt"
  printf '%s\n' "$@" > "$STUB_DIR/wt.skript"
  [ "$art" != compose ] || pfad="$BIN2:$PATH"
  NEWSLETTER_UI=tui SETTINGS_ROWS=30 SETTINGS_COLS=100 PATH="$pfad" timeout 60 "$B" "$UE/deploy/$art/setup.sh" --no-deploy > "$WORK/ue-$name.out" 2>&1 </dev/null
}
FRAGEN=('0|' '0|newsletter.example.test' '0|db.example.test' '0|3306' '0|newsletter' '0|newsletter' '0|dbpw' '0|')

tui_setup aendern swarm "${FRAGEN[@]}" '0|DB-Host' '0|db2.example.test' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: Server dort ändern, weiter: Exit 0" gleich "$rc" 0
pruefe "  Menü zeigt die Angaben" bash -c 'grep -F "[--menu]" "$1" | head -1 | grep -qF "[DB-Host] [db.example.test]"' _ "$STUB_LOG.wt"
pruefe "  .env hat den geänderten Server" wert_ist "$UE/.env" DB_HOST db2.example.test
pruefe "  Passwort nie als Argument eines Dialogs" nicht enthaelt "$STUB_LOG.wt" dbpw

tui_setup abbruch swarm "${FRAGEN[@]}" '1|'; rc=$?
pruefe "Übersicht: Abbrechen bricht ab" nicht gleich "$rc" 0
pruefe "  nichts angelegt" bash -c '[ ! -e "$1" ] && ! grep -q "secret create" "$2" && grep -q "nichts angelegt" "$3"' _ "$UE/.env" "$STUB_LOG" "$WORK/ue-abbruch.out"

tui_setup zurueck swarm "${FRAGEN[@]}" '0|DB-Port' '1|' '0|DB-Port' '0|99999' '0|' '0|3310' '0|DB-Passwort' '0|' '0|' '0|neupw' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: Abbrechen im Feld behält den Wert, ungültig fragt erneut: Exit 0" gleich "$rc" 0
pruefe "  Port geändert" wert_ist "$UE/.env" DB_PORT 3310
pruefe "  neues Passwort im Secret" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" neupw

export STUB_SECRETS=newsletter_db_password
tui_setup secret swarm "${FRAGEN[@]:0:6}" '0|' '0|DB-Passwort' '0|' '0|Weiter' '1|' '0|'; rc=$?
pruefe "An vorhandenes Secret wird ohne neue Passwortfrage angeknüpft" gleich "$rc" 0
pruefe "  bestehendes Secret bleibt, Name erscheint in keinem Eingabefeld" \
  bash -c 'grep -F "[--menu]" "$1" | tail -1 | grep -qF "[DB-Passwort] [vorhandenes Secret bleibt]" && ! grep -Eq "DB-Secret|\[--passwordbox\]" "$1" && [ ! -e "$2/secret.newsletter_db_password" ]' _ "$STUB_LOG.wt" "$STUB_DIR"
unset STUB_SECRETS

tui_setup tippfehler compose '0|' '0|newsletter.example.test' '0|verwalter-ohne-at' '0|' '0|verwalter@example.test' '0|Weiter' '0|'; rc=$?
pruefe "Tippfehler in der E-Mail: fragt erneut statt abzubrechen" gleich "$rc" 0

tui_setup compose compose '0|' '0|newsletter.example.test' '0|' '0|Adresse' '0|kein gültiger name' '0|' '0|news.example.test' '0|Zugang' '0|chef@example.test' '0|Weiter' '0|'; rc=$?
pruefe "compose Übersicht: Adresse und Zugang ändern: Exit 0" gleich "$rc" 0
pruefe "  neue Adresse in .env" wert_ist "$UE/.env" NEWSLETTER_PUBLIC_URL https://news.example.test
pruefe "  Menü ohne Datenbank, Zugang erst 'später', dann die Adresse" bash -c \
  'grep -F "[--menu]" "$1" | head -1 | grep -qF "[Zugang] [später anlegen]" && grep -F "[--menu]" "$1" | tail -1 | grep -qF "[chef@example.test]" && ! grep -F "[--menu]" "$1" | grep -qF "[DB-Host]"' _ "$STUB_LOG.wt"

# Abnahme f-01531e08: fehlgeschlagene Datenbankprüfung im Dialog erklärt sich und lässt korrigieren (B1, B2).
FALSCH=("${FRAGEN[@]}"); FALSCH[6]='0|falsch'
tui_setup dbkorrektur swarm "${FALSCH[@]}" '0|Weiter' '0|' '0|Ändern' '0|DB-Passwort' '0|richtig' '0|Weiter' '0|'; rc=$?
pruefe "DB-Prüfung schlägt fehl: ändern, erneut geprüft: Exit 0" gleich "$rc" 0
pruefe "  Dialog nennt Grund und was zu prüfen ist" bash -c \
  'z="$(cat "$1")"; [[ $z == *"Anmeldung an der Datenbank ist fehlgeschlagen"*"Access denied"*"Passwort"*"[Trotzdem]"* ]]' _ "$STUB_LOG.wt"
pruefe "  korrigiertes Passwort im Secret" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" richtig
pruefe "  zweimal geprüft, nur einmal gefragt" bash -c '[ "$(grep -c "^docker run --rm" "$1")" = 2 ] && [ "$(grep -c "auf Erreichbarkeit prüfen" "$2")" = 1 ]' _ "$STUB_LOG" "$STUB_LOG.wt"
tui_setup dbabbruch swarm "${FALSCH[@]}" '0|Weiter' '0|' '1|'; rc=$?
pruefe "DB-Prüfung schlägt fehl: Abbrechen legt nichts an" bash -c '[ "$1" != 0 ] && [ ! -e "$2" ] && ! grep -q "secret create" "$3"' _ "$rc" "$UE/.env" "$STUB_LOG"
pruefe "  Abbruch ohne 'Fehler:'" bash -c 'grep -q "Abgebrochen, nichts angelegt" "$1" && ! grep -q "Fehler:" "$1"' _ "$WORK/ue-dbabbruch.out"
tui_setup dbtrotzdem swarm "${FALSCH[@]}" '0|Weiter' '0|' '0|Trotzdem' '0|'; rc=$?
pruefe "DB-Prüfung schlägt fehl: Trotzdem legt an" bash -c '[ "$1" = 0 ] && [ -e "$2" ]' _ "$rc" "$UE/.env"
pruefe "  Titel und Ursache auf Deutsch" bash -c 'grep -q "Datenbankprüfung fehlgeschlagen" "$1" && grep -q "Benutzer oder DB-Passwort werden abgelehnt" "$1"' _ "$STUB_LOG.wt"
# B4: Trockenlauf aus der Übersicht wie im Menü des Formular-Backends.
tui_setup trocken swarm "${FRAGEN[@]}" '0|Trockenlauf' '0|' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: Trockenlauf anzeigen, dann anlegen: Exit 0" gleich "$rc" 0
pruefe "  zeigt, was angelegt würde, ohne Passwort" bash -c \
  'cat "$1"/textbox.* > "$1/tl"; grep -q "docker secret create newsletter_db_password" "$1/tl" && grep -q "db.example.test" "$1/tl" && ! grep -q dbpw "$1/tl"' _ "$STUB_DIR"
pruefe "  ohne Zwischenschritte, mit dem, was folgt" bash -c \
  '! grep -qE "Verbindungsprüfung|fertig \(Trockenlauf|Update vom alten Stand" "$1/tl" && grep -q "Nach „Weiter“" "$1/tl" && grep -q "Tab wechselt" "$1/tl"' _ "$STUB_DIR"
pruefe "  jedes Secret nur einmal angelegt (Trockenlauf legt nichts an)" gleich "$(grep -c "secret create newsletter_db_password" "$STUB_LOG")" 1
rm -f "$STUB_DIR"/textbox.*
tui_setup trockencompose compose '0|' '0|newsletter.example.test' '0|' '0|Trockenlauf' '0|' '1|'; rc=$?
pruefe "compose Übersicht: Trockenlauf anzeigen, nichts angelegt" bash -c 'grep -q "schreiben (Modus 0600)" "$1"/textbox.* && ! grep -qE "Update vom alten Stand|Env-Datei:" "$1"/textbox.* && [ ! -e "$2" ]' _ "$STUB_DIR" "$UE/.env"
rm -f "$STUB_DIR"/textbox.*

# Rückfall ohne whiptail und dialog: PATH aus Verweisen auf alle Werkzeuge außer diesen beiden.
OHNE="$WORK/ohne-dialog"; mkdir -p "$OHNE"
for d in /bin /usr/bin "$(dirname "$(command -v openssl)")"; do for f in "$d"/*; do
  case "${f##*/}" in whiptail|dialog|docker) ;; *) ln -sf "$f" "$OHNE/${f##*/}" ;; esac
done; done
ln -sf "$WORK/bin/docker" "$OHNE/docker"
pruefe "ohne-dialog-PATH: weder whiptail noch dialog" bash -c '! PATH="$1" "$2" -c "command -v whiptail || command -v dialog"' _ "$OHNE" "$B"
OW="$WORK/ohne-whiptail"; projekt "$OW"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
printf 'newsletter.example.test\ndb.example.test\n\n\n\ndbpw\n\nj\nj\n' |
  NEWSLETTER_UI=tui PATH="$OHNE" "$B" "$OW/deploy/swarm/setup.sh" --no-deploy > "$WORK/ow.out" 2>&1; rc=$?
pruefe "setup.sh ohne whiptail: Zeilenfragen, Exit 0" gleich "$rc" 0
pruefe "  kein Fehler, keine Übersicht" nicht grep -qi 'Fehler\|command not found\|Übersicht' "$WORK/ow.out"
pruefe "  .env und Passwort-Secret angelegt" bash -c '[ -e "$1" ] && [ "$(cat "$2/secret.newsletter_db_password")" = dbpw ]' _ "$OW/.env" "$STUB_DIR"
printf 'newsletter.example.test\nohne-at\nchef@example.test\nj\n' > "$WORK/ow-zeilen"
OWC="$WORK/ohne-whiptail-compose"; projekt "$OWC"; : > "$STUB_LOG"
NEWSLETTER_UI=tui PATH="$BIN2:$OHNE" "$B" "$OWC/deploy/compose/setup.sh" --no-deploy > "$WORK/owc.out" 2>&1 < "$WORK/ow-zeilen"; rc=$?
pruefe "compose setup.sh ohne whiptail, mit Tippfehler: Exit 0" gleich "$rc" 0

# Nicht interaktiv: bisherige Optionen bleiben, --domain neu; ohne Terminal und ohne --yes bricht es ab.
NF="$WORK/ohne-tty"; projekt "$NF"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
"$B" "$NF/deploy/swarm/setup.sh" "$@" --no-deploy > "$WORK/ohne-tty.out" 2>&1 </dev/null; rc=$?
pruefe "ohne Terminal und ohne --yes: bricht ab mit Hinweis" bash -c '[ "$1" != 0 ] && grep -q -- "--yes" "$2"' _ "$rc" "$WORK/ohne-tty.out"
"$B" "$NF/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --db-password-file "$WORK/db-pw" --no-deploy > "$WORK/domain.out" 2>&1 </dev/null; rc=$?
pruefe "--yes --domain nur mit Domain und Datenbank: Exit 0" gleich "$rc" 0
pruefe "  https://<domain>" wert_ist "$NF/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test

echo "== compose update.sh: der gemerkte Stand ändert sich erst nach Erfolg"
CF="$WORK/compose-fehler"; projekt "$CF"
ausgang_c() { # IMAGE_TAG [VORGAENGER]
  cp "$CP/.env" "$CF/.env"; sed -i.x '/^NEWSLETTER_IMAGE_TAG/d;/^NEWSLETTER_MIGRATE_ON_START=/d' "$CF/.env"; rm -f "$CF/.env.x"
  [ -z "$1" ] || printf 'NEWSLETTER_IMAGE_TAG=%s\n' "$1" >> "$CF/.env"
  [ -z "${2:-}" ] || printf 'NEWSLETTER_IMAGE_TAG_PREVIOUS=%s\n' "$2" >> "$CF/.env"
  stand "$CF/.env" > "$WORK/stand.vorher"; : > "$STUB_LOG"
}
upc() { # Ausgabedatei Argumente...
  local aus="$1"; shift
  PATH="$BIN2:$PATH" timeout 60 "$B" "$CF/deploy/compose/update.sh" "$@" --skip-backup --yes > "$aus" 2>&1 </dev/null
}
for schritt in pull up; do
  ausgang_c sha-aaaaaaa sha-9999999
  STUB_COMPOSE_FEHLER=$schritt upc "$WORK/cf-$schritt.out" --tag sha-bbbbbbb; rc=$?
  pruefe "compose $schritt scheitert: Abbruch" nicht gleich "$rc" 0
  pruefe "  .env nennt weiter den bisherigen Stand und Vorgänger" stand_ist "$CF/.env"
  pruefe "  sagt, was zu tun ist" enthaelt "$WORK/cf-$schritt.out" "erneut ausführen"
  : > "$STUB_LOG"; upc "$WORK/cf-$schritt-2.out" --tag sha-bbbbbbb; rc=$?
  pruefe "  zweiter Lauf holt das Update nach" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-bbbbbbb "$2" && grep -qx NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa "$2"' _ "$rc" "$CF/.env"
  pruefe "  compose bekommt dabei den neuen Stand" bash -c 'grep -q "compose-env tag=sha-bbbbbbb" "$1" && grep -q " pull app" "$1" && grep -q " up -d" "$1"' _ "$STUB_LOG"
done
ausgang_c ""
STUB_COMPOSE_FEHLER=up upc "$WORK/cf-erst.out" --tag sha-bbbbbbb; rc=$?
pruefe "compose erste Installation scheitert: .env merkt sich keinen Stand" bash -c '[ "$1" != 0 ] && ! grep -q "^NEWSLETTER_IMAGE_TAG=." "$2"' _ "$rc" "$CF/.env"
upc "$WORK/cf-erst2.out" --tag sha-bbbbbbb; rc=$?
pruefe "  zweiter Lauf installiert" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-bbbbbbb "$2"' _ "$rc" "$CF/.env"
ausgang_c sha-bbbbbbb sha-aaaaaaa
STUB_COMPOSE_FEHLER=up upc "$WORK/cf-zurueck.out" --rollback; rc=$?
pruefe "compose Rückweg, up scheitert: Stand, Rücksprungziel und Migrationen unverändert" bash -c '[ "$1" != 0 ]' _ "$rc"
pruefe "  .env unverändert" stand_ist "$CF/.env"
: > "$STUB_LOG"; upc "$WORK/cf-zurueck2.out" --rollback; rc=$?
pruefe "  zweiter Lauf geht zurück, Migrationen aus" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=sha-aaaaaaa "$2" && grep -qx NEWSLETTER_MIGRATE_ON_START=aus "$2" && grep -q "compose-env tag=sha-aaaaaaa migrate=aus" "$3"' _ "$rc" "$CF/.env" "$STUB_LOG"
# Läuft der neue Container, meldet aber nicht bereit, ist er trotzdem der laufende Stand: --rollback muss auf den alten führen.
mkdir -p "$WORK/ohne-warten"; printf '#!/bin/sh\nexit 0\n' > "$WORK/ohne-warten/sleep"; chmod +x "$WORK/ohne-warten/sleep"
ausgang_c sha-aaaaaaa
STUB_GESUND=unhealthy PATH="$WORK/ohne-warten:$PATH" upc "$WORK/cf-krank.out" --tag sha-bbbbbbb; rc=$?
pruefe "compose neuer Container nicht bereit: Abbruch" nicht gleich "$rc" 0
pruefe "  .env nennt den laufenden neuen Stand, Rückweg auf den alten" bash -c 'grep -qx NEWSLETTER_IMAGE_TAG=sha-bbbbbbb "$1" && grep -qx NEWSLETTER_IMAGE_TAG_PREVIOUS=sha-aaaaaaa "$1"' _ "$CF/.env"
# Compose-Einrichtung
CS="$WORK/compose-setup"; projekt "$CS"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CS/deploy/compose/setup.sh" --yes --domain newsletter.example.test --no-deploy > "$WORK/cs.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh --yes: Exit 0" gleich "$rc" 0
pruefe "  .env Modus 600" gleich "$(modus "$CS/.env" 2>/dev/null)" 600
pruefe "  Datenbank-Passwörter erzeugt (32+ Zeichen)" bash -c '[ "$(sed -n "s/^MARIADB_PASSWORD=//p" "$1" | wc -c)" -gt 32 ] && [ "$(sed -n "s/^MARIADB_ROOT_PASSWORD=//p" "$1" | wc -c)" -gt 32 ]' _ "$CS/.env"
pruefe "  Passwörter nie in der Ausgabe" bash -c '! grep -q "$(sed -n "s/^MARIADB_PASSWORD=//p" "$1")" "$2"' _ "$CS/.env" "$WORK/cs.out"
pruefe "  Adresse und Schlüssel (32 Byte)" bash -c 'grep -qx "NEWSLETTER_PUBLIC_URL=https://newsletter.example.test" "$1" && [ "$(sed -n "s/^NEWSLETTER_ENCRYPTION_KEY=//p" "$1" | openssl base64 -d -A | wc -c | tr -d " ")" = 32 ]' _ "$CS/.env"
pruefe "  compose settings.sh --check in Ordnung" "$B" "$CS/deploy/compose/settings.sh" --env "$CS/.env" --check
pruefe "  zweiter Lauf: bricht ab, .env bleibt" bash -c 'cp "$2" "$2.k"; ! PATH="$1:$PATH" "$3" "$4" --yes --domain x.example.test --no-deploy </dev/null && cmp -s "$2" "$2.k"' _ "$BIN2" "$CS/.env" "$B" "$CS/deploy/compose/setup.sh"
# Update einer Compose-Installation aus der Zeit vor der Mailserver-Verwaltung: Schlüssel einmal anlegen, nie ersetzen;
# der Rückweg startet das alte Abbild ohne Migrationen, das nächste Update schaltet sie wieder ein.
CK="$WORK/compose-schluessel"; projekt "$CK"
grep -v '^NEWSLETTER_ENCRYPTION_KEY=' "$CP/.env" | grep -v '^NEWSLETTER_IMAGE_TAG' > "$CK/.env"; chmod 600 "$CK/.env"; echo 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa' >> "$CK/.env"
PATH="$BIN2:$PATH" "$B" "$CK/deploy/compose/update.sh" --tag sha-bbbbbbb --dry-run > "$WORK/ck-trocken.out" 2>&1 </dev/null
pruefe "compose update.sh --dry-run ohne Schlüssel: legt keinen an" bash -c '! grep -q "^NEWSLETTER_ENCRYPTION_KEY=" "$1"' _ "$CK/.env"
PATH="$BIN2:$PATH" "$B" "$CK/deploy/compose/update.sh" --tag sha-bbbbbbb --skip-backup --yes > "$WORK/ck.out" 2>&1 </dev/null; rc=$?
pruefe "compose update.sh vom alten Stand: Exit 0" gleich "$rc" 0
pruefe "  Schlüssel angelegt (32 Byte Base64)" bash -c '[ "$(sed -n "s/^NEWSLETTER_ENCRYPTION_KEY=//p" "$1" | openssl base64 -d -A | wc -c | tr -d " ")" = 32 ]' _ "$CK/.env"
schluessel="$(grep '^NEWSLETTER_ENCRYPTION_KEY=' "$CK/.env" || true)"
pruefe "  Schlüssel nicht in der Ausgabe" bash -c '! grep -qF "${2#*=}" "$1"' _ "$WORK/ck.out" "$schluessel"
PATH="$BIN2:$PATH" "$B" "$CK/deploy/compose/update.sh" --rollback --yes --skip-backup > "$WORK/ck-zurueck.out" 2>&1 </dev/null; rc=$?
pruefe "compose Rückweg: Exit 0, Migrationen aus" bash -c '[ "$1" = 0 ] && grep -qx "NEWSLETTER_MIGRATE_ON_START=aus" "$2"' _ "$rc" "$CK/.env"
PATH="$BIN2:$PATH" "$B" "$CK/deploy/compose/update.sh" --tag sha-ccccccc --skip-backup --yes > "$WORK/ck-vor.out" 2>&1 </dev/null; rc=$?
pruefe "compose Update danach: Migrationen wieder an, Schlüssel unverändert" bash -c '[ "$1" = 0 ] && grep -qx "NEWSLETTER_MIGRATE_ON_START=an" "$2" && grep -qxF "$3" "$2"' _ "$rc" "$CK/.env" "$schluessel"
CZ="$WORK/compose-start"; projekt "$CZ"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CZ/deploy/compose/setup.sh" --yes --domain newsletter.example.test --tag sha-aaaaaaa --admin-email verwalter@example.test > "$WORK/cz.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh mit Start und Verwalter: Exit 0" gleich "$rc" 0
pruefe "  Tag gesetzt" wert_ist "$CZ/.env" NEWSLETTER_IMAGE_TAG sha-aaaaaaa
pruefe "  startet mit up -d" grep -q 'up -d' "$STUB_LOG"
pruefe "  legt den Verwalter an" grep -q 'benutzer anlegen --email verwalter@example.test --name Verwalter' "$STUB_LOG"
pruefe "  Erstinstallation: nichts von Sicherung" nicht enthaelt "$WORK/cz.out" "--skip-backup"
pruefe "  Erstinstallation: startet die App, ersetzt nichts" bash -c 'grep -q "App starten" "$1" && ! grep -q "Unterbrechung" "$1"' _ "$WORK/cz.out"
CM="$WORK/compose-mailpit"; projekt "$CM"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CM/deploy/compose/setup.sh" --yes --domain newsletter.example.test --smtp-host mailpit --no-deploy > "$WORK/cm.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh --smtp-host: unbekannt (Postausgang steht in der Verwaltung)" bash -c '[ "$1" != 0 ] && grep -q "unbekannte Option" "$2" && [ ! -e "$3" ]' _ "$rc" "$WORK/cm.out" "$CM/.env"
CL="$WORK/compose-zeile"; projekt "$CL"; : > "$STUB_LOG"
printf 'newsletter.example.test\n\nj\n' | NEWSLETTER_UI=zeile PATH="$BIN2:$PATH" "$B" "$CL/deploy/compose/setup.sh" --no-deploy > "$WORK/cl.out" 2>&1; rc=$?
pruefe "compose setup.sh Zeilenmodus: zwei Fragen, kein Postausgang" bash -c '[ "$1" = 0 ] && ! grep -q "Postausgang (SMTP" "$2"' _ "$rc" "$WORK/cl.out"
CLB="$WORK/compose-line-backup"; projekt "$CLB"; mkdir -p "$WORK/cron-line"
printf 'newsletter.example.test\n\nj\nj\n' | NEWSLETTER_CRON_DIR="$WORK/cron-line" NEWSLETTER_UI=zeile PATH="$BIN2:$PATH" "$B" "$CLB/deploy/compose/setup.sh" --no-deploy > "$WORK/clb.out" 2>&1; rc=$?
pruefe "compose setup.sh on a server with cron: one more answer installs the daily backup" bash -c '[ "$1" = 0 ] && grep -q "compose-line-backup/.env" "$2"' _ "$rc" "$WORK/cron-line/newsletter-daily-backup"
CP2="$WORK/compose-port"; projekt "$CP2"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP2/deploy/compose/setup.sh" --port 18080 --yes --domain newsletter.example.test --tag sha-aaaaaaa > "$WORK/cp2.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh --port 18080: Exit 0" gleich "$rc" 0
pruefe "  .env hat den Port" grep -qx "NEWSLETTER_PORT=18080" "$CP2/.env"
pruefe "  Proxy-Hinweis nennt 127.0.0.1:18080" enthaelt "$WORK/cp2.out" "127.0.0.1:18080"
# Einrichtung im Dialog: Titel zählen Themen, Teilfragen tragen ihren Teil im Titel; Passwörter einmal
CT="$WORK/compose-tui"; projekt "$CT"; : > "$STUB_LOG"; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|' '0|newsletter.example.test' '0|verwalter@example.test' '0|Weiter' '0|' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=30 SETTINGS_COLS=100 PATH="$BIN2:$PATH" "$B" "$CT/deploy/compose/setup.sh" --no-deploy > "$WORK/ct.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh im Dialog: Exit 0" gleich "$rc" 0
pruefe "  Titel '1 von 2' und '2 von 2'" bash -c 'grep -q "1 von 2" "$1" && grep -q "2 von 2" "$1"' _ "$STUB_LOG.wt"
pruefe "  Wortlaut: erste Person mit Zugang" enthaelt "$STUB_LOG.wt" "erste Person mit Zugang"
pruefe "  nirgends 'Verwalter' als Rolle in den Masken" nicht enthaelt "$STUB_LOG.wt" "ersten Verwalters"
# Einstellungen (Compose): kein Swarm-Begriff, Einzahl
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_MODE=compose SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > /dev/null 2>&1 </dev/null
pruefe "Compose-Einstellungen: kein 'Abbild und Stack'" nicht enthaelt "$STUB_LOG.wt" "Abbild und Stack"
pruefe "  kein '(1 Einträge)'" nicht enthaelt "$STUB_LOG.wt" "(1 Einträge)"

# ---------------------------------------------------------------- Swarm: eigener Dienst und eigener Port auf dem bevorzugten Node
echo "== Stack-Dateien: bevorzugter Node (Abnahme f-74f4b880, Vorbild Todolino stack.pinned.yaml)"
SY="$QUELLE/deploy/swarm/stack.yaml"; SNY="$QUELLE/deploy/swarm/stack.node.yaml"
pruefe "stack.node.yaml: eigener Dienst app-bevorzugt" grep -q '^  app-bevorzugt:' "$SNY"
pruefe "  fest auf dem Node (node.hostname ==)" grep -q 'node.hostname == \${NEWSLETTER_BEVORZUGTER_NODE' "$SNY"
pruefe "  eigener Port, Standard 38091" grep -q 'published: \${NEWSLETTER_BEVORZUGT_PORT:-38091}' "$SNY"
pruefe "  eigene Zahl Replikas, Standard 1" grep -q 'replicas: \${NEWSLETTER_BEVORZUGT_REPLICAS:-1}' "$SNY"
pruefe "  der allgemeine Dienst app meidet den Node (node.hostname !=)" grep -q 'node.hostname != \${NEWSLETTER_BEVORZUGTER_NODE' "$SNY"
pruefe "  kein Wächter, kein Docker-Socket, keine Vorliebe (außerhalb von Kommentaren)" bash -c '! grep -v "^[[:space:]]*#" "$1" | grep -qi "waechter\|docker.sock\|preferences\|labels"' _ "$SNY"
pruefe "stack.yaml: allgemeiner Dienst bleibt wie heute (Port NEWSLETTER_SWARM_PORT, Replikas NEWSLETTER_REPLICAS)" bash -c 'grep -q "published: \${NEWSLETTER_SWARM_PORT:-38090}" "$1" && grep -q "replicas: \${NEWSLETTER_REPLICAS:-1}" "$1"' _ "$SY"
dienst_block() { # Datei Dienst Von Bis -> Zeilen ohne Kommentare
  awk -v d="$2" -v von="$3" -v bis="$4" '
    $0 ~ "^  " d ":$" { im = 1; next }
    im && /^  [a-z-]+:$/ { exit }
    im && $0 ~ von { an = 1 }
    im && $0 ~ bis { an = 0 }
    an { print }' "$1" | grep -v '^[[:space:]]*#'
}
pruefe "Umgebung und Secrets von app-bevorzugt wie in app (kein Auseinanderlaufen)" bash -c '
  [ -n "$(sed -n 1p <<<"$2")" ] && [ "$2" = "$3" ]' _ x "$(dienst_block "$SY" app '^    environment:' '^    networks:')" "$(dienst_block "$SNY" app-bevorzugt '^    environment:' '^    networks:')"
pruefe "Healthcheck von app-bevorzugt wie in app" bash -c '[ -n "$1" ] && [ "$1" = "$2" ]' _ "$(dienst_block "$SY" app '^    healthcheck:' '^    deploy:')" "$(dienst_block "$SNY" app-bevorzugt '^    healthcheck:' '^    deploy:')"
pruefe "Abbild von app-bevorzugt wie in app" bash -c '[ -n "$1" ] && [ "$1" = "$2" ]' _ "$(dienst_block "$SY" app '^    image:' '^    environment:')" "$(dienst_block "$SNY" app-bevorzugt '^    image:' '^    environment:')"
pruefe "Update-, Rückroll-, Neustart-Regeln und Grenzen von app-bevorzugt wie in app" bash -c '[ -n "$1" ] && [ "$1" = "$2" ]' _ "$(dienst_block "$SY" app '^      update_config:' '^NIE$')" "$(dienst_block "$SNY" app-bevorzugt '^      update_config:' '^NIE$')"

echo "== Proxy-Beispiel: bevorzugter Port zuerst, allgemeiner als backup"
NGX="$QUELLE/deploy/proxy/nginx.conf.example"
STANDARD() { awk -F'\t' -v k="$1" '$1 == k { print $4 }' "$QUELLE"/deploy/swarm/config-{registry,extra}.tsv; }
pruefe "upstream mit dem bevorzugten Port als erstem Server" bash -c 'awk "/^upstream /,/^}/" "$1" | grep -E "^[[:space:]]*server " | head -1 | grep -q "127.0.0.1:$2 "' _ "$NGX" "$(STANDARD NEWSLETTER_BEVORZUGT_PORT)"
pruefe "  allgemeiner Port nur als backup" bash -c 'awk "/^upstream /,/^}/" "$1" | grep -E "^[[:space:]]*server " | grep -q "127.0.0.1:$2 .*backup"' _ "$NGX" "$(STANDARD NEWSLETTER_SWARM_PORT)"
pruefe "  Zahlen stimmen mit den Standardwerten der Tabelle überein" bash -c '[ "$1" = 38091 ] && [ "$2" = 38090 ]' _ "$(STANDARD NEWSLETTER_BEVORZUGT_PORT)" "$(STANDARD NEWSLETTER_SWARM_PORT)"
pruefe "  Wechsel zum Ersatz bei Ausfall (proxy_next_upstream, max_fails)" bash -c 'grep -q "proxy_next_upstream" "$1" && grep -q "max_fails" "$1"' _ "$NGX"
pruefe "  jeder proxy_pass geht auf den upstream" bash -c 'n="$(grep -E "^[^#]*proxy_pass" "$1" | wc -l)"; [ "$n" -ge 2 ] && ! grep -E "^[^#]*proxy_pass" "$1" | grep -q "127.0.0.1"' _ "$NGX"
pruefe "  Ratelimit für die Anmeldung bleibt" grep -q 'limit_req_zone' "$NGX"
pruefe "  sagt, was bei Compose und ohne bevorzugten Node gilt" bash -c 'grep -q "Compose" "$1" && grep -q "ohne bevorzugten Node" "$1"' _ "$NGX"

echo "== setup.sh: bevorzugter Node und Replikas"
pruefe "--help nennt Node, Replikas und Port" bash -c 'h="$("$1" "$2" --help)"; for o in --preferred-node --replicas --preferred-replicas --preferred-port; do grep -q -- "$o" <<<"$h" || exit 1; done' _ "$B" "$H/deploy/swarm/setup.sh"
SN="$WORK/setup-node"; projekt "$SN"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
cat > "$SN/deploy/swarm/update.sh" <<'EOF'
#!/usr/bin/env bash
printf 'update.sh %s\n' "$*" >> "$STUB_LOG"
EOF
chmod +x "$SN/deploy/swarm/update.sh"
STUB_NODES="knoten-1 knoten-2" "$B" "$SN/deploy/swarm/setup.sh" "${EINGABE[@]}" --preferred-node knoten-2 --preferred-port 38095 --replicas 2 --preferred-replicas 3 > "$WORK/setup-node.out" 2>&1; rc=$?
pruefe "setup.sh mit Node, Port und Replikas: Exit 0" gleich "$rc" 0
for kv in NEWSLETTER_BEVORZUGTER_NODE=knoten-2 NEWSLETTER_BEVORZUGT_PORT=38095 NEWSLETTER_REPLICAS=2 NEWSLETTER_BEVORZUGT_REPLICAS=3; do
  pruefe "  .env: $kv" wert_ist "$SN/.env" "${kv%%=*}" "${kv#*=}"
done
pruefe "  Übersicht nennt Node und beide Ports" bash -c 'grep -q "knoten-2" "$1" && grep -q "38095" "$1" && grep -q "38091" "$1"' _ "$WORK/setup-node.out"
pruefe "  Hinweis zum Proxy: bevorzugter Port zuerst, allgemeiner als backup" bash -c 'grep -q "127.0.0.1:38095" "$1" && grep -q "backup" "$1" && grep -q "127.0.0.1:38091" "$1"' _ "$WORK/setup-node.out"
pruefe "  settings.sh --check: neue .env in Ordnung" env STUB_NODES="knoten-1 knoten-2" "$B" "$SN/deploy/swarm/settings.sh" --env "$SN/.env" --check
SN2="$WORK/setup-node2"; projekt "$SN2"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
cp "$SN/deploy/swarm/update.sh" "$SN2/deploy/swarm/update.sh"
STUB_NODES="knoten-1 knoten-2" "$B" "$SN2/deploy/swarm/setup.sh" "${EINGABE[@]}" --preferred-node gibtsnicht --preferred-port 38095 > "$WORK/setup-node2.out" 2>&1; rc=$?
pruefe "setup.sh mit unbekanntem Node: bricht ab, nennt die Nodes, legt nichts an" bash -c '[ "$1" != 0 ] && grep -q "gibtsnicht" "$2" && grep -q "knoten-1" "$2" && [ ! -e "$3/.env" ] && ! grep -q "secret create" "$4"' _ "$rc" "$WORK/setup-node2.out" "$SN2" "$STUB_LOG"
STUB_NODES="knoten-1 knoten-2" "$B" "$SN2/deploy/swarm/setup.sh" "${EINGABE[@]}" --preferred-node knoten-2 --preferred-port 38091 --port 38091 > "$WORK/setup-node3.out" 2>&1; rc=$?
pruefe "setup.sh mit gleichem Port für beide Dienste: bricht ab" bash -c '[ "$1" != 0 ] && grep -q "NEWSLETTER_BEVORZUGT_PORT" "$2" && [ ! -e "$3/.env" ]' _ "$rc" "$WORK/setup-node3.out" "$SN2"
STUB_NODES="knoten-1 knoten-2" "$B" "$SN2/deploy/swarm/setup.sh" "${EINGABE[@]}" --preferred-node knoten-2 --preferred-port 38095 --dry-run > "$WORK/setup-node4.out" 2>&1; rc=$?
pruefe "setup.sh --dry-run mit Node: zeigt die Werte, legt nichts an" bash -c '[ "$1" = 0 ] && grep -q "NEWSLETTER_BEVORZUGTER_NODE" "$2" && [ ! -e "$3/.env" ]' _ "$rc" "$WORK/setup-node4.out" "$SN2"
FRAGEN_N=("${FRAGEN[@]}")
STUB_NODES="knoten-1 knoten-2" tui_setup node swarm "${FRAGEN_N[@]}" '0|Node' '0|knoten-2' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: Node aus der Liste wählen: Exit 0" gleich "$rc" 0
pruefe "  Übersicht hat eine Zeile Node (vorher 'keiner')" bash -c 'grep -F "[--menu]" "$1" | head -1 | grep -qF "[Node] [keiner"' _ "$STUB_LOG.wt"
pruefe "  Auswahl zeigt die vorhandenen Nodes samt Hinweis zum Proxy" bash -c 'tr "\n" " " < "$1" | grep -F "[--menu]" | grep -F "[knoten-1]" | grep -F "[knoten-2]" | grep -q "backup"' _ "$STUB_LOG.wt"
pruefe "  .env hat den gewählten Node" wert_ist "$UE/.env" NEWSLETTER_BEVORZUGTER_NODE knoten-2
pruefe "  Übersicht danach: Node knoten-2" bash -c 'grep -F "[--menu]" "$1" | tail -1 | grep -qF "[Node] [knoten-2"' _ "$STUB_LOG.wt"
STUB_NODES="knoten-1 knoten-2" tui_setup replikas swarm "${FRAGEN_N[@]}" '0|Replikas' '0|2' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: Replikas ändern: Exit 0" gleich "$rc" 0
pruefe "  .env hat die Zahl" wert_ist "$UE/.env" NEWSLETTER_REPLICAS 2

echo "== admin.sh (Swarm): von jedem Manager aus, auch wenn die App auf einem anderen Node läuft"
AD="$WORK/admin"; projekt "$AD"; cp "$WORK/env-install" "$AD/.env"; : > "$STUB_LOG"
STUB_PS=abc123 "$B" "$AD/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef > "$WORK/admin1.out" 2>&1; rc=$?
pruefe "Container der App auf diesem Node: docker exec, Exit 0" bash -c '[ "$1" = 0 ] && grep -q "^docker exec abc123 /usr/local/bin/newsletter benutzer anlegen --email chef@example.test --name Chef" "$2" && ! grep -q "service create" "$2"' _ "$rc" "$STUB_LOG"
: > "$STUB_LOG"
STUB_PS="" "$B" "$AD/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef > "$WORK/admin2.out" 2>&1; rc=$?
pruefe "App läuft auf einem anderen Node: Einmal-Dienst auf dem Manager, Exit 0" bash -c '[ "$1" = 0 ] && grep -q "^docker service create" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  übernimmt Abbild, Umgebung und Secrets der App" bash -c 'z="$(grep "^docker service create" "$1")"; [[ $z == *"--env DB_HOST=db.example.test"* && $z == *"source=newsletter_db_password,target=db_password"* && $z == *"ghcr.io/magicalwig34653/newsletter-rs:sha-aaaaaaa"* && $z == *"benutzer anlegen --email chef@example.test --name Chef"* ]]' _ "$STUB_LOG"
pruefe "  zeigt den Einrichtungslink und räumt den Dienst auf" bash -c 'grep -q "Einrichtungslink: https://newsletter.example.test" "$1" && grep -q "^docker service rm newsletter_verwalter" "$2"' _ "$WORK/admin2.out" "$STUB_LOG"
pruefe "  nennt den Link nur einmal" gleich "$(grep -c 'Einrichtungslink: https' "$WORK/admin2.out")" 1
: > "$STUB_LOG"
STUB_PS="" STUB_JOB="Failed 1 second ago" STUB_JOB_LOG="FEHLER Datenbank nicht erreichbar" "$B" "$AD/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef > "$WORK/admin3.out" 2>&1; rc=$?
pruefe "Einmal-Dienst scheitert: Exit ungleich 0 mit der Meldung des Programms, Dienst entfernt" bash -c '[ "$1" != 0 ] && grep -q "Datenbank nicht erreichbar" "$2" && grep -q "^docker service rm newsletter_verwalter" "$3"' _ "$rc" "$WORK/admin3.out" "$STUB_LOG"

rm "$AD/.env"; : > "$STUB_LOG"
STUB_PS=abc123 "$B" "$AD/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef > "$WORK/admin4.out" 2>&1; rc=$?
pruefe "ohne .env: Abbruch mit Meldung statt stillem Ende, kein Verwalter angelegt" bash -c '[ "$1" != 0 ] && grep -q "Fehler:.*\.env fehlt" "$2" && ! grep -q "benutzer anlegen" "$3"' _ "$rc" "$WORK/admin4.out" "$STUB_LOG"
printf 'STACK=alt\nSTACK="kunde-a"\n' > "$AD/.env"; : > "$STUB_LOG"
STUB_PS=abc123 "$B" "$AD/deploy/swarm/admin.sh" anlegen --email chef@example.test --name Chef > "$WORK/admin5.out" 2>&1; rc=$?
pruefe "doppelter Eintrag in .env: der letzte gilt, wie in den anderen Skripten" bash -c '[ "$1" = 0 ] && grep -q "service.name=kunde-a_app" "$2"' _ "$rc" "$STUB_LOG"

echo "== healthcheck.sh (Swarm): beide Dienste, Hinweis auf den Ersatz"
CB="$WORK/curlbin"; mkdir -p "$CB"
cat > "$CB/curl" <<'EOF'
#!/usr/bin/env bash
echo "curl $*" >> "$STUB_LOG"
url="${*: -1}"
for p in ${STUB_CURL_AUS:-}; do [[ $url == *":$p/"* ]] && exit 22; done
echo '{"status":"ok","version":"9.8.7"}'
EOF
chmod +x "$CB/curl"
HC="$WORK/hc"; projekt "$HC"; cp "$WORK/env-install" "$HC/.env"; printf 'NEWSLETTER_SWARM_PORT=38090\n' >> "$HC/.env"
hc() { PATH="$CB:$PATH" "$B" "$HC/deploy/swarm/healthcheck.sh" "$@"; }
: > "$STUB_LOG"; hc > "$WORK/hc1.out" 2>&1; rc=$?
pruefe "ohne bevorzugten Node: Exit 0, nur der allgemeine Port" bash -c '[ "$1" = 0 ] && grep -q ":38091/" "$2" && ! grep -q ":38091" "$2" || true; [ "$1" = 0 ] && ! grep -q "38095\|:38091" "$2"' _ "$rc" "$STUB_LOG"
printf 'NEWSLETTER_BEVORZUGTER_NODE=knoten-2\nNEWSLETTER_BEVORZUGT_PORT=38095\n' >> "$HC/.env"
: > "$STUB_LOG"; STUB_JOB="knoten-2 Running 5 seconds ago" hc > "$WORK/hc2.out" 2>&1; rc=$?
pruefe "mit bevorzugtem Node: Exit 0, beide Ports geprüft" bash -c '[ "$1" = 0 ] && grep -q ":38095/ready" "$2" && grep -q ":38090/ready" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  nennt bevorzugten Dienst und allgemeinen Dienst" bash -c 'grep -qi "bevorzugt" "$1" && grep -qi "allgemein" "$1"' _ "$WORK/hc2.out"
pruefe "  nennt den Node, auf dem die App läuft" bash -c 'grep -q "knoten-2" "$1"' _ "$WORK/hc2.out"
: > "$STUB_LOG"; STUB_CURL_AUS=38095 hc > "$WORK/hc3.out" 2>&1; rc=$?
pruefe "bevorzugter Dienst antwortet nicht: Exit 1 und der Hinweis, dass der Ersatz arbeitet" bash -c '[ "$1" = 1 ] && grep -q "Ersatz" "$2"' _ "$rc" "$WORK/hc3.out"
: > "$STUB_LOG"; STUB_CURL_AUS=38090 hc > "$WORK/hc4.out" 2>&1; rc=$?
pruefe "allgemeiner Dienst antwortet nicht: Exit 1, Ersatz fehlt" bash -c '[ "$1" = 1 ] && grep -qi "kein Ersatz\|Ersatz.*fehlt\|ohne Ersatz" "$2"' _ "$rc" "$WORK/hc4.out"
: > "$STUB_LOG"; hc --url http://127.0.0.1:1234 > "$WORK/hc5.out" 2>&1
pruefe "--url: nur diese Adresse" bash -c '! grep -q "38095\|38090" "$1" && grep -q ":1234/" "$1"' _ "$STUB_LOG"
# Von einem anderen Rechner (und im Smoke): beide Adressen angeben, beide Dienste werden dort geprüft
: > "$STUB_LOG"; hc --url http://allgemein.example.test:1234 --preferred-url http://bevorzugt.example.test:5678 > "$WORK/hc6.out" 2>&1; rc=$?
pruefe "--url mit --preferred-url: beide Adressen geprüft, Exit 0" bash -c '[ "$1" = 0 ] && grep -q "bevorzugt.example.test:5678/ready" "$2" && grep -q "allgemein.example.test:1234/ready" "$2" && ! grep -q "38095" "$2"' _ "$rc" "$STUB_LOG"

echo "== Doku: Entscheidung, Zähler der Anmeldesperre, Abstimmung"
ADR="$QUELLE/docs/entscheidungen.md"
pruefe "ADR: Eintrag zum eigenen Dienst mit eigenem Port" bash -c 'sed -n "/^## 2026-12-14 – Swarm: bevorzugter Node/,/^## 2026-12-1[5-9]\|^## 2026-12-[23]/p" "$1" | grep -q "eigenen Port"' _ "$ADR"
pruefe "  nennt Linos Bestätigung (Kommentar 14.12., 11:20) und die Abstimmung mit 582D19AF" bash -c 'e="$(sed -n "/^## 2026-12-14 – Swarm: bevorzugter Node/,\$p" "$1")"; grep -q "582D19AF" <<<"$e" && grep -q "11:20" <<<"$e"' _ "$ADR"
pruefe "  nennt die verworfene Lösung (Vorliebe mit Wächter) unter Verworfen" bash -c 'sed -n "/^## 2026-12-14 – Swarm: bevorzugter Node/,\$p" "$1" | grep -i "verworfen" | grep -qi "wächter"' _ "$ADR"
pruefe "  der Eintrag aus PR 55 (Vorliebe, Wächter) ist als überholt gekennzeichnet" bash -c 'grep -q "^## 2026-12-14 – Swarm: bevorzugter Node mit Rückfall, Repliken einstellbar.*überholt" "$1" && grep -q "^> \*\*Überholt:\*\*" "$1"' _ "$ADR"
pruefe "BETRIEB.md: Zähler der Anmeldesperre beginnen beim Wechsel auf den Ersatz neu" bash -c 'grep -qi "Wechsel auf den Ersatz" "$1" && grep -qi "neu" "$1"' _ "$QUELLE/docs/BETRIEB.md"
pruefe "lockout.rs: docs name the switch to the standby" grep -qi "standby" "$QUELLE/src/lockout.rs"
pruefe "Konzept 8.2: die vier Variablen" bash -c 'for k in NEWSLETTER_REPLICAS NEWSLETTER_BEVORZUGTER_NODE NEWSLETTER_BEVORZUGT_REPLICAS NEWSLETTER_BEVORZUGT_PORT; do grep -q "^| \`$k\`" "$1" || exit 1; done' _ "$QUELLE/docs/konzept/mehrfach-newsletter.md"


# ---------------------------------------------------------------- Abgleich setup.sh ↔ settings.sh (D1, Karte 582D19AF)
echo "== Abgleich: was setup.sh setzt, lässt sich mit settings.sh ändern"
# Optionen aus dem ersten case-Block von setup.sh: "Optionen VARIABLE" (VARIABLE nur, wenn die Zeile WERT[..] setzt).
setup_optionen() {
  sed -n '/^ *case "\$1" in$/,/^ *esac$/{p;/^ *esac$/q;}' "$1" |
    grep -v 'option_entfallen' | # schreibt nichts: die Verwaltung pflegt den Wert
    sed -n 's/^ *\(-[-a-z|]*\)) *\(WERT\[\([A-Z_]*\)\]\)\{0,1\}.*/\1 \3/p'
}
# Optionen ohne .env-Wert: steuern nur diesen Lauf, oder ein anderes Skript ändert sie.
ohne_env_wert() {
  case "$1" in
    --keep-secrets|--skip-checks|--env-file|--yes|--no-tui|--no-color|--dry-run|--no-deploy|-h) ;;
    --non-interactive|--answers-file|--reconfigure|--swarm-init) ;; # Ablauf; die Werte der Datei heißen wie in .env
    --tag) ;;                        # update.sh --tag
    --admin-email|--admin-name) ;;   # admin.sh
    --db-admin-user|--db-admin-password-file|--firewall|--daily-backup) ;; # einmalig beim Einrichten, nichts davon steht in .env
    *) return 1 ;;
  esac
}
variable_zu() { # Optionen, die setup.sh nicht über WERT[..] setzt
  case "$1" in
    --db-host) echo DB_HOST ;;
    --db-port) echo DB_PORT ;;
    --db-name) echo DB_NAME ;;
    --db-user) echo DB_USER ;;
    --db-password-secret|--db-password-file) echo DB_PASSWORD_SECRET ;;
    --encryption-key-file) echo ENCRYPTION_KEY_SECRET ;;
    --stack) echo STACK ;;
  esac
}
AG="$WORK/abgleich"; projekt "$AG"; cp "$AG/.env.example" "$AG/.env"; chmod 600 "$AG/.env"
for m in swarm compose; do
  SETTINGS_MODE=$m timeout 60 "$B" "$AG/deploy/swarm/settings.sh" --env "$AG/.env" --list > "$WORK/abgleich-$m.list" 2>&1
  pruefe "$m setup.sh: Optionen gefunden" test "$(setup_optionen "$AG/deploy/$m/setup.sh" | wc -l)" -ge 8
  while read -r opt var; do
    opt1="${opt%%|*}"; ohne_env_wert "$opt1" && continue
    var="${var:-$(variable_zu "$opt1")}"
    pruefe "$m setup.sh $opt: settings.sh ändert ${var:-(unbekannt, in variable_zu/ohne_env_wert einordnen)}" \
      grep -q "^${var:-?} " "$WORK/abgleich-$m.list"
  done < <(setup_optionen "$AG/deploy/$m/setup.sh")
done

# Die drei Werte pflegt nur noch die Verwaltung. Alte Aufrufe brechen nicht ab, sagen aber, wo der Wert hingehört.
echo "== setup.sh: Versandbericht, Prüfadressen und Proxy-Netze nur in der Verwaltung"
DREI='NEWSLETTER_REPORT_TO|NEWSLETTER_MCP_TEST_ADDRESSES|NEWSLETTER_TRUSTED_PROXIES'
ALTE=(--report-to pruefer@example.test --test-addresses "pruefer@example.test,zweite@example.test" --trusted-proxies 10.0.0.0/8)
for m in swarm compose; do
  "$B" "$AG/deploy/$m/setup.sh" --help > "$WORK/hilfe-$m.out" 2>&1
  pruefe "$m setup.sh --help bietet die drei Optionen nicht an" nicht grep -qE -- '--(report-to|test-addresses|trusted-proxies)' "$WORK/hilfe-$m.out"
done
ALT1="$WORK/alte-optionen"; projekt "$ALT1"; cp "$I/deploy/swarm/update.sh" "$ALT1/deploy/swarm/update.sh"; : > "$STUB_LOG"
"$B" "$ALT1/deploy/swarm/setup.sh" "${EINGABE[@]}" "${ALTE[@]}" > "$WORK/alte.out" 2>&1 </dev/null; rc=$?
pruefe "swarm setup.sh mit den alten Optionen: Exit 0 (kein Abbruch)" gleich "$rc" 0
pruefe "  schreibt die drei Werte nicht in die .env" nicht grep -qE "^($DREI)=." "$ALT1/.env"
for o in --report-to --test-addresses --trusted-proxies; do
  pruefe "  sagt: $o entfällt, in der Verwaltung pflegen" grep -q -- "$o.*Verwaltung" "$WORK/alte.out"
done
ALT2="$WORK/alte-optionen-compose"; projekt "$ALT2"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$ALT2/deploy/compose/setup.sh" --yes --domain newsletter.example.test --no-deploy "${ALTE[@]}" > "$WORK/alte-c.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh mit den alten Optionen: Exit 0 (kein Abbruch)" gleich "$rc" 0
pruefe "  schreibt die drei Werte nicht in die .env" nicht grep -qE "^($DREI)=." "$ALT2/.env"
for o in --report-to --test-addresses --trusted-proxies; do
  pruefe "  sagt: $o entfällt, in der Verwaltung pflegen" grep -q -- "$o.*Verwaltung" "$WORK/alte-c.out"
done

# Alte Zeilen in einer bestehenden .env stören nicht: die Skripte lassen sie stehen, der Stack reicht sie nicht mehr durch.
echo "== Bestand mit den drei alten Werten in der .env: kein Abbruch, keine Änderung"
drei_zeilen() {
  printf '%s\n' 'NEWSLETTER_REPORT_TO=pruefer@example.test' \
    'NEWSLETTER_MCP_TEST_ADDRESSES="pruefer@example.test,zweite@example.test"' 'NEWSLETTER_TRUSTED_PROXIES=10.0.0.0/8'
}
BS="$WORK/bestand"; projekt "$BS"; cp "$WORK/env-install" "$BS/.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$BS/.env"; drei_zeilen >> "$BS/.env"; cp "$BS/.env" "$WORK/env-bestand"
: > "$STUB_LOG"
"$B" "$BS/deploy/swarm/setup.sh" "${EINGABE[@]}" "${ALTE[@]}" > "$WORK/bestand-setup.out" 2>&1 </dev/null
pruefe "erneutes setup.sh: .env unverändert" cmp -s "$BS/.env" "$WORK/env-bestand"
pruefe "  wegen der vorhandenen .env, nicht wegen der Werte" bash -c 'grep -q "gibt es schon" "$1" && ! grep -q "unbekannte Option" "$1"' _ "$WORK/bestand-setup.out"
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
"$B" "$BS/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/bestand-update.out" 2>&1 </dev/null; rc=$?
pruefe "update.sh --redeploy --dry-run: Exit 0" gleich "$rc" 0
pruefe "  .env unverändert" cmp -s "$BS/.env" "$WORK/env-bestand"
"$B" "$BS/deploy/swarm/settings.sh" --env "$BS/.env" --check > "$WORK/bestand-check.out" 2>&1; rc=$?
pruefe "settings.sh --check: names the old lines as notes (exit 0)" bash -c '[ "$1" = 0 ] && grep -q "^WARNUNG  NEWSLETTER_REPORT_TO: wird nicht mehr gebraucht" "$2"' _ "$rc" "$WORK/bestand-check.out"
for k in NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES; do
  pruefe "  settings.sh --unset $k räumt die Zeile weg" "$B" "$BS/deploy/swarm/settings.sh" --env "$BS/.env" --unset "$k"
done
pruefe "  danach ist --check in Ordnung" "$B" "$BS/deploy/swarm/settings.sh" --env "$BS/.env" --check
BC="$WORK/bestand-compose"; projekt "$BC"; cp "$BC/.env.example" "$BC/.env"; chmod 600 "$BC/.env"
sed -i.x '/^NEWSLETTER_IMAGE_TAG=$/d;s/^MARIADB_PASSWORD=.*/MARIADB_PASSWORD=pw1/;s/^MARIADB_ROOT_PASSWORD=.*/MARIADB_ROOT_PASSWORD=pw2/' "$BC/.env"; rm -f "$BC/.env.x"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$BC/.env"; drei_zeilen >> "$BC/.env"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$BC/deploy/compose/update.sh" --tag sha-bbbbbbb --yes --skip-backup > "$WORK/bestand-c.out" 2>&1 </dev/null; rc=$?
pruefe "compose update.sh auf neuen Stand: Exit 0" gleich "$rc" 0
for k in NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES; do
  pruefe "  $k bleibt unangetastet in .env (settings.sh --unset räumt es weg)" grep -q "^$k=" "$BC/.env"
done
for f in swarm/stack.yaml swarm/stack.node.yaml compose/compose.yaml; do
  for k in NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_TRUSTED_PROXIES; do
    pruefe "$f reicht $k nicht mehr durch" nicht grep -qF "$k:" "$QUELLE/deploy/$f"
  done
done

# ---------------------------------------------------------------- retired .env lines (card EA751D25)
echo "== Retired .env lines: note instead of error, cleanup (menu, --cleanup, update.sh once)"
OLD_LINES=('SMTP_HOST=smtp.example.test' 'SMTP_PASS=streng-geheim' 'NEWSLETTER_REPORT_TO=pruefer@example.test'
  'NEWSLETTER_WEBSITE_KEY=streng-geheim2' 'DATABASE_URL_SECRET=newsletter_database_url' 'RUST_LOG=info')
with_old() { neu; printf '%s\n' "${OLD_LINES[@]}" >> "$E"; }
with_old
st --env "$E" --check > "$WORK/old.out" 2>&1; rc=$?
pruefe "--check with old lines (also old passwords): exit 0" gleich "$rc" 0
pruefe "  no error, no typo wording" nicht grep -qE '^FEHLER|Tippfehler|unbekannt' "$WORK/old.out"
pruefe "  old password never shown" nicht grep -q streng-geheim "$WORK/old.out"
pruefe "--set of another value saves although old lines are there" st --env "$E" --set NEWSLETTER_RELEASE_CHANNEL=rolling
pruefe "  old lines stay until cleaned up" grep -q '^SMTP_HOST=' "$E"
st --env "$E" --list > "$WORK/old.list" 2>&1
pruefe "--list marks them as without effect" grep -q '^SMTP_HOST .*ohne Wirkung' "$WORK/old.list"
echo 'NEWSLETTER_REPLICA=2' >> "$E"
st --env "$E" --check > "$WORK/old.out" 2>&1; rc=$?
pruefe "real typo stays an error" bash -c '[ "$1" = 1 ] && grep -q "^FEHLER   NEWSLETTER_REPLICA: unbekannte Variable" "$2"' _ "$rc" "$WORK/old.out"
neu
for k in SMTP_HOST NEWSLETTER_SIGNUP_HEADING RUST_LOG SMTP_PASS; do
  st --env "$E" --unset "$k" > "$WORK/old.out" 2>&1; rc=$?
  pruefe "--unset $k not in the file: exit 0" gleich "$rc" 0
done
pruefe "--unset of a real typo: still exit 2" bash -c '"$1" "$2" --env "$3" --unset NEWSLETTER_REPLICA; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "absent old name does not abort a call with other actions" st --env "$E" --unset SMTP_HOST --set NEWSLETTER_SWARM_PORT=38105
pruefe "  the other change is saved" wert_ist "$E" NEWSLETTER_SWARM_PORT 38105

with_old
st --env "$E" --cleanup > "$WORK/clean.out" 2>&1; rc=$?
pruefe "--cleanup: exit 0" gleich "$rc" 0
pruefe "  lines commented out" bash -c 'grep -q "^# SMTP_HOST=smtp.example.test" "$1" && grep -q "^# NEWSLETTER_REPORT_TO=" "$1" && grep -q "^# RUST_LOG=info" "$1"' _ "$E"
pruefe "  old passwords removed, not kept as comments" nicht grep -q streng-geheim "$E"
pruefe "  a backup keeps the old state" bash -c 'grep -q "^SMTP_PASS=streng-geheim" "$1".bak.*' _ "$E"
pruefe "  password never printed" nicht grep -q streng-geheim "$WORK/clean.out"
pruefe "  no roll-out needed" enthaelt "$WORK/clean.out" "kein Ausrollen nötig"
st --env "$E" --cleanup > "$WORK/clean.out" 2>&1; rc=$?
pruefe "--cleanup without old lines: exit 0, says so" bash -c '[ "$1" = 0 ] && grep -q "Keine alten Zeilen" "$2"' _ "$rc" "$WORK/clean.out"

# Menu: change the channel and save with old lines present, then clean up with the menu entry.
with_old; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt" "$STUB_DIR"/textbox.*
printf '%s\n' '0|Abbild und Stack' '0|NEWSLETTER_RELEASE_CHANNEL' '0|stable' '1|' '0|Speichern' '0|' '0|' '0|' \
  '0|Alte Zeilen aufräumen' '0|' '0|' '0|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/old-menu.out" 2>&1 </dev/null
pruefe "menu: channel saved with old lines present" wert_ist "$E" NEWSLETTER_RELEASE_CHANNEL stable
pruefe "menu: offers „Alte Zeilen aufräumen“" enthaelt "$STUB_LOG.wt" "[Alte Zeilen aufräumen]"
pruefe "menu: cleanup commented the lines out" bash -c 'grep -q "^# SMTP_HOST=" "$1" && ! grep -q "^SMTP_HOST=" "$1" && ! grep -q streng-geheim "$1"' _ "$E"
pruefe "menu: passwords never shown" bash -c '! grep -q streng-geheim "$1" "$2"/textbox.*' _ "$STUB_LOG.wt" "$STUB_DIR"
pruefe "menu: no shell errors on the terminal" nicht grep -q 'unbound variable' "$WORK/old-menu.out"
pruefe "menu: review says what happens to each old line" bash -c 'cat "$1"/textbox.* > "$1/tl"; grep -q "^  SMTP_HOST: smtp.example.test  ->  Zeile wird auskommentiert$" "$1/tl" && grep -q "^  SMTP_PASS: \*\*\*  ->  Zeile wird gelöscht$" "$1/tl" && ! grep -q "(Default: ," "$1/tl"' _ "$STUB_DIR"
pruefe "menu: channel and cleanup ask for no roll-out" bash -c '! grep -q "Wirksam erst nach dem Ausrollen" "$1"/tl && ! grep -q "alten Werten\|wirksam nach Anwenden" "$2"' _ "$STUB_DIR" "$STUB_LOG.wt"
pruefe "  channel: says update.sh reads it next time" enthaelt "$STUB_LOG.wt" "Kein Ausrollen nötig: update.sh liest die Werte beim nächsten Aufruf."
pruefe "  cleanup: says the lines had no effect" enthaelt "$STUB_LOG.wt" "Kein Ausrollen nötig: Die alten Zeilen wirkten schon nicht mehr."
rm -f "$STUB_DIR"/textbox.* "$STUB_DIR/tl"
pruefe "menu: entry gone once nothing is left" bash -c '! tail -n 1 "$1" | grep -q "Alte Zeilen"' _ "$STUB_LOG.wt"
with_old; cp "$E" "$WORK/old.before"; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Alte Zeilen aufräumen' '0|' '1|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/old-menu.out" 2>&1 </dev/null
pruefe "menu: cleanup declined: file unchanged, nothing left queued" bash -c 'cmp -s "$1" "$2" && ! grep -q "nicht gespeichert" "$3"' _ "$E" "$WORK/old.before" "$STUB_LOG.wt"

# update.sh offers the cleanup once (Swarm and Compose).
OU="$WORK/old-update"; projekt "$OU"
old_update() { # ANSWERS...: run update.sh with a dialog, already on the target tag
  rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' "$@" > "$STUB_DIR/wt.skript"
  NEWSLETTER_UI=tui PATH="$BIN2:$PATH" "$B" "$OU/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/old-update.out" 2>&1 </dev/null
}
ou_env() { cp "$E" "$OU/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-bbbbbbb\n' >> "$OU/.env"; }
with_old; ou_env; old_update '1|'; rc=$?
pruefe "update.sh with old lines: offers the cleanup" bash -c '[ "$1" = 0 ] && grep -q "Alte Zeilen" "$2"' _ "$rc" "$STUB_LOG.wt"
pruefe "  the question says that password lines are deleted" enthaelt "$STUB_LOG.wt" "Passwörtern oder Schlüsseln werden gelöscht"
pruefe "  declined: lines stay" grep -q '^SMTP_HOST=' "$OU/.env"
old_update '1|'
pruefe "  not offered a second time" nicht grep -q 'Alte Zeilen' "$STUB_LOG.wt"
with_old; ou_env; old_update '0|'; rc=$?
pruefe "update.sh: accepted: exit 0, lines commented out" bash -c '[ "$1" = 0 ] && grep -q "^# SMTP_HOST=" "$2/.env" && ! grep -q streng-geheim "$2/.env"' _ "$rc" "$OU"
pruefe "  backup written" bash -c 'ls "$1"/.env.bak.* >/dev/null' _ "$OU"
with_old; ou_env; cp "$OU/.env" "$WORK/old.before"; : > "$STUB_LOG.wt"
PATH="$BIN2:$PATH" "$B" "$OU/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/old-update.out" 2>&1 </dev/null; rc=$?
pruefe "update.sh --yes: exit 0, only a note, file unchanged" bash -c '[ "$1" = 0 ] && grep -q "Alte Zeilen aufräumen" "$2" && cmp -s "$3" "$4"' _ "$rc" "$WORK/old-update.out" "$OU/.env" "$WORK/old.before"
OC="$WORK/old-update-compose"; projekt "$OC"; with_old; cp "$E" "$OC/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-bbbbbbb\n' >> "$OC/.env"
rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '0|\n' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui PATH="$BIN2:$PATH" "$B" "$OC/deploy/compose/update.sh" --tag sha-bbbbbbb > "$WORK/old-update.out" 2>&1 </dev/null; rc=$?
pruefe "compose update.sh: accepted: lines commented out" bash -c '[ "$1" = 0 ] && grep -q "^# SMTP_HOST=" "$2/.env"' _ "$rc" "$OC"

# ---------------------------------------------------------------- Deploy-Sperre
echo "== Deploy-Sperre (update.sh und settings.sh nie gleichzeitig)"
SP="$WORK/sperre"; projekt "$SP"
# eigene Docker-Attrappe, nur für die Sperre: eine Swarm-Config, die sich nur anlegen lässt, wenn es sie nicht gibt;
# das Label holder (wer hält sie) steht in der Datei
SPBIN="$WORK/binsperre"; mkdir -p "$SPBIN"
cat > "$SPBIN/docker" <<'EOF3'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "info --format") echo true ;;
  "config create")
    n="${@: -2:1}"; [ ! -e "$STUB_DIR/config.$n" ] || exit 1
    lab=""; for a in "$@"; do case "$a" in holder=*) lab="${a#holder=}" ;; esac; done
    printf '%s' "$lab" > "$STUB_DIR/config.$n" ;;
  "config inspect") [ -e "$STUB_DIR/config.${@: -1}" ] || exit 1; cat "$STUB_DIR/config.${@: -1}" ;;
  "config rm") [ -e "$STUB_DIR/config.$3" ] || exit 1; rm -f "$STUB_DIR/config.$3" ;;
  *) exit 0 ;;
esac
EOF3
chmod +x "$SPBIN/docker"
SPPATH="$SPBIN:$PATH"; unset SETTINGS_MODE; : > "$STUB_LOG"
SE="$SP/.env"; cp "$SP/.env.example" "$SE"; chmod 600 "$SE"
SPERRE="$STUB_DIR/config.newsletter_deployment-lock"; rm -f "$SPERRE"
printf 'update.sh --redeploy von anna@rechner-eins (PID 4711) seit 2026-12-16 06:00' > "$SPERRE"
vorher="$(cksum < "$SE")"
PATH="$SPPATH" timeout 60 "$B" "$SP/deploy/swarm/update.sh" --env-file "$SE" --redeploy --yes > "$WORK/sperre-update.out" 2>&1; rc=$?
pruefe "update.sh bei gehaltener Sperre: bricht ab (Exit 1)" gleich "$rc" 1
pruefe "  nennt den Halter" enthaelt "$WORK/sperre-update.out" "anna@rechner-eins"
pruefe "  nennt, wie die Sperre bei totem Halter fällt" enthaelt "$WORK/sperre-update.out" "docker config rm newsletter_deployment-lock"
pruefe "  .env unverändert" gleich "$(cksum < "$SE")" "$vorher"
pruefe "  Sperre des anderen bleibt liegen" test -e "$SPERRE"
PATH="$SPPATH" timeout 60 "$B" "$SP/deploy/swarm/settings.sh" --env "$SE" --set NEWSLETTER_REPLICAS=3 > "$WORK/sperre-settings.out" 2>&1; rc=$?
pruefe "settings.sh bei gehaltener Sperre: bricht ab (Exit 1)" gleich "$rc" 1
pruefe "  nennt den Halter" enthaelt "$WORK/sperre-settings.out" "anna@rechner-eins"
pruefe "  .env unverändert" gleich "$(cksum < "$SE")" "$vorher"
pruefe "  keine Sicherungsdatei angelegt" bash -c '! ls "$1".bak.* >/dev/null 2>&1' _ "$SE"
pruefe "  Sperre des anderen bleibt liegen" test -e "$SPERRE"
rm -f "$SPERRE"
PATH="$SPPATH" timeout 60 "$B" "$SP/deploy/swarm/settings.sh" --env "$SE" --set NEWSLETTER_REPLICAS=3 > "$WORK/sperre-frei.out" 2>&1; rc=$?
pruefe "settings.sh bei freier Sperre: speichert (Exit 0)" gleich "$rc" 0
pruefe "  nahm die Sperre und gab sie wieder zurück" bash -c 'grep -q "config create .*newsletter_deployment-lock" "$1" && grep -q "config rm newsletter_deployment-lock" "$1" && [ ! -e "$2" ]' _ "$STUB_LOG" "$SPERRE"
# Menü (Abnahme f-a9172650, Befund 2): gehaltene Sperre darf weder „Gespeichert“ melden noch ausrollen
sperre_menu() { # Protokoll-Name, Zeilen des whiptail-Skripts
  local name="$1"; shift
  cp "$SP/.env.example" "$SE"; chmod 600 "$SE"; rm -f "$SE".bak.* "$STUB_DIR/wt.n" "$STUB_LOG.wt"
  printf 'update.sh --redeploy von anna@rechner-eins (PID 4711) seit 2026-12-16 06:00' > "$SPERRE"
  printf '%s\n' "$@" > "$STUB_DIR/wt.skript"; vorher="$(cksum < "$SE")"
  PATH="$SPPATH" SETTINGS_ROWS=40 SETTINGS_COLS=120 timeout 60 "$B" "$SP/deploy/swarm/settings.sh" --env "$SE" > "$WORK/$name.out" 2>&1 </dev/null
  cp "$STUB_LOG.wt" "$WORK/$name.wt"
}
# Gruppe, Port ändern, zurück; Speichern bzw. Anwenden: Übersicht, Ja, Meldung; Beenden, verwerfen
for weg in Speichern Anwenden; do
  sperre_menu "sperre-$weg" '0|Abbild und Stack' '0|NEWSLETTER_SWARM_PORT' '0|38107' '1|' "0|$weg" '0|' '0|' '0|' '1|' '0|'
  pruefe "Menü $weg bei gehaltener Sperre: meldet 'Nicht gespeichert' mit Halter" bash -c 'm="$(tr "\n" " " < "$1")"; grep -qF "[--title] [Nicht gespeichert]" <<<"$m" && grep -qF "anna@rechner-eins" <<<"$m"' _ "$WORK/sperre-$weg.wt"
  pruefe "  nie 'Gespeichert'" nicht grep -qF '[--title] [Gespeichert]' "$WORK/sperre-$weg.wt"
  pruefe "  bietet kein Ausrollen an" nicht grep -qF '[--title] [Anwenden]' "$WORK/sperre-$weg.wt"
  pruefe "  Änderung bleibt vorgemerkt (Rückfrage beim Beenden)" grep -qF '[--title] [Beenden]' "$WORK/sperre-$weg.wt"
  pruefe "  .env unverändert" gleich "$(cksum < "$SE")" "$vorher"
done
rm -f "$SPERRE"

# Schreibfehler (hier: Projektordner nicht beschreibbar) ist ebenfalls kein „Gespeichert“
if [ "$(id -u)" != 0 ]; then
  cp "$SP/.env.example" "$SE"; chmod 600 "$SE"; rm -f "$SE".bak.*; vorher="$(cksum < "$SE")"
  chmod 500 "$SP"
  PATH="$SPPATH" timeout 60 "$B" "$SP/deploy/swarm/settings.sh" --env "$SE" --set NEWSLETTER_REPLICAS=3 > "$WORK/schreibfehler.out" 2>&1; rc=$?
  chmod 700 "$SP"
  pruefe "Schreibfehler: Exit 1" gleich "$rc" 1
  pruefe "  meldet nicht 'Gespeichert'" nicht grep -q '^Gespeichert' "$WORK/schreibfehler.out"
  pruefe "  .env unverändert, Sperre zurückgegeben" bash -c '[ "$1" = "$2" ] && [ ! -e "$3" ]' _ "$(cksum < "$SE")" "$vorher" "$SPERRE"
fi

# Docker nicht erreichbar (Befund 3): im Swarm-Betrieb Abbruch wie beim Vorbild, nie still ohne Sperre
OFFBIN="$WORK/bindockeraus"; mkdir -p "$OFFBIN"
# zwei Arten: CLI 29 meldet Exit 1; CLI bis 28 meldet bei "docker info" Exit 0 (Server der CI: 28.0.4)
for art in "1:permission denied while trying to connect to the Docker daemon socket" "0:Cannot connect to the Docker daemon at tcp://127.0.0.1:1"; do
  info_rc=${art%%:*} grund=${art#*:}
  cat > "$OFFBIN/docker" <<EOF4
#!/usr/bin/env bash
printf 'docker %s\n' "\$*" >> "\$STUB_LOG"
[ "\$1" != info ] || echo false
echo "$grund" >&2
[ "\$1" != info ] || exit $info_rc
exit 1
EOF4
  chmod +x "$OFFBIN/docker"
  cp "$SP/.env.example" "$SE"; chmod 600 "$SE"; rm -f "$SE".bak.*; vorher="$(cksum < "$SE")"
  for s in "settings.sh --env $SE --set NEWSLETTER_REPLICAS=3" "update.sh --env-file $SE --redeploy --yes"; do
    read -ra cmd <<<"$s"
    PATH="$OFFBIN:$PATH" timeout 60 "$B" "$SP/deploy/swarm/${cmd[0]}" "${cmd[@]:1}" > "$WORK/docker-aus.out" 2>&1; rc=$?
    pruefe "${cmd[0]} ohne erreichbaren Docker (info Exit $info_rc): bricht ab (Exit 1)" gleich "$rc" 1
    pruefe "  nennt den Grund" bash -c 'grep -q "Docker ist nicht erreichbar" "$1" && grep -qF "$2" "$1"' _ "$WORK/docker-aus.out" "$grund"
    pruefe "  .env unverändert, keine Sicherung" bash -c '[ "$1" = "$2" ] && ! ls "$3".bak.* >/dev/null 2>&1' _ "$(cksum < "$SE")" "$vorher" "$SE"
  done
done
PATH="$OFFBIN:$PATH" timeout 60 "$B" "$SP/deploy/compose/settings.sh" --env "$SE" --set NEWSLETTER_REPLICAS=3 > "$WORK/docker-aus-compose.out" 2>&1; rc=$?
pruefe "Compose ohne erreichbaren Docker: speichert weiter (keine Sperre)" gleich "$rc" 0
# Entwicklung: Docker läuft, aber ohne Swarm
printf '#!/usr/bin/env bash\ncase "$1" in info) echo false ;; version) echo 28.0.4 ;; *) exit 1 ;; esac\n' > "$OFFBIN/docker"
PATH="$OFFBIN:$PATH" timeout 60 "$B" "$SP/deploy/swarm/settings.sh" --env "$SE" --set NEWSLETTER_REPLICAS=4 > "$WORK/ohne-swarm.out" 2>&1; rc=$?
pruefe "Entwicklung ohne Swarm: speichert weiter (keine Sperre)" gleich "$rc" 0
pruefe "BETRIEB.md nennt die Sperre und den Befehl zum Entfernen" bash -c 'grep -q "deployment-lock" "$1" && grep -q "docker config rm <STACK>_deployment-lock" "$1"' _ "$QUELLE/docs/BETRIEB.md"

# ---------------------------------------------------------------- Ein Sicherungsweg, Vorlagen-Optionen (Karte 1EC18CA9)
BIN3="$WORK/bin3"; mkdir -p "$BIN3"
cat > "$BIN3/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
# Client-Container: den eingebundenen Ordner füllen, wie es mariadb-dump darin täte
for a in "$@"; do
  case "$a" in type=bind,source=*,target=/sicherung) o="${a#type=bind,source=}"; o="${o%,target=/sicherung}"
    case "$*" in *mariadb-dump*) echo "-- dump" > "$o/database.sql"; (cd "$o" && { sha256sum database.sql 2>/dev/null || shasum -a 256 database.sql; } > SHA256SUMS) ;; esac ;;
  esac
done
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "info --format")
    an=1; [ "${STUB_SWARM:-active}" != inactive ] || [ -e "$STUB_DIR/swarm-an" ] || an=0
    case "$*" in *NodeID*) echo nid2 ;; *LocalNodeState*) [ "$an" = 1 ] && echo active || echo inactive ;; *) [ "$an" = 1 ] && echo true || echo false ;; esac ;;
  "swarm init") touch "$STUB_DIR/swarm-an" ;;
  "secret inspect") for s in ${STUB_SECRETS:-}; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3" ;;
  "node ls") echo nid2 ;;
  "service ps")
    case "$*" in
      *Image*) echo "ghcr.io/magicalwig34653/newsletter-rs:${STUB_TAG:-sha-bbbbbbb}|Running 2 seconds ago" ;;
      *" -q "*) echo t-alt ;;
      *'{{.ID}}'*) echo "t-neu Complete 1 second ago" ;;
      *'{{.Error}}'*) echo "${STUB_JOB_ERROR:-}" ;;
      *) echo "${STUB_JOB:-Complete 1 second ago}" ;;
    esac ;;
  "service logs") echo "${STUB_JOB_LOG:-FERTIG}" ;;
  "service inspect")
    case "$*" in *app-bevorzugt*|*node-waechter*) exit 1 ;; *_zurueckspielen*) [ -n "${STUB_RESTORE:-}" ] || exit 1 ;; *UpdateStatus*) echo completed ;; *Replicas*) echo "${STUB_REPLICAS:-1}" ;; esac ;;
esac
exit 0
EOF
chmod +x "$BIN3/docker"
SI="$WORK/sichern"; projekt "$SI"
neue_env() { cp "$WORK/env-install" "$SI/.env"; sed -i.x '/^NEWSLETTER_BACKUP_COMMAND=/d' "$SI/.env"; rm -f "$SI/.env.x"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$SI/.env"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*; }
SECS="newsletter_db_password newsletter_encryption_key"
x() { STUB_SECRETS="$SECS" PATH="$BIN3:$PATH" timeout 60 "$B" "$SI/$1" "${@:2}" </dev/null; }

echo "== Ein Sicherungsweg: scripts/backup-db.sh und restore-db.sh (externe Datenbank)"
neue_env
x scripts/backup-db.sh "$WORK/s1" > "$WORK/bk.out" 2>&1; rc=$?
pruefe "backup-db.sh: Exit 0" gleich "$rc" 0
pruefe "  Dump und Prüfsummen im neuen Ordner" bash -c '[ -s "$1/database.sql" ] && [ -s "$1/SHA256SUMS" ]' _ "$WORK/s1"
pruefe "  Einmal-Dienst mit dem DB-Secret auf diesem Manager" bash -c 'grep -q "source=newsletter_db_password,target=db_password" "$1" && grep -q "node.id==nid2" "$1"' _ "$STUB_LOG"
pruefe "  sichert die Datenbank aus .env" enthaelt "$STUB_LOG" "DB_H=db.example.test"
pruefe "  entfernt den Einmal-Dienst wieder" grep -q '^docker service rm newsletter_sicherung' "$STUB_LOG"
pruefe "  kein Passwort in docker-Argumenten oder Ausgabe" nicht grep -q 'p@ss' "$STUB_LOG" "$WORK/bk.out"
pruefe "  vorhandener Ordner wird nicht überschrieben" nicht x scripts/backup-db.sh "$WORK/s1"
STUB_JOB="Failed 1 second ago" STUB_JOB_LOG="ERROR 1045" x scripts/backup-db.sh "$WORK/s2" > "$WORK/bk2.out" 2>&1; rc=$?
pruefe "  gescheiterte Sicherung: Fehler mit Meldung" bash -c '[ "$1" != 0 ] && grep -q "ERROR 1045" "$2"' _ "$rc" "$WORK/bk2.out"
pruefe "  und kein halber Ordner" nicht test -e "$WORK/s2"

neue_env
x scripts/restore-db.sh "$WORK/s1" > "$WORK/rs0.out" 2>&1; rc=$?
pruefe "restore-db.sh ohne Bestätigung: bricht ab, ohne etwas anzufassen" bash -c '[ "$1" != 0 ] && ! grep -qE "service (create|scale)" "$2"' _ "$rc" "$STUB_LOG"
STUB_TAG=sha-aaaaaaa x scripts/restore-db.sh "$WORK/s1" --yes > "$WORK/rs1.out" 2>&1; rc=$?
pruefe "restore-db.sh --yes: Exit 0" gleich "$rc" 0
pruefe "  hält die App vorher an und startet sie danach" bash -c 'awk "/service scale.*newsletter_app=0/ { a = NR } /service create .*newsletter_zurueckspielen/ { b = NR } /service scale.*newsletter_app=1/ { c = NR } END { exit !(a && b > a && c > b) }" "$1"' _ "$STUB_LOG"
: > "$STUB_LOG"
x scripts/restore-db.sh "$WORK/s1" restore_probe --yes > "$WORK/rs2.out" 2>&1; rc=$?
pruefe "  in eine neue Datenbank restore_…: App läuft weiter" bash -c '[ "$1" = 0 ] && grep -q "ZIEL_DB=restore_probe" "$2" && ! grep -q "service scale" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  andere Namen werden abgelehnt" nicht x scripts/restore-db.sh "$WORK/s1" mysql --yes
echo alt | gzip > "$WORK/alt.sql.gz"; : > "$STUB_LOG"
STUB_TAG=sha-aaaaaaa x scripts/restore-db.sh "$WORK/alt.sql.gz" --yes > "$WORK/rs3.out" 2>&1; rc=$?
pruefe "  alte Sicherung .sql.gz lässt sich weiter zurückspielen" bash -c '[ "$1" = 0 ] && grep -q "DATEI=alt.sql.gz" "$2"' _ "$rc" "$STUB_LOG"

neue_env; cp -r "$WORK/s1" "$WORK/s4"; echo kaputt >> "$WORK/s4/database.sql"
x scripts/restore-db.sh "$WORK/s4" --yes > "$WORK/rs4.out" 2>&1; rc=$?
pruefe "  beschädigte Sicherung: Abbruch, bevor die App angehalten wird" bash -c '[ "$1" != 0 ] && grep -q "Prüfsumme" "$2" && ! grep -qE "service (create|scale)" "$3"' _ "$rc" "$WORK/rs4.out" "$STUB_LOG"
neue_env
STUB_REPLICAS=0 STUB_TAG=sha-aaaaaaa x scripts/restore-db.sh "$WORK/s1" --yes > "$WORK/rs5.out" 2>&1; rc=$?
pruefe "  zweiter Versuch nach einem Fehlschlag (App auf 0): startet die Zahl aus .env" bash -c 'grep -q "service scale.*newsletter_app=1" "$1"' _ "$STUB_LOG"
neue_env
STUB_RESTORE=1 STUB_JOB="Running 2 seconds ago" x scripts/backup-db.sh "$WORK/s5" > "$WORK/bk5.out" 2>&1; rc=$?
pruefe "  keine Sicherung, während zurückgespielt wird" bash -c '[ "$1" != 0 ] && ! grep -q "service create" "$2" && [ ! -e "$3" ]' _ "$rc" "$STUB_LOG" "$WORK/s5"
neue_env
STUB_JOB="Running 2 seconds ago" x scripts/backup-db.sh "$WORK/s6" > "$WORK/bk6.out" 2>&1; rc=$?
pruefe "  läuft schon eine Sicherung: wird nicht abgebrochen" bash -c '[ "$1" != 0 ] && grep -q "läuft noch" "$2" && ! grep -q "service rm newsletter_sicherung" "$3"' _ "$rc" "$WORK/bk6.out" "$STUB_LOG"

neue_env
STUB_JOB="Running 2 seconds ago" x scripts/restore-db.sh "$WORK/s1" --yes > "$WORK/rs7.out" 2>&1; rc=$?
pruefe "  kein Zurückspielen, während eine Sicherung läuft" bash -c '[ "$1" != 0 ] && grep -q "läuft eine Sicherung" "$2" && ! grep -qE "service (create|scale)" "$3"' _ "$rc" "$WORK/rs7.out" "$STUB_LOG"

neue_env
STUB_JOB="Rejected 1 second ago" STUB_JOB_ERROR="bind source path does not exist" STUB_JOB_LOG=" " x scripts/backup-db.sh "$WORK/s8" > "$WORK/bk8.out" 2>&1; rc=$?
pruefe "  vom Swarm abgelehnter Dienst: die Meldung von Docker wird genannt" bash -c '[ "$1" != 0 ] && grep -q "bind source path does not exist" "$2"' _ "$rc" "$WORK/bk8.out"

echo "== update.sh: eingebaute Sicherung, NEWSLETTER_BACKUP_COMMAND überschreibt"
neue_env
x deploy/swarm/update.sh --tag sha-bbbbbbb --yes > "$WORK/up-bk.out" 2>&1; rc=$?
pruefe "update.sh ohne Backup-Befehl: Exit 0" gleich "$rc" 0
pruefe "  sichert mit backup-db.sh vor der Migration" bash -c 'awk "/service create .*newsletter_sicherung/ { a = NR } /service update .*newsletter_migrate/ { b = NR } END { exit !(a && b > a) }" "$1"' _ "$STUB_LOG"
pruefe "  nach backups/" bash -c 'ls "$1"/backups/newsletter-*/database.sql >/dev/null' _ "$SI"
neue_env; printf "NEWSLETTER_BACKUP_COMMAND='echo gesichert >> %s'\n" "$WORK/eigene" >> "$SI/.env"
x deploy/swarm/update.sh --tag sha-bbbbbbb --yes > "$WORK/up-cmd.out" 2>&1; rc=$?
pruefe "  mit Backup-Befehl: der Befehl läuft, backup-db.sh nicht" bash -c '[ "$1" = 0 ] && grep -q gesichert "$2" && ! grep -q newsletter_sicherung "$3"' _ "$rc" "$WORK/eigene" "$STUB_LOG"
neue_env
x deploy/swarm/update.sh --tag sha-bbbbbbb --yes --skip-backup > "$WORK/up-skip.out" 2>&1; rc=$?
pruefe "  --skip-backup: keine Sicherung" bash -c '[ "$1" = 0 ] && ! grep -q newsletter_sicherung "$2"' _ "$rc" "$STUB_LOG"
neue_env
STUB_JOB="Failed 1 second ago" STUB_JOB_LOG=ERROR x deploy/swarm/update.sh --tag sha-bbbbbbb --yes > "$WORK/up-kaputt.out" 2>&1; rc=$?
pruefe "  scheitert die Sicherung, wird nicht ausgerollt" bash -c '[ "$1" != 0 ] && ! grep -q "stack deploy" "$2" && grep -qx "NEWSLETTER_IMAGE_TAG=sha-aaaaaaa" "$3"' _ "$rc" "$STUB_LOG" "$SI/.env"

echo "== settings.sh --generate und --secret"
neue_env
SECS="newsletter_db_password" x deploy/swarm/settings.sh --env "$SI/.env" --generate NEWSLETTER_ENCRYPTION_KEY > "$WORK/gen.out" 2>&1; rc=$?
pruefe "--generate: fehlendes Secret wird erzeugt (32 Byte, Base64)" bash -c '[ "$1" = 0 ] && [ "$(openssl base64 -d -A < "$2" | wc -c | tr -d " ")" = 32 ]' _ "$rc" "$STUB_DIR/secret.newsletter_encryption_key"
pruefe "  Wert erscheint nirgends" bash -c '! grep -qF "$(cat "$1")" "$2" "$3" "$4"' _ "$STUB_DIR/secret.newsletter_encryption_key" "$WORK/gen.out" "$STUB_LOG" "$SI/.env"
neue_env
x deploy/swarm/settings.sh --env "$SI/.env" --generate NEWSLETTER_ENCRYPTION_KEY > "$WORK/gen2.out" 2>&1; rc=$?
pruefe "  vorhandenes Secret bleibt" bash -c '[ "$1" = 0 ] && ! grep -q "secret create" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  andere Variablen: abgelehnt" nicht x deploy/swarm/settings.sh --env "$SI/.env" --generate DB_PASSWORD
neue_env
printf 'getippt geheim\n' | STUB_SECRETS="$SECS" PATH="$BIN3:$PATH" "$B" "$SI/deploy/swarm/settings.sh" --env "$SI/.env" --secret DB_PASSWORD > "$WORK/sec.out" 2>&1; rc=$?
n="$(sed -n 's/^DB_PASSWORD_SECRET=//p' "$SI/.env")"
pruefe "--secret DB_PASSWORD: Wert von stdin in ein neues Secret, Name in .env" bash -c '[ "$1" = 0 ] && [ "$(cat "$2/secret.$3")" = "getippt geheim" ] && [ "$3" != newsletter_db_password ]' _ "$rc" "$STUB_DIR" "$n"
pruefe "  Wert nie in Ausgabe, .env oder docker-Argumenten" nicht grep -q 'getippt geheim' "$WORK/sec.out" "$SI/.env" "$STUB_LOG"

echo "== setup.sh --non-interactive, --answers-file, --reconfigure, --swarm-init"
A="$WORK/antworten"; projekt "$A"; cp "$I/deploy/swarm/update.sh" "$A/deploy/swarm/update.sh"
printf '%s\n' 'NEWSLETTER_PUBLIC_URL=https://antwort.example.test' 'DB_HOST=db.example.test' 'DB_PASSWORD=antwort geheim' \
  'NEWSLETTER_SWARM_PORT=38100' 'BOESE=$(touch '"$WORK"'/boese2)' > "$WORK/antworten.env"
su() { PATH="$BIN3:$PATH" timeout 60 "$B" "$A/deploy/swarm/setup.sh" "$@" </dev/null; }
rm -f "$STUB_DIR"/secret.* "$STUB_DIR/swarm-an"; : > "$STUB_LOG"
STUB_SWARM=inactive su --non-interactive --answers-file "$WORK/antworten.env" --tag sha-aaaaaaa > "$WORK/sw.out" 2>&1; rc=$?
pruefe "ohne aktiven Swarm und ohne --swarm-init: Abbruch, nennt die Option" bash -c '[ "$1" != 0 ] && grep -q -- "--swarm-init" "$2" && ! grep -q "^docker swarm init" "$3" && [ ! -e "$4" ]' _ "$rc" "$WORK/sw.out" "$STUB_LOG" "$A/.env"
: > "$STUB_LOG"
STUB_SWARM=inactive su --non-interactive --swarm-init --answers-file "$WORK/antworten.env" --tag sha-aaaaaaa > "$WORK/antw.out" 2>&1; rc=$?
pruefe "--swarm-init: docker swarm init, dann Einrichtung" bash -c '[ "$1" = 0 ] && grep -q "^docker swarm init" "$2"' _ "$rc" "$STUB_LOG"
pruefe "--answers-file: Werte stehen in .env" bash -c 'grep -qx NEWSLETTER_PUBLIC_URL=https://antwort.example.test "$1" && grep -qx NEWSLETTER_SWARM_PORT=38100 "$1" && grep -qx DB_HOST=db.example.test "$1"' _ "$A/.env"
pruefe "  Passwort nur im Secret" bash -c '[ "$(cat "$1")" = "antwort geheim" ] && ! grep -q "antwort geheim" "$2" "$3" "$4"' _ "$STUB_DIR/secret.newsletter_db_password" "$A/.env" "$WORK/antw.out" "$STUB_LOG"
pruefe "  die Datei wird gelesen, nie ausgeführt" nicht test -e "$WORK/boese2"
STUB_SECRETS="newsletter_db_password newsletter_encryption_key"
export STUB_SECRETS
pruefe "ohne --reconfigure bleibt eine vorhandene .env unangetastet" nicht su --non-interactive --answers-file "$WORK/antworten.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$A/.env"; : > "$STUB_LOG"
su --non-interactive --reconfigure --port 38200 > "$WORK/reconf.out" 2>&1; rc=$?
pruefe "--reconfigure: neuer Wert, übrige bleiben (auch Stand und Secrets)" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_SWARM_PORT=38200 "$2" && grep -qx NEWSLETTER_PUBLIC_URL=https://antwort.example.test "$2" && grep -qx NEWSLETTER_IMAGE_TAG=sha-aaaaaaa "$2" && ! grep -q "secret create" "$3"' _ "$rc" "$A/.env" "$STUB_LOG"
pruefe "  rollt mit update.sh --redeploy aus" grep -q '^update.sh .*--redeploy' "$STUB_LOG"
printf 'neu geheim\n' > "$WORK/neu-pw"
su --non-interactive --reconfigure --db-password-file "$WORK/neu-pw" > "$WORK/reconf2.out" 2>&1
pruefe "  neues Passwort bei vorhandenem Secret: sagt, dass es nicht gespeichert wird" enthaelt "$WORK/reconf2.out" "--secret DB_PASSWORD"
# Übersicht: den bevorzugten Node abwählen
printf 'NEWSLETTER_BEVORZUGTER_NODE=knoten-2\n' >> "$A/.env"
rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' '0|' '0|Node' '0|keiner' '0|Weiter' '1|' '0|' > "$STUB_DIR/wt.skript"
STUB_NODES="knoten-1 knoten-2" NEWSLETTER_UI=tui SETTINGS_ROWS=30 SETTINGS_COLS=100 timeout 60 "$B" "$A/deploy/swarm/setup.sh" --reconfigure --no-deploy > "$WORK/reconf3.out" 2>&1 </dev/null; rc=$?
pruefe "  --reconfigure: in der Übersicht abgewählter Node verschwindet aus .env" bash -c '[ "$1" = 0 ] && ! grep -q "^NEWSLETTER_BEVORZUGTER_NODE=knoten-2" "$2"' _ "$rc" "$A/.env"
unset STUB_SECRETS

# ---------------------------------------------------------------- Karte 661F1EA8: Schlüsselwechsel, erzeugte Schlüssel
echo "== Schlüsselwechsel ohne Handarbeit (settings.sh --rotate)"
SR="$WORK/rotation"; projekt "$SR"; cp "$WORK/env-install" "$SR/.env"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
rot() { STUB_SECRETS="${STUB_SECRETS:-newsletter_encryption_key}" timeout 60 "$B" "$SR/deploy/swarm/settings.sh" --env "$SR/.env" "$@"; }
rot --rotate NEWSLETTER_ENCRYPTION_KEY > "$WORK/rot.out" 2>&1; rc=$?
neu_name="$(env_von ENCRYPTION_KEY_SECRET "$SR/.env")"
pruefe "--rotate: Exit 0" gleich "$rc" 0
pruefe "  neues Secret mit eigenem Namen" bash -c '[[ $1 == newsletter_encryption_key_[0-9]* ]]' _ "$neu_name"
pruefe "  32 Byte Base64" zweiunddreissig "$STUB_DIR/secret.$neu_name"
pruefe "  der bisherige Schlüssel bleibt für die Neuverschlüsselung eingetragen" wert_ist "$SR/.env" ENCRYPTION_KEY_OLD_SECRET newsletter_encryption_key
pruefe "  Wert nie in Ausgabe oder .env" bash -c 'k="$(cat "$1")"; ! grep -qF -- "$k" "$2" "$3"' _ "$STUB_DIR/secret.$neu_name" "$WORK/rot.out" "$SR/.env"
pruefe "  Meldung: Geheimnisse bleiben lesbar" bash -c 'grep -q "bleiben lesbar" "$1" && ! grep -q "unlesbar" "$1"' _ "$WORK/rot.out"
sleep 1
rot --rotate NEWSLETTER_ENCRYPTION_KEY > /dev/null 2>&1
pruefe "  zweiter Wechsel vor dem Ausrollen: alter Stand bleibt der alte" wert_ist "$SR/.env" ENCRYPTION_KEY_OLD_SECRET newsletter_encryption_key
pruefe "--rotate DB_PASSWORD im Swarm: abgelehnt mit Erklärung" bash -c '! STUB_SECRETS= "$1" "$2" --env "$3" --rotate DB_PASSWORD > "$4" 2>&1 && grep -q -- "--secret DB_PASSWORD" "$4"' _ "$B" "$SR/deploy/swarm/settings.sh" "$SR/.env" "$WORK/rot-db.out"
echo 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa' >> "$SR/.env"
STUB_SECRETS="$neu_name newsletter_encryption_key" "$B" "$SR/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/rot-re.out" 2>&1
pruefe "update.sh bindet den alten Schlüssel mit ein" enthaelt "$WORK/rot-re.out" "stack.schluessel-alt.yaml"
pruefe "stack.schluessel-alt.yaml nimmt den Namen aus .env" grep -qF 'name: "${ENCRYPTION_KEY_OLD_SECRET:?' "$QUELLE/deploy/swarm/stack.schluessel-alt.yaml"
# docker stack deploy löst ${A:-${B}} falsch auf (Swarm-Smoke 18.12.: „secret not found: …_old}“)
pruefe "kein Stack verschachtelt eine Ersetzung" bash -c '! grep -E "[$][{][^}]*[$][{]" "$1"/deploy/swarm/stack*.yaml' _ "$QUELLE"

echo "== setup.sh erzeugt Schlüssel selbst und legt sie zum Wegsichern ab"
I661="$WORK/erzeugt"; projekt "$I661"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
"$B" "$I661/deploy/swarm/setup.sh" "${EINGABE[@]}" --no-deploy > "$WORK/erzeugt.out" 2>&1 </dev/null; rc=$?
pruefe "ohne Schlüsseldatei: Exit 0" gleich "$rc" 0
ABLAGE="$I661/schluessel-sichern.txt"
pruefe "  Ablagedatei mit Modus 0600" gleich "$(modus "$ABLAGE" 2>/dev/null)" 600
pruefe "  darin der Schlüssel für die Geheimnisse in der Datenbank" grep -qF -- "NEWSLETTER_ENCRYPTION_KEY=$(cat "$STUB_DIR/secret.newsletter_encryption_key")" "$ABLAGE"
pruefe "  Wert nie in Ausgabe oder .env" bash -c '! grep -qF -- "$(cat "$1")" "$2" "$3"' _ "$STUB_DIR/secret.newsletter_encryption_key" "$WORK/erzeugt.out" "$I661/.env"
pruefe "  Ausgabe nennt die Datei und das Löschen" bash -c 'grep -q "schluessel-sichern.txt" "$1" && grep -q "löschen" "$1"' _ "$WORK/erzeugt.out"
pruefe "  Branch deploy ignoriert die Datei" grep -qx 'schluessel-sichern.txt' "$I661/.gitignore"

echo "== Compose: Schlüssel und Datenbank-Passwort rotieren"
CR="$WORK/rot-compose"; projekt "$CR"; : > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CR/deploy/compose/setup.sh" --yes --domain newsletter.example.test --no-deploy > "$WORK/cr-setup.out" 2>&1 </dev/null
ALT_KEY="$(env_von NEWSLETTER_ENCRYPTION_KEY "$CR/.env")"; ALT_PW="$(env_von MARIADB_PASSWORD "$CR/.env")"
pruefe "Compose setup.sh: Schlüssel auch in der Ablagedatei" grep -qF -- "NEWSLETTER_ENCRYPTION_KEY=$ALT_KEY" "$CR/schluessel-sichern.txt"
PATH="$BIN2:$PATH" "$B" "$CR/deploy/compose/settings.sh" --env "$CR/.env" --rotate NEWSLETTER_ENCRYPTION_KEY > "$WORK/cr.out" 2>&1; rc=$?
pruefe "--rotate NEWSLETTER_ENCRYPTION_KEY: Exit 0" gleich "$rc" 0
pruefe "  neuer Schlüssel" bash -c '[ -n "$1" ] && [ "$1" != "$2" ]' _ "$(env_von NEWSLETTER_ENCRYPTION_KEY "$CR/.env")" "$ALT_KEY"
pruefe "  alter Schlüssel als ..._OLD" gleich "$(env_von NEWSLETTER_ENCRYPTION_KEY_OLD "$CR/.env")" "$ALT_KEY"
pruefe "  .env bleibt 0600" gleich "$(modus "$CR/.env")" 600
: > "$STUB_LOG"; rm -f "$STUB_DIR/stdin"
PATH="$BIN2:$PATH" "$B" "$CR/deploy/compose/settings.sh" --env "$CR/.env" --rotate MARIADB_PASSWORD > "$WORK/cr2.out" 2>&1; rc=$?
NEU_PW="$(env_von MARIADB_PASSWORD "$CR/.env")"
pruefe "--rotate MARIADB_PASSWORD: Exit 0" gleich "$rc" 0
pruefe "  neues Passwort in .env" bash -c '[ -n "$1" ] && [ "$1" != "$2" ]' _ "$NEU_PW" "$ALT_PW"
pruefe "  Datenbank bekommt es per stdin (ALTER USER)" bash -c 'grep -q "exec -T db" "$1" && ! grep -qF -- "$2" "$1"' _ "$STUB_LOG" "$NEU_PW"
pruefe "  Werte nie in der Ausgabe" bash -c '! grep -qF -- "$1" "$2" "$3"' _ "$NEU_PW" "$WORK/cr.out" "$WORK/cr2.out"
# ---------------------------------------------------------------- Release-Kanal stable/rolling (Karte 76AD2CF7)
echo "== Release-Kanal"
KB="$WORK/bin-kanal"; mkdir -p "$KB"
cat > "$KB/curl" <<'XX'
#!/usr/bin/env bash
u="${@: -1}"
[ -z "${STUB_CURL_FEHLER:-}" ] || exit 22
case "$u" in
  */releases/latest) printf '{\n  "url": "x",\n  "tag_name": "v%s",\n  "name": "Release"\n}\n' "${STUB_RELEASE:-1.2.0}" ;;
  */compare/*) printf '{\n "status": "%s",\n "files": [{"status": "modified"}]\n}\n' "${STUB_COMPARE:-ahead}"; echo "$u" >> "$STUB_LOG" ;;
esac
XX
cat > "$KB/docker" <<'XX'
#!/usr/bin/env bash
case "$1 ${2:-}" in "image inspect") echo cafe1234567 ;; esac
XX
chmod +x "$KB"/*
ziel() { # KANAL LAUFEND -> bestimmter Tag (Meldungen nach $WORK/kanal.out)
  PATH="$KB:$PATH" NEWSLETTER_RELEASE_CHANNEL="$1" "$B" -c 'set -euo pipefail; source "$1"; CUR="$2" TAG="" DRY=0 IMAGE=ghcr.io/x/y; ziel_tag >&2; printf %s "$TAG"' _ "$QUELLE/deploy/swarm/lib.sh" "$2" 2>"$WORK/kanal.out"
}
pruefe "stable, Erstinstallation: neuestes Release" gleich "$(ziel stable "")" 1.2.0
pruefe "rolling: Build hinter latest" gleich "$(ziel rolling "")" sha-cafe123
pruefe "ohne Angabe, Erstinstallation: stable" gleich "$(ziel "" "")" 1.2.0
pruefe "ohne Angabe (Bestand): rolling" gleich "$(ziel "" sha-aaaaaaa)" sha-cafe123
pruefe "stable, älteres Release läuft: neues" gleich "$(ziel stable 1.1.9)" 1.2.0
pruefe "stable, 1.10.0 läuft, 1.9.0 ist neuestes Release: bleibt" gleich "$(STUB_RELEASE=1.9.0 ziel stable 1.10.0)" 1.10.0
pruefe "  Meldung: nächstes Release abwarten" enthaelt "$WORK/kanal.out" "nächste Release abwarten"
pruefe "rolling -> stable, Release enthält den laufenden Stand: Release" gleich "$(STUB_COMPARE=ahead ziel stable sha-aaaaaaa)" 1.2.0
pruefe "rolling -> stable, Release ist älter: bleibt (kein stiller Rückschritt)" gleich "$(STUB_COMPARE=behind ziel stable sha-aaaaaaa)" sha-aaaaaaa
pruefe "  Vergleich laufender Stand ... Release" grep -q 'compare/aaaaaaa...v1.2.0' "$STUB_LOG"
pruefe "stable ohne GitHub: Abbruch mit Hinweis auf --tag" bash -c '! STUB_CURL_FEHLER=1 PATH="$1:$PATH" NEWSLETTER_RELEASE_CHANNEL=stable "$2" -c "set -euo pipefail; source \"\$1\"; CUR= TAG= DRY=0; ziel_tag" _ "$3" > "$4" 2>&1 && grep -q -- "--tag" "$4"' _ "$KB" "$B" "$QUELLE/deploy/swarm/lib.sh" "$WORK/kanal.out"
pruefe "Vorlage: der Kanal muss vor dem Start nicht feststehen" nicht grep -q 'RELEASE_' "$QUELLE/.env.example"
kanal_aus() { # ENV-ZEILEN... -> wirksamer Kanal, wie update.sh ihn nach dem Einlesen sieht
  env "$@" "$B" -c 'source "$1"; kanal' _ "$QUELLE/deploy/swarm/lib.sh"
}
pruefe "alter Name wird weiter gelesen" gleich "$(kanal_aus NEWSLETTER_RELEASE_KANAL=stable CUR=sha-aaaaaaa)" stable
pruefe "  neuer Name geht vor" gleich "$(kanal_aus NEWSLETTER_RELEASE_KANAL=stable NEWSLETTER_RELEASE_CHANNEL=rolling)" rolling
merken() { # CUR -> .env nach stand_merken
  ENV_FILE="$E" DRY=0 CUR="$1" "$B" -c 'set -euo pipefail; source "$1"; stand_merken 1.2.0 ""' _ "$QUELLE/deploy/swarm/lib.sh"
}
neu; merken ""
pruefe "Erstinstallation: stable bleibt in der .env stehen" wert_ist "$E" NEWSLETTER_RELEASE_CHANNEL stable
neu; NEWSLETTER_IMAGE_TAG=1.2.0 merken "" # update.sh has already exported the new tag at this point
pruefe "  auch wenn update.sh den neuen Stand schon exportiert hat" wert_ist "$E" NEWSLETTER_RELEASE_CHANNEL stable
neu; merken sha-aaaaaaa
pruefe "  Bestand ohne Angabe: nichts dazugeschrieben" nicht grep -q '^NEWSLETTER_RELEASE_' "$E"
neu; echo NEWSLETTER_RELEASE_KANAL=rolling >> "$E"; merken ""
pruefe "  alter Eintrag genügt: nichts dazugeschrieben" nicht grep -q '^NEWSLETTER_RELEASE_CHANNEL=' "$E"
neu
pruefe "settings.sh: Kanal wählbar" st --env "$E" --set NEWSLETTER_RELEASE_CHANNEL=rolling
pruefe "  gespeichert" wert_ist "$E" NEWSLETTER_RELEASE_CHANNEL rolling
pruefe "  anderer Wert abgelehnt" nicht st --env "$E" --set NEWSLETTER_RELEASE_CHANNEL=beta
neu; echo NEWSLETTER_RELEASE_KANAL=stable >> "$E"
pruefe "settings.sh: alter Eintrag gilt als Wert" gleich "$(st --env "$E" --get NEWSLETTER_RELEASE_CHANNEL)" stable
pruefe "  --check nimmt ihn an" st --env "$E" --check
pruefe "  --unset nimmt auch den alten Eintrag" st --env "$E" --unset NEWSLETTER_RELEASE_CHANNEL
pruefe "  danach keine Kanal-Zeile mehr" nicht grep -q '^NEWSLETTER_RELEASE_' "$E"

# Skripte passen zum Release: der Checkout wechselt auf das Tag deploy-<Version> und für rolling zurück.
GO="$WORK/git-origin"; GK="$WORK/git-checkout"
g() { git -c user.name=t -c user.email=t@example.test "$@"; }
( g init -q -b deploy "$GO" && cd "$GO" && echo alt > stand && g add stand && g commit -qm r && g tag deploy-1.2.0 && echo neu > stand && g commit -qam main ) >/dev/null 2>&1
g clone -q "$GO" "$GK" 2>/dev/null
kanal_wechsel() { # KANAL TAG -> Rückgabe von sync_operating_files
  ENV_FILE="$WORK/wechsel.env" NEWSLETTER_RELEASE_CHANNEL="$1" "$B" -c 'set -uo pipefail; source "$1"; ROOT="$2" DRY=0; sync_operating_files "$3"' _ "$QUELLE/deploy/swarm/lib.sh" "$GK" "$2" >"$WORK/wechsel.out" 2>&1
}
: > "$WORK/wechsel.env"
kanal_wechsel stable 1.2.0; rc=$?
pruefe "  Skriptstand ohne neuen Namen: bekommt den alten" wert_ist "$WORK/wechsel.env" NEWSLETTER_RELEASE_KANAL stable
pruefe "stable: Checkout auf deploy-1.2.0, Neustart verlangt" bash -c '[ "$1" = 10 ] && [ "$(cat "$2/stand")" = alt ]' _ "$rc" "$GK"
kanal_wechsel stable 1.2.0; rc=$?
pruefe "  schon dort: nichts zu tun" gleich "$rc" 0
kanal_wechsel stable 0.9.0; rc=$?
pruefe "  Release ohne Skriptstand: Skripte bleiben, mit Hinweis" bash -c '[ "$1" = 0 ] && grep -q "deploy-0.9.0" "$2"' _ "$rc" "$WORK/wechsel.out"
kanal_wechsel rolling sha-cafe123; rc=$?
pruefe "zurück auf rolling: Branch deploy auf neuestem Stand" bash -c '[ "$1" = 10 ] && [ "$(cat "$2/stand")" = neu ]' _ "$rc" "$GK"

pruefe "image.yml: ein Release-Tag verschiebt latest nicht" grep -q 'latest=false' "$QUELLE/.github/workflows/image.yml"
pruefe "deploy-branch.yml: Release bekommt seinen Skriptstand deploy-<Version>" \
  grep -qF 'deploy-${GITHUB_REF_NAME#v}' "$QUELLE/.github/workflows/deploy-branch.yml"
# Card 14B52CFB: manifest first, then the script state, then the release. Nothing of a release is visible before.
job() { awk -v job="  $1:" '$0 == job { on = 1; next } on && /^  [a-z-]+:$/ { exit } on' "$QUELLE/.github/workflows/image.yml"; }
pruefe "  ein Release-Tag allein legt ihn nicht an" \
  bash -c '! grep -qE "^ +tags:" "$1" && grep -q "^  workflow_call:" "$1"' _ "$QUELLE/.github/workflows/deploy-branch.yml"
pruefe "image.yml: Skriptstand erst nach dem Manifest" \
  bash -c 'grep -q "needs: merge" <<<"$1" && grep -q "uses: ./.github/workflows/deploy-branch.yml" <<<"$1"' _ "$(job deploy-state)"
pruefe "image.yml: veröffentlicht den Release-Entwurf erst danach" \
  bash -c 'grep -q "needs: deploy-state" <<<"$1" && grep -q "gh release edit .*--draft=false" <<<"$1"' _ "$(job publish-release)"
# ---------------------------------------------------------------- Einrichtung komplett (Karte 498B4CF0)
BIN6="$WORK/bin-neu"; mkdir -p "$BIN6"
cat > "$BIN6/docker" <<'EOF'
#!/usr/bin/env bash
case "$1 ${2:-}" in
  "create "*) echo cid ;;
  "run --rm") printf 'docker %s\n' "$*" >> "$STUB_LOG"
    case " $* " in *" -i "*) cat >> "$STUB_DIR/sql" ;; *) [ -z "${STUB_DB_FEHLT:-}" ] || [ -s "$STUB_DIR/sql" ] || { echo "ERROR 1045 (28000): Access denied" >&2; exit 1; } ;; esac ;;
  "version --format") echo "${STUB_ARCH:-amd64}" ;;
  *) exec "$STUB_DOCKER" "$@" ;;
esac
EOF
chmod +x "$BIN6/docker"
export STUB_DOCKER="$WORK/bin/docker"
PATH_VORHER="$PATH"; export PATH="$BIN6:$PATH"
echo "== setup.sh legt Datenbank und Benutzer an (M1)"
M1="$WORK/m1"; projekt "$M1"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/sql"
printf 'verwalter-geheim-123\n' > "$WORK/db-admin-pw"
STUB_DB_FEHLT=1 "$B" "$M1/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --no-deploy \
  --db-admin-user root --db-admin-password-file "$WORK/db-admin-pw" > "$WORK/m1.out" 2>&1 </dev/null; rc=$?
pruefe "mit Verwalter-Zugang ohne DB-Passwort: Exit 0" gleich "$rc" 0
pruefe "  legt die Datenbank an" grep -qF 'CREATE DATABASE IF NOT EXISTS `newsletter`' "$STUB_DIR/sql"
pruefe "  legt den Benutzer mit dem erzeugten Passwort an" grep -qF "CREATE USER IF NOT EXISTS 'newsletter'@'%' IDENTIFIED BY '$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)'" "$STUB_DIR/sql"
pruefe "  erzeugtes Passwort mindestens 32 Zeichen" bash -c '[ "$(wc -c < "$1")" -ge 32 ]' _ "$STUB_DIR/secret.newsletter_db_password"
pruefe "  Rechte nur auf diese Datenbank" grep -qF "GRANT ALL PRIVILEGES ON \`newsletter\`.* TO 'newsletter'@'%'" "$STUB_DIR/sql"
pruefe "  Passwort zum Wegsichern abgelegt" grep -q '^DB_PASSWORD=' "$M1/schluessel-sichern.txt"
pruefe "  Verwalter-Passwort nirgends gespeichert oder ausgegeben" bash -c '! grep -rqF verwalter-geheim-123 "$1" "$2" "$3" "$4"' _ "$M1" "$WORK/m1.out" "$STUB_LOG" "$STUB_DIR"
M1B="$WORK/m1b"; projekt "$M1B"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/sql"
printf 'x\n' > "$WORK/db-pw-x"
STUB_DB_FEHLT=1 "$B" "$M1B/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --no-deploy \
  --db-password-file "$WORK/db-pw-x" > "$WORK/m1b.out" 2>&1 </dev/null; rc=$?
pruefe "ohne Verwalter-Zugang: bricht ab" nicht gleich "$rc" 0
pruefe "  nennt das fertige SQL ohne Passwort" bash -c 'grep -q "CREATE DATABASE" "$1" && grep -q "<passwort>" "$1"' _ "$WORK/m1b.out"

rm -f "$STUB_DIR/sql"
STUB_DB_FEHLT=1 tui_setup provision-db swarm "${FRAGEN[@]}" '0|Weiter' '0|' '0|Anlegen' '0|root' '0|fixture-admin' '0|'; rc=$?
pruefe "Interactive database creation succeeds" gleich "$rc" 0
pruefe "  creates the database only once" gleich "$(grep -c 'CREATE DATABASE' "$STUB_DIR/sql")" 1
pruefe "  generates a new user password rather than saving the failed password" bash -c '[ "$(wc -c < "$1")" -ge 32 ] && ! grep -qF dbpw "$1"' _ "$STUB_DIR/secret.newsletter_db_password"
pruefe "  verifies the generated password with a new connection" gleich "$(grep -c -- "select 1" "$STUB_LOG")" 2

echo "== setup.sh schreibt die Proxy-Datei (M2)"
P1="$M1/proxy-nginx.conf"
pruefe "Proxy-Datei mit dem eigenen Namen" grep -q 'server_name newsletter.example.test;' "$P1"
pruefe "  leitet auf den Port aus .env" grep -q 'server 127.0.0.1:38090;' "$P1"
pruefe "  ohne bevorzugten Node kein zweiter Server" nicht grep -q '127.0.0.1:38091' "$P1"
pruefe "  Importgröße passt (S4)" grep -q 'client_max_body_size 21m;' "$P1"
pruefe "  allows 600 seconds for large imports (S7)" grep -q 'proxy_read_timeout 600s;' "$P1"
pruefe "  Zoraxy-Felder genannt" grep -q 'Zoraxy' "$WORK/m1.out"
M2="$WORK/m2"; projekt "$M2"; rm -f "$STUB_DIR"/secret.*
STUB_NODES="knoten-1 knoten-2" "$B" "$M2/deploy/swarm/setup.sh" --yes --public-url https://post.example.test:8443 --db-host db.example.test --db-password-file "$WORK/db-pw-x" \
  --skip-checks --no-deploy --preferred-node knoten-2 --port 39000 --preferred-port 39001 > "$WORK/m2.out" 2>&1 </dev/null
pruefe "bevorzugter Node: erst dessen Port, allgemeiner als Ersatz" bash -c 'grep -q "server 127.0.0.1:39001 " "$1" && grep -q "server 127.0.0.1:39000 backup;" "$1" && grep -q "server_name post.example.test;" "$1"' _ "$M2/proxy-nginx.conf"
pruefe "A custom HTTPS port is used in the TLS listener and redirect" bash -c 'grep -qF "listen 8443 ssl;" "$1" && grep -qF '\''https://$host:8443$request_uri'\'' "$1"' _ "$M2/proxy-nginx.conf"

echo "== Port nach außen sperren (M3)"
BIN4="$WORK/bin-fw"; mkdir -p "$BIN4"
for c in iptables ip6tables systemctl; do
  printf '#!/usr/bin/env bash\nprintf "%s %%s\\n" "$*" >> "$STUB_LOG"\na="$*"; case "$a" in "-C "*) [ -e "$STUB_DIR/fw-offen" ] && exit 1; [[ -n ${FW_OPEN_PORT:-} && $a == *"--dport $FW_OPEN_PORT "* ]] && exit 1; grep -qF -- "%s -I ${a#-C }" "$STUB_LOG" ;; esac\n' "$c" "$c" > "$BIN4/$c"
done
printf '#!/usr/bin/env bash\necho "default via 192.0.2.1 dev eth9 proto static"\n' > "$BIN4/ip"; chmod +x "$BIN4"/*
M3="$WORK/m3"; projekt "$M3"; : > "$STUB_LOG"; rm -f "$STUB_DIR/fw-offen"; mkdir -p "$WORK/systemd"
fw() { PATH="$BIN4:$PATH" NEWSLETTER_FIREWALL_ROOT=1 NEWSLETTER_SYSTEMD_DIR="$WORK/systemd" "$B" "$M3/deploy/swarm/firewall.sh" "$@"; }
fw block --port 38090 > "$WORK/fw.out" 2>&1; rc=$?
pruefe "firewall.sh block: Exit 0, Schnittstelle selbst erkannt" bash -c '[ "$1" = 0 ] && grep -q "iptables -I DOCKER-USER -i eth9 -p tcp --dport 38090 -j DROP" "$2"' _ "$rc" "$STUB_LOG"
pruefe "  auch IPv6 gesperrt" grep -q 'ip6tables -I INPUT -i eth9 -p tcp --dport 38090 -j DROP' "$STUB_LOG"
pruefe "  dauerhaft: Dienst legt die Regel nach Neustart wieder an" grep -q 'ExecStart=.*firewall.sh" apply --port 38090 --interface eth9' "$WORK/systemd/newsletter-firewall.service"
pruefe "  Dienst eingeschaltet" grep -q 'systemctl enable newsletter-firewall.service' "$STUB_LOG"
: > "$STUB_LOG.alt"; cp "$STUB_LOG" "$STUB_LOG.alt"; fw apply --port 38090 --interface eth9 >/dev/null 2>&1
pruefe "  zweimal anwenden legt die Regel nicht doppelt an" gleich "$(grep -c 'iptables -I DOCKER-USER' "$STUB_LOG")" "$(grep -c 'iptables -I DOCKER-USER' "$STUB_LOG.alt")"
pruefe "  prüfen: Exit 0, wenn die Regel da ist" fw check --port 38090
touch "$STUB_DIR/fw-offen"
pruefe "  prüfen: Fehler, wenn sie fehlt" nicht fw check --port 38090
rm -f "$STUB_DIR/fw-offen"
pruefe "  ohne root: Abbruch mit sudo-Befehl" bash -c '! out=$(PATH="$1:$PATH" NEWSLETTER_FIREWALL_ROOT=0 "$2" "$3" block --port 38090 2>&1) && grep -q sudo <<<"$out"' _ "$BIN4" "$B" "$M3/deploy/swarm/firewall.sh"
M3S="$WORK/m3s"; projekt "$M3S"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
PATH="$BIN4:$PATH" NEWSLETTER_FIREWALL_ROOT=1 NEWSLETTER_SYSTEMD_DIR="$WORK/systemd" "$B" "$M3S/deploy/swarm/setup.sh" --yes --domain newsletter.example.test \
  --db-host db.example.test --db-password-file "$WORK/db-pw-x" --skip-checks --no-deploy --firewall > "$WORK/m3s.out" 2>&1 </dev/null
pruefe "setup.sh --firewall sperrt den Port" grep -q 'iptables -I DOCKER-USER -i eth9 -p tcp --dport 38090 -j DROP' "$STUB_LOG"
pruefe "setup.sh ohne --firewall nennt den Befehl" grep -q 'sudo deploy/swarm/firewall.sh block --port 38090' "$WORK/m1.out"

echo "== Checkliste: was noch fehlt (M6)"
BIN5="$WORK/bin-hc"; mkdir -p "$BIN5"
printf '#!/usr/bin/env bash\ncase "${*: -1}" in https://*) [ -z "${STUB_OEFFENTLICH_TOT:-}" ] || exit 22 ;; esac\necho "{\\"status\\":\\"ok\\"}"\n' > "$BIN5/curl"; chmod +x "$BIN5/curl"
touch "$STUB_DIR/fw-offen"
STUB_OEFFENTLICH_TOT=1 PATH="$BIN5:$BIN4:$PATH" NEWSLETTER_FIREWALL_ROOT=1 "$B" "$M1/deploy/swarm/healthcheck.sh" --setup > "$WORK/m6.out" 2>&1; rc=$?
rm -f "$STUB_DIR/fw-offen"
pruefe "healthcheck.sh --setup: intern bereit, Exit 0" bash -c '[ "$1" = 0 ] && grep -q "Noch offen" "$2"' _ "$rc" "$WORK/m6.out"
pruefe "  öffentliche Adresse antwortet nicht" grep -q 'offen: .*https://newsletter.example.test' "$WORK/m6.out"
pruefe "  Port noch nicht gesperrt" grep -q 'offen: .*38090' "$WORK/m6.out"
pruefe "  Schlüsseldatei noch nicht weggesichert" grep -q 'offen: .*schluessel-sichern.txt' "$WORK/m6.out"
pruefe "  keine tägliche Sicherung" grep -q 'offen: .*Sicherung' "$WORK/m6.out"
pruefe "  verweist auf die Liste in der Verwaltung" grep -q '/admin' "$WORK/m6.out"

fw block --port 39000 --port 39001 >/dev/null 2>&1
FW_OPEN_PORT=39001 PATH="$BIN5:$BIN4:$PATH" NEWSLETTER_FIREWALL_ROOT=1 "$B" "$M2/deploy/swarm/healthcheck.sh" --setup > "$WORK/m6-preferred.out" 2>&1; rc=$?
pruefe "Setup check reports an unblocked preferred port even when the general port is blocked" grep -q 'offen: .*39001' "$WORK/m6-preferred.out"

echo "== Daily backup offered by setup.sh"
CRON="$WORK/cron.d"; mkdir -p "$CRON"; CRON_FILE="$CRON/newsletter-daily-backup"
D1="$WORK/daily"; projekt "$D1"; rm -f "$STUB_DIR"/secret.*
DAILY_SETUP=(--yes --domain newsletter.example.test --db-host db.example.test --db-password-file "$WORK/db-pw-x" --skip-checks --no-deploy)
NEWSLETTER_CRON_DIR="$CRON" "$B" "$D1/deploy/swarm/setup.sh" "${DAILY_SETUP[@]}" > "$WORK/daily0.out" 2>&1 </dev/null
pruefe "without --daily-backup nothing is installed, the command is named" bash -c '[ ! -e "$1" ] && grep -q "sudo scripts/daily-backup.sh" "$2"' _ "$CRON_FILE" "$WORK/daily0.out"
NEWSLETTER_CRON_DIR="$CRON" "$B" "$D1/deploy/swarm/setup.sh" "${DAILY_SETUP[@]}" --reconfigure --daily-backup --dry-run > "$WORK/daily-dry.out" 2>&1 </dev/null
pruefe "dry run installs nothing" bash -c '[ ! -e "$1" ] && grep -q "daily-backup" "$2"' _ "$CRON_FILE" "$WORK/daily-dry.out"
rm -rf "$D1/.env"; rm -f "$STUB_DIR"/secret.*
NEWSLETTER_CRON_DIR="$CRON" "$B" "$D1/deploy/swarm/setup.sh" "${DAILY_SETUP[@]}" --daily-backup > "$WORK/daily1.out" 2>&1 </dev/null; rc=$?
pruefe "setup.sh --daily-backup: exit 0" gleich "$rc" 0
pruefe "  cron file runs every night as the owner of .env" grep -qE "^15 3 \* \* \* $(id -un) .*/scripts/daily-backup.sh' --run --env-file '.*/daily/.env'" "$CRON_FILE"
pruefe "  cron file is readable for cron (0644)" gleich "$(modus "$CRON_FILE")" 644
pruefe "  log folder exists and is private" gleich "$(modus "$D1/backups")" 700
NEWSLETTER_CRON_DIR="$CRON" PATH="$BIN5:$PATH" "$B" "$D1/deploy/swarm/healthcheck.sh" --setup > "$WORK/daily-hc.out" 2>&1
pruefe "healthcheck.sh --setup: daily backup is set up, not listed as open" bash -c 'grep -q "tägliche Sicherung eingerichtet" "$1" && ! grep -q "offen: tägliche Sicherung" "$1"' _ "$WORK/daily-hc.out"
NEWSLETTER_CRON_DIR="$CRON" PATH="$BIN5:$PATH" "$B" "$M1/deploy/swarm/healthcheck.sh" --setup > "$WORK/daily-hc2.out" 2>&1
pruefe "  another installation's cron file does not count" grep -q "offen: tägliche Sicherung.*sudo scripts/daily-backup.sh" "$WORK/daily-hc2.out"
pruefe "  and it is never overwritten" bash -c '! NEWSLETTER_CRON_DIR="$1" "$2" "$3/scripts/daily-backup.sh" && grep -q "/daily/.env" "$4"' _ "$CRON" "$B" "$M1" "$CRON_FILE"
pruefe "without cron on the server: clear message" bash -c '! out=$(NEWSLETTER_CRON_DIR="$1/missing" "$2" "$3/scripts/daily-backup.sh" 2>&1) && grep -q "cron" <<<"$out"' _ "$WORK" "$B" "$D1"
printf '#!/usr/bin/env bash\necho "backup-db $*" >> "$STUB_LOG"\n' > "$D1/scripts/backup-db.sh"; : > "$STUB_LOG"
"$B" "$D1/scripts/daily-backup.sh" --run --env-file "$D1/.env" >/dev/null 2>&1
pruefe "--run uses the built-in backup" grep -q "backup-db --env-file $D1/.env" "$STUB_LOG"
printf "NEWSLETTER_BACKUP_COMMAND='echo own-backup >> %s'\n" "$STUB_LOG" >> "$D1/.env"; : > "$STUB_LOG"
"$B" "$D1/scripts/daily-backup.sh" --run --env-file "$D1/.env" >/dev/null 2>&1
pruefe "--run uses NEWSLETTER_BACKUP_COMMAND instead, like update.sh" bash -c 'grep -q own-backup "$1" && ! grep -q backup-db "$1"' _ "$STUB_LOG"
D2="$WORK/daily-compose"; projekt "$D2"; rm -f "$CRON_FILE"
NEWSLETTER_CRON_DIR="$CRON" "$B" "$D2/deploy/compose/setup.sh" --yes --domain newsletter.example.test --no-deploy --daily-backup > "$WORK/daily2.out" 2>&1 </dev/null
pruefe "compose setup.sh --daily-backup installs the compose backup" grep -q -- "--run --env-file '.*/daily-compose/.env' --compose" "$CRON_FILE"
ask() { # ANSWER: the one question of both setup.sh
  rm -f "$CRON_FILE"; echo "$1" | NEWSLETTER_CRON_DIR="$CRON" NEWSLETTER_UI=zeile "$B" -c 'set -eu; source "$1/deploy/swarm/lib.sh"; YES=0; offer_daily_backup "$1" "$1/.env" 1' _ "$D2" > "$WORK/ask.out" 2>&1
}
ask j
pruefe "one answer yes: installed" test -s "$CRON_FILE"
ask n
pruefe "answer no: nothing installed, the command is named" bash -c '[ ! -e "$1" ] && grep -q "sudo scripts/daily-backup.sh --compose" "$2"' _ "$CRON_FILE" "$WORK/ask.out"

echo "== Compose auf ARM (S3)"
S3="$WORK/s3"; projekt "$S3"
STUB_ARCH=arm64 "$B" "$S3/deploy/compose/setup.sh" --yes --domain newsletter.example.test --no-deploy > "$WORK/s3.out" 2>&1 </dev/null
pruefe "Server mit arm64: Plattform in .env angepasst" gleich "$(env_von NEWSLETTER_PLATFORM "$S3/.env")" linux/arm64
export PATH="$PATH_VORHER"

# ---------------------------------------------------------------- Server folder stays small (card 9CF3423A)
# Real git against a throwaway origin: big files on main and on other branches must never reach the server folder.
echo "== Server folder: only branch deploy, without history"
DS="$WORK/size"; SRC="$DS/src"; URL="file://$SRC"; INST="$DS/inst"; mkdir -p "$DS"
upstream() { g -C "$SRC" "$@" >/dev/null 2>&1; }
big_file() { head -c 3000000 /dev/urandom > "$SRC/$1"; upstream add "$1"; upstream commit -qm "$1"; }
new_deploy() { # FILE: one more commit on branch deploy, then back to main
  upstream checkout -q deploy; echo "# $RANDOM$RANDOM" >> "$SRC/$1"; upstream commit -qam "$1"; upstream checkout -q main
}
g init -q -b main "$SRC"; big_file concept.pdf; upstream tag v0.1.0; upstream branch brain/old-picture
upstream checkout -q --orphan deploy; upstream rm -rqf .; "$B" "$QUELLE/deploy/branch/export.sh" "$SRC"
upstream add -A; upstream commit -qm "deploy 1"; new_deploy README.md; upstream checkout -q main
size_kb() { du -sk "$1" | cut -f1; }
smaller_than() { [ "$(size_kb "$1")" -lt "$2" ]; }
only_deploy() { [ "$(git -C "$1" for-each-ref --format='%(refname)' refs/remotes)" = refs/remotes/origin/deploy ]; }
at_upstream() { [ "$(git -C "$1" rev-parse HEAD)" = "$(git -C "$SRC" rev-parse deploy)" ]; }
pull_deploy() { "$B" "$INST/scripts/pull-deploy.sh" >"$DS/pull.out" 2>&1; }

pruefe "every documented clone takes only branch deploy, without history" bash -c \
  '! grep -rhE "git clone .*newsletter-rs\.git" "$1/docs" "$1/deploy" | grep -vF -- "--depth 1 --single-branch -b deploy"' _ "$QUELLE"
clone_line="$(grep -m1 -E 'git clone .*newsletter-rs\.git' "$QUELLE/deploy/branch/README.md")"
clone_line="${clone_line%% && *}"
clone_line="${clone_line/https:\/\/github.com\/MagicalWig34653\/newsletter-rs.git/$URL}"
"$B" -c "${clone_line/\/srv\/newsletter/$INST}" >/dev/null 2>&1
pruefe "  the documented command gives a folder under 1 MB" smaller_than "$INST" 1024
pruefe "  one commit, only origin/deploy" bash -c '[ "$(git -C "$1" rev-list --count HEAD)" = 1 ]' _ "$INST"
pruefe "  no other branch" only_deploy "$INST"

printf 'SECRET=keep-me\n' > "$INST/.env"; chmod 600 "$INST/.env"; mkdir -p "$INST/backups"; echo dump > "$INST/backups/one"
new_deploy README.md; big_file screenshot.png; upstream branch brain/new-picture
pruefe "pull-deploy.sh brings the newest operating files" pull_deploy
pruefe "  folder is at the newest deploy commit" at_upstream "$INST"
pruefe "  still without history, other branches not fetched" bash -c '[ "$(git -C "$1" rev-list --count HEAD)" = 1 ]' _ "$INST"
pruefe "  still under 1 MB" smaller_than "$INST" 1024
pruefe "  .env and backups untouched" bash -c 'grep -qx SECRET=keep-me "$1/.env" && grep -qx dump "$1/backups/one"' _ "$INST"

new_deploy README.md; echo "# operator" >> "$INST/CHANGELOG.md"
pruefe "an uncommitted change of the operator survives the pull" pull_deploy
pruefe "  change still there, folder up to date" bash -c 'grep -qx "# operator" "$1/CHANGELOG.md"' _ "$INST"
pruefe "  and the newest commit is checked out" at_upstream "$INST"
git -C "$INST" checkout -q CHANGELOG.md
new_deploy README.md; echo "# mine" >> "$INST/README.md"
pruefe "a conflicting change stops the pull" nicht pull_deploy
pruefe "  and is not overwritten" grep -qx "# mine" "$INST/README.md"
git -C "$INST" checkout -q README.md
pruefe "  after undoing it the pull works" pull_deploy
pruefe "  newest commit" at_upstream "$INST"
echo "# server" >> "$INST/CHANGELOG.md"; g -C "$INST" commit -qam "server change"; new_deploy README.md
mine="$(git -C "$INST" rev-parse HEAD)"
pruefe "a local commit stops the pull" nicht pull_deploy
pruefe "  and stays checked out" gleich "$(git -C "$INST" rev-parse HEAD)" "$mine"
pruefe "  with a message that says why" grep -qi "commit" "$DS/pull.out"
git -C "$INST" reset -q --hard HEAD~1

upstream checkout -q deploy; upstream tag deploy-9.9.9; upstream checkout -q main; new_deploy README.md
ENV_FILE="$INST/.env" NEWSLETTER_RELEASE_CHANNEL=stable "$B" -c 'set -uo pipefail; source "$1"; ROOT="$2" DRY=0; sync_operating_files 9.9.9' \
  _ "$INST/deploy/swarm/lib.sh" "$INST" >/dev/null 2>&1; rc=$?
pruefe "stable: the release scripts come without history too" bash -c \
  '[ "$1" = 10 ] && [ "$(git -C "$2" rev-list --count HEAD)" = 1 ]' _ "$rc" "$INST"
pruefe "  and the folder stays under 1 MB" smaller_than "$INST" 1024
pruefe "  back to branch deploy afterwards" pull_deploy

# ---------------------------------------------------------------- update.sh fetches itself (card C8FE5D64)
# Real git against a throwaway origin, docker is the stub: CUR = --tag, so update.sh ends after the file sync.
echo "== update.sh: fetches the operating files itself, shrinks .git, keeps local changes"
server() { # DIR [clone options...]: operations checkout with .env, override file and backups
  local d="$1"; shift
  [ $# -gt 0 ] || set -- --depth 1 --single-branch
  g clone -q "$@" -b deploy "$URL" "$d" 2>/dev/null
  printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\nNEWSLETTER_RELEASE_CHANNEL=rolling\nSECRET=keep-me\n' > "$d/.env"; chmod 600 "$d/.env"
  mkdir -p "$d/backups"; echo dump > "$d/backups/one"; echo "services: {}" > "$d/compose.override.yaml"
}
untouched() { grep -qx SECRET=keep-me "$1/.env" && grep -qx dump "$1/backups/one" && grep -qx 'services: {}' "$1/compose.override.yaml"; }
update() { # DIR swarm|compose [options...]
  local d="$1" way="$2"; shift 2
  "$B" "$d/deploy/$way/update.sh" --tag sha-aaaaaaa --yes "$@" > "$DS/update.out" 2>&1 </dev/null
}
said() { grep -qF -- "$1" "$DS/update.out"; }
deploy_commit() { # SHELL-SNIPPET: run inside a checkout of branch deploy, then commit
  upstream checkout -q deploy; (cd "$SRC" && "$B" -c "$1"); upstream add -A; upstream commit -qm change; upstream checkout -q main
}
head_of() { git -C "$1" rev-parse HEAD; }
snapshot() { (cd "$1" && find . -type f -print0 | sort -z | xargs -0 cksum); }
clean_checkout() { [ -z "$(git -C "$1" status --porcelain --untracked-files=no)" ]; }
script_marker='sed "s/^set -euo pipefail\$/set -euo pipefail\necho NEW-SCRIPT/" deploy/$way/update.sh > x && cat x > deploy/$way/update.sh && rm x'

for way in swarm compose; do
  S="$DS/srv-$way"; server "$S"
  pruefe "$way: fresh install, nothing to fetch" update "$S" "$way"
  pruefe "  says the files are current" said "Betriebsdateien sind aktuell"
  pruefe "  and does not shrink a small folder" nicht said "Git-Ordner"
  deploy_commit "way=$way; $script_marker"
  before="$(snapshot "$S")"
  pruefe "$way: --dry-run with a newer state" update "$S" "$way" --dry-run
  pruefe "  names the changed file" said "deploy/$way/update.sh"
  pruefe "  and changes nothing, not even in .git" gleich "$(snapshot "$S")" "$before"
  pruefe "$way, rolling: update.sh fetches the newest files itself" update "$S" "$way"
  pruefe "  folder is at the newest deploy commit" at_upstream "$S"
  pruefe "  names what changed" said "deploy/$way/update.sh"
  pruefe "  restarts exactly once with the new script" gleich "$(grep -c NEW-SCRIPT "$DS/update.out")" 1
  pruefe "  and reaches the update itself" said "läuft bereits auf sha-aaaaaaa"
  pruefe "  .env, override and backups untouched" untouched "$S"
  deploy_commit "echo '# again' >> README.md"
  mv "$SRC" "$SRC.gone"; old="$(head_of "$S")"
  pruefe "$way: GitHub unreachable stops with a clear message" nicht update "$S" "$way"
  pruefe "  says so" said "GitHub ist nicht erreichbar"
  pruefe "  and changes nothing" gleich "$(head_of "$S")" "$old"
  pruefe "  --no-fetch runs with the files at hand" update "$S" "$way" --no-fetch
  pruefe "  --redeploy needs no GitHub" "$B" "$S/deploy/$way/update.sh" --redeploy --dry-run --yes
  mv "$SRC.gone" "$SRC"
  pruefe "  loop guard: no second fetch after a restart" env NEWSLETTER_SKRIPTE_GEWECHSELT=1 "$B" "$S/deploy/$way/update.sh" --tag sha-aaaaaaa --yes
  pruefe "  folder unchanged by it" gleich "$(head_of "$S")" "$old"
done

# Acceptance finding 1: a folder git refuses to read (other owner) must never end the fetch silently.
for way in swarm compose; do
  R="$DS/foreign-$way"; server "$R"; deploy_commit "echo '# owner' >> README.md"; old="$(head_of "$R")"
  # CI runners ship safe.directory=*, so keep system and user config out of this test.
  export GIT_TEST_ASSUME_DIFFERENT_OWNER=1 GIT_CONFIG_NOSYSTEM=1 GIT_CONFIG_GLOBAL=/dev/null
  pruefe "$way: folder of another user stops the update" nicht update "$R" "$way"
  pruefe "  says that git cannot read it, and what to do" bash -c 'grep -q "Git kann" "$1" && grep -q "safe.directory" "$1" && grep -q -- "--no-fetch" "$1"' _ "$DS/update.out"
  pruefe "  the update itself is not reached" nicht said "läuft bereits"
  pruefe "  --no-fetch still runs" update "$R" "$way" --no-fetch
  unset GIT_TEST_ASSUME_DIFFERENT_OWNER GIT_CONFIG_NOSYSTEM GIT_CONFIG_GLOBAL
  pruefe "  nothing was changed meanwhile" gleich "$(head_of "$R")" "$old"
  rm -rf "$R/.git"
  pruefe "$way: folder without git: update runs" update "$R" "$way"
  pruefe "  and says that nothing was fetched" said "kein Git-Ordner"
done

# Acceptance finding 2: stable --dry-run shows the target release, the changed files and conflicts.
dry_stable() { # RELEASE DIR swarm|compose
  STUB_RELEASE="$1" "$B" "$2/deploy/$3/update.sh" --dry-run --yes > "$DS/update.out" 2>&1 </dev/null
}
for way in swarm compose; do
  Q="$DS/stable-$way"; server "$Q"; sed -i.bak 's/CHANNEL=rolling/CHANNEL=stable/' "$Q/.env"; rm "$Q/.env.bak"
  release="7.7.1"; [ "$way" = swarm ] || release="7.7.2"
  deploy_commit "echo '# release $way' >> docs/BETRIEB.md"; upstream tag "deploy-$release" deploy
  before="$(snapshot "$Q")"
  pruefe "$way: stable --dry-run with a newer release" dry_stable "$release" "$Q" "$way"
  pruefe "  names the target version" said "$release"
  pruefe "  lists the changed file" said "docs/BETRIEB.md"
  pruefe "  changes nothing" gleich "$(snapshot "$Q")" "$before"
  echo "# mine" >> "$Q/docs/BETRIEB.md"; before="$(snapshot "$Q")"
  pruefe "$way: stable --dry-run reports the conflict" nicht dry_stable "$release" "$Q" "$way"
  pruefe "  says so and names the file" bash -c 'grep -q widersprechen "$1" && grep -q "docs/BETRIEB.md" "$1"' _ "$DS/update.out"
  pruefe "  changes nothing" gleich "$(snapshot "$Q")" "$before"
  export STUB_CURL_FEHLER=1
  pruefe "$way: stable --dry-run without the release list still runs" dry_stable "$release" "$Q" "$way"
  pruefe "  says the release could not be read" said "nicht abrufbar"
  unset STUB_CURL_FEHLER
done

echo "== local changes"
L="$DS/local"; server "$L"
deploy_commit "echo '# upstream' >> docs/BETRIEB.md"
git -C "$SRC" show deploy:docs/BETRIEB.md > "$L/docs/BETRIEB.md"
pruefe "same content as upstream: taken over" update "$L" swarm
pruefe "  nothing left modified" clean_checkout "$L"
pruefe "  newest commit" at_upstream "$L"

echo "# operator" >> "$L/deploy/swarm/stack.yaml"; chmod +x "$L/CHANGELOG.md"
deploy_commit "echo '# upstream' >> README.md"
pruefe "change in a file upstream left alone: kept" update "$L" swarm
pruefe "  still there" grep -qx "# operator" "$L/deploy/swarm/stack.yaml"
pruefe "  mode change kept" test -x "$L/CHANGELOG.md"
pruefe "  named in the output" said "deploy/swarm/stack.yaml"
pruefe "  newest commit" at_upstream "$L"
pruefe "  and without any newer state it still runs" update "$L" compose

deploy_commit "{ echo '# upstream top'; cat deploy/swarm/stack.yaml; } > x && cat x > deploy/swarm/stack.yaml && rm x"
pruefe "both changed, different places: merged" update "$L" swarm
pruefe "  both changes present" bash -c 'grep -qx "# operator" "$1" && grep -qx "# upstream top" "$1"' _ "$L/deploy/swarm/stack.yaml"
pruefe "  newest commit" at_upstream "$L"

refused() { # NAME FILE: update stops before any change and names the file
  local old before
  old="$(head_of "$L")"; before="$(cksum < "$L/$2" 2>/dev/null || echo gone)"
  pruefe "$1: stops" nicht update "$L" swarm
  pruefe "  names $2" said "$2"
  pruefe "  head unchanged" gleich "$(head_of "$L")" "$old"
  pruefe "  file unchanged" gleich "$(cksum < "$L/$2" 2>/dev/null || echo gone)" "$before"
  pruefe "  other local change unchanged" grep -qx "# operator" "$L/deploy/swarm/stack.yaml"
}
echo "# mine" >> "$L/README.md"; deploy_commit "echo '# theirs' >> README.md"
refused "conflicting change" README.md
git -C "$L" checkout -q README.md
pruefe "  after undoing it the update works" update "$L" swarm

rm "$L/README.md"; deploy_commit "echo '# theirs 2' >> README.md"
refused "deleted here, changed upstream" README.md
git -C "$L" checkout -q README.md; update "$L" swarm

echo "# staged" >> "$L/README.md"; git -C "$L" add README.md; git -C "$L" show HEAD:README.md > "$L/README.md"
deploy_commit "echo '# x' >> CHANGELOG.md"
refused "change only staged" README.md
git -C "$L" reset -q --hard; echo "# operator" >> "$L/deploy/swarm/stack.yaml"

echo mine > "$L/docs/new.md"; deploy_commit "echo theirs > docs/new.md"
refused "own file where upstream adds another one" docs/new.md
echo theirs > "$L/docs/new.md"
pruefe "  same content: taken over" update "$L" swarm
pruefe "  and tracked now" git -C "$L" ls-files --error-unmatch docs/new.md
pruefe "  .env, override and backups untouched" untouched "$L"

echo "== shrinking the git folder"
big() { ! smaller_than "$1/.git" 3000; }
F="$DS/full"; server "$F" --no-single-branch
g -C "$F" branch main origin/main; g -C "$F" branch server/host-local
pruefe "old full clone is big" big "$F"
pruefe "  update.sh shrinks it" update "$F" swarm
pruefe "  .git under 1 MB" smaller_than "$F/.git" 1024
pruefe "  only branch deploy and origin/deploy, no tags" gleich \
  "$(git -C "$F" for-each-ref --format='%(refname)' | tr '\n' ' ')" "refs/heads/deploy refs/remotes/origin/deploy "
pruefe "  one commit" gleich "$(git -C "$F" rev-list --count --all)" 1
pruefe "  names size before and after" bash -c 'grep -q "Git-Ordner verkleinert: vorher .*, nachher " "$1"' _ "$DS/update.out"
pruefe "  .env, override and backups untouched" untouched "$F"
deploy_commit "echo '# after shrinking' >> README.md"; big_file later.bin
pruefe "  next update works and stays small" update "$F" compose
pruefe "  newest commit" at_upstream "$F"
pruefe "  still under 1 MB" smaller_than "$F/.git" 1024
pruefe "  plain git pull stays small too" bash -c 'git -C "$1" pull -q --ff-only && [ "$(du -sk "$1/.git" | cut -f1)" -lt 1024 ]' _ "$F"

not_shrunk() { # NAME DIR WORD: update runs, folder stays, output says what was found
  pruefe "$1: update runs" update "$2" swarm
  pruefe "  newest commit" at_upstream "$2"
  pruefe "  not shrunk" big "$2"
  pruefe "  says what it found" said "$3"
}
O="$DS/own-branch"; server "$O" --no-single-branch
g -C "$O" checkout -qb server/own; echo "# own" >> "$O/CHANGELOG.md"; g -C "$O" commit -qam own; g -C "$O" checkout -q deploy
deploy_commit "echo '# o' >> README.md"
not_shrunk "own commit on another branch" "$O" server/own
pruefe "  branch still there" git -C "$O" rev-parse -q --verify server/own
T="$DS/own-stash"; server "$T" --no-single-branch
echo "# parked" >> "$T/CHANGELOG.md"; g -C "$T" stash -q
deploy_commit "echo '# t' >> README.md"
not_shrunk "stash" "$T" Stash
pruefe "  stash still there" bash -c '[ -n "$(git -C "$1" stash list)" ]' _ "$T"
W="$DS/own-worktree"; server "$W" --no-single-branch
g -C "$W" worktree add -q --detach "$DS/extra-worktree"
deploy_commit "echo '# w' >> README.md"
not_shrunk "second worktree" "$W" Worktree
G="$DS/own-tag"; server "$G" --no-single-branch
g -C "$G" checkout -q --detach; echo "# tagged" >> "$G/CHANGELOG.md"; g -C "$G" commit -qam tagged; g -C "$G" tag keep-me; g -C "$G" checkout -q deploy
deploy_commit "echo '# g' >> README.md"
not_shrunk "own commit held by a tag" "$G" keep-me

DEV="$DS/dev"; g clone -q "$URL" "$DEV" 2>/dev/null; g -C "$DEV" checkout -q deploy
: > "$DEV/Cargo.toml"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\nNEWSLETTER_RELEASE_CHANNEL=rolling\n' > "$DEV/.env"
deploy_commit "echo '# d' >> README.md"; old="$(head_of "$DEV")"
pruefe "development folder: update runs" update "$DEV" swarm
pruefe "  nothing fetched or checked out" gleich "$(head_of "$DEV")" "$old"
pruefe "  not shrunk" big "$DEV"
pruefe "  says why" said "kein Betriebs-Checkout"

# The state found on a real server: full clone, only remote refs removed, shallow fetch after deploy had moved on.
half_shrunk() { # DIR
  server "$1" --no-single-branch; g -C "$1" branch main v0.1.0
  deploy_commit "echo '# h' >> README.md"
  g -C "$1" config remote.origin.fetch +refs/heads/deploy:refs/remotes/origin/deploy
  git -C "$1" for-each-ref --format='delete %(refname)' refs/remotes | git -C "$1" update-ref --no-deref --stdin
  g -C "$1" fetch -q --depth 1 origin +refs/heads/deploy:refs/remotes/origin/deploy
  g -C "$1" reflog expire --expire=now --all; g -C "$1" gc -q --prune=now
}
HALF="$DS/half"; half_shrunk "$HALF"
pruefe "half shrunk folder is still big" big "$HALF"
pruefe "  update.sh finishes it, without a false stop" update "$HALF" swarm
pruefe "  .git under 1 MB" smaller_than "$HALF/.git" 1024
pruefe "  newest operating files" at_upstream "$HALF"
HALF2="$DS/half2"; half_shrunk "$HALF2"
pruefe "pull-deploy.sh also works after a shallow fetch by hand" "$B" "$HALF2/scripts/pull-deploy.sh"
pruefe "  newest operating files" at_upstream "$HALF2"
g -C "$INST" config --add remote.origin.fetch +refs/heads/main:refs/remotes/origin/main
pruefe "pull-deploy.sh replaces several fetch lines by deploy alone" bash -c \
  '"$1" "$2/scripts/pull-deploy.sh" && [ "$(git -C "$2" config --get-all remote.origin.fetch)" = +refs/heads/deploy:refs/remotes/origin/deploy ]' _ "$B" "$INST"

# ---------------------------------------------------------------- git pull on a release state (card CA9FF6D9)
# Real git: a release commit beside the branch as deploy-branch.yml makes it, shallow server clones as documented.
echo "== git pull on a release state"
RP="$WORK/release-pull"; RO="$RP/origin.git"; RD="$RP/deploy"; mkdir -p "$RP"
g init -q --bare "$RO"; g init -q -b deploy "$RD"; g -C "$RD" remote add origin "file://$RO"
"$B" "$QUELLE/deploy/branch/export.sh" "$RD"
g -C "$RD" add -A; g -C "$RD" commit -qm "deploy 1"
echo "# 1.0.0" >> "$RD/README.md"; g -C "$RD" commit -qam "deploy: Release v1.0.0"; g -C "$RD" tag deploy-1.0.0
g -C "$RD" reset -q --hard HEAD~1; echo "# main moved on" >> "$RD/CHANGELOG.md"; g -C "$RD" commit -qam "deploy 2"
g -C "$RD" push -q origin deploy deploy-1.0.0
plain_git() { env GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1 git "$@"; }
pull_ok() { plain_git -C "$1" pull > "$RP/git.out" 2>&1 && ! grep -qiE "divergent|fatal|error|conflict" "$RP/git.out"; }
release_server() { # DIR CHANNEL: documented clone of branch deploy
  g clone -q --depth 1 --single-branch -b deploy "file://$RO" "$1" 2>/dev/null
  printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\nNEWSLETTER_RELEASE_CHANNEL=%s\n' "$2" > "$1/.env"
}
to_release() { "$B" "$1/scripts/pull-deploy.sh" --tag deploy-1.0.0 > "$RP/pull.out" 2>&1; }
run_update() { # DIR WAY [env...]
  local d="$1" way="$2"; shift 2
  env "$@" "$B" "$d/deploy/$way/update.sh" --tag sha-aaaaaaa --yes > "$RP/update.out" 2>&1 </dev/null &&
    ! grep -q "kein Betriebs-Checkout" "$RP/update.out"
}
for way in swarm compose; do
  # As a release script before this rule left the folder: on the tag, git pull still aimed at the branch.
  S="$RP/$way-old"; release_server "$S" stable; to_release "$S"
  g -C "$S" config --replace-all remote.origin.fetch +refs/heads/deploy:refs/remotes/origin/deploy
  pruefe "$way: left by an older script, git pull reports diverged branches" nicht pull_ok "$S"
  g -C "$S" checkout -q deploy-1.0.0
  pruefe "  the new script, restarted by the old one, finishes the switch" run_update "$S" "$way" NEWSLETTER_SKRIPTE_GEWECHSELT=1
  pruefe "  git pull then ends cleanly" pull_ok "$S"
  for channel in stable rolling; do
    S="$RP/$way-$channel"; release_server "$S" "$channel"
    pruefe "$way, $channel: switch to the release state" to_release "$S"
    pruefe "  git pull ends cleanly" pull_ok "$S"
    pruefe "  again: still clean" pull_ok "$S"
    pruefe "  update.sh afterwards works" run_update "$S" "$way"
    pruefe "  and git pull is still clean" pull_ok "$S"
  done
  pruefe "$way, rolling: update.sh went back to the branch" \
    gleich "$(g -C "$RP/$way-rolling" symbolic-ref --short HEAD)" deploy
  pruefe "  and says that git pull is not needed" grep -qF "git pull ist nicht nötig" "$RP/update.out"
done

# ---------------------------------------------------------------- newest release without its image (card 14B52CFB)
echo "== update.sh: Release ohne Abbild (wird noch gebaut)"
BM="$WORK/bin-manifest"; mkdir -p "$BM"
cat > "$BM/docker" <<EOF
#!/usr/bin/env bash
case "\$1 \${2:-}" in
  "inspect --format") echo healthy; exit 0 ;;
  "compose "*) case "\$*" in *" ps -q app") echo cid; exit 0 ;; esac ;;
  "image inspect") case "\${@: -1}" in *:1.0.0) exit 1 ;; esac ;; # not on this server yet
  "manifest inspect")
    printf 'docker %s\n' "\$*" >> "\$STUB_LOG"
    [ -z "\${STUB_MANIFEST_ERROR:-}" ] || { echo "\$STUB_MANIFEST_ERROR" >&2; exit 1; }
    exit 0 ;;
esac
exec "\${STUB_BASE:-$BIN2}/docker" "\$@"
EOF
chmod +x "$BM/docker"
state() { { g -C "$1" rev-parse HEAD; g -C "$1" symbolic-ref -q HEAD; g -C "$1" status --porcelain; cat "$1/.env"; } 2>&1; }
missing_image_run() { # DIR WAY ERROR [args...]
  local d="$1" way="$2" error="$3"; shift 3
  : > "$STUB_LOG"
  PATH="$BM:$PATH" STUB_RELEASE=1.0.0 STUB_MANIFEST_ERROR="$error" NEWSLETTER_WARTEN=0 \
    timeout 60 "$B" "$d/deploy/$way/update.sh" --yes "$@" > "$RP/missing.out" 2>&1 </dev/null
}
for way in swarm compose; do
  for missing in "manifest unknown" "no such manifest: ghcr.io/magicalwig34653/newsletter-rs:1.0.0"; do
    S="$RP/$way-missing-${missing%% *}"; release_server "$S" stable
    sed -i.x 's/^NEWSLETTER_IMAGE_TAG=.*/NEWSLETTER_IMAGE_TAG=0.9.0/' "$S/.env"; rm -f "$S/.env.x"
    state "$S" > "$RP/before"
    missing_image_run "$S" "$way" "$missing"; rc=$?
    pruefe "$way, $missing: Abbruch" nicht gleich "$rc" 0
    pruefe "  sagt: wird noch gebaut" enthaelt "$RP/missing.out" "Version 1.0.0 wird noch gebaut, bitte später erneut"
    pruefe "  Betriebsdateien und .env unverändert" gleich "$(state "$S")" "$(cat "$RP/before")"
    pruefe "  nichts gezogen, angelegt oder ausgerollt" nicht grep -qE '^docker (pull|create |stack|service|secret create|compose .*(pull|up|run))' "$STUB_LOG"
  done
  missing_image_run "$S" "$way" "manifest unknown" --dry-run; rc=$?
  pruefe "  --dry-run sagt es auch" bash -c '[ "$1" != 0 ] && grep -q "wird noch gebaut" "$2"' _ "$rc" "$RP/missing.out"
  missing_image_run "$S" "$way" "dial tcp: lookup ghcr.io: no such host" --dry-run
  pruefe "$way: Registry nicht erreichbar heißt nicht 'wird noch gebaut'" nicht grep -q "wird noch gebaut" "$RP/missing.out"
  missing_image_run "$S" "$way" "" --dry-run
  pruefe "$way: Abbild da: weiter wie bisher" bash -c 'grep -q "^docker manifest inspect .*newsletter-rs:1.0.0" "$1" && ! grep -q "wird noch gebaut" "$2"' _ "$STUB_LOG" "$RP/missing.out"
done

echo "== setup.sh: Erstinstallation, Release ohne Abbild"
printf 'db geheim\n' > "$RP/db-pw"
first_setup() { # DIR WAY ERROR
  local d="$1" way="$2" args=(--yes --domain newsletter.example.test) base="$BIN2"
  [ "$way" = compose ] || { base="$BIN3"
    args+=(--swarm-init --db-host db.example.test --db-admin-user root --db-admin-password-file "$RP/db-pw"); }
  : > "$STUB_LOG"
  PATH="$BM:$PATH" STUB_BASE="$base" STUB_SWARM=inactive STUB_RELEASE=1.0.0 STUB_TAG=1.0.0 STUB_MANIFEST_ERROR="$3" NEWSLETTER_WARTEN=0 \
    timeout 60 "$B" "$d/deploy/$way/setup.sh" "${args[@]}" > "$RP/setup.out" 2>&1 </dev/null
}
files() { (cd "$1" && find . -path ./.git -prune -o -type f -print | sort); }
for way in swarm compose; do
  S="$RP/$way-first"; release_server "$S" stable; rm -f "$S/.env" "$STUB_DIR"/secret.* "$STUB_DIR/swarm-an"
  files "$S" > "$RP/before"
  first_setup "$S" "$way" "manifest unknown"; rc=$?
  pruefe "$way: Abbruch" nicht gleich "$rc" 0
  pruefe "  sagt: wird noch gebaut" enthaelt "$RP/setup.out" "Version 1.0.0 wird noch gebaut, bitte später erneut. Am System wurde nichts geändert."
  pruefe "  keine Datei angelegt (.env, Schlüsseldatei)" gleich "$(files "$S")" "$(cat "$RP/before")"
  pruefe "  kein swarm init, keine Datenbank, kein Secret, nichts gestartet" nicht grep -qE '^docker (swarm init|run |secret create|pull|stack|service|compose .*(pull|up|run))' "$STUB_LOG"
  first_setup "$S" "$way" ""; rc=$?
  [ "$rc" = 0 ] || tail -n 15 "$RP/setup.out"
  pruefe "$way: derselbe Befehl läuft durch, sobald das Abbild da ist" bash -c '[ "$1" = 0 ] && grep -qx NEWSLETTER_IMAGE_TAG=1.0.0 "$2"' _ "$rc" "$S/.env"
done

echo
echo "$((anzahl - fehler)) von $anzahl Prüfungen grün"
[ "$fehler" = 0 ]
