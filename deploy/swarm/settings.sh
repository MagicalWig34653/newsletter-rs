#!/usr/bin/env bash
# Einstellungen der .env per Menü (whiptail oder dialog) oder per Kommandozeile ändern.
#
# Aufruf: deploy/swarm/settings.sh [Optionen]
#   (ohne Aktion)     Menü starten (braucht whiptail oder dialog)
#   --env DATEI       Env-Datei (Standard: .env im Projektordner, zwei Ebenen über diesem Skript)
#   --list            alle Variablen mit Wert, Default und Quelle
#   --get KEY         Wert einer Variablen ausgeben (Geheimnisse nie)
#   --set KEY=WERT    Wert prüfen und speichern (mit Sicherung); mehrfach möglich, alle in einem Schritt
#   --unset KEY       Variable aus der Datei nehmen (Zeile auskommentiert, danach gilt der Default); mehrfach möglich
#   --cleanup         alle abgeschafften Zeilen auskommentieren (Passwörter darin löschen), mit Sicherung
#   --info KEY        ausführliche Erklärung einer Variablen
#   --secret-file KEY=PFAD  Geheimnis ersetzen (DB_PASSWORD, NEWSLETTER_ENCRYPTION_KEY): neues Swarm-Secret
#                     aus der Datei, sein Name kommt in die .env
#   --secret KEY      wie --secret-file, der Wert kommt von stdin (am Terminal verdeckt mit Wiederholung)
#   --generate KEY    nur NEWSLETTER_ENCRYPTION_KEY: legt das fehlende Secret mit einem Zufallsschlüssel an
#   --rotate KEY      neuer Zufallswert: NEWSLETTER_ENCRYPTION_KEY (Passwörter bleiben lesbar) und unter Compose
#                     MARIADB_PASSWORD; danach update.sh --redeploy
#   --check           gesamte Datei prüfen (Typ, Grenzen, Abhängigkeiten, unbekannte Variablen, Geheimnisse, Quotierung)
#   --no-color        ohne Farben (auch NO_COLOR=1); --no-tui: Rückfragen als Zeile
#   -h, --help        diese Hilfe
#
# Metadaten: config-registry.tsv (Typ, Grenzen, Default) und config-help.tsv (Erklärungen) neben diesem Skript.
# Geheimnisse (DB_PASSWORD, NEWSLETTER_ENCRYPTION_KEY, MariaDB-Passwörter) werden nie angezeigt und nie in die Datei
# geschrieben; im Swarm sind sie Docker-Secrets (setup.sh legt sie an, --secret-file bzw. Menü „Geheimnisse“ ersetzt sie). Gespeichert wird atomar mit Modus 0600, vorher entsteht eine
# Sicherung <Datei>.bak.JJJJMMTT-HHMMSS. Werte mit Leerzeichen oder Sonderzeichen stehen in Anführungszeichen, denn
# update.sh liest die .env per Bash. Ausgerollt wird nur im Menü ("Anwenden") nach Bestätigung (update.sh --redeploy);
# --set, --unset, --secret, --secret-file und --generate rollen nie aus.
set -euo pipefail

if [ "${BASH_VERSINFO[0]}" -lt 4 ] || { [ "${BASH_VERSINFO[0]}" -eq 4 ] && [ "${BASH_VERSINFO[1]}" -lt 4 ]; }; then
  echo "settings.sh braucht Bash 4.4 oder neuer (gefunden: ${BASH_VERSION}); auf dem Server (Linux) ist Bash 5 üblich." >&2
  exit 1
fi

SETTINGS_DIR="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
SETTINGS_ROOT="$(cd "$SETTINGS_DIR/../.." && pwd)"
TSV_REGISTRY="$SETTINGS_DIR/config-registry.tsv"
TSV_EXTRA="$SETTINGS_DIR/config-extra.tsv"
TSV_HELP="$SETTINGS_DIR/config-help.tsv"
ENV_FILE=""
# shellcheck source=deploy/swarm/lib.sh
source "$SETTINGS_DIR/lib.sh"
# shellcheck source=deploy/swarm/lock.sh
source "$SETTINGS_DIR/lock.sh"
# shellcheck source=deploy/swarm/secrets.sh
source "$SETTINGS_DIR/secrets.sh"
# Wer anderes ausrollt (Compose), setzt SETTINGS_UPDATE_SH auf sein update.sh.
SETTINGS_UPDATE_SH="${SETTINGS_UPDATE_SH:-$SETTINGS_DIR/update.sh}"

die() { echo "Fehler: $*" >&2; exit 1; }

# ---------------------------------------------------------------- Tabelle
declare -a KEYS=() GRUPPEN=()
declare -A T_GROUP_SEEN=() T_GROUP=() T_TYPE=() T_DEF=() T_UNIT=() T_MIN=() T_MAX=() T_CHOICES=() T_APPLY=() T_SECRET=() T_SUM=() T_HELP=()

load_tables() {
  local k g ty d u mn mx ch ap se sm t
  for t in "$TSV_EXTRA" "$TSV_REGISTRY"; do [ -r "$t" ] || die "Tabelle fehlt: $t"; done
  # Unit Separator als Trenner: Tabulatoren würden leere Felder zusammenziehen.
  while IFS=$'\x1f' read -r k g ty d u mn mx ch ap se sm; do
    [ -n "$k" ] || continue
    [ "${SETTINGS_MODE:-swarm}" != compose ] || g="${g/Abbild und Stack/Abbild}" # Stack ist ein Swarm-Begriff
    T_GROUP[$k]="$g"; T_TYPE[$k]="$ty"; T_DEF[$k]="$d"; T_UNIT[$k]="$u"; T_MIN[$k]="$mn"; T_MAX[$k]="$mx"
    T_CHOICES[$k]="$ch"; T_APPLY[$k]="$ap"; T_SECRET[$k]="$se"; T_SUM[$k]="$sm"
    KEYS+=("$k")
    [ -n "${T_GROUP_SEEN[$g]+x}" ] || { GRUPPEN+=("$g"); T_GROUP_SEEN[$g]=1; }
  done < <(awk -F'\t' -v OFS='\037' '!/^#/ && NF >= 11 { $1 = $1; print }' "$TSV_EXTRA" "$TSV_REGISTRY")
  [ -r "$TSV_HELP" ] || return 0
  while IFS=$'\x1f' read -r k t; do
    [ -n "$k" ] && T_HELP[$k]="${t//\\n/$'\n'}"
  done < <(awk -F'\t' -v OFS='\037' '!/^#/ && NF >= 2 { print $1, $2 }' "$TSV_HELP")
}
is_known() { [ -n "${T_GROUP[$1]+x}" ]; }
retired_hint() { # KEY
  case " ${RETIRED_FIXED[*]} " in
    *" $1 "*) printf '%s: inzwischen fest vorgegeben, die Zeile wirkt nicht mehr' "$1" ;;
    *) printf '%s: wird nicht mehr gebraucht, steht jetzt in der Verwaltung' "$1" ;;
  esac
  printf ' (aufräumen: Menüpunkt „Alte Zeilen aufräumen“ oder --unset %s).' "$1"
}
is_secret() { # Tabelle entscheidet; unbekannte Namen mit PASS/SECRET/TOKEN/KEY gelten vorsichtshalber als Geheimnis
  if is_known "$1"; then [ "${T_SECRET[$1]}" = 1 ]; return; fi
  [[ ${1^^} == *PASS* || ${1^^} == *SECRET* || ${1^^} == *TOKEN* || ${1^^} == *KEY* || ${1^^} == *DATABASE_URL* ]]
}
is_readonly() { is_known "$1" && [ "${T_TYPE[$1]}" = readonly ]; }
secret_hint() {
  if [ "${SETTINGS_MODE:-swarm}" = compose ]; then
    printf '%s ist ein Geheimnis: Es steht in der .env (Modus 0600) und wird hier nie angezeigt oder geändert. Von Hand ändern, danach update.sh --redeploy.' "$1"
    return 0
  fi
  printf '%s ist ein Geheimnis und steht nie in der .env. Im Swarm ist es ein Docker-Secret. Ersetzen: settings.sh --secret %s (Eingabe), --secret-file %s=<Datei> oder im Menü.' "$1" "$1" "$1"
}

