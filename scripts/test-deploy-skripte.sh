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
  for f in lib.sh setup.sh settings.sh update.sh admin.sh healthcheck.sh stack.yaml stack.smtp-pass.yaml stack.website.yaml config-registry.tsv config-help.tsv; do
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
  awk -F'\t' '!/^#/ && NF && NF != 12 { bad = 1 } END { exit bad }' "$P/deploy/swarm/config-registry.tsv"
pruefe "Tabelle kennt nur Variablen der Vorlage (außer DATABASE_URL und den ausgeblendeten, Gruppe -)" \
  bash -c 'for k in $(awk -F"\t" "!/^#/ && NF && \$2 != \"-\" { print \$1 }" "$1/deploy/swarm/config-registry.tsv"); do
             [ "$k" = DATABASE_URL ] || grep -qE "^(# )?$k=" "$1/.env.example" || { echo "$k"; exit 1; }
           done' _ "$P"

echo "== settings.sh --set"
neu
pruefe "--check: frische Kopie der Vorlage ist in Ordnung" st --env "$E" --check
pruefe "--set gültiger Wert" st --env "$E" --set NEWSLETTER_REPLICAS=3
pruefe "  steht in der Datei" grep -qx 'NEWSLETTER_REPLICAS=3' "$E"
pruefe "  Sicherung .env.bak.JJJJMMTT-HHMMSS angelegt" bash -c 'ls "$1".bak.* | grep -qE "\.bak\.[0-9]{8}-[0-9]{6}$"' _ "$E"
pruefe "  Sicherung ist der alte Stand" bash -c 'cmp -s "$(ls "$1".bak.* | head -1)" "$2"' _ "$E" "$P/.env.example"
pruefe "  Modus .env 600" gleich "$(modus "$E")" 600
pruefe "  Modus Sicherung 600" gleich "$(modus "$(ls "$E".bak.* | head -1)")" 600
pruefe "  --get liefert den Wert" gleich "$(st --env "$E" --get NEWSLETTER_REPLICAS)" 3
pruefe "  --set rollt nicht aus (kein docker-Aufruf)" nicht test -s "$STUB_LOG"
cp "$E" "$WORK/vorher"
pruefe "--set keine Zahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_REPLICAS=abc; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set außerhalb der Grenzen: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_REPLICAS=99; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set falsche Auswahl: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_PLATFORM=linux/mips; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set kein Ursprung: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_PASSKEY_ORIGIN=kein-ursprung; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set kein Netz: Exit 3" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_TRUSTED_PROXIES=10.0.0.0/40; [ $? = 3 ]' _ "$B" "$S" "$E"
pruefe "--set unbekannte Variable: Exit 2" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_GIBT_ES_NICHT=1; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set Tag von update.sh: abgelehnt" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_IMAGE_TAG=sha-1234567; [ $? = 2 ]' _ "$B" "$S" "$E"
pruefe "--set \$( ) in einem Text: abgelehnt" bash -c '"$1" "$2" --env "$3" --set "NEWSLETTER_MCP_IMPORT_DIR=\$(touch $4/boese)"; [ $? = 3 ]' _ "$B" "$S" "$E" "$WORK"
pruefe "  abgelehnte Werte ändern die Datei nicht" cmp -s "$E" "$WORK/vorher"
pruefe "  und legen keine Sicherung an" gleich "$(ls "$E".bak.* | wc -l | tr -d ' ')" 1

echo "== Quotierung"
neu
BEFEHL='mariadb-dump newsletter | gzip > /srv/newsletter/backups/$(date +%F).sql.gz'
pruefe "--set Befehl mit Leerzeichen und \$( )" st --env "$E" --set "NEWSLETTER_BACKUP_COMMAND=$BEFEHL"
pruefe "  Bash liest ihn wie update.sh, ohne ihn auszuführen" wert_ist "$E" NEWSLETTER_BACKUP_COMMAND "$BEFEHL"
pruefe "  --get liefert denselben Text" gleich "$(st --env "$E" --get NEWSLETTER_BACKUP_COMMAND)" "$BEFEHL"
BEFEHL="echo Praxis' Sicherung"
pruefe "--set Befehl mit Apostroph" st --env "$E" --set "NEWSLETTER_BACKUP_COMMAND=$BEFEHL"
pruefe "  Bash liest ihn wie update.sh" wert_ist "$E" NEWSLETTER_BACKUP_COMMAND "$BEFEHL"
pruefe "--check nach allen Änderungen in Ordnung" st --env "$E" --check
pruefe "kein Befehl aus einem Wert ausgeführt" nicht test -e "$WORK/boese"
pruefe "--unset kommentiert die Zeile aus" st --env "$E" --unset NEWSLETTER_BACKUP_COMMAND
pruefe "  Zeile auskommentiert" grep -q '^# NEWSLETTER_BACKUP_COMMAND=' "$E"
pruefe "  Bash liest die Datei" lies_wie_update "$E" STACK

