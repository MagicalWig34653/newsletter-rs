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
  for f in setup.sh settings.sh update.sh stack.yaml stack.smtp-pass.yaml config-registry.tsv config-help.tsv; do
    cp "$QUELLE/deploy/swarm/$f" "$1/deploy/swarm/" 2>/dev/null || true
  done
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
pruefe "Tabelle kennt nur Variablen der Vorlage (außer DATABASE_URL)" \
  bash -c 'for k in $(awk -F"\t" "!/^#/ && NF { print \$1 }" "$1/deploy/swarm/config-registry.tsv"); do
             [ "$k" = DATABASE_URL ] || grep -q "^$k=" "$1/.env.example" || { echo "$k"; exit 1; }
           done' _ "$P"

echo "== settings.sh --set"
neu
pruefe "--check: frische Kopie der Vorlage ist in Ordnung" st --env "$E" --check
pruefe "--set gültiger Wert" st --env "$E" --set NEWSLETTER_SEND_PER_MINUTE=20
pruefe "  steht in der Datei" grep -qx 'NEWSLETTER_SEND_PER_MINUTE=20' "$E"
pruefe "  Sicherung .env.bak.JJJJMMTT-HHMMSS angelegt" bash -c 'ls "$1".bak.* | grep -qE "\.bak\.[0-9]{8}-[0-9]{6}$"' _ "$E"
pruefe "  Sicherung ist der alte Stand" bash -c 'cmp -s "$(ls "$1".bak.* | head -1)" "$2"' _ "$E" "$P/.env.example"
pruefe "  Modus .env 600" gleich "$(modus "$E")" 600
pruefe "  Modus Sicherung 600" gleich "$(modus "$(ls "$E".bak.* | head -1)")" 600
pruefe "  --get liefert den Wert" gleich "$(st --env "$E" --get NEWSLETTER_SEND_PER_MINUTE)" 20
pruefe "  --set rollt nicht aus (kein docker-Aufruf)" nicht test -s "$STUB_LOG"
cp "$E" "$WORK/vorher"
pruefe "--set keine Zahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SEND_PER_MINUTE=abc; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set außerhalb der Grenzen: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SEND_MAX_ATTEMPTS=99; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set falsche Auswahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set SMTP_TLS=starttls; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set keine Adresse: Exit 3" bash -c '"$1" "$2" --env "$3" --set SMTP_FROM=kein-postfach; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set kein Netz: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_TRUSTED_PROXIES=10.0.0.0/40; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set unbekannte Variable: Exit 2" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_GIBT_ES_NICHT=1; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set Tag von update.sh: abgelehnt" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_IMAGE_TAG=sha-1234567; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set \$( ) in einem Text: abgelehnt" bash -c '"$1" "$2" --env "$3" --set "NEWSLETTER_TOPIC=\$(touch $4/boese)"; [ $? = 3 ]' _ "$B" "$S" "$E" "$WORK"
pruefe "--set SMTP_USER bei SMTP_TLS=none: abgelehnt (Programm startet sonst nicht)" \
  bash -c '"$1" "$2" --env "$3" --set SMTP_TLS=none --set SMTP_USER=konto; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "  abgelehnte Werte ändern die Datei nicht" cmp -s "$E" "$WORK/vorher"
pruefe "  und legen keine Sicherung an" gleich "$(ls "$E".bak.* | wc -l | tr -d ' ')" 1
pruefe "SMTP_USER mit SMTP_TLS=required in einem Aufruf: erlaubt" st --env "$E" --set SMTP_TLS=required --set SMTP_USER=konto

echo "== Quotierung"
neu
pruefe "--set Text mit Leerzeichen" st --env "$E" --set "NEWSLETTER_SIGNUP_HEADING=Neuigkeiten aus der Praxis"
pruefe "  Bash liest ihn wie update.sh" wert_ist "$E" NEWSLETTER_SIGNUP_HEADING "Neuigkeiten aus der Praxis"
pruefe "--set Text mit Apostroph" st --env "$E" --set "NEWSLETTER_TOPIC=Was es Neues gibt – Praxis' Tipps"
pruefe "  Bash liest ihn wie update.sh" wert_ist "$E" NEWSLETTER_TOPIC "Was es Neues gibt – Praxis' Tipps"
pruefe "--set Backup-Befehl mit \$( ) bleibt wörtlich" \
  st --env "$E" --set 'NEWSLETTER_BACKUP_COMMAND=mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  Bash liest ihn ohne Ausführung" \
  wert_ist "$E" NEWSLETTER_BACKUP_COMMAND 'mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  --get liefert denselben Text" \
  gleich "$(st --env "$E" --get NEWSLETTER_BACKUP_COMMAND)" 'mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "  Anmeldetext der Vorlage unverändert lesbar" \
  wert_ist "$E" NEWSLETTER_SIGNUP_INTRO "Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein."
