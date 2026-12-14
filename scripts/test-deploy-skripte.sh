#!/usr/bin/env bash
# Test der Betriebsskripte deploy/swarm/setup.sh, settings.sh und update.sh --redeploy, ohne Docker und ohne Server:
# docker und whiptail sind Stubs auf PATH, der Projektordner ist ein Wegwerf-Ordner wie der Checkout von deploy.
#   scripts/test-deploy-skripte.sh        (braucht Bash 4.4+, auf macOS /opt/homebrew/bin/bash; make test wählt sie)
# Geprüft: --set gültig/ungültig, Grenzen, unbekannte Variablen, Quotierung (die .env wird wie in update.sh per Bash
# gelesen), --check, Sicherung, Modus 0600, Geheimnisse nie in Datei oder Ausgabe, Menü; setup.sh --dry-run ändert
# nichts, nicht-interaktiver Lauf legt .env und die Secrets an (Schlüssel der Mailserver-Passwörter erzeugt), fragt
# keinen Mailserver ab, nie still überschreiben; update.sh legt einen fehlenden Schlüssel einmal an.
# shellcheck disable=SC2016,SC2012  # $ und Backticks in Testdaten sind Absicht; Sicherungen per ls gezählt
set -uo pipefail
QUELLE="$(cd "$(dirname "$0")/.." && pwd)"
B="${BASH:-bash}"
WORK="$(mktemp -d)"; trap 'rm -rf "$WORK"' EXIT
mkdir -p "$WORK/bin"
unset NO_COLOR NEWSLETTER_FARBE NEWSLETTER_UI NO_TUI # die Prüfungen setzen sie selbst
export STUB_LOG="$WORK/stub.log" STUB_DIR="$WORK/stub"
mkdir -p "$STUB_DIR"

cat > "$WORK/bin/docker" <<'EOF'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "info --format") echo "${STUB_MANAGER:-true}" ;;
  "secret inspect") for s in ${STUB_SECRETS:-}; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") [ -z "${STUB_SECRET_FEHLER:-}" ] || exit 1; cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "ps -q") echo "${STUB_PS:-}" ;;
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
chmod +x "$WORK/bin/docker" "$WORK/bin/whiptail"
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