echo "== In der Verwaltung statt in der .env"
IN_DER_VERWALTUNG="NEWSLETTER_ACCENT_COLOR NEWSLETTER_CONSENT_VERSION NEWSLETTER_TOPIC NEWSLETTER_SIGNUP_HEADING NEWSLETTER_SIGNUP_INTRO NEWSLETTER_SIGNUP_BUTTON NEWSLETTER_SEND_MAX_ATTEMPTS NEWSLETTER_SEND_POLL_MS NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_FOTO_QUELLEN NEWSLETTER_MCP_HTTP NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET NEWSLETTER_SENDER_NAME SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USER SMTP_FROM SMTP_PASS NEWSLETTER_SEND_PER_MINUTE NEWSLETTER_SEND_PER_HOUR NEWSLETTER_SEND_PER_DAY"
pruefe "Vorlage nennt keine davon" bash -c 'for k in $2; do ! grep -q "^$k=" "$1" || { echo "$k"; exit 1; }; done' _ "$P/.env.example" "$IN_DER_VERWALTUNG"
neu
printf '%s\n' 'NEWSLETTER_SIGNUP_HEADING="Neues aus der Praxis"' 'NEWSLETTER_REPORT_TO=pruefer@example.test' \
  'SMTP_HOST=smtp.example.test' 'SMTP_FROM=newsletter@example.test' 'NEWSLETTER_SEND_PER_HOUR=60' 'NEWSLETTER_MCP_HTTP=an' >> "$E"
pruefe "alte .env mit diesen Werten bleibt gültig" st --env "$E" --check
st --env "$E" --list > "$WORK/list.out" 2>&1
pruefe "  --list zeigt sie nicht" bash -c 'for k in $2; do ! grep -q "^$k " "$1" || { echo "$k"; exit 1; }; done' _ "$WORK/list.out" "$IN_DER_VERWALTUNG"
st --env "$E" --set NEWSLETTER_REPORT_TO=neu@example.test > "$WORK/alt.out" 2>&1; rc=$?
pruefe "  --set verweigert (Exit 2) und nennt die Verwaltung" bash -c '[ "$1" = 2 ] && grep -q Verwaltung "$2"' _ "$rc" "$WORK/alt.out"
pruefe "  --unset räumt die alte Zeile auf" st --env "$E" --unset SMTP_HOST
rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > /dev/null 2>&1 </dev/null
pruefe "Menü: Gruppe Erweitert, Hinweis auf die Verwaltung" bash -c 'grep -q "\[Erweitert\]" "$1" && grep -q Verwaltung "$1"' _ "$STUB_LOG.wt"
pruefe "  im Swarm keine Gruppe Nur Compose" nicht grep -q "\[Nur Compose\]" "$STUB_LOG.wt"
pruefe "  keine Übernahme vom alten Stand, kein Versand, keine Darstellung" bash -c '! grep -q "Übernahme\|\[Versand\]\|\[Darstellung\]\|\[-\]" "$1"' _ "$STUB_LOG.wt"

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
pruefe "Speichern setzt 0600" bash -c '"$1" "$2" --env "$3" --set NEWSLETTER_REPLICAS=2 && [ "$(stat -c %a "$3" 2>/dev/null || stat -f %Lp "$3")" = 600 ]' _ "$B" "$S" "$E"
pruefe "--info erklärt eine Variable" bash -c '"$1" "$2" --env "$3" --info NEWSLETTER_TRUSTED_PROXIES | grep -q Proxy' _ "$B" "$S" "$E"
pruefe "fehlende .env: --set verweigert" bash -c '"$1" "$2" --env "$3/fehlt.env" --set NEWSLETTER_REPLICAS=2; [ $? != 0 ] && [ ! -e "$3/fehlt.env" ]' _ "$B" "$S" "$WORK"

echo "== Menü (whiptail-Stub)"
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"
# 1 Hauptmenü -> Gruppe Adresse, 2 Gruppe -> Proxy-Netze, 3 Eingabe, 4 Gruppe -> Zurück,
# 5 Hauptmenü -> Speichern, 6 Übersicht, 7 Ja, 8 Gespeichert, 9 Hauptmenü -> Beenden
printf '%s\n' '0|Adresse' '0|Proxy-Netze' '0|10.9.0.0/16' '1|' \
  '0|Speichern' '0|' '0|' '0|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > "$WORK/menu.out" 2>&1 </dev/null