pruefe "--check nach allen Änderungen in Ordnung" st --env "$E" --check
pruefe "kein Befehl aus einem Wert ausgeführt" nicht test -e "$WORK/boese"
pruefe "--unset kommentiert die Zeile aus" st --env "$E" --unset NEWSLETTER_TOPIC
pruefe "  Zeile auskommentiert" grep -q '^# NEWSLETTER_TOPIC=' "$E"
pruefe "  Bash liest die Datei" lies_wie_update "$E" STACK

echo "== Geheimnisse"
neu
pruefe "--set SMTP_PASS: Exit 2" bash -c '"$1" "$2" --env "$3" --set SMTP_PASS=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set DATABASE_URL: Exit 2" bash -c '"$1" "$2" --env "$3" --set DATABASE_URL=mysql://u:streng-geheim@db/n; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set MARIADB_PASSWORD: Exit 2" bash -c '"$1" "$2" --env "$3" --set MARIADB_PASSWORD=streng-geheim; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "  nichts davon in der Datei" nicht grep -q streng-geheim "$E"
sed -i.x 's/^SMTP_PASS=.*/SMTP_PASS=streng-geheim/' "$E"; rm -f "$E.x"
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
pruefe "Speichern setzt 0600" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_SEND_PER_HOUR=61 && [ "$(stat -c %a "$3" 2>/dev/null || stat -f %Lp "$3")" = 600 ]' _ "$B" "$S" "$E"
pruefe "--info erklärt eine Variable" bash -c '"$1" "$2" --env "$3" --info NEWSLETTER_TRUSTED_PROXIES | grep -q Proxy' _ "$B" "$S" "$E"
pruefe "fehlende .env: --set verweigert" bash -c '"$1" "$2" --env "$3/fehlt.env" --set NEWSLETTER_SEND_PER_HOUR=61; [ $? != 0 ] && [ ! -e "$3/fehlt.env" ]' _ "$B" "$S" "$WORK"

echo "== Menü (whiptail-Stub)"
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
# 1 Hauptmenü -> Gruppe Darstellung, 2 Gruppe -> Überschrift, 3 Eingabe, 4 Gruppe -> Zurück,
# 5 Hauptmenü -> Speichern, 6 Übersicht, 7 Ja, 8 Gespeichert, 9 Hauptmenü -> Beenden
printf '%s\n' '0|Darstellung' '0|NEWSLETTER_SIGNUP_HEADING' '0|Willkommen in der Praxis' '1|' \
  '0|Speichern' '0|' '0|' '0|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/menu.out" 2>&1 </dev/null
pruefe "Menü: Wert gesetzt und gespeichert" wert_ist "$E" NEWSLETTER_SIGNUP_HEADING "Willkommen in der Praxis"
pruefe "Menü: Übersicht zeigt die Änderung" bash -c 'grep -q "Willkommen in der Praxis" "$1"/textbox.* 2>/dev/null || grep -q "Willkommen in der Praxis" "$2"' _ "$STUB_DIR" "$STUB_LOG.wt"
pruefe "Menü: nichts ausgerollt" nicht grep -q 'update.sh\|stack deploy' "$STUB_LOG"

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
pruefe "  Anmeldetext der Vorlage bleibt" wert_ist "$I/.env" NEWSLETTER_SIGNUP_INTRO "Möchten Sie Neuigkeiten von uns per E-Mail erhalten? Dann tragen Sie sich hier ein."
pruefe "  kein Passwort in der .env" bash -c '! grep -q "p@ss\|p%40ss\|mysql://" "$1"' _ "$I/.env"
pruefe "  kein Passwort in der Ausgabe" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$WORK/install.out"
pruefe "  settings.sh --check: neue .env in Ordnung" "$B" "$I/deploy/swarm/settings.sh" --env "$I/.env" --check
pruefe "  Secret newsletter_database_url (Passwort URL-kodiert, TLS)" gleich "$(cat "$STUB_DIR/secret.newsletter_database_url" 2>/dev/null)" \
  'mysql://newsletter:p%40ss%20wort%2F1@db.example.test:3306/newsletter?ssl-mode=required'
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
"$B" "$O/deploy/swarm/setup.sh" --yes --public-url http://newsletter.example.test --db-host db.example.test --db-tls aus \
  --db-password-file "$WORK/db-pw" --encryption-key-file "$WORK/enc-key" --no-deploy > "$WORK/ohne.out" 2>&1 </dev/null; rc=$?
pruefe "nur Pflichtangaben, --no-deploy: Exit 0" gleich "$rc" 0
pruefe "  Schlüssel aus der Datei übernommen" gleich "$(cat "$STUB_DIR/secret.newsletter_encryption_key" 2>/dev/null)" 'MDEyMzQ1Njc4OWFiY2RlZjAxMjM0NTY3ODlhYmNkZWY='
pruefe "  DB ohne TLS" gleich "$(cat "$STUB_DIR/secret.newsletter_database_url" 2>/dev/null)" 'mysql://newsletter:p%40ss%20wort%2F1@db.example.test:3306/newsletter'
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

echo
echo "$((anzahl - fehler)) von $anzahl Prüfungen grün"
[ "$fehler" = 0 ]