projekt() { # Ordner -> Projektordner wie der Checkout von deploy
  mkdir -p "$1/deploy/swarm"
  cp "$QUELLE/.env.example" "$1/"
  local f
  for f in lib.sh setup.sh settings.sh update.sh admin.sh healthcheck.sh stack.yaml stack.node.yaml stack.smtp-pass.yaml config-registry.tsv config-help.tsv; do
    cp "$QUELLE/deploy/swarm/$f" "$1/deploy/swarm/" 2>/dev/null || true
  done
  mkdir -p "$1/deploy/compose"
  cp "$QUELLE"/deploy/compose/* "$1/deploy/compose/" 2>/dev/null || true
}

# ---------------------------------------------------------------- settings.sh
P="$WORK/einstellungen"; projekt "$P"
S="$P/deploy/swarm/settings.sh"; E="$P/.env"
neu() { rm -f "$E" "$E".bak.*; cp "$P/.env.example" "$E"; chmod 600 "$E"; : > "$STUB_LOG"; }
st() { "$B" "$S" "$@"; }

echo "== Tabellen"
pruefe "jede Variable der Vorlage steht in config-registry.tsv" \
  bash -c 'for k in $(grep -oE "^[A-Z][A-Z0-9_]*=" "$1/.env.example" | tr -d =); do
             awk -F"\t" -v k="$k" "\$1 == k { f = 1 } END { exit !f }" "$1/deploy/swarm/config-registry.tsv" || { echo "$k"; exit 1; }
           done' _ "$P"
pruefe "jede Zeile der Tabelle hat 11 Spalten" \
  awk -F'\t' '!/^#/ && NF && NF != 11 { bad = 1 } END { exit bad }' "$P/deploy/swarm/config-registry.tsv"
pruefe "Tabelle kennt nur Variablen der Vorlage und der Stacks (außer Geheimnisse und Zustand von update.sh)" \
  bash -c 'for k in $(awk -F"\t" "!/^#/ && NF { print \$1 }" "$1/deploy/swarm/config-registry.tsv"); do
             [ "$k" = DATABASE_URL ] || [ "$k" = DB_PASSWORD ] || [ "$k" = NEWSLETTER_IMAGE_TAG_PREVIOUS ] || [ "$k" = DATABASE_URL_SECRET ] || grep -q "^$k=" "$1/.env.example" || grep -qw "$k" "$1/deploy/swarm/stack.yaml" "$1/deploy/swarm/stack.node.yaml" "$1/deploy/compose/compose.yaml" || { echo "$k"; exit 1; }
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
pruefe "  --set rollt nicht aus (kein docker-Aufruf)" nicht test -s "$STUB_LOG"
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
pruefe "--set SMTP_PASS: Exit 2" bash -c '"$1" "$2" --env "$3" --set SMTP_PASS=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set DATABASE_URL: Exit 2" bash -c '"$1" "$2" --env "$3" --set DATABASE_URL=mysql://u:streng-geheim@db/n; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set MARIADB_PASSWORD: Exit 2" bash -c '"$1" "$2" --env "$3" --set MARIADB_PASSWORD=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "  nichts davon in der Datei" nicht grep -q streng-geheim "$E"
echo 'SMTP_PASS=streng-geheim' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "--check: Geheimnis in der Datei ist ein Fehler" gleich "$rc" 1
pruefe "  Meldung nennt SMTP_PASS" enthaelt "$WORK/check.out" SMTP_PASS
pruefe "  aber nie den Wert" nicht enthaelt "$WORK/check.out" streng-geheim
st --env "$E" --list > "$WORK/list.out" 2>&1
pruefe "--list zeigt den Wert nicht" nicht enthaelt "$WORK/list.out" streng-geheim
pruefe "--get SMTP_PASS verweigert" bash -c '"$1" "$2" --env "$3" --get SMTP_PASS; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set an anderer Stelle schreibt das Geheimnis nicht weiter" st --env "$E" --unset SMTP_PASS
pruefe "  --unset löscht die Zeile mit dem Geheimnis (nicht auskommentiert)" nicht grep -q streng-geheim "$E"

echo "== --check"
neu
echo 'NEWSLETTER_UNBEKANNT=1' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "unbekannte Variable: Exit 1" gleich "$rc" 1
pruefe "  Meldung nennt sie" enthaelt "$WORK/check.out" NEWSLETTER_UNBEKANNT
neu
echo 'NEWSLETTER_SEND_PER_DAY=viele' >> "$E"
pruefe "ungültiger Wert in der Datei: Exit 1" bash -c '"$1" "$2" --env "$3" --check; [ $? = 1 ]' _ "$B" "$S" "$E"
neu
echo 'NEWSLETTER_TOPIC=zwei Wörter' >> "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1; rc=$?
pruefe "Leerzeichen ohne Anführungszeichen: Exit 1 (update.sh könnte die Datei nicht lesen)" gleich "$rc" 1
pruefe "  Meldung nennt update.sh" enthaelt "$WORK/check.out" update.sh
neu; chmod 644 "$E"
st --env "$E" --check > "$WORK/check.out" 2>&1
pruefe "Modus 644: Warnung" enthaelt "$WORK/check.out" 600
pruefe "Speichern setzt 0600" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SWARM_PORT=38101 && [ "$(stat -c %a "$3" 2>/dev/null || stat -f %Lp "$3")" = 600 ]' _ "$B" "$S" "$E"
pruefe "--info erklärt eine Variable" bash -c '"$1" "$2" --env "$3" --info NEWSLETTER_TRUSTED_PROXIES | grep -q "nur beim ersten Start"' _ "$B" "$S" "$E"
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
pruefe "Menü: keine Werte, die nur beim ersten Start wirken" \
  nicht grep -q 'NEWSLETTER_SIGNUP\|Übernahme vom alten Stand' "$STUB_LOG.wt"
pruefe "Menü: nichts ausgerollt" nicht grep -q 'update.sh\|stack deploy' "$STUB_LOG"

echo "== Nur beim ersten Start gelesen: nicht angeboten (Karte 11D4B3AD)"
NUR_START=(NEWSLETTER_SIGNUP_HEADING NEWSLETTER_SIGNUP_INTRO NEWSLETTER_SIGNUP_BUTTON NEWSLETTER_TOPIC
  NEWSLETTER_ACCENT_COLOR NEWSLETTER_CONSENT_VERSION NEWSLETTER_TRUSTED_PROXIES NEWSLETTER_REPORT_TO
  NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_MCP_HTTP NEWSLETTER_FOTO_QUELLEN NEWSLETTER_SENDER_NAME SMTP_HOST SMTP_PORT
  SMTP_TLS SMTP_USER SMTP_FROM NEWSLETTER_SEND_PER_MINUTE NEWSLETTER_SEND_PER_HOUR NEWSLETTER_SEND_PER_DAY
  WEBSITE_KEY_SECRET TURNSTILE_SECRET_SECRET)
neu; cp "$E" "$WORK/vorher"
st --env "$E" --list > "$WORK/list.out" 2>&1
for k in "${NUR_START[@]}" SMTP_PASS NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET; do
  pruefe "--list ohne $k" nicht grep -q "^$k " "$WORK/list.out"
done
for k in "${NUR_START[@]}"; do
  st --env "$E" --set "$k=x" > "$WORK/nur.out" 2>&1; rc=$?
  pruefe "--set $k: abgelehnt, weil ohne Wirkung" bash -c '[ "$1" = 2 ] && grep -q "Verwaltung" "$2"' _ "$rc" "$WORK/nur.out"
done
for k in NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET; do
  st --env "$E" --secret-file "$k=$WORK/vorher" > "$WORK/nur.out" 2>&1; rc=$?
  pruefe "--secret-file $k: abgelehnt" bash -c '[ "$1" != 0 ] && grep -q "Verwaltung" "$2"' _ "$rc" "$WORK/nur.out"
done
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
pruefe "  Datei unverändert" cmp -s "$E" "$WORK/vorher"
echo 'NEWSLETTER_SIGNUP_HEADING=Alt' >> "$E"
pruefe "--check: alte Einträge in der .env bleiben erlaubt" st --env "$E" --check
pruefe "--unset räumt einen alten Eintrag weg" st --env "$E" --unset NEWSLETTER_SIGNUP_HEADING
pruefe "  Zeile auskommentiert" grep -q '^# NEWSLETTER_SIGNUP_HEADING=' "$E"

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

echo "== Repliken und bevorzugter Node"
neu
pruefe "--set Repliken und Node: angenommen" st --env "$E" --set NEWSLETTER_REPLICAS=3 --set NEWSLETTER_BEVORZUGTER_NODE=knoten-2
pruefe "  gespeichert" bash -c 'grep -qx NEWSLETTER_REPLICAS=3 "$1" && grep -qx NEWSLETTER_BEVORZUGTER_NODE=knoten-2 "$1"' _ "$E"
for w in 0 11 zwei; do
  pruefe "--set NEWSLETTER_REPLICAS=$w: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_REPLICAS=$w"
done
pruefe "--set Node mit Leerzeichen: abgelehnt" nicht st --env "$E" --set "NEWSLETTER_BEVORZUGTER_NODE=a b"

# ---------------------------------------------------------------- setup.sh
echo "== setup.sh"
EINGABE=(--public-url https://newsletter.example.test
  --report-to pruefer@example.test --test-addresses "pruefer@example.test,zweite@example.test"
  --trusted-proxies 10.0.0.0/8 --db-host db.example.test --db-user newsletter --db-name newsletter
  --db-password-file "$WORK/db-pw" --backup-command 'echo sicherung >> /srv/newsletter/backups/log'
  --website-key-file "$WORK/website-key" --turnstile-secret-file "$WORK/turnstile"
  --port 38091 --tag sha-aaaaaaa --yes)
printf 'MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY=\n' > "$WORK/enc-key"
printf 'zu-kurz\n' > "$WORK/enc-key-kurz"
zweiunddreissig() { [ "$(openssl base64 -d -A < "$1" 2>/dev/null | wc -c | tr -d ' ')" = 32 ]; }
printf 'webschluessel-0123456789abcdef-0123456789\n' > "$WORK/website-key"
printf 'turnstile geheim 1\n' > "$WORK/turnstile"
printf 'zu-kurz\n' > "$WORK/website-key-kurz"
printf 'p@ss wort/1\n' > "$WORK/db-pw"

H="$WORK/hilfe"; projekt "$H"
pruefe "--help zeigt alle Optionen bis --yes" bash -c '"$1" "$2" --help | grep -qE -- "^ +--yes +nicht nachfragen"' _ "$B" "$H/deploy/swarm/setup.sh"
pruefe "  und den Host-Port" bash -c '"$1" "$2" --help | grep -qE -- "^ +--port PORT"' _ "$B" "$H/deploy/swarm/setup.sh"
T="$WORK/trocken"; projekt "$T"; : > "$STUB_LOG"; find "$T" | sort > "$WORK/trocken.vorher"
"$B" "$T/deploy/swarm/setup.sh" --dry-run "${EINGABE[@]}" > "$WORK/trocken.out" 2>&1; rc=$?
pruefe "--dry-run: Exit 0" gleich "$rc" 0
pruefe "  keine .env angelegt" nicht test -e "$T/.env"
pruefe "  kein Secret angelegt" nicht grep -q 'secret create' "$STUB_LOG"
pruefe "  nichts ausgerollt" nicht grep -q 'stack deploy\|service' "$STUB_LOG"
pruefe "  zeigt den Trockenlauf von update.sh" enthaelt "$WORK/trocken.out" "[trocken]"
pruefe "  zeigt die Werte der .env" enthaelt "$WORK/trocken.out" "zweite@example.test"
pruefe "  nennt das Secret für den Schlüssel" enthaelt "$WORK/trocken.out" "newsletter_encryption_key"
pruefe "  zeigt nie ein Passwort" bash -c '! grep -q "p@ss\|p%40ss\|webschluessel\|turnstile geheim" "$1"' _ "$WORK/trocken.out"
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
pruefe "  fragt keinen Absender ab (Mailserver in der Verwaltung)" wert_ist "$I/.env" NEWSLETTER_SENDER_NAME ""
pruefe "  öffentliche Adresse" wert_ist "$I/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  Proxy-Netz" wert_ist "$I/.env" NEWSLETTER_TRUSTED_PROXIES 10.0.0.0/8
pruefe "  fragt keinen Postausgang ab" wert_ist "$I/.env" SMTP_HOST ""
pruefe "  keine Übernahme beim ersten Start (SMTP_FROM leer)" wert_ist "$I/.env" SMTP_FROM ""
pruefe "  Prüfadressen" wert_ist "$I/.env" NEWSLETTER_MCP_TEST_ADDRESSES "pruefer@example.test,zweite@example.test"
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
pruefe "  Passwörter nie als Argument an docker" bash -c '! grep -q "p@ss\|p%40ss\|webschluessel\|turnstile geheim" "$1"' _ "$STUB_LOG"
pruefe "  Secret newsletter_website_key" gleich "$(cat "$STUB_DIR/secret.newsletter_website_key" 2>/dev/null)" 'webschluessel-0123456789abcdef-0123456789'
pruefe "  Secret newsletter_turnstile_secret" gleich "$(cat "$STUB_DIR/secret.newsletter_turnstile_secret" 2>/dev/null)" 'turnstile geheim 1'
pruefe "  Website-Schlüssel nie in .env oder Ausgabe" bash -c '! grep -q "webschluessel\|turnstile geheim" "$1" "$2"' _ "$I/.env" "$WORK/install.out"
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
pruefe "  ohne Website-Anbindung: Secret website_key leer (aus)" \
  bash -c '[ -e "$1" ] && [ -z "$(tr -d "\n" < "$1")" ]' _ "$STUB_DIR/secret.newsletter_website_key"
pruefe "  ohne Website-Anbindung: Secret turnstile_secret leer (aus)" \
  bash -c '[ -e "$1" ] && [ -z "$(tr -d "\n" < "$1")" ]' _ "$STUB_DIR/secret.newsletter_turnstile_secret"

W="$WORK/website"; projekt "$W"; : > "$STUB_LOG"
X=("${EINGABE[@]}"); for i in "${!X[@]}"; do [ "${X[$i]}" != "$WORK/website-key" ] || X[i]="$WORK/website-key-kurz"; done
"$B" "$W/deploy/swarm/setup.sh" "${X[@]}" > "$WORK/kurz.out" 2>&1 </dev/null; rc=$?
pruefe "Website-Schlüssel unter 32 Zeichen: bricht ab" nicht gleich "$rc" 0
pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1/.env" ] && ! grep -q "secret create" "$2"' _ "$W" "$STUB_LOG"
X=(); for a in "${EINGABE[@]}"; do [ "$a" = --turnstile-secret-file ] || [ "$a" = "$WORK/turnstile" ] || X+=("$a"); done
"$B" "$W/deploy/swarm/setup.sh" "${X[@]}" > "$WORK/halb.out" 2>&1 </dev/null; rc=$?
pruefe "Website-Schlüssel ohne Turnstile-Geheimnis: bricht ab" nicht gleich "$rc" 0
pruefe "  Meldung nennt --turnstile-secret-file" enthaelt "$WORK/halb.out" "--turnstile-secret-file"
pruefe "  keine .env, kein Secret" bash -c '[ ! -e "$1/.env" ] && ! grep -q "secret create" "$2"' _ "$W" "$STUB_LOG"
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
pruefe "  Update vom alten Stand: fehlender Schlüssel würde einmal angelegt" enthaelt "$WORK/redeploy.out" "[trocken] docker secret create newsletter_encryption_key"
STUB_SECRETS=newsletter_encryption_key "$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy2.out" 2>&1
pruefe "  vorhandener Schlüssel bleibt (kein secret create)" nicht enthaelt "$WORK/redeploy2.out" "secret create"
pruefe "  ohne altes Secret smtp_pass: nur stack.yaml" nicht enthaelt "$WORK/redeploy2.out" "stack.smtp-pass.yaml"
STUB_SECRETS="newsletter_encryption_key newsletter_smtp_pass" "$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy3.out" 2>&1
pruefe "  altes Secret smtp_pass vorhanden: für Übernahme und Rückweg mit eingebunden" enthaelt "$WORK/redeploy3.out" "stack.smtp-pass.yaml"
pruefe "stack.smtp-pass.yaml: gültiges YAML, SMTP_PASS_FILE" \
  bash -c 'ruby -ryaml -e "YAML.parse_file(ARGV[0])" "$1" && grep -q "SMTP_PASS_FILE: /run/secrets/smtp_pass" "$1"' _ "$QUELLE/deploy/swarm/stack.smtp-pass.yaml"
pruefe "Branch deploy bekommt stack.smtp-pass.yaml" grep -q "deploy/swarm/stack.smtp-pass.yaml" "$QUELLE/.github/workflows/deploy-branch.yml"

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
  "service logs") printf '%s\n' "${STUB_UMSTELLUNG:-}" ;;
  "image inspect") exit 0 ;;
  "node inspect") case "$*" in *knoten-2) echo nid2 ;; *) exit 1 ;; esac ;;
  "node ls") printf 'nid2\nnid9\n' ;;
  "stack deploy"|"service update")
    n=$(cat "$STUB_DIR/seq.$2" 2>/dev/null || echo 0); n=$((n + 1)); echo "$n" > "$STUB_DIR/seq.$2"
    if [ "$2" = "${STUB_SEQ_BEI:-}" ] && [ "$n" -le "${STUB_SEQ:-0}" ]; then
      echo "failed to update service newsletter_app: Error response from daemon: rpc error: code = Unknown desc = ${STUB_SEQ_TEXT:-update out of sequence}" >&2; exit 1
    fi ;;
  "create "*) case "$2" in *sha-aaaaaaa) echo cid-alt ;; *) echo cid ;; esac ;;
  "cp cid:"*) tar -c -f - -C "$STUB_DIR/cl" CHANGELOG.md ;;
  "cp cid-alt:"*) tar -c -f - -C "$STUB_DIR/cl-alt" CHANGELOG.md ;;
  "rm cid"*) ;;
  "service inspect")
    case "$*" in
      *UpdateStatus*) echo completed ;;
      *Replicas*) echo 1 ;;
      *"json .Spec.TaskTemplate}}"*) # ganze Vorlage: ändert sich beim Ausrollen nur in der Platzierung
        if [ -n "${STUB_NUR_PLATZIERUNG:-}" ]; then
          n=$(cat "$STUB_DIR/seq.vorlage" 2>/dev/null || echo 0); echo $((n + 1)) > "$STUB_DIR/seq.vorlage"; echo "vorlage-$n"
        fi ;;
      *) exit 0 ;;
    esac ;;
  "service ps")
    case "$*" in
      *Image*) echo "ghcr.io/magicalwig34653/newsletter-rs:${STUB_TAG:-sha-bbbbbbb}|Running 2 seconds ago" ;;
      *" -q "*) echo t-alt ;;
      *'{{.ID}}'*) echo "t-neu ${STUB_MIGRATION:-Complete 1 second ago}" ;;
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
pruefe "Update: scheitert das Ausrollen nach der Migration, nennt es --redeploy" bash -c '[ "$1" != 0 ] && grep -q "update.sh --redeploy" "$2"' _ "$rc" "$WORK/seq-up.out"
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

echo "== update.sh: bevorzugter Node"
node_lauf() { # Datei Zeilen für .env...
  local aus="$1"; shift
  cp "$WORK/env-install" "$U/.env"; printf '%s\n' NEWSLETTER_IMAGE_TAG=sha-aaaaaaa "$@" >> "$U/.env"
  : > "$STUB_LOG"
  STUB_TAG=sha-aaaaaaa PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --redeploy --yes > "$aus" 2>&1 </dev/null
}
node_lauf "$WORK/node.out" NEWSLETTER_BEVORZUGTER_NODE=knoten-2; rc=$?
pruefe "mit Node: Exit 0" gleich "$rc" 0
pruefe "  Stack mit Vorliebe und Wächter" grep -q 'stack deploy.*stack.node.yaml' "$STUB_LOG"
pruefe "  Kennzeichen am gewählten Node" grep -qx 'docker node update --label-add newsletter.bevorzugt=ja nid2' "$STUB_LOG"
pruefe "  Kennzeichen am früheren Node entfernt" grep -qx 'docker node update --label-rm newsletter.bevorzugt nid9' "$STUB_LOG"
pruefe "  nicht am gewählten entfernt" nicht grep -q 'label-rm newsletter.bevorzugt nid2' "$STUB_LOG"
node_lauf "$WORK/node-ohne.out"; rc=$?
pruefe "ohne Node: Exit 0, kein Zusatz, kein Kennzeichen" bash -c '[ "$1" = 0 ] && ! grep -q "stack.node.yaml\|node update" "$2"' _ "$rc" "$STUB_LOG"
node_lauf "$WORK/node-falsch.out" NEWSLETTER_BEVORZUGTER_NODE=gibtsnicht; rc=$?
pruefe "unbekannter Node: Abbruch mit Erklärung" bash -c '[ "$1" != 0 ] && grep -q "gibtsnicht" "$2" && grep -q "docker node ls" "$2"' _ "$rc" "$WORK/node-falsch.out"
pruefe "  nichts ausgerollt" nicht grep -q 'stack deploy\|service update\|node update' "$STUB_LOG"

# Nur die Platzierung ändert sich (Vorliebe gesetzt oder entfernt): Swarm lässt passende Instanzen laufen.
mkdir -p "$WORK/schnell"; printf '#!/bin/sh\nexit 0\n' > "$WORK/schnell/sleep"; chmod +x "$WORK/schnell/sleep"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
rm -f "$STUB_DIR"/seq.*; : > "$STUB_LOG"
STUB_NUR_PLATZIERUNG=1 STUB_TAG=sha-aaaaaaa PATH="$WORK/schnell:$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --redeploy --yes > "$WORK/platz.out" 2>&1 </dev/null; rc=$?
pruefe "--redeploy, nur Platzierung geändert: wartet nicht auf neue Instanzen, Exit 0" gleich "$rc" 0

# ---------------------------------------------------------------- Bestand: ganze Adresse als Secret
echo "== update.sh: Umstellung vom Datenbank-Adress-Secret"
UMST=$'WERT DB_HOST db.example.test\nWERT DB_PORT 3307\nWERT DB_NAME news\nWERT DB_USER nl\nWERT DATABASE_URL_SECRET newsletter_database_url_ohne_tls\nFERTIG'
bestand() { # .env wie vor der Umstellung: keine DB_*-Zeilen
  grep -v '^DB_\|_SECRET=' "$WORK/env-install" > "$U/.env"
  printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\nNEWSLETTER_IMAGE_TAG_PREVIOUS=sha-0000000\n' >> "$U/.env"
  : > "$STUB_LOG"
}
up() { STUB_SECRETS="newsletter_database_url newsletter_encryption_key" PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup --yes </dev/null; }
bestand; STUB_UMSTELLUNG="$UMST" up > "$WORK/umst.out" 2>&1; rc=$?
pruefe "Bestand: update.sh stellt selbst um, Exit 0" gleich "$rc" 0
for kv in DB_HOST=db.example.test DB_PORT=3307 DB_NAME=news DB_USER=nl DB_PASSWORD_SECRET=newsletter_db_password DATABASE_URL_SECRET=newsletter_database_url_ohne_tls; do
  pruefe "  .env: $kv" wert_ist "$U/.env" "${kv%%=*}" "${kv#*=}"
done
pruefe "  Stack mit dem Zusatz für den Rückweg" bash -c 'grep -q "stack deploy.*stack.database-url.yaml" "$1"' _ "$STUB_LOG"
pruefe "  Migrationsjob bekommt die neue Verbindung" bash -c 'grep -q "service update.*DB_HOST=db.example.test.*source=newsletter_db_password,target=db_password" "$1"' _ "$STUB_LOG"
pruefe "  Einmal-Dienst wieder entfernt" bash -c 'grep -q "service rm newsletter_db_umstellung" "$1"' _ "$STUB_LOG"
bestand; STUB_UMSTELLUNG='FEHLER die alte Adresse hat kein Passwort' up > "$WORK/umst-f.out" 2>&1; rc=$?
pruefe "Umstellung scheitert: bricht ab" nicht gleich "$rc" 0
pruefe "  nennt den Grund" enthaelt "$WORK/umst-f.out" "kein Passwort"
pruefe "  kein Ausrollen, kein Migrationsjob" nicht grep -q 'stack deploy\|service update' "$STUB_LOG"
pruefe "  .env unverändert beim Tag, ohne DB_HOST" bash -c 'grep -qx "NEWSLETTER_IMAGE_TAG=sha-aaaaaaa" "$1" && ! grep -q "^DB_HOST=." "$1"' _ "$U/.env"
bestand; STUB_UMSTELLUNG="$UMST" STUB_MIGRATION="Failed 1 second ago" up > "$WORK/mig-f.out" 2>&1; rc=$?
pruefe "Migration scheitert: bricht ab" nicht gleich "$rc" 0
pruefe "  App nicht angefasst" nicht grep -q 'stack deploy' "$STUB_LOG"
pruefe "  .env nennt wieder den laufenden Stand" wert_ist "$U/.env" NEWSLETTER_IMAGE_TAG sha-aaaaaaa
pruefe "  und den alten Vorgänger" wert_ist "$U/.env" NEWSLETTER_IMAGE_TAG_PREVIOUS sha-0000000
: > "$STUB_LOG"; up > "$WORK/mig-2.out" 2>&1; rc=$?
pruefe "zweiter Lauf führt es zu Ende (ohne erneute Umstellung)" bash -c '[ "$1" = 0 ] && ! grep -q "service create" "$2" && grep -q "stack deploy" "$2"' _ "$rc" "$STUB_LOG"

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
case "$*" in
  *"exec -T db"*) cat >/dev/null 2>&1 <&0 || true; echo "-- MariaDB dump (Stub)" ;;
  "info --format"*) echo true ;;
  "compose version"*) echo "Docker Compose version v2" ;;
  *"ps --format"*|*"ps -q"*) echo cid ;;
  *"inspect --format"*) echo healthy ;;
  *"image inspect"*) exit 0 ;;
esac
exit 0
EOF
chmod +x "$BIN2/docker"
CP="$WORK/compose"; projekt "$CP"
cp "$QUELLE/.env.example" "$CP/.env"; chmod 600 "$CP/.env"
printf 'NEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$CP/.env"; sed -i.x '/^NEWSLETTER_IMAGE_TAG=$/d;s/^MARIADB_PASSWORD=.*/MARIADB_PASSWORD=pw1/;s/^MARIADB_ROOT_PASSWORD=.*/MARIADB_ROOT_PASSWORD=pw2/' "$CP/.env"; rm -f "$CP/.env.x"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" --keep 2 > "$WORK/backup.out" 2>&1 </dev/null; rc=$?
pruefe "backup.sh: Exit 0" gleich "$rc" 0
pruefe "  Datei backups/newsletter-*.sql.gz" bash -c 'ls "$1"/backups/newsletter-*.sql.gz >/dev/null' _ "$CP"
pruefe "  Modus 600" bash -c '[ "$(stat -c %a "$1" 2>/dev/null || stat -f %Lp "$1")" = 600 ]' _ "$(ls "$CP"/backups/newsletter-*.sql.gz | head -1)"
pruefe "  Inhalt gzip-lesbar" bash -c 'gzip -dc "$1" | grep -q MariaDB' _ "$(ls "$CP"/backups/newsletter-*.sql.gz | head -1)"
pruefe "  Passwort nie als Argument an docker" bash -c '! grep -q "pw1\|pw2" "$1"' _ "$STUB_LOG"
for i in 1 2 3; do touch -t 20200101000$i "$CP/backups/newsletter-2020010100000$i.sql.gz"; done
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/backup.sh" --keep 2 > /dev/null 2>&1 </dev/null
pruefe "  --keep 2 räumt ältere weg" gleich "$(ls "$CP"/backups/newsletter-*.sql.gz | wc -l | tr -d ' ')" 2
BK="$(ls "$CP"/backups/newsletter-*.sql.gz | tail -1)"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/restore.sh" "$BK" > "$WORK/restore.out" 2>&1 </dev/null; rc=$?
pruefe "restore.sh ohne Bestätigung und ohne Terminal: bricht ab" nicht gleich "$rc" 0
pruefe "  rührt die Datenbank nicht an" nicht grep -q 'exec -T db' "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/restore.sh" "$BK" --yes > "$WORK/restore2.out" 2>&1 </dev/null; rc=$?
pruefe "restore.sh --yes: Exit 0" gleich "$rc" 0
pruefe "  spielt in db ein" grep -q 'exec -T db' "$STUB_LOG"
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
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --rollback --yes --skip-backup > "$WORK/crollback.out" 2>&1; rc=$?
pruefe "compose update.sh --rollback: Exit 0, Tag zurück" bash -c '[ "$1" = 0 ] && grep -qx "NEWSLETTER_IMAGE_TAG=sha-aaaaaaa" "$2"' _ "$rc" "$CP/.env"
: > "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --tag sha-ccccccc --skip-backup --yes --no-pull > "$WORK/cnopull.out" 2>&1; rc=$?
pruefe "compose update.sh --no-pull (lokales Abbild): Exit 0" gleich "$rc" 0
pruefe "  zieht nicht, startet aber" bash -c '! grep -q "pull" "$1" && grep -q "up -d" "$1"' _ "$STUB_LOG"
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/update.sh" --rollback --yes --skip-backup --no-pull > /dev/null 2>&1
PATH="$BIN2:$PATH" "$B" "$CP/deploy/compose/admin.sh" anlegen --email verwalter@example.test --name "Verwalter Beispiel" > "$WORK/cadmin.out" 2>&1; rc=$?
pruefe "compose admin.sh anlegen: Exit 0" gleich "$rc" 0
pruefe "  ruft benutzer anlegen im App-Container" grep -q 'exec.* app .*newsletter benutzer anlegen --email verwalter@example.test' "$STUB_LOG"
pruefe "admin.sh ohne Adresse: Fehler" bash -c '! PATH="$1:$PATH" "$2" "$3" anlegen' _ "$BIN2" "$B" "$CP/deploy/compose/admin.sh"
pruefe "compose settings.sh --check" "$B" "$CP/deploy/compose/settings.sh" --env "$CP/.env" --check
pruefe "compose settings.sh --set" "$B" "$CP/deploy/compose/settings.sh" --env "$CP/.env" --set NEWSLETTER_SWARM_PORT=38102

# Gesundheitsprüfung mit Version gegen einen kleinen Testserver
PORT="$(python3 -c 'import socket; s = socket.socket(); s.bind(("127.0.0.1", 0)); print(s.getsockname()[1])')"
python3 -I - "$PORT" > /dev/null 2>&1 <<'PY' &
import http.server, sys
class H(http.server.BaseHTTPRequestHandler):
    def do_GET(self):
        ok = self.path in ("/health", "/ready")
        self.send_response(200 if ok else 404); self.send_header("Content-Type", "application/json"); self.end_headers()
        self.wfile.write(b'{"status":"ok","version":"9.8.7"}' if ok else b"{}")
    def log_message(self, *a): pass
http.server.HTTPServer(("127.0.0.1", int(sys.argv[1])), H).serve_forever()
PY
SERVER=$!; sleep 1
"$B" "$CP/deploy/compose/healthcheck.sh" --url "http://127.0.0.1:$PORT" > "$WORK/health.out" 2>&1; rc=$?
pruefe "healthcheck.sh: Exit 0 bei gesunder App" gleich "$rc" 0
pruefe "  nennt die Version" enthaelt "$WORK/health.out" "9.8.7"
"$B" "$CP/deploy/compose/healthcheck.sh" --url "http://127.0.0.1:1" > "$WORK/health2.out" 2>&1; rc=$?
pruefe "healthcheck.sh: Exit 1 ohne Antwort" gleich "$rc" 1
kill "$SERVER" 2>/dev/null; wait "$SERVER" 2>/dev/null

# ---------------------------------------------------------------- Einrichtung: wenige Fragen, ohne Absender
echo "== setup.sh: Fragen"
FQ="$WORK/fragen"; projekt "$FQ"
cat > "$WORK/bin/docker" <<'EOF2'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "info --format") echo true ;;
  "secret inspect") exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "compose version") echo v2 ;;