pruefe "Menü: Wert gesetzt und gespeichert" wert_ist "$E" NEWSLETTER_TRUSTED_PROXIES 10.9.0.0/16
pruefe "Menü: Übersicht zeigt die Änderung" bash -c 'grep -q "10.9.0.0/16" "$1"/textbox.* 2>/dev/null || grep -q "10.9.0.0/16" "$2"' _ "$STUB_DIR" "$STUB_LOG.wt"
pruefe "Menü: nichts ausgerollt" nicht grep -q 'update.sh\|stack deploy' "$STUB_LOG"
pruefe "  Untermenüs mit deutschem Knopf (nie Cancel)" bash -c '! grep -F -- "[--menu]" "$1" | grep -vF -- "--cancel-button" | grep -q .' _ "$STUB_LOG.wt"


neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' '0|Erweitert' '1|' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > /dev/null 2>&1 </dev/null
sed -n '/^#2:/p' "$STUB_LOG.wt" > "$WORK/erw.out"
pruefe "Erweitert: deutsche Namen wie im Setup" bash -c 'for t in Repliken CPU Speicher Protokoll Sicherung; do grep -qF "[$t]" "$1" || exit 1; done' _ "$WORK/erw.out"
pruefe "  keine Variablennamen, kein [Datei]/[Default]" nicht grep -q 'NEWSLETTER_\|RUST_LOG\|\[Datei\]\|\[Default\]' "$WORK/erw.out"
pruefe "  nichts zum Überlegen (Turnstile-Prüfadresse, Passkey, Importordner)" nicht grep -qi 'turnstile\|passkey\|import' "$WORK/erw.out"
pruefe "  Sonderfälle gehen weiter mit --set" st --env "$E" --set NEWSLETTER_PASSKEY_ORIGIN=https://admin.example.test
pruefe "  Vorlage setzt die Test-Adresse von Turnstile nicht" nicht grep -q '^NEWSLETTER_TURNSTILE_VERIFY_URL=' "$P/.env.example"

echo "== settings.sh Menü ohne whiptail (Zeilenfragen)"
neu; rm -f "$STUB_LOG.wt"
# Hauptmenü: 2 = Adresse; dort 2 = Proxy-Netze, Wert, Enter = zurück; 6 = Speichern, j; Enter = Beenden
printf '%s\n' 2 2 10.7.0.0/16 '' 6 j '' | st --env "$E" --no-tui > "$WORK/zeile.out" 2>&1; rc=$?
pruefe "läuft durch (Exit 0)" gleich "$rc" 0
pruefe "  Wert gesetzt und gespeichert" wert_ist "$E" NEWSLETTER_TRUSTED_PROXIES 10.7.0.0/16
pruefe "  zeigt nummerierte Punkte mit deutschen Namen" bash -c 'grep -q "2) Adresse" "$1" && grep -q "2) Proxy-Netze" "$1"' _ "$WORK/zeile.out"
pruefe "  ruft kein whiptail auf" test ! -e "$STUB_LOG.wt"
st --env "$E" --no-tui > /dev/null 2>&1 </dev/null; rc=$?
pruefe "ohne Eingabe: endet sauber statt zu hängen" gleich "$rc" 0
neu; printf '%s\n' '' | LC_ALL=C st --env "$E" --no-tui > "$WORK/spalte.out" 2>&1
pruefe "  Umlaute verschieben die Spalte nicht" grep -qE '^  [0-9]\) Prüfen {13}gesamte' "$WORK/spalte.out"