# ---------------------------------------------------------------- Env-Datei lesen
declare -a ENV_LINES=() ENV_BADLINES=()
declare -A ENV_VAL=() ENV_COUNT=() ENV_QUOTEBAD=() PEND_SET=() PEND_UNSET=()
ENV_EXISTS=0

# Ein Wert ist so zu lesen, wie Bash ihn beim Einlesen (". .env") sieht. Nur drei Formen sind sicher und werden
# geschrieben: ohne Anführungszeichen (nur unkritische Zeichen), in einfachen oder in doppelten Anführungszeichen.
SAFE_BARE='^[A-Za-z0-9_./:@%+,=#-]*$'
env_load() {
  local line key raw value n=0
  ENV_LINES=(); ENV_BADLINES=(); ENV_VAL=(); ENV_COUNT=(); ENV_QUOTEBAD=(); ENV_EXISTS=0
  [ -f "$ENV_FILE" ] || return 0
  ENV_EXISTS=1
  while IFS= read -r line || [ -n "$line" ]; do
    line="${line%$'\r'}"; n=$((n + 1))
    ENV_LINES+=("$line")
    [[ $line =~ ^[[:space:]]*(#.*)?$ ]] && continue
    if ! [[ $line =~ ^([A-Za-z_][A-Za-z0-9_]*)=(.*)$ ]]; then ENV_BADLINES+=("Zeile $n: KEY=WERT erwartet"); continue; fi
    key="${BASH_REMATCH[1]}"; raw="${BASH_REMATCH[2]}"
    ENV_COUNT[$key]=$(( ${ENV_COUNT[$key]:-0} + 1 ))
    unset 'ENV_QUOTEBAD[$key]'
    if [[ $raw =~ ^\'([^\']*)\'$ ]]; then value="${BASH_REMATCH[1]}"
    elif [[ $raw =~ ^\"([^\"\$\`\\]*)\"$ ]]; then value="${BASH_REMATCH[1]}"
    elif [[ $raw =~ $SAFE_BARE ]]; then value="$raw"
    else
      value="$raw"
      case "$raw" in \"*\"|\'*\') value="${raw:1:${#raw}-2}" ;; esac
      ENV_QUOTEBAD[$key]=1
    fi
    ENV_VAL[$key]="$value"
  done < "$ENV_FILE"
  # Former name of the release channel: counts as the current one until that is set.
  if [ -n "${ENV_COUNT[NEWSLETTER_RELEASE_KANAL]+x}" ] && [ -z "${ENV_COUNT[NEWSLETTER_RELEASE_CHANNEL]+x}" ]; then
    ENV_VAL[NEWSLETTER_RELEASE_CHANNEL]="${ENV_VAL[NEWSLETTER_RELEASE_KANAL]}" ENV_COUNT[NEWSLETTER_RELEASE_CHANNEL]=1
  fi
}

# Wert so schreiben, dass Bash ihn unverändert liest. validate() lehnt ab, was hier nicht sicher ginge.
quote_value() {
  if [[ $1 =~ $SAFE_BARE ]]; then printf '%s' "$1"
  elif [[ $1 != *"'"* ]]; then printf "'%s'" "$1"
  else printf '"%s"' "$1"; fi
}

# ---------------------------------------------------------------- wirksamer Zustand (Datei + offene Änderungen)
in_file() { [ -n "${ENV_COUNT[$1]+x}" ]; }
eff_value() {
  if [ -n "${PEND_UNSET[$1]+x}" ]; then printf '%s' "${T_DEF[$1]-}"
  elif [ -n "${PEND_SET[$1]+x}" ]; then printf '%s' "${PEND_SET[$1]}"
  elif in_file "$1"; then printf '%s' "${ENV_VAL[$1]}"
  else printf '%s' "${T_DEF[$1]-}"; fi
}
queue_set() { unset 'PEND_UNSET[$1]'; PEND_SET[$1]="$2"; }
queue_unset() { unset 'PEND_SET[$1]'; if in_file "$1"; then PEND_UNSET[$1]=1; fi; }
pending_count() { echo $(( ${#PEND_SET[@]} + ${#PEND_UNSET[@]} )); }

# ---------------------------------------------------------------- Prüfung eines Werts
V_ERR=""
cidr_ok() {
  local c="$1" ip pre="" max=32 o
  ip="${c%%/*}"
  if [[ $c == */* ]]; then pre="${c#*/}"; [[ $pre =~ ^[0-9]{1,3}$ ]] || return 1; fi
  if [[ $ip == *:* ]]; then [[ $ip =~ ^[0-9A-Fa-f:.]+$ && $ip != *:::* ]] || return 1; max=128
  else
    [[ $ip =~ ^([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})\.([0-9]{1,3})$ ]] || return 1
    for o in "${BASH_REMATCH[@]:1}"; do [ $((10#$o)) -le 255 ] || return 1; done
  fi
  [ -z "$pre" ] || [ $((10#$pre)) -le "$max" ]
}
mailbox_ok() {
  [[ $1 =~ ^[A-Za-z0-9._%+!-]+@[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?(\.[A-Za-z0-9]([A-Za-z0-9-]*[A-Za-z0-9])?)*\.[A-Za-z]{2,63}$ ]] &&
    [[ ${1%@*} != .* && ${1%@*} != *. && $1 != *..* ]]
}
list_ok() { # Prüffunktion kommagetrennte Liste (Leerraum um Einträge erlaubt)
  local fn="$1" item IFS=,
  for item in $2; do
    item="${item#"${item%%[![:space:]]*}"}"; item="${item%"${item##*[![:space:]]}"}"
    [ -n "$item" ] && "$fn" "$item" || return 1
  done
}
url_ok() { [[ $1 =~ ^https?://[A-Za-z0-9]([A-Za-z0-9.-]*[A-Za-z0-9])?(:[0-9]{1,5})?(/[^[:space:]]*)?$ ]]; }
origin_ok() { [[ $1 =~ ^https?://[A-Za-z0-9]([A-Za-z0-9.-]*[A-Za-z0-9])?(:[0-9]{1,5})?$ ]]; }

validate_text() { # WERT REGEL
  local v="$1"
  case "$2" in
    text|command) ;;
    stackname) [[ $v =~ ^[a-z][a-z0-9-]{0,30}$ ]] || { V_ERR="Kleinbuchstaben, Ziffern, Bindestrich; beginnt mit einem Buchstaben"; return 1; } ;;
    imageref) [[ $v =~ ^[a-z0-9][a-z0-9._/-]*(:[0-9]+)?(/[a-z0-9._-]+)*$ && $v != *:*:* ]] || { V_ERR="Abbild ohne Tag, z. B. ghcr.io/magicalwig34653/newsletter-rs"; return 1; } ;;
    memlimit) [[ $v =~ ^[0-9]+[KMG]?$ ]] || { V_ERR="Zahl mit Einheit K, M oder G, z. B. 256M"; return 1; } ;;
    url) url_ok "$v" || { V_ERR="Adresse wie https://newsletter.example.test"; return 1; } ;;
    origin) origin_ok "$v" || { V_ERR="Ursprung wie https://verwaltung.example.test (ohne Pfad)"; return 1; } ;;
    urls) list_ok origin_ok "$v" || { V_ERR="kommagetrennte Ursprünge wie https://dateien.example.test"; return 1; } ;;
    color) [[ $v =~ ^#[0-9A-Fa-f]{6}$ ]] || { V_ERR="Farbe als #rrggbb, z. B. #0054a3"; return 1; } ;;
    token) [[ $v =~ ^[A-Za-z0-9_.,:=/@+-]+$ ]] || { V_ERR="ohne Leerzeichen und Sonderzeichen"; return 1; } ;;
    host) [[ $v =~ ^[A-Za-z0-9]([A-Za-z0-9.:-]*[A-Za-z0-9])?$ ]] || { V_ERR="Hostname oder IP-Adresse ohne Schema und Port"; return 1; } ;;
    cidrs) list_ok cidr_ok "$v" || { V_ERR="kommagetrennte Netze oder Adressen wie 10.0.0.0/8,192.0.2.1"; return 1; } ;;
    mailbox) mailbox_ok "$v" || { V_ERR="E-Mail-Adresse erwartet, z. B. newsletter@example.test"; return 1; } ;;
    mailboxes) list_ok mailbox_ok "$v" || { V_ERR="kommagetrennte E-Mail-Adressen erwartet"; return 1; } ;;
    path) [[ $v == /* && $v != *..* && ! $v =~ [[:space:]] ]] || { V_ERR="absoluter Pfad ohne Leerzeichen und .."; return 1; } ;;
    dbuser) [[ $v =~ ^[A-Za-z][A-Za-z0-9_.-]{0,79}$ ]] || { V_ERR="Buchstabe am Anfang, dann Buchstaben, Ziffern, _ . -"; return 1; } ;;
    secretname) [[ $v =~ ^[A-Za-z0-9][A-Za-z0-9_.-]{0,63}$ ]] || { V_ERR="Name eines Swarm-Secrets (höchstens 64 Zeichen)"; return 1; } ;;
    dbident) [[ $v =~ ^[A-Za-z][A-Za-z0-9_]{0,63}$ ]] || { V_ERR="Buchstabe am Anfang, dann Buchstaben, Ziffern, _"; return 1; } ;;
    *) V_ERR="unbekannte Regel '$2' in der Tabelle"; return 1 ;;
  esac
}

# Prüft einen Wert gegen die Tabelle; Rückgabe 0 = gültig, sonst Meldung in V_ERR.
validate() { # KEY WERT
  local k="$1" v="$2" type base rule="" opt=0
  type="${T_TYPE[$k]}"; base="${type%%:*}"; [[ $type == *:* ]] && rule="${type#*:}"
  if [[ $base == *\? ]]; then base="${base%\?}"; opt=1; fi
  if [[ $rule == *\? ]]; then rule="${rule%\?}"; opt=1; fi
  V_ERR=""
  case "$base" in
    secret) V_ERR="$(secret_hint "$k")"; return 1 ;;
    readonly) V_ERR="wird von update.sh gesetzt (Update: update.sh --tag, Rückweg: update.sh --rollback)"; return 1 ;;
  esac
  if [[ $v =~ [[:cntrl:]] ]]; then V_ERR="Steuerzeichen und Zeilenumbrüche sind nicht erlaubt"; return 1; fi
  if [ "$rule" != command ] && [[ $v == *[\$\`\\]* ]]; then V_ERR="\$, Backtick und Backslash sind nicht erlaubt"; return 1; fi
  if [[ $v == *"'"* && $v == *[\$\`\\\"]* ]]; then V_ERR="Apostroph zusammen mit \$, Backtick, Backslash oder \" lässt sich nicht sicher schreiben"; return 1; fi
  if [ -z "$v" ]; then
    [ "$opt" = 1 ] && return 0
    V_ERR="darf nicht leer sein${T_DEF[$k]:+ (Default: ${T_DEF[$k]}; zurücksetzen mit --unset $k)}"; return 1
  fi
  case "$base" in
    int)
      [[ $v =~ ^(0|[1-9][0-9]{0,11})$ ]] || { V_ERR="ganze Zahl erwartet"; return 1; }
      if [ "$v" -lt "${T_MIN[$k]}" ] || [ "$v" -gt "${T_MAX[$k]}" ]; then V_ERR="muss zwischen ${T_MIN[$k]} und ${T_MAX[$k]} liegen"; return 1; fi ;;
    number)
      [[ $v =~ ^[0-9]{1,6}(\.[0-9]{1,6})?$ ]] || { V_ERR="Zahl mit Dezimalpunkt erwartet, z. B. 1.0"; return 1; }
      awk -v v="$v" -v lo="${T_MIN[$k]}" -v hi="${T_MAX[$k]}" 'BEGIN { exit !(v + 0 >= lo + 0 && v + 0 <= hi + 0) }' ||
        { V_ERR="muss zwischen ${T_MIN[$k]} und ${T_MAX[$k]} liegen"; return 1; } ;;
    choice) [[ "|${T_CHOICES[$k]}|" == *"|$v|"* ]] || { V_ERR="erlaubt: ${T_CHOICES[$k]//|/, }"; return 1; } ;;
    text)
      [ "${#v}" -le "${T_MAX[$k]}" ] || { V_ERR="höchstens ${T_MAX[$k]} Zeichen"; return 1; }
      validate_text "$v" "$rule" || return 1 ;;
    *) V_ERR="unbekannter Typ '$type' in der Tabelle"; return 1 ;;
  esac
}

describe_type() {
  local k="$1" t="${T_TYPE[$1]}" r="" opt=""
  [[ $t == *:* ]] && r="${t#*:}"
  [[ $t == *\? ]] && opt=", leer erlaubt"
  case "${t%%:*}" in
    int) echo "ganze Zahl ${T_MIN[$k]} bis ${T_MAX[$k]}${T_UNIT[$k]:+ ${T_UNIT[$k]}}" ;;
    number) echo "Zahl ${T_MIN[$k]} bis ${T_MAX[$k]}${T_UNIT[$k]:+ ${T_UNIT[$k]}}" ;;
    choice*) echo "Auswahl: ${T_CHOICES[$k]//|/, }$opt" ;;
    secret) echo "Geheimnis (nie in der Datei)" ;;
    readonly) echo "setzt update.sh" ;;
    text) echo "Text (${r%\?}), höchstens ${T_MAX[$k]} Zeichen$opt" ;;
    *) echo "$t" ;;
  esac
}
effect_text() {
  case "${T_APPLY[$1]}" in
    rollout) echo "wirkt nach dem Ausrollen (Menü: Anwenden, oder update.sh --redeploy)" ;;
    skript) echo "liest update.sh beim nächsten Aufruf" ;;
    update) echo "setzt update.sh selbst" ;;
    compose) echo "nur Docker Compose; im Swarm ohne Wirkung" ;;
    *) echo "${T_APPLY[$1]}" ;;
  esac
}
show_val() { # KEY WERT -> Anzeige (Geheimnisse nie)
  if is_secret "$1"; then if [ -n "$2" ]; then printf '***'; else printf '(leer)'; fi
  elif [ -z "$2" ]; then printf '(leer)'; else printf '%s' "$2"; fi
}
state_label() {
  if [ -n "${PEND_UNSET[$1]+x}" ]; then echo zurück
  elif [ -n "${PEND_SET[$1]+x}" ]; then echo neu
  elif in_file "$1"; then echo Datei
  else echo Default; fi
}
info_text() {
  local k="$1" h="${T_HELP[$1]:-${T_SUM[$1]}}"
  printf '%s\n\nTyp:      %s\nDefault:  %s\nAktuell:  %s (%s)\nWirkung:  %s' "$h" "$(describe_type "$k")" \
    "$(show_val "$k" "${T_DEF[$k]}")" "$(show_val "$k" "$(eff_value "$k")")" "$(state_label "$k")" "$(effect_text "$k")"
}

# ---------------------------------------------------------------- Prüfung der gesamten Datei
declare -a CHK_ERR=() CHK_WARN=()
check_all() {
  CHK_ERR=(); CHK_WARN=()
  local k v m
  if [ "$ENV_EXISTS" = 0 ]; then CHK_ERR+=("$ENV_FILE fehlt; zuerst deploy/swarm/setup.sh ausführen."); return 0; fi
  [ ! -L "$ENV_FILE" ] || CHK_ERR+=("Die .env darf kein Symlink sein.")
  m="$(stat -c '%a' "$ENV_FILE" 2>/dev/null || stat -f '%Lp' "$ENV_FILE" 2>/dev/null || true)"
  [ -z "$m" ] || [ "$m" = 600 ] || CHK_WARN+=("Dateimodus ist $m, erwartet 600 (chmod 600 $ENV_FILE; Speichern setzt 600).")
  for m in ${ENV_BADLINES[@]+"${ENV_BADLINES[@]}"}; do CHK_ERR+=("$m"); done
  for k in $(printf '%s\n' ${ENV_VAL[@]+"${!ENV_VAL[@]}"} | sort); do
    [ -z "${PEND_UNSET[$k]+x}" ] || continue
    v="${ENV_VAL[$k]}"
    [ -z "${PEND_SET[$k]+x}" ] || v="${PEND_SET[$k]}"
    if is_retired "$k"; then CHK_WARN+=("$(retired_hint "$k")"); continue; fi
    if is_secret "$k"; then
      # Compose kennt keine Docker-Secrets: dort stehen die Geheimnisse in der .env (Modus 0600, nie im Repo).
      [ -z "$v" ] || [ "${SETTINGS_MODE:-swarm}" = compose ] || CHK_ERR+=("$k: Geheimnis in der Datei. Entfernen mit --unset $k; im Swarm ist es ein Docker-Secret.")
      continue
    fi
    [ "$k" != NEWSLETTER_RELEASE_KANAL ] || continue # checked under its current name
    if ! is_known "$k"; then CHK_ERR+=("$k: unbekannte Variable (nicht in config-registry.tsv); Tippfehler?"); continue; fi
    [ "${ENV_COUNT[$k]}" = 1 ] || CHK_WARN+=("$k steht ${ENV_COUNT[$k]}-mal in der Datei; der letzte Wert gilt.")
    if [ -n "${ENV_QUOTEBAD[$k]+x}" ] && [ -z "${PEND_SET[$k]+x}" ]; then
      CHK_ERR+=("$k: update.sh liest die .env per Bash; Werte mit Leerzeichen oder Sonderzeichen in Anführungszeichen setzen (settings.sh --set schreibt das richtig).")
      continue
    fi
    is_readonly "$k" && continue
    validate "$k" "$v" || CHK_ERR+=("$k=$v: $V_ERR")
  done
  # Abhängigkeiten, wie das Programm sie beim Start prüft
  if [ "${SETTINGS_MODE:-swarm}" != compose ]; then check_node; fi
  v="$(eff_value NEWSLETTER_PUBLIC_URL)"
  if [[ $v == http://* ]]; then CHK_WARN+=("NEWSLETTER_PUBLIC_URL=$v ohne https: Passkeys für die Verwaltung gehen dann nicht (nur für Probeläufe).") ; fi
  return 0
}
# Bevorzugter Node: eigener Dienst mit eigenem Port (stack.node.yaml), der allgemeine Dienst bleibt als Ersatz.
check_node() {
  local node port allg vorhanden
  node="$(eff_value NEWSLETTER_BEVORZUGTER_NODE)"
  if [ -z "$node" ]; then
    if [ "$(eff_value NEWSLETTER_BEVORZUGT_REPLICAS)" != "${T_DEF[NEWSLETTER_BEVORZUGT_REPLICAS]}" ] ||
      [ "$(eff_value NEWSLETTER_BEVORZUGT_PORT)" != "${T_DEF[NEWSLETTER_BEVORZUGT_PORT]}" ]; then
      CHK_WARN+=("NEWSLETTER_BEVORZUGT_REPLICAS und NEWSLETTER_BEVORZUGT_PORT wirken nur mit NEWSLETTER_BEVORZUGTER_NODE; ohne Node läuft nur der allgemeine Dienst.")
    fi
    return 0
  fi
  port="$(eff_value NEWSLETTER_BEVORZUGT_PORT)"; allg="$(eff_value NEWSLETTER_SWARM_PORT)"
  if [ -n "$port" ] && [ "$port" = "$allg" ]; then
    CHK_ERR+=("NEWSLETTER_BEVORZUGT_PORT=$port ist derselbe Port wie NEWSLETTER_SWARM_PORT: jeder der beiden Dienste braucht einen eigenen (Standard 38091 und 38090).")
  fi
  if vorhanden="$(nodes_liste)"; then
    grep -qxF -- "$node" <<<"$vorhanden" ||
      CHK_ERR+=("NEWSLETTER_BEVORZUGTER_NODE=$node ist kein Node dieses Swarms. Vorhanden: $(paste -sd, - <<<"$vorhanden" | sed 's/,/, /g').")
  fi
}
print_check() { # Rückgabe 1 bei Fehlern
  local m
  for m in ${CHK_ERR[@]+"${CHK_ERR[@]}"}; do echo "FEHLER   $m"; done
  for m in ${CHK_WARN[@]+"${CHK_WARN[@]}"}; do echo "WARNUNG  $m"; done
  echo "Ergebnis: ${#CHK_ERR[@]} Fehler, ${#CHK_WARN[@]} Warnungen."
  [ "${#CHK_ERR[@]}" -eq 0 ]
}

# ---------------------------------------------------------------- Schreiben
declare -a NEW_LINES=() TMPFILES=()
cleanup() { sperre_geben; local f; for f in ${TMPFILES[@]+"${TMPFILES[@]}"}; do rm -f "$f"; done; }

build_new_lines() {
  local k i last first
  local -a kept=()
  NEW_LINES=(${ENV_LINES[@]+"${ENV_LINES[@]}"})
  for k in $(printf '%s\n' ${PEND_SET[@]+"${!PEND_SET[@]}"} | sort); do
    is_secret "$k" && die "interner Schutz: $k ist ein Geheimnis und wird nie in die Datei geschrieben"
    last=-1; first=-1
    for i in "${!NEW_LINES[@]}"; do
      if [[ ${NEW_LINES[$i]} == "$k="* ]]; then last=$i
      elif [[ ${NEW_LINES[$i]} =~ ^#[[:space:]]*"$k"= ]] && [ "$first" = -1 ]; then first=$i; fi
    done
    [ "$last" != -1 ] || last=$first
    if [ "$last" != -1 ]; then NEW_LINES[last]="$k=$(quote_value "${PEND_SET[$k]}")"
    else NEW_LINES+=("$k=$(quote_value "${PEND_SET[$k]}")"); fi
  done
  for k in $(printf '%s\n' ${PEND_UNSET[@]+"${!PEND_UNSET[@]}"} | sort); do
    for i in "${!NEW_LINES[@]}"; do
      [[ ${NEW_LINES[$i]} == "$k="* ||
        ($k == NEWSLETTER_RELEASE_CHANNEL && ${NEW_LINES[$i]} == NEWSLETTER_RELEASE_KANAL=*) ]] || continue
      # Ein Geheimnis wird gelöscht, nicht auskommentiert: es soll nicht als Kommentar lesbar bleiben.
      if is_secret "$k"; then NEW_LINES[i]=$'\x01'; else NEW_LINES[i]="# ${NEW_LINES[$i]}"; fi
    done
  done
  for i in "${!NEW_LINES[@]}"; do [ "${NEW_LINES[$i]}" = $'\x01' ] || kept+=("${NEW_LINES[$i]}"); done
  NEW_LINES=(${kept[@]+"${kept[@]}"})
}

# Schreibt NEW_LINES atomar mit Modus 0600 nach DATEI (temporäre Datei im selben Ordner, dann mv).
write_atomic() { # DATEI
  local tmp
  # jeder Schritt einzeln geprüft: unter "write_env || …" wirkt set -e nicht
  tmp="$(umask 077; mktemp "$(dirname "$1")/.settings.XXXXXX")" || return 1
  TMPFILES+=("$tmp")
  if [ "${#NEW_LINES[@]}" -gt 0 ]; then printf '%s\n' "${NEW_LINES[@]}" > "$tmp" || return 1; else : > "$tmp" || return 1; fi
  chmod 600 "$tmp" || return 1
  [ ! -e "$1" ] || chown --reference="$1" "$tmp" 2>/dev/null || true
  mv -f "$tmp" "$1"
}

BACKUP_PATH=""
nicht_gespeichert() { # TEXT: Meldung im Menü bzw. auf stderr, Sperre zurückgeben
  if [ -n "${UI_MODE:-}" ]; then ui_msg "Nicht gespeichert" "$1"$'\n\n'"Die Änderungen bleiben vorgemerkt."
  else echo "Fehler: $1"$'\n'"Nicht gespeichert." >&2; fi
  sperre_geben
}
write_env() { # Rückgabe 1 = nicht gespeichert (Meldung ist ausgegeben)
  [ "$ENV_EXISTS" = 1 ] || die "$ENV_FILE fehlt; zuerst deploy/swarm/setup.sh ausführen"
  [ ! -L "$ENV_FILE" ] || die "Die .env darf kein Symlink sein"
  local ts bak n=1
  local stack_name; stack_name="$(eff_value STACK || true)"
  # Nie zugleich mit update.sh: die Sperre gilt nur für das Schreiben, das Ausrollen nimmt update.sh selbst.
  sperre_nehmen "${stack_name:-newsletter}" "settings.sh" || { nicht_gespeichert "$SPERRE_MELDUNG"; return 1; }
  env_load # unter der Sperre neu lesen: update.sh kann den Tag seit dem Start geändert haben
  build_new_lines
  BACKUP_PATH=""
  if [ "${NEW_LINES[*]-}" = "${ENV_LINES[*]-}" ] && [ "${#NEW_LINES[@]}" = "${#ENV_LINES[@]}" ]; then
    PEND_SET=(); PEND_UNSET=(); sperre_geben; return 0
  fi
  ts="$(date +%Y%m%d-%H%M%S)"; bak="$ENV_FILE.bak.$ts"
  while [ -e "$bak" ]; do bak="$ENV_FILE.bak.$ts-$n"; n=$((n + 1)); done
  { ( umask 077; cp -p "$ENV_FILE" "$bak" ) && chmod 600 "$bak" && write_atomic "$ENV_FILE"; } ||
    { nicht_gespeichert "$ENV_FILE ließ sich nicht schreiben (Rechte am Projektordner, freier Platz?)."; return 1; }
  BACKUP_PATH="$bak"
  PEND_SET=(); PEND_UNSET=()
  env_load
  sperre_geben
}

redact_line() { # Zeile ohne Geheimnis
  if [[ $1 =~ ^#?[[:space:]]*([A-Za-z_][A-Za-z0-9_]*)=(.+)$ ]] && is_secret "${BASH_REMATCH[1]}"; then printf '%s=***' "${BASH_REMATCH[1]}"
  else printf '%s' "$1"; fi
}
pending_effect() { # what the queued changes still need: rollout, script (update.sh reads them) or none
  local k effect=none
  for k in ${PEND_SET[@]+"${!PEND_SET[@]}"} ${PEND_UNSET[@]+"${!PEND_UNSET[@]}"}; do
    is_retired "$k" && continue
    case "${T_APPLY[$k]-rollout}" in
      skript | update) [ "$effect" = rollout ] || effect=script ;;
      compose) [ "${SETTINGS_MODE:-swarm}" != compose ] || effect=rollout ;;
      *) effect=rollout ;;
    esac
  done
  echo "$effect"
}
no_rollout_text() { # EFFECT (script or none)
  if [ "$1" = script ]; then echo "Kein Ausrollen nötig: update.sh liest die Werte beim nächsten Aufruf."
  else echo "Kein Ausrollen nötig: Die alten Zeilen wirkten schon nicht mehr."; fi
}
review_text() { # Änderungen, Diff und Prüfung (ohne Geheimnisse)
  local k old new before after line effect
  echo "ÄNDERUNGEN"
  for k in $(printf '%s\n' ${PEND_SET[@]+"${!PEND_SET[@]}"} ${PEND_UNSET[@]+"${!PEND_UNSET[@]}"} | sort -u); do
    if in_file "$k"; then old="$(show_val "$k" "${ENV_VAL[$k]}")"; else old="(Default: $(show_val "$k" "${T_DEF[$k]}"))"; fi
    if is_retired "$k"; then
      if is_secret "$k"; then new="Zeile wird gelöscht"; else new="Zeile wird auskommentiert"; fi
    elif [ -n "${PEND_SET[$k]+x}" ]; then new="$(show_val "$k" "${PEND_SET[$k]}")"; else new="(Default: $(show_val "$k" "${T_DEF[$k]}"), Zeile wird auskommentiert)"; fi
    echo "  $k: $old  ->  $new"
  done
  effect="$(pending_effect)"
  echo
  if [ "$effect" = rollout ]; then echo "Wirksam erst nach dem Ausrollen (Anwenden bzw. update.sh --redeploy)."
  else no_rollout_text "$effect"; fi
  echo; echo "DIFF $ENV_FILE"
  before="$(mktemp)"; after="$(mktemp)"; TMPFILES+=("$before" "$after")
  printf '%s\n' ${ENV_LINES[@]+"${ENV_LINES[@]}"} > "$before"
  build_new_lines
  printf '%s\n' ${NEW_LINES[@]+"${NEW_LINES[@]}"} > "$after"
  diff -U0 "$before" "$after" | tail -n +3 | while IFS= read -r line; do
    case "$line" in [+-]*) printf '%s%s\n' "${line:0:1}" "$(redact_line "${line:1}")" ;; esac
  done || true
  check_all
  echo; echo "PRÜFUNG"; print_check | sed 's/^/  /' || true
}

secret_menu() {
  local k
  while :; do
    ui_size
    wt --title "Geheimnisse ersetzen" --cancel-button Abbrechen --menu "Der alte Wert wird nie angezeigt. Esc: zurück" "$UI_H" "$UI_W" 5 \
      DB_PASSWORD "Passwort des Datenbank-Benutzers" \
      NEWSLETTER_ENCRYPTION_KEY "Schlüssel für die Geheimnisse in der Datenbank neu erzeugen" || return 0
    k="$UI_OUT"
    if [ "$k" = NEWSLETTER_ENCRYPTION_KEY ]; then
      ui_yesno "$k" "Neuen Zufallsschlüssel erzeugen? Gespeicherte Passwörter bleiben lesbar, sie werden beim Ausrollen neu verschlüsselt." --defaultno || continue
      if secret_rotieren "$k" >/dev/null; then save_flow || true; else ui_msg "$k" "$GEHEIM_ERR"; fi
      continue
    fi
    wt --title "$k" --passwordbox "Neuer Wert (leer = abbrechen):" "$UI_H" "$UI_W" || continue
    [ -n "$UI_OUT" ] || continue
    if secret_ersetzen "$k" "$UI_OUT" >/dev/null; then
      UI_OUT=""; save_flow || true
    else ui_msg "$k" "$GEHEIM_ERR"; fi
  done
}

# ---------------------------------------------------------------- Menü
ui_backtitle() {
  local bt="Newsletter: Einstellungen | ${ENV_FILE##*/}"
  [ "$(pending_count)" = 0 ] || bt+=" | $(pending_count) ungespeichert"
  echo "$bt"
}

edit_key() {
  local k="$1" v opts=() c
  if is_secret "$k"; then ui_msg "$k" "$(secret_hint "$k")"; return 0; fi
  if is_readonly "$k"; then ui_msg "$k" "$(info_text "$k")"; return 0; fi
  ui_size
  if [ "$k" = NEWSLETTER_BEVORZUGTER_NODE ] && [ "${SETTINGS_MODE:-swarm}" != compose ]; then
    local rc=0
    node_waehlen "Einstellungen › Bevorzugter Node" "$(eff_value "$k")" || rc=$?
    case "$rc" in
      0) queue_set "$k" "$UI_OUT"; return 0 ;;
      1) return 0 ;;
    esac # 2: Liste nicht lesbar (kein Manager): wie jedes Textfeld
  fi
  if [[ ${T_TYPE[$k]} == choice* ]]; then
    for c in ${T_CHOICES[$k]//|/ }; do opts+=("$c" ""); done
    [[ ${T_TYPE[$k]} != *\? ]] || opts+=("leer" "")
    opts+=("Default" "zurück auf ${T_DEF[$k]:-leer}")
    wt --title "$k" --default-item "$(eff_value "$k")" --cancel-button Abbrechen --menu "$(info_text "$k")" "$UI_H" "$UI_W" 6 "${opts[@]}" || return 0
    case "$UI_OUT" in Default) queue_unset "$k" ;; leer) queue_set "$k" "" ;; *) queue_set "$k" "$UI_OUT" ;; esac
    return 0
  fi
  v="$(eff_value "$k")"
  while :; do
    wt --title "$k" --cancel-button Abbrechen --inputbox "$(info_text "$k")"$'\n\n'"Neuer Wert (leer = zurück auf den Default):" "$UI_H" "$UI_W" "$v" || return 0
    v="$UI_OUT"
    if [ -z "$v" ] && in_file "$k"; then queue_unset "$k"; return 0; fi
    if validate "$k" "$v"; then queue_set "$k" "$v"; return 0; fi
    ui_msg "Ungültiger Wert" "$k: $V_ERR"$'\n\n'"Erlaubt: $(describe_type "$k")"
  done
}
group_menu() { # Gruppenname
  local g="$1" k items=()
  while :; do
    items=()
    for k in "${KEYS[@]}"; do
      [ "${T_GROUP[$k]}" = "$g" ] || continue
      if is_secret "$k"; then items+=("$k" "Geheimnis (nicht in der Datei)")
      else items+=("$k" "$(show_val "$k" "$(eff_value "$k")" | cut -c1-40)  [$(state_label "$k")]"); fi
    done
    ui_size
    wt --title "Einstellungen › $g" --cancel-button Abbrechen --menu "Enter: ändern, Esc: zurück" "$UI_H" "$UI_W" "$UI_LH" "${items[@]}" || return 0
    edit_key "$UI_OUT"
  done
}
save_flow() {
  local f
  [ "$(pending_count)" -gt 0 ] || { ui_msg Speichern "Keine Änderungen."; return 1; }
  f="$(mktemp)"; TMPFILES+=("$f")
  review_text > "$f"
  ui_size
  wt --title "Änderungen prüfen" --scrolltext --textbox "$f" "$UI_H" "$UI_W" || true
  check_all
  if [ "${#CHK_ERR[@]}" -gt 0 ]; then
    ui_msg Speichern "Die Prüfung meldet Fehler (siehe Übersicht); so würde update.sh oder das Programm abbrechen. Nicht gespeichert."
    return 1
  fi
  ui_yesno Speichern "Änderungen in $ENV_FILE speichern? Vorher wird eine Sicherung angelegt." || return 1
  local effect note
  effect="$(pending_effect)" # write_env empties the queue
  if [ "$effect" = rollout ]; then note="Die Dienste laufen noch mit den alten Werten; wirksam nach Anwenden (update.sh --redeploy)."
  else note="$(no_rollout_text "$effect")"; fi
  write_env || return 1
  ui_msg Gespeichert "Sicherung: ${BACKUP_PATH:-keine nötig}"$'\n'"Datei: $ENV_FILE"$'\n\n'"$note"
}
cleanup_retired() {
  local k f added=()
  f="$(mktemp)"; TMPFILES+=("$f")
  {
    echo "Diese Zeilen wirken nicht mehr:"; echo
    for k in $(retired_present); do
      if is_secret "$k"; then echo "  $k (wird gelöscht, weil es ein Passwort oder Schlüssel ist)"
      else echo "  $k (wird auskommentiert)"; fi
    done
    echo; echo "Vorher wird eine Sicherung der Datei angelegt."
  } > "$f"
  ui_size
  wt --title "Alte Zeilen aufräumen" --scrolltext --textbox "$f" "$UI_H" "$UI_W" || true
  for k in $(retired_present); do [ -n "${PEND_UNSET[$k]+x}" ] || { queue_unset "$k"; added+=("$k"); }; done
  # not saved (declined or refused): take back only what this entry queued
  save_flow || for k in ${added[@]+"${added[@]}"}; do unset 'PEND_UNSET[$k]'; done
}
apply_now() {
  local args=()
  if [ "$(pending_count)" -gt 0 ]; then save_flow || return 0; fi
  check_all
  if [ "${#CHK_ERR[@]}" -gt 0 ]; then ui_msg Anwenden "Erst die Fehler beheben:"$'\n'"$(printf '%s\n' "${CHK_ERR[@]}")"; return 0; fi
  ui_size
  wt --title Anwenden --cancel-button Abbrechen --menu "Nichts wird ohne Bestätigung ausgerollt." "$UI_H" "$UI_W" 3 \
    A "Einstellungen ausrollen (update.sh --redeploy, gleicher Stand)" \
    D "Trockenlauf anzeigen (update.sh --redeploy --dry-run)" || return 0
  case "$UI_OUT" in
    A) ui_yesno "Ausrollen" "Den laufenden Stand mit den Werten aus $ENV_FILE neu ausrollen (rollierend; bei neuen Datenbank-Angaben erst der Migrationsjob)?" --defaultno || return 0
       args=(--yes) ;;
    D) args=(--dry-run) ;;
    *) return 0 ;;
  esac
  clear 2>/dev/null || true
  "$BASH" "$SETTINGS_UPDATE_SH" --env-file "$ENV_FILE" --redeploy "${args[@]}" || echo "update.sh endete mit einem Fehler."
  read -r -p "Enter zum Zurückkehren ... " _ || true
}
main_menu() {
  local g k items n
  while :; do
    items=()
    for g in "${GRUPPEN[@]}"; do
      # Compose bringt eine eigene MariaDB mit und kennt keine Swarm-Secrets.
      [ "${SETTINGS_MODE:-swarm}" != compose ] || [[ $g != Datenbank && $g != Secret-Namen ]] || continue
      n=0; for k in "${KEYS[@]}"; do [ "${T_GROUP[$k]}" != "$g" ] || n=$((n + 1)); done
      items+=("$g" "($n $([ "$n" = 1 ] && echo Eintrag || echo Einträge))")
    done
    [ "${SETTINGS_MODE:-swarm}" = compose ] || items+=(Passwörter "DB-Passwort und andere Geheimnisse ersetzen")
    n="$(retired_present | wc -l | tr -d ' ')"
    [ "$n" = 0 ] || items+=("Alte Zeilen aufräumen" "$n ohne Wirkung, mit Sicherung")
    items+=(Prüfen "gesamte Datei prüfen" Speichern "$(pending_count) Änderung(en) speichern" Anwenden "ausrollen (mit Bestätigung)")
    ui_size
    if wt --title Einstellungen --cancel-button Beenden --menu "Gruppe wählen (Enter), Esc beendet." "$UI_H" "$UI_W" "$UI_LH" "${items[@]}"; then
      case "$UI_OUT" in
        Passwörter) secret_menu ;;
        "Alte Zeilen aufräumen") cleanup_retired ;;
        Prüfen) check_all; ui_msg Prüfung "$(print_check || true)" ;;
        Speichern) save_flow || true ;;
        Anwenden) apply_now ;;
        *) group_menu "$UI_OUT" ;;
      esac
    else
      [ "$(pending_count)" -gt 0 ] || return 0
      ui_yesno Beenden "$(pending_count) Änderung(en) sind nicht gespeichert. Verwerfen und beenden?" --defaultno && return 0
    fi
  done
}

# ---------------------------------------------------------------- Kommandozeile
usage() { sed -n '4,19p' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; }

cli_list() {
  local k v src
  printf '%-32s %-34s %-14s %s\n' VARIABLE WERT DEFAULT QUELLE
  for k in "${KEYS[@]}"; do
    if is_secret "$k"; then
      if in_file "$k" && [ -n "${ENV_VAL[$k]}" ]; then src="FEHLER: steht in der Datei"; else src="Docker-Secret"; fi
      printf '%-32s %-34s %-14s %s\n' "$k" "(Geheimnis)" - "$src"; continue
    fi
    v="$(eff_value "$k")"
    if in_file "$k"; then src=Datei; else src=Default; fi
    printf '%-32s %-34s %-14s %s\n' "$k" "${v:-(leer)}" "${T_DEF[$k]:-(leer)}" "$src"
  done
  for k in $(printf '%s\n' ${ENV_VAL[@]+"${!ENV_VAL[@]}"} | sort); do
    is_known "$k" && continue
    if is_secret "$k"; then v='***'; else v="${ENV_VAL[$k]:-(leer)}"; fi
    if is_retired "$k"; then printf '%-32s %-34s %-14s %s\n' "$k" "$v" - "Datei (ohne Wirkung)"; continue; fi
    printf '%-32s %-34s %-14s %s\n' "$k" "$v" - "Datei (unbekannt)"
  done
}
cli_get() {
  if is_secret "$1"; then echo "$1 ist ein Geheimnis und wird nie ausgegeben." >&2; return 2; fi
  if ! is_known "$1"; then echo "Unbekannte Variable: $1" >&2; return 2; fi
  eff_value "$1"; echo
}
cli_set() { # KEY=WERT
  local k="${1%%=*}" v="${1#*=}"
  [[ $1 == ?*=* ]] || { echo "Format: --set KEY=WERT" >&2; return 64; }
  if is_retired "$k"; then retired_hint "$k" >&2; echo >&2; return 2; fi
  if is_secret "$k"; then secret_hint "$k" >&2; echo >&2; return 2; fi
  if ! is_known "$k"; then echo "Unbekannte Variable: $k (siehe --list)" >&2; return 2; fi
  if is_readonly "$k"; then echo "$k wird von update.sh gesetzt (Update: update.sh --tag, Rückweg: update.sh --rollback)." >&2; return 2; fi
  validate "$k" "$v" || { echo "Ungültiger Wert für $k: $V_ERR" >&2; return 3; }
  queue_set "$k" "$v"
  echo "$k = $(show_val "$k" "$v")"
}
retired_present() { # retired names that are still set, one per line
  local k
  for k in $(printf '%s\n' ${ENV_VAL[@]+"${!ENV_VAL[@]}"} | sort); do ! is_retired "$k" || echo "$k"; done
}
cli_cleanup() {
  local k found=0
  for k in $(retired_present); do
    found=1; queue_unset "$k"
    if is_secret "$k"; then echo "$k wird aus der Datei gelöscht."; else echo "$k wird auskommentiert."; fi
  done
  [ "$found" = 1 ] || echo "Keine alten Zeilen in $ENV_FILE."
}
cli_unset() {
  if ! is_known "$1" && ! in_file "$1" && ! is_retired "$1"; then echo "Unbekannte Variable: $1" >&2; return 2; fi
  if is_readonly "$1"; then echo "$1 wird von update.sh gesetzt." >&2; return 2; fi
  if ! in_file "$1"; then echo "$1 ist nicht gesetzt (Default)."; return 0; fi
  queue_unset "$1"
  if is_secret "$1"; then echo "$1 wird aus der Datei gelöscht."; else echo "$1 zurück auf den Default (Zeile auskommentiert)."; fi
}

main() {
  local -a actions=()
  local act rc=0 before after line new_err="" mutate=0
  while [ $# -gt 0 ]; do
    case "$1" in
      --env|--env-file) ENV_FILE="${2:?--env braucht einen Pfad}"; shift 2 ;;
      --list|--check|--cleanup) actions+=("${1#--}"); shift ;;
      --get|--set|--unset|--info|--secret-file|--secret|--generate|--rotate) actions+=("${1#--}:${2:?$1 braucht einen Wert}"); shift 2 ;;
      --no-tui) NO_TUI=1; shift ;;
      --no-color) NO_COLOR=1; lib_farben; shift ;;
      -h|--help) usage; exit 0 ;;
      *) echo "Unbekannte Option: $1 (siehe --help)" >&2; exit 64 ;;
    esac
  done
  ENV_FILE="${ENV_FILE:-$SETTINGS_ROOT/.env}"
  [[ $ENV_FILE == /* ]] || ENV_FILE="$PWD/$ENV_FILE"
  load_tables
  env_load
  trap cleanup EXIT

  if [ "${#actions[@]}" = 0 ]; then
    [ "$ENV_EXISTS" = 1 ] || die "$ENV_FILE fehlt; zuerst deploy/swarm/setup.sh ausführen"
    ui_init; main_menu; return 0
  fi
  for act in "${actions[@]}"; do case "$act" in set:*|unset:*|cleanup|secret-file:*|secret:*|rotate:*) mutate=1 ;; esac; done
  if [ "$mutate" = 1 ]; then
    [ "$ENV_EXISTS" = 1 ] || die "$ENV_FILE fehlt; zuerst deploy/swarm/setup.sh ausführen"
    check_all; before="$(print_check || true)"
  fi
  for act in "${actions[@]}"; do
    case "$act" in
      list) cli_list ;;
      check) check_all; print_check || rc=1 ;;
      cleanup) cli_cleanup ;;
      get:*) cli_get "${act#get:}" || rc=$? ;;
      info:*) if is_known "${act#info:}"; then echo "${act#info:}"; info_text "${act#info:}"; echo; else echo "Unbekannte Variable: ${act#info:}" >&2; rc=2; fi ;;
      set:*) cli_set "${act#set:}" || { rc=$?; break; } ;;
      unset:*) cli_unset "${act#unset:}" || { rc=$?; break; } ;;
      secret-file:*) secret_aus_datei "${act#secret-file:}" || { rc=$?; break; } ;;
      secret:*) secret_eingeben "${act#secret:}" || { rc=$?; break; } ;;
      rotate:*) secret_rotieren "${act#rotate:}" || { rc=$?; break; } ;;
      generate:*) secret_erzeugen "${act#generate:}" || { rc=$?; break; } ;;
    esac
  done
  [ "$rc" = 0 ] || return "$rc"
  [ "$(pending_count)" -gt 0 ] || return 0
  # Neue Fehler gegenüber vorher verhindern das Speichern (sonst bräche update.sh oder das Programm ab).
  check_all; after="$(print_check || true)"
  while IFS= read -r line; do
    case "$line" in FEHLER*) [[ $before == *"$line"* ]] || new_err+="$line"$'\n' ;; esac
  done <<< "$after"
  if [ -n "$new_err" ]; then
    printf '%s' "$new_err" >&2
    echo "Nicht gespeichert. Zusammengehörige Werte in einem Aufruf setzen (mehrere --set)." >&2
    return 3
  fi
  local effect
  effect="$(pending_effect)"
  write_env || return 1
  if [ -n "$BACKUP_PATH" ]; then
    echo "Sicherung:   $BACKUP_PATH"
    if [ "$effect" = rollout ]; then echo "Gespeichert: $ENV_FILE (wirksam nach dem Ausrollen: deploy/swarm/update.sh --redeploy)"
    elif [ "$effect" = script ]; then echo "Gespeichert: $ENV_FILE (kein Ausrollen nötig: update.sh liest die Werte beim nächsten Aufruf)"
    else echo "Gespeichert: $ENV_FILE (kein Ausrollen nötig: diese Zeilen wirken nicht mehr)"; fi
  else echo "Unverändert: $ENV_FILE"; fi
}

# Beim Einbinden per source (setup.sh) wird nicht gestartet.
if [ "${BASH_SOURCE[0]}" = "$0" ]; then main "$@"; fi
