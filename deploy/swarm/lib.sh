#!/usr/bin/env bash
# Gemeinsame Bausteine der Betriebsskripte (Swarm und Compose): Farben, Meldungen, Terminal-Oberfläche und die
# Schritte, die setup.sh, settings.sh und update.sh beider Wege teilen. Nur mit `source` laden, nie ausführen.
#
# Terminal-Oberfläche (ui_*): mit Terminal und whiptail (oder dialog) als Dialog, sonst als Zeilenabfrage. Für CI und
# Skripte: --yes (alle Rückfragen mit „ja“, Pflichtangaben als Optionen), --no-tui (nur Zeilenabfrage), --no-color
# oder NO_COLOR=1 (keine Farben). Umgebung: NEWSLETTER_UI=tui|zeile|auto, NEWSLETTER_FARBE=an|aus|auto.
# Ohne Terminal und ohne --yes bricht jede Rückfrage mit einer klaren Meldung ab, statt zu hängen.
# shellcheck disable=SC2034  # Variablen werden von den ladenden Skripten gelesen

# ---------------------------------------------------------------- Farben und Meldungen
C_ROT="" C_GRUEN="" C_GELB="" C_FETT="" C_BLASS="" C_AUS=""
lib_farben() {
  C_ROT="" C_GRUEN="" C_GELB="" C_FETT="" C_BLASS="" C_AUS=""
  [ -z "${NO_COLOR:-}" ] || return 0
  case "${NEWSLETTER_FARBE:-auto}" in
    aus) return 0 ;;
    an) ;;
    *) { [ -t 1 ] && [ "${TERM:-dumb}" != dumb ]; } || return 0 ;;
  esac
  C_ROT=$'\033[31m' C_GRUEN=$'\033[32m' C_GELB=$'\033[33m' C_FETT=$'\033[1m' C_BLASS=$'\033[2m' C_AUS=$'\033[0m'
}
lib_farben

fail() { lib_farben; printf '%sFehler:%s %s\n' "$C_ROT$C_FETT" "$C_AUS" "$*" >&2; exit 1; }
step() { printf '%s==>%s %s%s%s\n' "$C_GRUEN$C_FETT" "$C_AUS" "$C_FETT" "$*" "$C_AUS"; }
ok() { printf '    %s✓%s %s\n' "$C_GRUEN" "$C_AUS" "$*"; }
warn() { printf '    %sAchtung:%s %s\n' "$C_GELB$C_FETT" "$C_AUS" "$*" >&2; }
hinweis() { printf '    %s%s%s\n' "$C_BLASS" "$*" "$C_AUS"; }
trocken() { printf '    %s[trocken]%s %s\n' "$C_GELB" "$C_AUS" "$*"; }

# ---------------------------------------------------------------- Terminal-Oberfläche
UI_MODE="" UI_TOOL="" UI_OUT="" UI_HE=12 UI_H=22 UI_W=76 UI_LH=12
ui_backtitle() { echo "Newsletter"; }