# ---------------------------------------------------------------- setup.sh
echo "== setup.sh"
EINGABE=(--public-url https://newsletter.example.test
  --trusted-proxies 10.0.0.0/8 --db-host db.example.test --db-user newsletter --db-name newsletter
  --db-password-file "$WORK/db-pw" --backup-command 'echo sicherung >> /srv/newsletter/backups/log'
  --port 38091 --image ghcr.io/example/newsletter --tag sha-aaaaaaa --yes)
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
pruefe "  nichts ausgerollt" nicht grep -q 'stack deploy\|service' "$STUB_LOG"
pruefe "  zeigt den Trockenlauf von update.sh" enthaelt "$WORK/trocken.out" "[trocken]"
pruefe "  zeigt die Werte der .env" enthaelt "$WORK/trocken.out" "ghcr.io/example/newsletter"
pruefe "  Zusammenfassung ohne Variablennamen" bash -c 'sed -n "/^==> Erstinstallation/,/Secret /p" "$1" | grep -q "Adresse:" && ! sed -n "/^==> Erstinstallation/,/Secret /p" "$1" | grep -q "NEWSLETTER_"' _ "$WORK/trocken.out"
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
pruefe "  nichts, was in der Verwaltung steht" bash -c 'for k in $2; do ! grep -q "^$k=" "$1" || { echo "$k"; exit 1; }; done' _ "$I/.env" "$IN_DER_VERWALTUNG"
pruefe "  Abbild aus --image" wert_ist "$I/.env" NEWSLETTER_IMAGE ghcr.io/example/newsletter
pruefe "  öffentliche Adresse" wert_ist "$I/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  Proxy-Netz" wert_ist "$I/.env" NEWSLETTER_TRUSTED_PROXIES 10.0.0.0/8
pruefe "  Backup-Befehl" wert_ist "$I/.env" NEWSLETTER_BACKUP_COMMAND 'echo sicherung >> /srv/newsletter/backups/log'
pruefe "  kein Passwort in der .env" bash -c '! grep -q "p@ss\|p%40ss\|mysql://" "$1"' _ "$I/.env"
pruefe "  kein Passwort in der Ausgabe" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$WORK/install.out"
pruefe "  settings.sh --check: neue .env in Ordnung" "$B" "$I/deploy/swarm/settings.sh" --env "$I/.env" --check
pruefe "  Secret newsletter_database_url (Passwort URL-kodiert, TLS)" gleich "$(cat "$STUB_DIR/secret.newsletter_database_url" 2>/dev/null)" \
  'mysql://newsletter:p%40ss%20wort%2F1@db.example.test:3306/newsletter?ssl-mode=required'
pruefe "  Secret newsletter_encryption_key: neu erzeugt, 32 Byte Base64" zweiunddreissig "$STUB_DIR/secret.newsletter_encryption_key"
pruefe "  Schlüssel nie in .env oder Ausgabe" bash -c 'k="$(cat "$1")"; ! grep -qF -- "$k" "$2" "$3" "$4"' _ "$STUB_DIR/secret.newsletter_encryption_key" "$I/.env" "$WORK/install.out" "$STUB_LOG"
pruefe "  kein Secret newsletter_smtp_pass mehr" nicht test -e "$STUB_DIR/secret.newsletter_smtp_pass"
pruefe "  Passwörter nie als Argument an docker" bash -c '! grep -q "p@ss\|p%40ss" "$1"' _ "$STUB_LOG"
pruefe "  keine Website-Secrets (Website-Anbindung steht in der Verwaltung)" bash -c '[ ! -e "$1/secret.newsletter_website_key" ] && [ ! -e "$1/secret.newsletter_turnstile_secret" ]' _ "$STUB_DIR"
pruefe "  update.sh erst als Trockenlauf" bash -c 'grep "^update.sh" "$1" | head -1 | grep -q -- "--dry-run.*--tag sha-aaaaaaa"' _ "$STUB_LOG"
pruefe "  dann ausgerollt" bash -c 'grep "^update.sh" "$1" | sed -n 2p | grep -- "--tag sha-aaaaaaa" | grep -q -- "--yes"' _ "$STUB_LOG"
pruefe "  nennt den nächsten Schritt (erster Verwalter)" enthaelt "$WORK/install.out" "admin.sh anlegen"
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

pruefe "stack.yaml verlangt keine Website-Secrets mehr" nicht grep -q 'website_key\|turnstile_secret' <(grep -v '^ *#' "$SY")
pruefe "stack.website.yaml: gültiges YAML, beide Dateien" \
  bash -c 'ruby -ryaml -e "YAML.parse_file(ARGV[0])" "$1" && grep -q "NEWSLETTER_WEBSITE_KEY_FILE: /run/secrets/website_key" "$1" && grep -q "NEWSLETTER_TURNSTILE_SECRET_FILE: /run/secrets/turnstile_secret" "$1"' _ "$QUELLE/deploy/swarm/stack.website.yaml"
pruefe "Branch deploy bekommt stack.website.yaml" grep -q "deploy/swarm/stack.website.yaml" "$QUELLE/.github/workflows/deploy-branch.yml"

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