esac
exit 0
EOF2
rm -f "$STUB_DIR"/secret.*; : > "$STUB_LOG"
printf 'newsletter.example.test\ndb.example.test\n\n\n\n\ndbpw\n\nj\nj\n' | NEWSLETTER_UI=zeile "$B" "$FQ/deploy/swarm/setup.sh" --no-deploy > "$WORK/fragen.out" 2>&1; rc=$?
pruefe "Fragen im Zeilenmodus (3 Themen, Verwalter leer): Exit 0" gleich "$rc" 0
pruefe "  fragt weder Absender noch Postausgang" nicht grep -qi 'Absendername\|Absenderadresse\|Postausgang (SMTP' "$WORK/fragen.out"
pruefe "  Adresse bekommt https://" wert_ist "$FQ/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  Datenbank-Secret mit dem Passwort" gleich "$(cat "$STUB_DIR/secret.newsletter_db_password" 2>/dev/null)" dbpw
pruefe "  Schlüssel-Secret angelegt (32 Byte), kein SMTP-Secret" bash -c '[ "$(openssl base64 -d -A < "$1/secret.newsletter_encryption_key" | wc -c | tr -d " ")" = 32 ] && [ ! -e "$1/secret.newsletter_smtp_pass" ]' _ "$STUB_DIR"
# Datenbank wie Todolino: Port, Name, Benutzer und Secret-Name werden abgefragt, vor dem Anlegen 'select 1'.
cat > "$WORK/bin/docker" <<'EOF2'
#!/usr/bin/env bash
printf 'docker %s\n' "$*" >> "$STUB_LOG"
case "$1 ${2:-}" in
  "info --format") echo true ;;
  "secret inspect") for s in ${STUB_SECRETS:-}; do [ "$s" = "$3" ] && exit 0; done; exit 1 ;;
  "secret create") cat > "$STUB_DIR/secret.$3"; echo "id-$3" ;;
  "run --rm") if [ -n "${STUB_DB_FEHLER:-}" ] || [ "${MYSQL_PWD:-}" = falsch ]; then echo "ERROR 1045 (28000): Access denied for user 'newsletter'" >&2; exit 1; fi; printf '%s' "${MYSQL_PWD:-}" > "$STUB_DIR/mysql_pwd" ;;
  "compose version") echo v2 ;;