ui_mode() { # setzt UI_MODE auf tui oder zeile (einmal je Lauf)
  [ -z "$UI_MODE" ] || return 0
  UI_MODE=zeile
  [ "${NO_TUI:-0}" != 1 ] && [ "${YES:-0}" != 1 ] && [ "${NEWSLETTER_UI:-auto}" != zeile ] || return 0
  if command -v whiptail >/dev/null 2>&1; then UI_TOOL=whiptail
  elif command -v dialog >/dev/null 2>&1; then UI_TOOL=dialog
  else return 0; fi
  if [ "${NEWSLETTER_UI:-auto}" = tui ] || { [ -t 0 ] && [ -t 1 ] && [ "${TERM:-dumb}" != dumb ]; }; then UI_MODE=tui; else UI_TOOL=""; fi
}
ui_init() { # Menü verlangt einen Dialog (settings.sh ohne Aktion)
  if command -v whiptail >/dev/null 2>&1; then UI_TOOL=whiptail
  elif command -v dialog >/dev/null 2>&1; then UI_TOOL=dialog
  else
    echo "whiptail (oder dialog) fehlt; das Menü ist nicht verfügbar (apt install whiptail)." >&2
    echo "Ohne Menü: --list, --get KEY, --set KEY=WERT, --unset KEY, --info KEY, --check" >&2
    exit 1
  fi
  UI_MODE=tui
}
ui_size() {
  local rows="${SETTINGS_ROWS:-}" cols="${SETTINGS_COLS:-}" sz
  if [ -z "$rows" ] && sz="$(stty size 2>/dev/null </dev/tty)"; then rows="${sz% *}"; cols="${sz#* }"; fi
  [[ $rows =~ ^[0-9]+$ ]] || rows=24; [[ $cols =~ ^[0-9]+$ ]] || cols=80
  UI_H=$((rows - 2)); [ "$UI_H" -le 30 ] || UI_H=30; [ "$UI_H" -ge 14 ] || UI_H=14
  UI_W=$((cols - 4)); [ "$UI_W" -le 100 ] || UI_W=100; [ "$UI_W" -ge 50 ] || UI_W=50
  UI_LH=$((UI_H - 8))
}
wt() { # Dialog-Aufruf; Auswahl in UI_OUT, Rückgabe = Exit-Code
  local rc=0
  ui_size
  UI_OUT="$("$UI_TOOL" --backtitle "$(ui_backtitle)" "$@" 3>&1 1>&2 2>&3)" || rc=$?
  return "$rc"
}
ui_hoehe() { # TEXT EXTRA -> UI_HE: Höhe passend zum Text (umbrochen auf die Dialogbreite), höchstens UI_H
  local n
  ui_size
  n="$(printf '%s\n' "$1" | fold -s -w $((UI_W - 6)) | wc -l | tr -d ' ')"
  UI_HE=$((n + $2)); UI_LANG=""; [ "$UI_HE" -ge 8 ] || UI_HE=8
  if [ "$UI_HE" -gt "$UI_H" ]; then UI_HE=$UI_H; UI_LANG=1; fi
}
zeile_lesen() { # Antwort in REPLY; ohne Eingabemöglichkeit klare Meldung statt Hängen
  IFS= read -r REPLY || fail "keine Eingabe möglich (ohne Terminal: --yes und alle Angaben als Optionen)"
}

ui_msg() { # TITEL TEXT
  ui_mode
  if [ "$UI_MODE" = tui ]; then ui_hoehe "$2" 8; wt --title "$1" ${UI_LANG:+--scrolltext} --msgbox "$2" "$UI_HE" "$UI_W" || true
  else printf '%s%s%s\n%s\n' "$C_FETT" "$1" "$C_AUS" "$2"; fi
}
ui_yesno() { # TITEL TEXT [--defaultno]; Rückgabe 0 = ja. Mit YES=1 ohne Rückfrage ja.
  [ "${YES:-0}" != 1 ] || return 0
  ui_mode
  if [ "$UI_MODE" = tui ]; then
    local text="$2" farben="" rc=0
    if [ -n "$NEU_PLAIN" ]; then # die Änderungsliste steht im selben Dialog: eine Bestätigung, Liste blätterbar
      text="$2"$'\n\n'"Was ist neu:"$'\n'"$NEU_PLAIN"
      case "$NEU_STUFE" in
        B) farben='window=white,red;border=white,red;title=white,red;textbox=white,red;acttextbox=white,red' ;;
        H) farben='window=black,yellow;border=black,yellow;title=black,yellow;textbox=black,yellow;acttextbox=black,yellow' ;;
      esac
    fi
    ui_hoehe "$text" 8
    if [ -n "$NEU_PLAIN" ] && [ -n "${UI_LANG:-}" ]; then text="$2"$'\n'"(Liste: Pfeiltasten blättern, Tab wechselt zu Ja/Nein)"$'\n\n'"Was ist neu:"$'\n'"$NEU_PLAIN"; fi
    NEU_PLAIN=""
    NEWT_COLORS="${farben:-${NEWT_COLORS:-}}" wt --title "$1" --yes-button Ja --no-button Nein ${UI_LANG:+--scrolltext} ${3:+"$3"} --yesno "$text" "$UI_HE" "$UI_W" || rc=$?
    return "$rc"
  fi
  printf '%s%s%s [j/N] ' "$C_FETT" "$2" "$C_AUS" >&2
  zeile_lesen
  [[ $REPLY == [jJ]* ]]
}
ui_input() { # TITEL FRAGE [VORGABE] -> UI_OUT (leere Eingabe = Vorgabe)
  ui_mode
  if [ "$UI_MODE" = tui ]; then ui_hoehe "$2" 9; wt --title "$1" --cancel-button Abbrechen --inputbox "$2" "$UI_HE" "$UI_W" "${3:-}" || return 1; return 0; fi
  printf '%s%s%s%s: ' "$C_FETT" "$2" "$C_AUS" "${3:+ [$3]}" >&2
  zeile_lesen
  UI_OUT="${REPLY:-${3:-}}"
}
ui_password() { # TITEL FRAGE -> UI_OUT (nie im Klartext angezeigt)
  ui_mode
  if [ "$UI_MODE" = tui ]; then ui_hoehe "$2" 9; wt --title "$1" --cancel-button Abbrechen --passwordbox "$2" "$UI_HE" "$UI_W" || return 1; return 0; fi
  printf '%s%s%s: ' "$C_FETT" "$2" "$C_AUS" >&2
  if [ -t 0 ]; then IFS= read -r -s UI_OUT || fail "keine Eingabe möglich"; echo >&2
  else IFS= read -r UI_OUT || fail "keine Eingabe möglich (ohne Terminal: Passwort per Datei, z. B. --db-password-file)"; fi
}