pruefe "  ohne Website-Secrets: kein stack.website.yaml" nicht enthaelt "$WORK/redeploy2.out" "stack.website.yaml"
STUB_SECRETS="newsletter_encryption_key newsletter_website_key newsletter_turnstile_secret" "$B" "$R/deploy/swarm/update.sh" --redeploy --dry-run > "$WORK/redeploy4.out" 2>&1
pruefe "  vorhandene Website-Secrets (Installation vor diesem Stand): weiter eingebunden" enthaelt "$WORK/redeploy4.out" "stack.website.yaml"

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
  "image inspect") exit 0 ;;
  "create "*) case "$2" in *sha-aaaaaaa) echo cid-alt ;; *) echo cid ;; esac ;;
  "cp cid:"*) tar -c -f - -C "$STUB_DIR/cl" CHANGELOG.md ;;
  "cp cid-alt:"*) tar -c -f - -C "$STUB_DIR/cl-alt" CHANGELOG.md ;;
  "rm cid"*) ;;
  "service inspect")
    case "$*" in
      *UpdateStatus*) echo completed ;;
      *Replicas*) echo 1 ;;
      *) exit 0 ;;
    esac ;;
  "service ps")
    case "$*" in
      *Image*) echo "ghcr.io/example/newsletter:${STUB_TAG:-sha-bbbbbbb}|Running 2 seconds ago" ;;
      *) echo "Complete 1 second ago" ;;
    esac ;;