esac
exit 0
EOF2
db_lauf() { # Name -> neuer Projektordner DB, Log und Secrets leer
  DB="$WORK/db-$1"; projekt "$DB"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/mysql_pwd"; : > "$STUB_LOG"
}
db_setup() { "$B" "$DB/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --no-deploy "$@" </dev/null; }

db_lauf fragen
printf 'newsletter.example.test\ndb.example.test\n3307\nnl_db\nnl_user\nmein_db_secret\ndbpw\n\nj\nj\n' |
  NEWSLETTER_UI=zeile "$B" "$DB/deploy/swarm/setup.sh" --no-deploy > "$WORK/db-fragen.out" 2>&1; rc=$?
pruefe "Datenbank abgefragt (Port, Name, Benutzer, Secret-Name): Exit 0" gleich "$rc" 0
for kv in DB_PORT=3307 DB_NAME=nl_db DB_USER=nl_user DB_PASSWORD_SECRET=mein_db_secret; do
  pruefe "  .env: $kv" wert_ist "$DB/.env" "${kv%%=*}" "${kv#*=}"
done
pruefe "  Passwort im genannten Secret" gleich "$(cat "$STUB_DIR/secret.mein_db_secret" 2>/dev/null)" dbpw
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
printf 'newsletter.example.test\ndb.example.test\n\n\n\n\ndbpw\n\nj\nn\n' |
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
  bash -c '! sed -n "/Schritt Datenbank/,/einr_verwalter/p" "$1" | grep -q TLS && grep -q "Schritt Datenbank" "$1"' _ "$QUELLE/deploy/swarm/setup.sh"

# Übersicht wie im Formular-Backend: vor dem Anlegen alle Angaben auf einen Blick, Auswahl ändert eine (Karte EF49591A).
tui_setup() { # Projektordner-Name, Skript (swarm|compose), Antworten wie "Code|Eingabe"...
  local name="$1" art="$2" pfad="$PATH"; shift 2
  UE="$WORK/ue-$name"; projekt "$UE"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/wt.n" "$STUB_LOG.wt"
  printf '%s\n' "$@" > "$STUB_DIR/wt.skript"
  [ "$art" != compose ] || pfad="$BIN2:$PATH"
  NEWSLETTER_UI=tui SETTINGS_ROWS=30 SETTINGS_COLS=100 PATH="$pfad" "$B" "$UE/deploy/$art/setup.sh" --no-deploy > "$WORK/ue-$name.out" 2>&1 </dev/null
}
FRAGEN=('0|' '0|newsletter.example.test' '0|db.example.test' '0|3306' '0|newsletter' '0|newsletter' '0|newsletter_db_password' '0|dbpw' '0|')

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

export STUB_SECRETS=vorhanden_secret
tui_setup secret swarm "${FRAGEN[@]}" '0|DB-Secret' '0|vorhanden_secret' '0|DB-Passwort' '0|' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: auf ein vorhandenes Secret wechseln: Exit 0" gleich "$rc" 0
pruefe "  Passwort-Zeile sagt 'bleibt', kein Passwort-Secret angelegt" \
  bash -c 'grep -F "[--menu]" "$1" | tail -1 | grep -qF "[DB-Passwort] [vorhandenes Secret bleibt]" && [ ! -e "$2/secret.vorhanden_secret" ] && [ ! -e "$2/secret.newsletter_db_password" ]' _ "$STUB_LOG.wt" "$STUB_DIR"
tui_setup secretneu swarm '0|' '0|newsletter.example.test' '0|db.example.test' '0|3306' '0|newsletter' '0|newsletter' '0|vorhanden_secret' '0|' '0|DB-Secret' '0|neues_secret' '0|pwneu' '0|Weiter' '1|' '0|'; rc=$?
pruefe "Übersicht: von vorhandenem auf neues Secret fragt das Passwort: Exit 0" gleich "$rc" 0
pruefe "  Passwort im neuen Secret" gleich "$(cat "$STUB_DIR/secret.neues_secret" 2>/dev/null)" pwneu
unset STUB_SECRETS

tui_setup tippfehler compose '0|' '0|newsletter.example.test' '0|verwalter-ohne-at' '0|' '0|verwalter@example.test' '0|Weiter' '0|'; rc=$?
pruefe "Tippfehler in der E-Mail: fragt erneut statt abzubrechen" gleich "$rc" 0

tui_setup compose compose '0|' '0|newsletter.example.test' '0|' '0|Adresse' '0|kein gültiger name' '0|' '0|news.example.test' '0|Zugang' '0|chef@example.test' '0|Weiter' '0|'; rc=$?
pruefe "compose Übersicht: Adresse und Zugang ändern: Exit 0" gleich "$rc" 0
pruefe "  neue Adresse in .env" wert_ist "$UE/.env" NEWSLETTER_PUBLIC_URL https://news.example.test
pruefe "  Menü ohne Datenbank, Zugang erst 'später', dann die Adresse" bash -c \
  'grep -F "[--menu]" "$1" | head -1 | grep -qF "[Zugang] [später anlegen]" && grep -F "[--menu]" "$1" | tail -1 | grep -qF "[chef@example.test]" && ! grep -F "[--menu]" "$1" | grep -qF "[DB-Host]"' _ "$STUB_LOG.wt"

# Abnahme f-01531e08: fehlgeschlagene Datenbankprüfung im Dialog erklärt sich und lässt korrigieren (B1, B2).
FALSCH=("${FRAGEN[@]}"); FALSCH[7]='0|falsch'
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
printf 'newsletter.example.test\ndb.example.test\n\n\n\n\ndbpw\n\nj\nj\n' |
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

echo
echo "$((anzahl - fehler)) von $anzahl Prüfungen grün"
[ "$fehler" = 0 ]