# ---------------------------------------------------------------- Tags, .env, Änderungsliste (update.sh beider Wege)
# Wandernde Tags taugen nicht als Ziel: latest, edge und Semver ohne Patch (1.2 folgt dem neuesten 1.2.x).
fest() { [[ -n "$1" && "$1" != latest && "$1" != edge && ! "$1" =~ ^v?[0-9]+(\.[0-9]+)?$ ]]; }

set_env() { # SCHLÜSSEL WERT: Zeile in ENV_FILE ersetzen oder anhängen (DRY=1: nur zeigen)
  if [ "${DRY:-0}" = 1 ]; then trocken "$ENV_FILE: $1=$2"; return; fi
  if grep -q "^$1=" "$ENV_FILE"; then sed -i.bak "s|^$1=.*|$1=$2|" "$ENV_FILE" && rm -f "$ENV_FILE.bak"
  else echo "$1=$2" >> "$ENV_FILE"; fi
}

neuester_tag() { # IMAGE -> TAG (sha-<kurz> des Builds hinter :latest)
  local rev
  docker pull -q "$1:latest" >/dev/null
  rev="$(docker image inspect --format '{{index .Config.Labels "org.opencontainers.image.revision"}}' "$1:latest")"
  [[ -n "$rev" && "$rev" != lokal ]] || fail "latest ohne Label org.opencontainers.image.revision"
  echo "sha-${rev:0:7}"
}

tag_schema() { # TAG: Abbilder heißen :sha-<kurz>; ein nackter SHA wäre ein Tag, den es nicht gibt
  [[ ! "$1" =~ ^[0-9a-f]{7,40}$ ]] || fail "Tag $1 gibt es nicht: Abbilder heißen sha-<kurzer SHA>, also --tag sha-${1:0:7}"
}

# Änderungsliste: nur Einträge, die das laufende Abbild noch nicht kennt. Stufen nach der Überschrift darüber:
# „Breaking“ rot, „Handgriffe“/„Migration“ gelb, alles andere (Neu, Geändert, Behoben) grün. Eintrag = „- “-Zeile
# samt Folgezeilen; als bekannt gilt, wessen erste Zeile im alten CHANGELOG steht.
NEU_PLAIN="" NEU_STUFE=""
neu_filtern() { # ALTDATEI NEUDATEI BREITE -> Zeilen „STUFE<TAB>TEXT“ (K Kopf, B, H, N)
  awk -v W="$3" '
    function stufe(t) { t = tolower(t); if (t ~ /breaking|inkompatibel/) return "B"; if (t ~ /handgriff|migration|manuell/) return "H"; return "N" }
    function wrap(txt, st,   n, i, w, z, first) {
      n = split(txt, w, " "); z = ""; first = 1
      for (i = 1; i <= n; i++) {
        if (z != "" && length(z) + 1 + length(w[i]) > W) { print st "\t" z; z = "  " w[i] }
        else z = (z == "" ? w[i] : z " " w[i])
      }
      if (z != "") print st "\t" z
    }
    function flush(   st) {
      if (ent == "") return
      if (!(erste in alt)) {
        if (!vk) { print "K\t" ver; vk = 1 }
        st = stufe(sub_)
        if (sub_ != "" && !sk) { print st "\t### " sub_; sk = 1 }
        wrap(ent, st)
      }
      ent = ""; erste = ""
    }
    FNR == NR { if ($0 ~ /^- /) alt[$0] = 1; next }
    /^## / { flush(); ver = substr($0, 4); vk = 0; sub_ = ""; sk = 0; ok = 1; next }
    /^### / { flush(); sub_ = substr($0, 5); sk = 0; next }
    !ok { next }
    /^- / { flush(); erste = $0; ent = $0; next }
    /^[ \t]+[^ \t]/ { if (ent != "") { x = $0; sub(/^[ \t]+/, "", x); ent = ent " " x } ; next }
    { flush() }
    END { flush() }
  ' "$1" "$2"
}