esac
exit 0
EOF
chmod +x "$BIN2/docker"
U="$WORK/update"; projekt "$U"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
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
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
printf 'j\n' | NEWSLETTER_FARBE=an PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/update-farbe.out" 2>&1
pruefe "  mit NEWSLETTER_FARBE=an Farbcodes" bash -c 'grep -q "$(printf "\033\[")" "$1"' _ "$WORK/update-farbe.out"
pruefe "  Breaking rot" bash -c 'grep -q "$(printf "\033\[31m\033\[1m")    *\|$(printf "\033\[31m")" "$1" && grep "Das Mail-Format" "$1" | grep -q "$(printf "\033\[31m")"' _ "$WORK/update-farbe.out"
pruefe "  Handgriffe gelb" bash -c 'grep "NEWSLETTER_BEISPIEL" "$1" | grep -q "$(printf "\033\[33m")"' _ "$WORK/update-farbe.out"
pruefe "  Neues grün" bash -c 'grep "Beispieländerung" "$1" | grep -q "$(printf "\033\[32m")"' _ "$WORK/update-farbe.out"
# Dialog: die Liste steht im selben (einzigen) Bestätigungsdialog, nicht davor
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '0|\n' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=16 SETTINGS_COLS=80 PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup > "$WORK/update-tui.out" 2>&1 </dev/null; rc=$?
pruefe "update im Dialog: Exit 0" gleich "$rc" 0
pruefe "  genau ein Dialog" gleich "$(grep -c '^#[0-9]*:' "$STUB_LOG.wt")" 1
pruefe "  der Dialog enthält die Liste (Breaking) und die Frage" bash -c 'grep -q "Das Mail-Format" "$1" && grep -q "Update ghcr.io/example/newsletter:sha-aaaaaaa -> sha-bbbbbbb" "$1"' _ "$STUB_LOG.wt"
pruefe "  Liste blätterbar (--scrolltext), wenn sie nicht passt" enthaelt "$STUB_LOG.wt" "--scrolltext"
pruefe "  nichts Schon-Laufendes im Dialog" nicht enthaelt "$STUB_LOG.wt" "Schon Laufendes"
# Erstinstallation: Installationswortlaut, kein Entwickler-Changelog, kein Rückweg
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --skip-backup --yes > "$WORK/update-erst.out" 2>&1 </dev/null; rc=$?
pruefe "Erstinstallation über update.sh: Exit 0" gleich "$rc" 0
pruefe "  spricht von Installation" enthaelt "$WORK/update-erst.out" "Installation"
pruefe "  kein Update-Wortlaut mit Fragezeichen-Tag" bash -c '! grep -q "Update .*:?" "$1"' _ "$WORK/update-erst.out"
pruefe "  kein Rückweg-Wortlaut" nicht enthaelt "$WORK/update-erst.out" "kein Rückweg"
pruefe "  keine Entwickler-Änderungsliste" nicht enthaelt "$WORK/update-erst.out" "Beispieländerung"
pruefe "  nichts von Sicherung (es gibt noch nichts zu sichern)" nicht enthaelt "$WORK/update-erst.out" "--skip-backup"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=\n' >> "$U/.env"
echo "NEWSLETTER_BACKUP_COMMAND=" >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/update-erst2.out" 2>&1 </dev/null; rc=$?
pruefe "Erstinstallation ohne Backup-Befehl (wie aus setup.sh): Exit 0" gleich "$rc" 0
pruefe "  Hinweis passt zur neuen Datenbank" bash -c 'grep -q "Liegen in der Datenbank schon Daten, vorher sichern" "$1" && ! grep -q "von Hand gesichert vorliegen" "$1"' _ "$WORK/update-erst2.out"
cp "$WORK/env-install" "$U/.env"; printf 'NEWSLETTER_IMAGE=ghcr.io/example/newsletter\nNEWSLETTER_IMAGE_TAG=sha-aaaaaaa\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb > "$WORK/update-nein.out" 2>&1 </dev/null; rc=$?
pruefe "update ohne Eingabe und ohne --yes: bricht ab, ändert nichts" bash -c '[ "$1" != 0 ] && ! grep -q "^NEWSLETTER_IMAGE_TAG=sha-bbbbbbb" "$2"' _ "$rc" "$U/.env"
printf 'NEWSLETTER_BACKUP_COMMAND='"'"'echo gesichert'"'"'\n' >> "$U/.env"
PATH="$BIN2:$PATH" "$B" "$U/deploy/swarm/update.sh" --tag sha-bbbbbbb --yes > "$WORK/update-yes.out" 2>&1 </dev/null; rc=$?
pruefe "update --yes mit Backup-Befehl ohne Eingabe: Exit 0" gleich "$rc" 0
pruefe "  Backup-Befehl lief" enthaelt "$WORK/update-yes.out" "gesichert"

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
pruefe "compose settings.sh --set" "$B" "$CP/deploy/compose/settings.sh" --env "$CP/.env" --set NEWSLETTER_PORT=18099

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
printf 'newsletter.example.test\n\n\n\n\ndb.example.test\n\n\n\ndbpw\n\n\n\nj\n' | NEWSLETTER_UI=zeile "$B" "$FQ/deploy/swarm/setup.sh" --no-deploy > "$WORK/fragen.out" 2>&1; rc=$?
pruefe "Zeilenmodus (Enter nimmt die Vorgabe, Verwalter leer): Exit 0" gleich "$rc" 0
pruefe "  fragt weder Absender noch Postausgang" nicht grep -qi 'Absendername\|Absenderadresse\|Postausgang (SMTP' "$WORK/fragen.out"
pruefe "  Adresse bekommt https://" wert_ist "$FQ/.env" NEWSLETTER_PUBLIC_URL https://newsletter.example.test
pruefe "  Datenbank-Secret mit dem Passwort" bash -c 'grep -q "dbpw@db.example.test" "$1"' _ "$STUB_DIR/secret.newsletter_database_url"
pruefe "  Schlüssel-Secret angelegt (32 Byte), kein SMTP-Secret" bash -c '[ "$(openssl base64 -d -A < "$1/secret.newsletter_encryption_key" | wc -c | tr -d " ")" = 32 ] && [ ! -e "$1/secret.newsletter_smtp_pass" ]' _ "$STUB_DIR"
pruefe "  fragt Stack, Abbild, Port, Proxy-Netze" bash -c 'grep -q "Stack" "$1" && grep -q "Abbild" "$1" && grep -q "Port" "$1" && grep -q "Proxy" "$1"' _ "$WORK/fragen.out"
pruefe "  Vorgaben übernommen" bash -c 'grep -qx "STACK=newsletter" "$1" && grep -qx "NEWSLETTER_SWARM_PORT=38090" "$1"' _ "$FQ/.env"
pruefe "  keine Frage nach Website, Berichten oder Prüfadressen" nicht grep -qi 'website\|turnstile\|bericht\|prüfadress' "$WORK/fragen.out"
for o in --report-to --test-addresses --website-key-file --turnstile-secret-file; do
  WEG="$WORK/weg$o"; projekt "$WEG"
  "$B" "$WEG/deploy/swarm/setup.sh" "$o" wert --yes > "$WORK/weg.out" 2>&1 </dev/null; rc=$?
  pruefe "$o gibt es nicht mehr: Meldung nennt die Verwaltung" bash -c '[ "$1" != 0 ] && grep -q Verwaltung "$2" && [ ! -e "$3" ]' _ "$rc" "$WORK/weg.out" "$WEG/.env"
done
WEG="$WORK/weg-compose"; projekt "$WEG"
PATH="$BIN2:$PATH" "$B" "$WEG/deploy/compose/setup.sh" --report-to wert --yes > "$WORK/weg.out" 2>&1 </dev/null; rc=$?
pruefe "compose --report-to gibt es nicht mehr: Meldung nennt die Verwaltung" bash -c '[ "$1" != 0 ] && grep -q Verwaltung "$2"' _ "$rc" "$WORK/weg.out"