was_ist_neu() { # IMAGE TAG [LAUFENDER_TAG]: Liste zeigen (Zeilenmodus) oder für den Bestätigungsdialog bereithalten (NEU_PLAIN)
  step "Was ist neu"
  NEU_PLAIN="" NEU_STUFE=""
  if [ "${DRY:-0}" = 1 ]; then trocken "$CHANGELOG_PFAD aus $1:$2 zeigen (nur Neues gegenüber ${3:-dem laufenden Stand})"; return 0; fi
  local neu alt id breite liste st z pair
  neu="$(mktemp)" alt="$(mktemp)" liste="$(mktemp)"
  for pair in "$2:$neu" "${3:-}:$alt"; do
    [ -n "${pair%%:*}" ] || continue
    docker image inspect "$1:${pair%%:*}" >/dev/null 2>&1 || docker pull -q "$1:${pair%%:*}" >/dev/null 2>&1 || continue
    id="$(docker create "$1:${pair%%:*}")"
    docker cp "$id:$CHANGELOG_PFAD" - 2>/dev/null | tar -xO >"${pair#*:}" 2>/dev/null || true
    docker rm "$id" >/dev/null
  done
  ui_mode
  breite="$(( $(tput cols 2>/dev/null || echo 80) - 12 ))"
  if [ "$UI_MODE" = tui ]; then ui_size; breite=$((UI_W - 10)); fi
  if [ ! -s "$neu" ]; then hinweis "(keine Änderungsliste im Abbild)"; rm -f "$neu" "$alt" "$liste"; return 0; fi
  neu_filtern "$alt" "$neu" "$breite" >"$liste"
  if [ ! -s "$liste" ]; then hinweis "(keine neuen Einträge gegenüber dem laufenden Stand)"; rm -f "$neu" "$alt" "$liste"; return 0; fi
  while IFS=$'\t' read -r st z; do
    case "$st" in B) NEU_STUFE=B ;; H) [ "$NEU_STUFE" = B ] || NEU_STUFE=H ;; N) [ -n "$NEU_STUFE" ] || NEU_STUFE=N ;; esac
    [ "$UI_MODE" != tui ] || continue
    case "$st" in
      K) printf '    %s## %s%s\n' "$C_FETT" "$z" "$C_AUS" ;;
      B) printf '    %s%s%s\n' "$C_ROT$C_FETT" "$z" "$C_AUS" ;;
      H) printf '    %s%s%s\n' "$C_GELB" "$z" "$C_AUS" ;;
      *) printf '    %s%s%s\n' "$C_GRUEN" "$z" "$C_AUS" ;;
    esac
  done <"$liste"
  [ "$UI_MODE" != tui ] || NEU_PLAIN="$(awk -F'\t' '{print ($1=="K" ? "## " $2 : $2)}' "$liste")"
  rm -f "$neu" "$alt" "$liste"
}

# ---------------------------------------------------------------- Compose (deploy/compose/*.sh)
# compose_init liest die .env im Projektordner (zwei Ebenen über deploy/compose) und setzt ROOT, ENV_FILE, COMPOSE_FILE.
compose_init() { # DEPLOY_DIR (Ordner des aufrufenden Skripts)
  ROOT="$(cd "$1/../.." && pwd)"
  COMPOSE_FILE="$ROOT/deploy/compose/compose.yaml"
  : "${ENV_FILE:=$ROOT/.env}"
  [[ $ENV_FILE == /* ]] || ENV_FILE="$PWD/$ENV_FILE"
  command -v docker >/dev/null || fail "docker fehlt"
  [ -f "$ENV_FILE" ] || fail "$ENV_FILE fehlt: erst deploy/compose/setup.sh ausführen"
  set -a
  # shellcheck disable=SC1090
  . "$ENV_FILE"
  set +a
}
C() { docker compose --env-file "$ENV_FILE" -f "$COMPOSE_FILE" "$@"; }
compose_exec() { # immer -T: ohne Pseudo-Terminal bleiben Dumps und Ausgaben unverfälscht
  C exec -T "$@"
}
compose_bereit() { # wartet, bis der App-Container gesund meldet (Healthcheck prüft /ready), höchstens 5 Minuten
  [ "${DRY:-0}" != 1 ] || { trocken "warten, bis app gesund meldet"; return 0; }
  local id st
  for _ in $(seq 1 60); do
    id="$(C ps -q app 2>/dev/null | head -1)"
    st=""
    [ -z "$id" ] || st="$(docker inspect --format '{{if .State.Health}}{{.State.Health.Status}}{{else}}{{.State.Status}}{{end}}' "$id" 2>/dev/null || true)"
    case "$st" in healthy|running) ok "app meldet bereit"; return 0 ;; esac
    sleep 5
  done
  fail "app nicht bereit nach 5 Minuten (docker compose logs app)"
}

# ---------------------------------------------------------------- Einrichtung (setup.sh beider Wege): höchstens vier Fragen
# Vier Themen (Compose drei); ein Thema kann bis zu drei Eingaben haben (Postausgang: Server, Benutzer, Passwort),
# der Dialogtitel nennt dann den Teil („2 von 4 · Passwort“). Gefragt wird nur, was der Server zum Starten braucht: Adresse, Datenbank (nur Swarm), Postausgang, erste Person mit Zugang.
# Alles andere (Absender, Port, Berichte, Prüfadressen …) hat einen Standard; der Absender wird nach dem Login in der
# Verwaltung gepflegt. Die Funktionen brauchen WERT[], validate(), T_DEF[] und mailbox_ok() aus settings.sh.
EINR_SCHRITT=0 EINR_VON=4 EINR_TITEL="Einrichtung" SMTP_SPAETER=0
einr_schritt() { EINR_SCHRITT=$((EINR_SCHRITT + 1)); EINR_TITEL="Einrichtung ($EINR_SCHRITT von $EINR_VON)"; }
einr_unter() { # TEIL: Dialogtitel „Einrichtung (2 von 4) · Teil“ – ein Thema kann mehrere Eingaben haben
  EINR_TITEL="Einrichtung ($EINR_SCHRITT von $EINR_VON) · $1"
}
frage() { # VORGABE Frage [verdeckt] -> REPLY
  if [ "${3:-}" = verdeckt ]; then ui_password "$EINR_TITEL" "$2" || fail "abgebrochen"
  else ui_input "$EINR_TITEL" "$2" "$1" || fail "abgebrochen"; fi
  REPLY="$UI_OUT"
}
passwort_fragen() { # TEXT -> PW_NEU (einmal, verdeckt: ein vorhandenes Passwort, kein neu erdachtes)
  frage "" "$1" verdeckt; PW_NEU="$REPLY"
  [ -n "$PW_NEU" ] || fail "$1 ist leer"
}
SMTP_PW_VORAB=""
url_normal() { local v="$1"; [[ $v == http://* || $v == https://* ]] || v="https://$v"; printf '%s' "${v%/}"; }

einr_adresse() { # Schritt: öffentliche Adresse (--public-url oder --domain)
  einr_schritt
  local u
  if [ -n "${WERT[NEWSLETTER_PUBLIC_URL]+x}" ]; then
    u="$(url_normal "${WERT[NEWSLETTER_PUBLIC_URL]}")"
    validate NEWSLETTER_PUBLIC_URL "$u" || fail "--public-url ${WERT[NEWSLETTER_PUBLIC_URL]}: $V_ERR"
    WERT[NEWSLETTER_PUBLIC_URL]="$u"; return 0
  fi
  [ "$YES" = 0 ] || fail "--public-url fehlt (öffentliche Adresse, z. B. https://newsletter.example.test; auch --domain)"
  while :; do
    frage "" "Unter welcher Adresse ist der Newsletter erreichbar?"$'\n'"(z. B. newsletter.example.test; TLS macht der Proxy des Servers)"
    u="$(url_normal "$REPLY")"
    if [ -n "$REPLY" ] && validate NEWSLETTER_PUBLIC_URL "$u"; then WERT[NEWSLETTER_PUBLIC_URL]="$u"; return 0; fi
    ui_msg "Ungültige Adresse" "${V_ERR:-Die Adresse ist eine Pflichtangabe.}"
  done
}

einr_absenderadresse() { # Standard der Absenderadresse aus der öffentlichen Adresse; der Absendername steht in der Verwaltung
  [ -z "${WERT[SMTP_FROM]+x}" ] || return 0
  local h="${WERT[NEWSLETTER_PUBLIC_URL]#*://}"; h="${h%%[:/]*}"
  if mailbox_ok "newsletter@$h"; then WERT[SMTP_FROM]="newsletter@$h"; else WERT[SMTP_FROM]="newsletter@example.test"; fi
}

einr_smtp() { # Schritt: Postausgang; leer lassen = später (settings.sh)
  einr_schritt
  if [ -z "${WERT[SMTP_HOST]+x}" ] && [ "$YES" = 0 ]; then
    einr_unter "Server"
    frage "" "Postausgang (SMTP-Server)"$'\n'"Leer lassen = später mit settings.sh einrichten (dann gehen noch keine Mails raus)."${EINR_SMTP_TIPP:+$'\n'"$EINR_SMTP_TIPP"}
    [ -z "$REPLY" ] || WERT[SMTP_HOST]="$REPLY"
  fi
  if [ -z "${WERT[SMTP_HOST]+x}" ]; then
    WERT[SMTP_HOST]=localhost WERT[SMTP_PORT]=25 WERT[SMTP_TLS]=none SMTP_SPAETER=1
    warn "Postausgang nicht eingerichtet: später deploy/swarm/settings.sh (Gruppe Postausgang) und update.sh --redeploy"
    return 0
  fi
  # Der mitgelieferte Testmailserver (Compose) nimmt Mails ohne Anmeldung und ohne TLS an und stellt nichts zu.
  if [ "${SETTINGS_MODE:-}" = compose ] && [ "${WERT[SMTP_HOST]}" = mailpit ]; then
    [ -n "${WERT[SMTP_PORT]+x}" ] || WERT[SMTP_PORT]=1025
    [ -n "${WERT[SMTP_TLS]+x}" ] || WERT[SMTP_TLS]=none
    [ -n "${WERT[SMTP_USER]+x}" ] || WERT[SMTP_USER]=""
  fi
  [ -n "${WERT[SMTP_PORT]+x}" ] || WERT[SMTP_PORT]="${T_DEF[SMTP_PORT]}"
  [ -n "${WERT[SMTP_TLS]+x}" ] || WERT[SMTP_TLS]="${T_DEF[SMTP_TLS]}"
  if [ -z "${WERT[SMTP_USER]+x}" ] && [ "$YES" = 0 ]; then
    einr_unter "Benutzer"
    frage "" "Benutzer am Postausgang (leer = ohne Anmeldung)"; [ -z "$REPLY" ] || WERT[SMTP_USER]="$REPLY"
  fi
  if [ -n "${WERT[SMTP_USER]-}" ] && [ -z "$SMTP_PW_FILE" ] && [ "$YES" = 0 ]; then
    einr_unter "Passwort"
    passwort_fragen "Passwort von ${WERT[SMTP_USER]} am Postausgang"; SMTP_PW_VORAB="$PW_NEU"
  fi
}

einr_verwalter() { # Schritt: erste Person mit Zugang (E-Mail); leer = später
  einr_schritt
  if [ -z "$ADMIN_EMAIL" ] && [ "$YES" = 0 ]; then
    frage "" "E-Mail-Adresse der ersten Person mit Zugang"$'\n'"Sie bekommt einen Einrichtungslink für den Passkey. Leer lassen = später."
    ADMIN_EMAIL="$REPLY"
  fi
  [ -n "$ADMIN_EMAIL" ] || return 0
  mailbox_ok "$ADMIN_EMAIL" || fail "--admin-email $ADMIN_EMAIL: E-Mail-Adresse erwartet"
  [ -n "$ADMIN_NAME" ] || { ADMIN_NAME="${ADMIN_EMAIL%@*}"; ADMIN_NAME="${ADMIN_NAME^}"; }
}

einr_flags_pruefen() { # Werte aus Optionen prüfen; Meldung nennt die Option
  local p k opt
  for p in NEWSLETTER_SENDER_NAME:--sender-name SMTP_FROM:--smtp-from SMTP_PORT:--smtp-port SMTP_TLS:--smtp-tls SMTP_USER:--smtp-user \
           NEWSLETTER_REPORT_TO:--report-to NEWSLETTER_MCP_TEST_ADDRESSES:--test-addresses NEWSLETTER_SWARM_PORT:--port \
           NEWSLETTER_PORT:--port NEWSLETTER_TRUSTED_PROXIES:--trusted-proxies NEWSLETTER_BACKUP_COMMAND:--backup-command; do
    k="${p%%:*}" opt="${p#*:}"
    [ -n "${WERT[$k]+x}" ] || continue
    validate "$k" "${WERT[$k]}" || fail "$opt ${WERT[$k]}: $V_ERR"
  done
}