echo "== setup.sh: Übersicht als Dialog"
SD="$WORK/swarm-dialog"; projekt "$SD"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/wt.n" "$STUB_LOG.wt"
# Übersicht -> Adresse, Datenbank (Server, Passwort, zurück), Erweitert -> Repliken -> zurück, Installieren -> Ja
printf '%s\n' '0|Adresse' '0|newsletter.example.test' '0|Datenbank' '0|DB-Server' '0|db.example.test' '0|DB-Passwort' '0|dbpw' '1|' \
  '0|Erweitert' '0|Repliken' '0|2' '1|' '0|Installieren' '0|' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=40 SETTINGS_COLS=100 "$B" "$SD/deploy/swarm/setup.sh" --no-deploy > "$WORK/sd.out" 2>&1 </dev/null; rc=$?
pruefe "Dialog: Exit 0" gleich "$rc" 0
pruefe "  erste Maske ist die Übersicht aller Angaben" bash -c 'z="$(grep -m1 "^#1:" "$1")"; for t in Stack Abbild Port Adresse Proxy-Netze Datenbank Schlüssel Superadmin Erweitert Installieren; do [[ $z == *"[$t]"* ]] || { echo "$t"; exit 1; }; done; [[ $z == *"(fehlt)"* && $z == *--menu* ]]' _ "$STUB_LOG.wt"
# Zehn Zeilen: auch in einem Terminal mit 24 Zeilen steht „Installieren“ ohne Scrollen da.
pruefe "  Datenbankfelder erst im Punkt Datenbank" bash -c '! grep -m1 "^#1:" "$1" | grep -q "\[DB-" && grep "^#4:" "$1" | grep -q "\[DB-Server\].*\[DB-Port\].*\[DB-Name\].*\[DB-Benutzer\].*\[DB-Passwort\].*\[DB-TLS\]"' _ "$STUB_LOG.wt"
pruefe "  Übersicht zeigt die fertige Datenbank in einer Zeile" enthaelt "$STUB_LOG.wt" "[newsletter@db.example.test:3306]"
pruefe "  Ressourcen nicht in der Übersicht" bash -c '! grep -m1 "^#1:" "$1" | grep -q "\[Repliken\]\|\[CPU\]\|\[Speicher\]\|\[Protokoll\]"' _ "$STUB_LOG.wt"
pruefe "  .env: Adresse und Repliken" bash -c 'grep -qx "NEWSLETTER_PUBLIC_URL=https://newsletter.example.test" "$1" && grep -qx "NEWSLETTER_REPLICAS=2" "$1"' _ "$SD/.env"
pruefe "  Datenbank-Secret mit dem Passwort" grep -q "dbpw@db.example.test" "$STUB_DIR/secret.newsletter_database_url"
pruefe "  Passwort nie angezeigt" bash -c '! grep -q dbpw "$1" "$2"' _ "$STUB_LOG.wt" "$WORK/sd.out"
pruefe "  Abfrage verdeckt" enthaelt "$STUB_LOG.wt" "--passwordbox"
pruefe "  keine Frage nach Website, Berichten oder Prüfadressen" nicht grep -qi 'website-schlüssel\|turnstile-geheim\|versandbericht\|prüfadress' "$STUB_LOG.wt"
SA="$WORK/swarm-abbruch"; projekt "$SA"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.* "$STUB_DIR/wt.n" "$STUB_LOG.wt"
printf '%s\n' '0|Installieren' '0|' '1|' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=40 SETTINGS_COLS=100 "$B" "$SA/deploy/swarm/setup.sh" > "$WORK/sa.out" 2>&1 </dev/null; rc=$?
pruefe "Dialog: Installieren ohne Pflichtangaben nennt, was fehlt" bash -c 'grep "^#2:" "$1" | grep -q msgbox && grep -q "Adresse fehlt" "$1" && grep -q "DB-Server fehlt" "$1"' _ "$STUB_LOG.wt"
# Echtes whiptail liest einen Text, der mit „-“ beginnt, als Option und zeigt dann nichts.
pruefe "  Meldungstext beginnt nicht mit - (sonst zeigt whiptail nichts)" nicht grep -q '\[--msgbox\] \[-' "$STUB_LOG.wt"
pruefe "  Abbrechen ändert nichts" bash -c '[ "$1" != 0 ] && [ ! -e "$2" ] && ! grep -q "secret create" "$3"' _ "$rc" "$SA/.env" "$STUB_LOG"

# Nicht interaktiv: bisherige Optionen bleiben, --domain neu; ohne Terminal und ohne --yes bricht es ab.
NF="$WORK/ohne-tty"; projekt "$NF"; : > "$STUB_LOG"; rm -f "$STUB_DIR"/secret.*
"$B" "$NF/deploy/swarm/setup.sh" "$@" --no-deploy > "$WORK/ohne-tty.out" 2>&1 </dev/null; rc=$?
pruefe "ohne Terminal und ohne --yes: bricht ab mit Hinweis" bash -c '[ "$1" != 0 ] && grep -q -- "--yes" "$2"' _ "$rc" "$WORK/ohne-tty.out"
pruefe "Abschluss: der nächste Schritt steht vor den Hinweisen" bash -c '
  NF2="$3/abschluss"; rm -rf "$NF2"; cp -R "$4" "$NF2"; rm -f "$NF2/.env"; rm -f "$5"/secret.*
  "$1" "$NF2/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --db-password-file "$3/db-pw" --no-deploy > "$3/abschluss.out" 2>&1 </dev/null || exit 1
  a=$(grep -n "NÄCHSTER SCHRITT" "$3/abschluss.out" | cut -d: -f1); b=$(grep -n "TLS-Proxy" "$3/abschluss.out" | cut -d: -f1)
  [ -n "$a" ] && [ -n "$b" ] && [ "$a" -lt "$b" ]' _ "$B" - "$WORK" "$NF" "$STUB_DIR"
pruefe "  ohne Ausrollen: genau ein nächster Schritt, und der ist update.sh" bash -c '
  [ "$(grep -c "NÄCHSTER SCHRITT" "$1")" = 1 ] && grep -A1 "NÄCHSTER SCHRITT" "$1" | tail -1 | grep -q "deploy/swarm/update.sh" && ! grep -q "Weiter mit" "$1"' _ "$WORK/abschluss.out"
pruefe "  die erste Person kommt erst nach dem Ausrollen" bash -c '
  a=$(grep -n "deploy/swarm/update.sh" "$1" | head -1 | cut -d: -f1); b=$(grep -n "admin.sh anlegen" "$1" | head -1 | cut -d: -f1); [ -n "$a" ] && [ -n "$b" ] && [ "$a" -lt "$b" ]' _ "$WORK/abschluss.out"
rm -f "$STUB_DIR"/secret.*
pruefe "  eigene .env steht in beiden Befehlen" bash -c '
  "$1" "$2/deploy/swarm/setup.sh" --yes --domain newsletter.example.test --db-host db.example.test --db-password-file "$3/db-pw" --env-file "$3/eigene.env" --no-deploy > "$3/eigene.out" 2>&1 </dev/null
  grep -q "update.sh --env-file $3/eigene.env" "$3/eigene.out" && grep -q "admin.sh anlegen --env-file $3/eigene.env" "$3/eigene.out"' _ "$B" "$WORK/abschluss" "$WORK"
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
printf '%s\n' '0|' '0|newsletter.example.test' '0|verwalter@example.test' '0|' > "$STUB_DIR/wt.skript"
NEWSLETTER_UI=tui SETTINGS_ROWS=30 SETTINGS_COLS=100 PATH="$BIN2:$PATH" "$B" "$CT/deploy/compose/setup.sh" --no-deploy > "$WORK/ct.out" 2>&1 </dev/null; rc=$?
pruefe "compose setup.sh im Dialog: Exit 0" gleich "$rc" 0
pruefe "  Titel '1 von 2' und '2 von 2'" bash -c 'grep -q "1 von 2" "$1" && grep -q "2 von 2" "$1"' _ "$STUB_LOG.wt"
pruefe "  Wortlaut: erste Person mit Zugang" enthaelt "$STUB_LOG.wt" "erste Person mit Zugang"
pruefe "  nirgends 'Verwalter' als Rolle in den Masken" nicht enthaelt "$STUB_LOG.wt" "ersten Verwalters"
# Einstellungen (Compose): kein Swarm-Begriff, Einzahl
neu; rm -f "$STUB_DIR/wt.n" "$STUB_LOG.wt"; printf '%s\n' '1|' > "$STUB_DIR/wt.skript"
SETTINGS_MODE=compose SETTINGS_ROWS=40 SETTINGS_COLS=120 st --env "$E" > /dev/null 2>&1 </dev/null
pruefe "Compose-Einstellungen: kein 'Abbild und Stack'" nicht enthaelt "$STUB_LOG.wt" "Abbild und Stack"
pruefe "  die Compose-Werte stehen dort" enthaelt "$STUB_LOG.wt" "[Nur Compose]"
pruefe "  kein '(1 Einträge)'" nicht enthaelt "$STUB_LOG.wt" "(1 Einträge)"

echo
echo "$((anzahl - fehler)) von $anzahl Prüfungen grün"
[ "$fehler" = 0 ]
