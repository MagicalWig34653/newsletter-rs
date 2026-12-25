#!/usr/bin/env bash
# Gemeinsame Bausteine der Betriebsskripte (Swarm und Compose): Farben, Meldungen, Terminal-Oberfläche und die
# Schritte, die setup.sh, settings.sh und update.sh beider Wege teilen. Nur mit `source` laden, nie ausführen.
#
# Terminal-Oberfläche (ui_*): mit Terminal und whiptail (oder dialog) als Dialog, sonst als Zeilenabfrage. Für CI und
# Skripte: --yes (alle Rückfragen mit „ja“, Pflichtangaben als Optionen), --no-tui (nur Zeilenabfrage), --no-color
# oder NO_COLOR=1 (keine Farben). Umgebung: NEWSLETTER_UI=tui|zeile|auto, NEWSLETTER_FARBE=an|aus|auto.
# Ohne Terminal und ohne --yes bricht jede Rückfrage mit einer klaren Meldung ab, statt zu hängen.
# shellcheck disable=SC2034,SC1111  # German quotes in user texts; Variablen werden von den ladenden Skripten gelesen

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

# ---------------------------------------------------------------- Retired .env names
# Names earlier releases read from the .env. Fixed list: they are a note, never a typo, and can be cleaned up.
RETIRED_TO_ADMIN=(SMTP_HOST SMTP_PORT SMTP_TLS SMTP_USER SMTP_PASS SMTP_FROM NEWSLETTER_SENDER_NAME
  NEWSLETTER_SEND_PER_MINUTE NEWSLETTER_SEND_PER_HOUR NEWSLETTER_SEND_PER_DAY NEWSLETTER_SIGNUP_HEADING
  NEWSLETTER_SIGNUP_INTRO NEWSLETTER_SIGNUP_BUTTON NEWSLETTER_TOPIC NEWSLETTER_ACCENT_COLOR NEWSLETTER_CONSENT_VERSION
  NEWSLETTER_REPORT_TO NEWSLETTER_MCP_TEST_ADDRESSES NEWSLETTER_MCP_HTTP NEWSLETTER_FOTO_QUELLEN
  NEWSLETTER_TRUSTED_PROXIES NEWSLETTER_WEBSITE_KEY NEWSLETTER_TURNSTILE_SECRET WEBSITE_KEY_SECRET
  TURNSTILE_SECRET_SECRET)
RETIRED_FIXED=(NEWSLETTER_IMAGE NEWSLETTER_CPU_LIMIT NEWSLETTER_MEMORY_LIMIT NEWSLETTER_SEND_MAX_ATTEMPTS
  NEWSLETTER_SEND_POLL_MS NEWSLETTER_TURNSTILE_VERIFY_URL RUST_LOG DATABASE_URL_SECRET)
is_retired() { case " ${RETIRED_TO_ADMIN[*]} ${RETIRED_FIXED[*]} " in *" $1 "*) return 0 ;; *) return 1 ;; esac; }
retired_in_file() { # FILE -> retired names set in it, one per line
  local k
  sed -n 's/^\([A-Za-z_][A-Za-z0-9_]*\)=.*/\1/p' "$1" | sort -u | while IFS= read -r k; do
    ! is_retired "$k" || printf '%s\n' "$k"
  done
}
CLEANUP_OFFERED="# update.sh: cleanup of retired lines already offered (settings.sh: „Alte Zeilen aufräumen“)"
# update.sh offers the cleanup once; without a person at the terminal it only says where to find it.
offer_cleanup() { # ENV_FILE SETTINGS_SH
  local n
  [ "${DRY:-0}" != 1 ] || return 0
  n="$(retired_in_file "$1" | wc -l | tr -d ' ')"
  [ "$n" != 0 ] || return 0
  ! grep -qxF -- "$CLEANUP_OFFERED" "$1" || return 0
  if [ "${YES:-0}" = 1 ] || { [ ! -t 0 ] && [ "${NEWSLETTER_UI:-}" != tui ]; }; then
    hinweis "In der .env stehen $n alte Zeile(n) ohne Wirkung. Aufräumen: $2, Menüpunkt „Alte Zeilen aufräumen“."
    return 0
  fi
  if ui_yesno "Alte Zeilen aufräumen" "In der .env stehen $n Zeile(n), die nicht mehr gebraucht werden. Zeilen mit Passwörtern oder Schlüsseln werden gelöscht, die übrigen auskommentiert; vorher wird eine Sicherung angelegt. Jetzt aufräumen?" --defaultyes; then
    ! declare -F sperre_geben >/dev/null || sperre_geben # settings.sh takes the deploy lock itself
    "$BASH" "$2" --env "$1" --cleanup || warn "nicht aufgeräumt; später: $2, Menüpunkt „Alte Zeilen aufräumen“"
  else
    [ -z "$(tail -c 1 "$1")" ] || echo >> "$1"
    printf '%s\n' "$CLEANUP_OFFERED" >> "$1"
    hinweis "Nicht aufgeräumt. Später jederzeit: $2, Menüpunkt „Alte Zeilen aufräumen“."
  fi
}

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
    echo "Ohne Menü: --list, --get KEY, --set KEY=WERT, --unset KEY, --cleanup, --info KEY, --check" >&2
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
ui_yesno() { # TITEL TEXT [--defaultno|--defaultyes]; Rückgabe 0 = ja. Mit YES=1 ohne Rückfrage ja.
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
    local vorgabe_nein=""; [ "${3:-}" != --defaultno ] || vorgabe_nein=1 # whiptail steht ohne Angabe auf Ja
    if [ -n "$NEU_PLAIN" ] && [ -n "${UI_LANG:-}" ]; then text="$2"$'\n'"(Liste: Pfeiltasten blättern, Tab wechselt zu Ja/Nein)"$'\n\n'"Was ist neu:"$'\n'"$NEU_PLAIN"; fi
    NEU_PLAIN=""
    NEWT_COLORS="${farben:-${NEWT_COLORS:-}}" wt --title "$1" --yes-button Ja --no-button Nein ${UI_LANG:+--scrolltext} ${vorgabe_nein:+--defaultno} --yesno "$text" "$UI_HE" "$UI_W" || rc=$?
    return "$rc"
  fi
  local wahl="j/N"; [ "${3:-}" != --defaultyes ] || wahl="J/n"
  printf '%s%s%s [%s] ' "$C_FETT" "$2" "$C_AUS" "$wahl" >&2
  zeile_lesen
  [[ $REPLY == [jJ]* || ( -z $REPLY && $wahl == J/n ) ]]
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

# ---------------------------------------------------------------- Swarm: Nodes und Verwalter
nodes_liste() { # Namen der Nodes des Swarms, einer je Zeile; Rückgabe 1, wenn dieser Rechner sie nicht lesen kann (kein Manager)
  command -v docker >/dev/null 2>&1 || return 1
  [ "$(docker info --format '{{.Swarm.ControlAvailable}}' 2>/dev/null)" = true ] || return 1
  docker node ls --format '{{.Hostname}}|{{.Status}}|{{.ManagerStatus}}' 2>/dev/null | cut -d'|' -f1 | grep . || return 1
}
node_status() { # NAME -> Status des Nodes laut docker node ls (Ready, Down, …); leer, wenn nicht lesbar
  docker node ls --format '{{.Hostname}}|{{.Status}}' 2>/dev/null | awk -F'|' -v n="$1" '$1 == n { print $2; exit }'
}
node_proxy_hinweis() { # Satz für Dialoge und Hilfe: was der Proxy mit einem bevorzugten Node tun muss
  printf '%s' "Auf dem gewählten Node läuft ein eigener Dienst mit eigenem Port (Standard 38091); der allgemeine Dienst bleibt auf den übrigen Nodes als Ersatz. Im TLS-Proxy: bevorzugter Port zuerst, allgemeiner Port nur als Ersatz (backup), dazu das Ratelimit für die Anmeldung (deploy/proxy/nginx.conf.example). Der Swarm braucht dafür mindestens zwei Nodes."
}
node_waehlen() { # TITEL AKTUELL -> UI_OUT (Name oder leer = keiner); Rückgabe 1 = abgebrochen, 2 = Liste nicht lesbar (Eingabefeld nutzen)
  local titel="$1" aktuell="${2:-}" n st liste=() eintraege=() text
  ui_mode
  [ "$UI_MODE" = tui ] || return 2
  while IFS= read -r n; do liste+=("$n"); done < <(nodes_liste) || true
  [ "${#liste[@]}" -gt 0 ] || return 2
  eintraege=(keiner "Der Swarm verteilt frei (wie bisher)")
  for n in "${liste[@]}"; do
    st="$(node_status "$n")"
    if [ -n "$st" ] && [ "$st" != Ready ]; then text="Node nicht erreichbar (Status $st)"; [ "$n" != "$aktuell" ] || text="$text, gewählt"
    elif [ "$n" = "$aktuell" ]; then text="Node (gewählt)"; else text="Node im Swarm"; fi
    eintraege+=("$n" "$text")
  done
  text="Welcher Node soll die Anfragen bevorzugt bekommen?"$'\n\n'"$(node_proxy_hinweis)"
  ui_hoehe "$text" $((${#liste[@]} + 10))
  wt --title "$titel" --cancel-button Abbrechen --default-item "${aktuell:-keiner}" --menu "$text" "$UI_HE" "$UI_W" "$((${#liste[@]} + 1))" "${eintraege[@]}" || return 1
  [ "$UI_OUT" != keiner ] || UI_OUT=""
  return 0
}

# Verwalter anlegen, gleich auf welchem Node die App läuft. Läuft hier eine Instanz, geht es per docker exec. Sonst startet
# ein Einmal-Dienst mit Abbild, Umgebung und Secrets der App (der Swarm setzt ihn auf einen passenden Node); sein Log
# enthält den Einrichtungslink.
verwalter_im_swarm() { # STACK E-MAIL NAME
  local stack="$1" email="$2" name="$3" id="" d job zustand="" log="" abbild z
  local args=()
  for d in app app-bevorzugt; do
    id="$(docker ps -q -f "label=com.docker.swarm.service.name=${stack}_$d" | head -1)"
    [ -z "$id" ] || break
  done
  if [ -n "$id" ]; then
    docker exec "$id" /usr/local/bin/newsletter benutzer anlegen --email "$email" --name "$name"
    return
  fi
  docker service inspect "${stack}_app" >/dev/null 2>&1 || fail "Dienst ${stack}_app nicht gefunden: läuft der Stack, und ist dies ein Manager-Node?"
  job="${stack}_verwalter"
  abbild="$(docker service inspect --format '{{.Spec.TaskTemplate.ContainerSpec.Image}}' "${stack}_app")"
  abbild="${abbild%%@*}"
  while IFS= read -r z; do [ -z "$z" ] || args+=(--env "$z"); done < <(docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Env}}{{println .}}{{end}}' "${stack}_app")
  while read -r z d; do [ -z "$z" ] || args+=(--secret "source=$z,target=$d"); done < <(docker service inspect --format \
    '{{range .Spec.TaskTemplate.ContainerSpec.Secrets}}{{.SecretName}} {{.File.Name}}{{println}}{{end}}' "${stack}_app")
  hinweis "Keine Instanz auf diesem Node: ein Einmal-Dienst $job legt den Verwalter an."
  docker service rm "$job" >/dev/null 2>&1 || true
  docker service create --detach --quiet --name "$job" --restart-condition none --with-registry-auth \
    --network "${stack}_intern" ${args[@]+"${args[@]}"} "$abbild" benutzer anlegen --email "$email" --name "$name" >/dev/null ||
    fail "Einmal-Dienst $job nicht gestartet (docker service ps $job)"
  for _ in $(seq 1 90); do
    zustand="$(docker service ps --format '{{.CurrentState}}' "$job" 2>/dev/null | sed -n 1p)"
    case "$zustand" in Complete*|Failed*|Rejected*) break ;; esac
    sleep 2
  done
  log="$(docker service logs --raw "$job" 2>&1 || true)"
  docker service rm "$job" >/dev/null 2>&1 || true
  printf '%s\n' "$log"
  case "$zustand" in Complete*) return 0 ;; esac
  fail "Verwalter nicht angelegt (${zustand:-keine Antwort}); Meldung des Programms oben"
}

# ---------------------------------------------------------------- Werte aus .env
# Ein Wert aus der .env, ohne sie einzulesen: der letzte Eintrag gilt, wie beim Einlesen mit Bash. Leer, wenn die
# Datei oder der Eintrag fehlt.
env_wert() { # SCHLÜSSEL [DATEI]
  local datei="${2:-$ENV_FILE}"
  [ -f "$datei" ] || return 0
  sed -n "s/^$1=//p" "$datei" | tail -n 1 | tr -d "'\""
}
# MariaDB-Client für Einrichtung, Sicherung und Rückspielen: eine Fassung an einer Stelle.
DB_CLIENT_IMAGE=mariadb:12.3
IMAGE="ghcr.io/magicalwig34653/newsletter-rs"  # fest: das Abbild ist das Produkt

# ---------------------------------------------------------------- Tags und .env (update.sh beider Wege)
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

# ---------------------------------------------------------------- Stand beim Update (update.sh beider Wege)
# NEWSLETTER_IMAGE_TAG und …_PREVIOUS in .env nennen nur, was wirklich ausgerollt ist: docker bekommt den neuen Stand
# über die Umgebung (sie geht der .env vor), stand_merken schreibt ihn erst danach. Nach einem Abbruch holt derselbe
# Befehl das Update nach.
rueckweg_ziel() { # -> PREV aus --tag oder dem gemerkten Vorgänger (liest TAG)
  PREV="${TAG:-${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}}"
  [ -n "$PREV" ] || fail "kein NEWSLETTER_IMAGE_TAG_PREVIOUS in $ENV_FILE (noch kein Update mit festem Tag): Rückweg nur mit --rollback --tag sha-<alter SHA>"
  fest "$PREV" || fail "Rücksprungziel $PREV wandert (latest/edge/1.2): Rückweg nur mit --rollback --tag sha-<alter SHA> oder 1.2.3"
}
# ---------------------------------------------------------------- Release-Kanal (NEWSLETTER_RELEASE_CHANNEL)
# Without a line: stable on a first install, rolling on an existing one. NEWSLETTER_RELEASE_KANAL is the former name.
# rolling: der Build hinter latest, also der letzte Stand von main.
# stable: das neueste GitHub-Release (Entwürfe und Vorabversionen zählen nicht), Abbild-Tag 1.2.3.
GITHUB_REPO_API="https://api.github.com/repos/MagicalWig34653/newsletter-rs"
kanal() {
  local default=stable
  [ -z "${CUR-${NEWSLETTER_IMAGE_TAG:-}}" ] || default=rolling # CUR wins even when empty
  printf '%s' "${NEWSLETTER_RELEASE_CHANNEL:-${NEWSLETTER_RELEASE_KANAL:-$default}}"
}
github() { curl -fsSL --max-time 20 -H 'Accept: application/vnd.github+json' "$GITHUB_REPO_API/$1"; }
nicht_aelter() { [ "$(printf '%s\n%s\n' "$1" "$2" | sort -V | tail -n 1)" = "$1" ]; } # Version $1 >= $2
stable_ziel() { # -> TAG (liest CUR); nie still auf einen älteren Stand, denn die Datenbank ist evtl. schon weiter
  local rel stand=""
  rel="$(github releases/latest | sed -n 's/.*"tag_name"[[:space:]]*:[[:space:]]*"v\([0-9][0-9]*\.[0-9][0-9]*\.[0-9][0-9]*\)".*/\1/p' | sed -n 1p)" || rel=""
  [ -n "$rel" ] || fail "Kanal stable: neuestes Release bei GitHub nicht abrufbar; später erneut oder gezielt --tag 1.2.3"
  TAG="$rel"
  case "${CUR:-}" in
    "") return 0 ;;
    sha-*)
      stand="$(github "compare/${CUR#sha-}...v$rel" | grep -o '"status"[^,}]*' | sed -n 1p)" || stand=""
      case "$stand" in
        *ahead*|*identical*) return 0 ;;
        *behind*|*diverged*) ;;
        *) fail "Kanal stable: ob Release $rel den laufenden Stand $CUR enthält, ist nicht feststellbar; gezielt --tag $rel" ;;
      esac ;;
    *) ! nicht_aelter "$rel" "$CUR" || return 0 ;;
  esac
  TAG="$CUR"
  hinweis "Kanal stable: Release $rel enthält den laufenden Stand $CUR noch nicht; nichts geändert, das nächste Release abwarten."
}
# Skripte und Stack-Datei gehören zum Kanal: rolling folgt dem Branch deploy, stable dem Stand deploy-<Version>, den
# deploy-branch.yml je Release anlegt. All git work lives in scripts/pull-deploy.sh.
# Returns 10 when the operating files changed (the caller restarts itself). An empty TAG in stable only shrinks.
sync_operating_files() { # TAG
  local args=(--dir "$ROOT" --report-change) rc=0
  if [ "$(kanal)" = stable ]; then
    if [ -n "$1" ]; then args+=(--tag "deploy-$1"); else args+=(--shrink-only); fi
  fi
  [ "${DRY:-0}" != 1 ] || args+=(--dry-run)
  "$BASH" "$(dirname "${BASH_SOURCE[0]}")/../../scripts/pull-deploy.sh" "${args[@]}" || rc=$?
  # Scripts of an older release only know the former name; without it they would treat this install as rolling.
  if [ "$rc" = 10 ] && [ "$(kanal)" = stable ] && ! grep -q NEWSLETTER_RELEASE_CHANNEL "$ROOT/deploy/swarm/lib.sh" 2>/dev/null; then
    set_env NEWSLETTER_RELEASE_KANAL stable
  fi
  return "$rc"
}

# The release exists before its image when somebody publishes it by hand: stop here, before update.sh switches the
# operating files. Only reads the registry; any other error is left to the pull, which reports it.
release_image_ready() { # VERSION
  local err
  ! docker image inspect "$IMAGE:$1" >/dev/null 2>&1 || return 0
  err="$(docker manifest inspect "$IMAGE:$1" 2>&1 >/dev/null)" && return 0
  case "$err" in
    *"manifest unknown"* | *"no such manifest"*) fail "Version $1 wird noch gebaut, bitte später erneut. Am System wurde nichts geändert." ;;
  esac
}

ziel_tag() { # -> TAG aus --tag, sonst je Kanal; fest, sonst Abbruch
  if [ -z "$TAG" ] && [ "$(kanal)" = stable ]; then
    step "Tag bestimmen: neuestes GitHub-Release (Kanal stable)"
    if [ "${DRY:-0}" != 1 ]; then stable_ziel
    # A dry run reads the release too, but carries on without it.
    elif ! { TAG="$({ stable_ziel >&4; printf '%s' "$TAG"; })"; } 4>&1; then TAG="<neuestes Release>"
    else trocken "neuestes Release bei GitHub: $TAG"
    fi
    [ "$TAG" = "${CUR:-}" ] || [[ "$TAG" == "<"* ]] || release_image_ready "$TAG"
  elif [ -z "$TAG" ]; then
    step "Tag bestimmen: sha-<kurzer Commit-SHA> hinter $IMAGE:latest (Label org.opencontainers.image.revision)"
    if [ "$DRY" = 1 ]; then
      trocken "docker pull $IMAGE:latest und Label revision lesen"
      TAG="sha-<kurzer SHA hinter latest>"
      return 0
    fi
    TAG="$(neuester_tag "$IMAGE")"
  fi
  tag_schema "$TAG"
  fest "$TAG" || fail "Update braucht einen festen Tag (sha-<kurzer SHA> oder Release 1.2.3), nicht ${TAG:-leer}"
}
# A first installation asks before it writes anything: update.sh would only notice after .env and secrets exist, and
# then the same setup.sh command no longer runs.
release_before_setup() { # CHANNEL from the answers, may be empty
  local CUR="" TAG="" NEWSLETTER_RELEASE_CHANNEL="${1:-${NEWSLETTER_RELEASE_CHANNEL:-}}"
  [ "$(kanal)" != stable ] || ziel_tag
}
vorgaenger_bei_update() { # NEU (liest CUR) -> VORGAENGER, RUECKWEG
  if [ "$1" = "$CUR" ]; then # der Vorgänger bleibt das Rücksprungziel
    VORGAENGER="${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}" RUECKWEG="gleicher Stand erneut ausgerollt"
  elif fest "$CUR"; then VORGAENGER="$CUR" RUECKWEG="Rückweg auf $CUR: $0 --rollback"
  elif [ -z "$CUR" ]; then VORGAENGER="" RUECKWEG="Installation"
  else VORGAENGER="" RUECKWEG="Rückweg erst nach dem nächsten Update, bisher $CUR"
  fi
}
stand_merken() { # TAG VORGAENGER: erst aufrufen, wenn TAG wirklich ausgerollt ist
  # Persist the first-install default, which is no longer derivable once a tag is stored.
  [ "$(kanal)" != stable ] || [ -n "$(env_wert NEWSLETTER_RELEASE_CHANNEL)$(env_wert NEWSLETTER_RELEASE_KANAL)" ] ||
    set_env NEWSLETTER_RELEASE_CHANNEL stable
  set_env NEWSLETTER_IMAGE_TAG_PREVIOUS "$2"
  set_env NEWSLETTER_IMAGE_TAG "$1"
}

# ---------------------------------------------------------------- Compose (deploy/compose/*.sh)
# compose_init liest die .env im Projektordner (zwei Ebenen über deploy/compose) und setzt ROOT, ENV_FILE, COMPOSE_FILE.
# What an image can do is read from its program, so it also works for images already published.
image_contains() { # IMAGE TEXT -> 0: yes, 1: no, 2: cannot tell
  local cid tmp rc=0
  cid="$(docker create "$1")" || cid=""
  [ -n "$cid" ] || return 2
  tmp="$(mktemp -d)"
  if docker cp "$cid:/usr/local/bin/newsletter" "$tmp/program" >/dev/null; then LC_ALL=C grep -aq -- "$2" "$tmp/program" || rc=1
  else rc=2; fi
  docker rm "$cid" >/dev/null 2>&1 || true
  rm -rf "$tmp"
  return "$rc"
}

# ---------------------------------------------------------------- Preflight of the new version (update.sh, both ways)
# Deploy standard: what a version needs checked runs here, with the new image, before anything changes (also in
# --dry-run). Nobody runs it by hand.
PREFLIGHT_MARKER="Die Vorprüfung ist nicht bestanden" # printed by images that know `access preflight`
preflight_ref() { # -> PREFLIGHT_REF, empty = nothing to check (reads CUR, TAG, IMAGE)
  PREFLIGHT_REF=""
  [ -n "$CUR" ] || return 0 # installation
  # A version that runs or ran here (rollback, then forward again) has passed already.
  [ "$TAG" != "$CUR" ] && [ "$TAG" != "${NEWSLETTER_IMAGE_TAG_PREVIOUS:-}" ] || return 0
  case "$TAG" in
    "sha-<"*) PREFLIGHT_REF="$IMAGE:latest" ;; # dry run: the build behind latest is the target
    "<"*) trocken "Vorabprüfung: Zielversion unbekannt (GitHub nicht erreichbar), nicht geprüft" ;;
    *) PREFLIGHT_REF="$IMAGE:$TAG" ;;
  esac
}
# The report without Docker's progress lines and the program's own error line (the script says that itself).
preflight_text() { grep -v -e '^Error:' -e 'Abbruch:' -e '^ *Container ' <<<"$PREFLIGHT_LOG" || true; }
# The findings for the operator. Published images print them in their own words, which name things the administration
# does not show, so they are said again here (the two sentences come from src/access_preflight.rs).
preflight_findings() {
  echo "Vorher zu klären:"
  sed -n \
    -e 's/^  - \(.*\): die inneren Listen zu einer zusammenlegen\.$/  - \1: mehr als eine interne Adressliste. In der Verwaltung lässt sich das nicht ändern./' \
    -e 's/^  - \(.*\): die eine vorgemerkte Person bestätigen lassen oder löschen\.$/  - \1: 1 vorgemerkte Person (noch ohne Newsletter)./' \
    -e 's/^  - \(.*\): die \([0-9]*\) Vorgemerkten bestätigen lassen oder löschen\.$/  - \1: \2 vorgemerkte Personen (noch ohne Newsletter)./' \
    -e '/^  - /p' <<<"$PREFLIGHT_LOG"
}
preflight() { # RUNNER: „RUNNER pull“ loads PREFLIGHT_REF, „RUNNER run“ checks and sets PREFLIGHT_LOG
  local rc=0 next="" reason
  preflight_ref
  [ -n "$PREFLIGHT_REF" ] || return 0
  local same="Am laufenden System wurde nichts geändert (Dienst, .env, Datenbank): $CUR läuft unverändert weiter."
  "$1" pull || fail "Neues Abbild $PREFLIGHT_REF nicht ladbar (Meldung von Docker oben). $same \
Nächster Schritt: Netz und Versionsnummer prüfen, dann denselben Befehl erneut ausführen."
  image_contains "$PREFLIGHT_REF" "$PREFLIGHT_MARKER" || rc=$?
  [ "$rc" != 1 ] || return 0 # this version has nothing to check
  [ "$rc" = 0 ] || fail "Neues Abbild $PREFLIGHT_REF nicht prüfbar (Meldung von Docker oben). $same \
Nächster Schritt: denselben Befehl erneut ausführen."
  step "Vorabprüfung mit dem neuen Abbild $PREFLIGHT_REF (liest nur, ändert nichts)"
  if "$1" run; then preflight_text; ok "Vorabprüfung bestanden"; return 0; fi
  if grep -q "$PREFLIGHT_MARKER" <<<"$PREFLIGHT_LOG"; then
    preflight_findings >&2
    reason="Die neue Version kann so nicht übernommen werden (Gründe oben)"
    if grep -q 'die inneren Listen' <<<"$PREFLIGHT_LOG"; then
      next="diese Ausgabe an die Entwicklung weitergeben (sie nennt den Newsletter, also nicht öffentlich)"
    fi
    if grep -q 'vorgemerkte Person\|Vorgemerkten' <<<"$PREFLIGHT_LOG"; then
      echo '  Vorgemerkte finden: Verwaltung, Seite „Empfänger“, Filter „Status: Kein Newsletter“.' >&2
      next="${next:+$next; }die vorgemerkten Personen bestätigen lassen oder löschen"
    fi
    next="${next:-die genannten Punkte klären}, dann denselben Befehl erneut ausführen"
  else
    printf '%s\n' "$PREFLIGHT_LOG" >&2
    reason="Die Vorabprüfung ließ sich nicht ausführen (Meldung oben)"
    next="prüfen, ob die Datenbank läuft und die Zugangsdaten stimmen, dann denselben Befehl erneut ausführen"
  fi
  fail "$reason. $same Nächster Schritt: $next."
}

# Rückweg-Sperre: Abbilder vor der Kundentrennung kennen die Tabelle mandant_mitglieder nicht (am Programm selbst
# geprüft, damit es auch für schon veröffentlichte Abbilder gilt) und schickten jeden Newsletter an alle Kunden.
trennt_kunden() { # ABBILD -> 0: trennt, 1: trennt nicht; nicht prüfbar: Abbruch
  local rc=0
  image_contains "$1" mandant_mitglieder || rc=$?
  [ "$rc" != 2 ] || fail "Rückweg abgebrochen: Abbild $1 nicht prüfbar (Meldung von Docker oben)"
  return "$rc"
}
# Zählen nur, wenn der Rückweg die Trennung wirklich aufheben würde.
trennung_entfaellt() { # ZIEL LAUFEND
  ! trennt_kunden "$1" && trennt_kunden "$2"
}
# Die Kundenzahl steht in der Ausgabe von „newsletter migrate“ (auch schon veröffentlichter Abbilder).
kunden_aus_bericht() { sed -n 's/.*Vor der Migration: \([0-9][0-9]*\) Kunden.*/\1/p' | tail -n 1; }
kunden_sperre() { # KUNDENZAHL ZIEL
  [ -n "$1" ] || fail "Rückweg abgebrochen: Zahl der Kunden nicht feststellbar (läuft die Datenbank?). $2 trennt keine \
Kunden, darum geht es ohne die Zahl nicht zurück."
  [ "$1" -le 1 ] || fail "Rückweg abgebrochen: Die Datenbank hat $1 Kunden, das Abbild $2 trennt keine Kunden. Ein \
Newsletter ginge dort an die Empfänger aller Kunden. Stattdessen mit update.sh --tag auf ein korrigiertes Abbild \
gehen (docs/deploy-anleitung.md, Abschnitt Rückweg)."
}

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

# ---------------------------------------------------------------- Einrichtung (setup.sh beider Wege): zwei bzw. drei Fragen
# Gefragt wird nur die Technik: Adresse, Datenbank (nur Swarm), erste Person mit Zugang (Compose zwei Themen, Swarm drei;
# die Datenbank hat zwei Eingaben, der Dialogtitel nennt den Teil, „2 von 3 · Passwort“). Alles andere hat einen
# Standard; Postausgang und Absender richtet man nach der Anmeldung in der Verwaltung unter „Mailserver“ ein.
# Die Funktionen brauchen WERT[], validate(), T_DEF[] und mailbox_ok() aus settings.sh.
EINR_SCHRITT=0 EINR_VON=3 EINR_TITEL="Einrichtung"
einr_schritt() { EINR_SCHRITT=$((EINR_SCHRITT + 1)); EINR_TITEL="Einrichtung ($EINR_SCHRITT von $EINR_VON)"; }
einr_unter() { # TEIL: Dialogtitel „Einrichtung (2 von 3) · Teil“ – ein Thema kann mehrere Eingaben haben
  EINR_TITEL="Einrichtung ($EINR_SCHRITT von $EINR_VON) · $1"
}
frage() { # VORGABE Frage [verdeckt] -> REPLY
  if [ "${3:-}" = verdeckt ]; then ui_password "$EINR_TITEL" "$2" || abbruch
  else ui_input "$EINR_TITEL" "$2" "$1" || abbruch; fi
  REPLY="$UI_OUT"
}
passwort_fragen() { # TEXT -> PW_NEU (einmal, verdeckt: ein vorhandenes Passwort, kein neu erdachtes)
  while :; do
    frage "" "$1" verdeckt; PW_NEU="$REPLY"
    [ -z "$PW_NEU" ] || return 0
    ui_msg "Pflichtangabe" "$1 darf nicht leer sein."
  done
}
url_normal() { local v="$1"; [[ $v == http://* || $v == https://* ]] || v="https://$v"; printf '%s' "${v%/}"; }

adresse_text() { printf '%s\n%s' "Unter welcher Adresse ist der Newsletter erreichbar?" "(z. B. newsletter.example.test; TLS macht der Proxy des Servers)"; }
adresse_setzen() { # EINGABE: gültig -> WERT, sonst Meldung und Rückgabe 1
  local u; u="$(url_normal "$1")"
  if [ -n "$1" ] && validate NEWSLETTER_PUBLIC_URL "$u"; then WERT[NEWSLETTER_PUBLIC_URL]="$u"; return 0; fi
  ui_msg "Ungültige Adresse" "${V_ERR:-Die Adresse ist eine Pflichtangabe.}"; return 1
}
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
    V_ERR=""; frage "" "$(adresse_text)"
    ! adresse_setzen "$REPLY" || return 0
  done
}

verwalter_text() { printf '%s\n%s' "E-Mail-Adresse der ersten Person mit Zugang" "Sie bekommt einen Einrichtungslink für den Passkey. Leer lassen = später."; }
verwalter_name() { # Anzeigename aus der E-Mail, wenn kein --admin-name kam
  [ -z "$ADMIN_NAME_OPTION" ] || { ADMIN_NAME="$ADMIN_NAME_OPTION"; return 0; }
  ADMIN_NAME="${ADMIN_EMAIL%@*}"; ADMIN_NAME="${ADMIN_NAME^}"
}
einr_verwalter() { # Schritt: erste Person mit Zugang (E-Mail); leer = später
  einr_schritt
  ADMIN_NAME_OPTION="$ADMIN_NAME"
  if [ -z "$ADMIN_EMAIL" ] && [ "$YES" = 0 ]; then
    while :; do
      frage "" "$(verwalter_text)"
      if [ -z "$REPLY" ] || mailbox_ok "$REPLY"; then break; fi
      ui_msg "Ungültige E-Mail-Adresse" "So sieht sie aus: name@example.test"
    done
    ADMIN_EMAIL="$REPLY"
  fi
  [ -n "$ADMIN_EMAIL" ] || return 0
  mailbox_ok "$ADMIN_EMAIL" || fail "--admin-email $ADMIN_EMAIL: E-Mail-Adresse erwartet"
  verwalter_name
}

# Übersicht wie das Setup-Menü im Formular-Backend: nur im Dialog, vor dem Anlegen; Auswahl ändert ein Feld,
# „Abbrechen“ im Feld behält den Wert. Felder der Datenbank beantwortet setup.sh im Swarm (db_anzeige, db_aendern).
einr_anzeige() { # FELD -> Wert für die Übersicht
  case "$1" in
    Adresse) printf '%s' "${WERT[NEWSLETTER_PUBLIC_URL]}" ;;
    Zugang) printf '%s' "${ADMIN_EMAIL:-später anlegen}" ;;
    Node) printf '%s' "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-keiner (Swarm verteilt frei)}" ;;
    Replikas)
      if [ -n "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ]; then
        printf 'allgemein %s, bevorzugt %s' "${WERT[NEWSLETTER_REPLICAS]:-1}" "${WERT[NEWSLETTER_BEVORZUGT_REPLICAS]:-1}"
      else printf '%s' "${WERT[NEWSLETTER_REPLICAS]:-1}"; fi ;;
    *) db_anzeige "$1" ;;
  esac
}
einr_aendern() { # FELD
  case "$1" in
    Adresse)
      while ui_input "Übersicht · Adresse" "$(adresse_text)" "${WERT[NEWSLETTER_PUBLIC_URL]}"; do
        V_ERR=""; ! adresse_setzen "$UI_OUT" || break
      done ;;
    Zugang)
      while ui_input "Übersicht · Zugang" "$(verwalter_text)" "$ADMIN_EMAIL"; do
        if [ -z "$UI_OUT" ] || mailbox_ok "$UI_OUT"; then ADMIN_EMAIL="$UI_OUT"; verwalter_name; break; fi
        ui_msg "Ungültige E-Mail-Adresse" "So sieht sie aus: name@example.test"
      done ;;
    Node)
      local rc=0
      node_waehlen "Übersicht · Node" "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" || rc=$?
      if [ "$rc" = 0 ]; then
        if [ -n "$UI_OUT" ]; then WERT[NEWSLETTER_BEVORZUGTER_NODE]="$UI_OUT"; else unset 'WERT[NEWSLETTER_BEVORZUGTER_NODE]'; fi
      elif [ "$rc" = 2 ]; then # Liste nicht lesbar: Name eintippen
        while ui_input "Übersicht · Node" "Name des bevorzugten Nodes (docker node ls); leer = keiner."$'\n\n'"$(node_proxy_hinweis)" "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}"; do
          if [ -z "$UI_OUT" ]; then unset 'WERT[NEWSLETTER_BEVORZUGTER_NODE]'; break; fi
          if validate NEWSLETTER_BEVORZUGTER_NODE "$UI_OUT"; then WERT[NEWSLETTER_BEVORZUGTER_NODE]="$UI_OUT"; break; fi
          ui_msg "Ungültiger Name" "$V_ERR"
        done
      fi ;;
    Replikas)
      while ui_input "Übersicht · Replikas" "Zahl der Replikas des allgemeinen Dienstes (1 bis 10)" "${WERT[NEWSLETTER_REPLICAS]:-1}"; do
        if validate NEWSLETTER_REPLICAS "$UI_OUT"; then WERT[NEWSLETTER_REPLICAS]="$UI_OUT"; break; fi
        ui_msg "Ungültige Zahl" "$V_ERR"
      done
      [ -n "${WERT[NEWSLETTER_BEVORZUGTER_NODE]:-}" ] || return 0
      while ui_input "Übersicht · Replikas bevorzugt" "Zahl der Replikas des bevorzugten Dienstes auf ${WERT[NEWSLETTER_BEVORZUGTER_NODE]} (1 bis 10)" "${WERT[NEWSLETTER_BEVORZUGT_REPLICAS]:-1}"; do
        if validate NEWSLETTER_BEVORZUGT_REPLICAS "$UI_OUT"; then WERT[NEWSLETTER_BEVORZUGT_REPLICAS]="$UI_OUT"; break; fi
        ui_msg "Ungültige Zahl" "$V_ERR"
      done ;;
    *) db_aendern "$1" ;;
  esac
}
# Daily backup (scripts/daily-backup.sh): one place for the cron file, used by both setup.sh and healthcheck.sh.
absolute_path() { printf '%s/%s' "$(cd "$(dirname "$1")" && pwd)" "$(basename "$1")"; }
daily_backup_file() { printf '%s/newsletter-daily-backup' "${NEWSLETTER_CRON_DIR:-/etc/cron.d}"; }
daily_backup_installed() { # ENV_FILE
  grep -qF -- "--env-file '$(absolute_path "$1")'" "$(daily_backup_file)" 2>/dev/null
}
daily_backup_command() { # ROOT ENV_FILE COMPOSE(0|1): what an operator types in the project folder
  local command="scripts/daily-backup.sh" env_file
  [ "$3" = 0 ] || command+=" --compose"
  env_file="$(absolute_path "$2")"
  [ "$env_file" = "$(absolute_path "$1/.env")" ] || command+=" --env-file $env_file"
  printf '%s' "$command"
}
offer_daily_backup() { # ROOT ENV_FILE COMPOSE(0|1); DAILY_BACKUP=1 (option) installs without asking
  local root="$1" env_file="$2" args=(--env-file "$2") command
  [ "$3" = 0 ] || args+=(--compose)
  command="$(daily_backup_command "$root" "$env_file" "$3")"
  if daily_backup_installed "$env_file"; then ok "tägliche Sicherung ist eingerichtet"; return 0; fi
  if [ "${DAILY_BACKUP:-0}" = 1 ]; then
    "$BASH" "$root/scripts/daily-backup.sh" "${args[@]}" || warn "tägliche Sicherung nicht eingerichtet; später: sudo $command"
  elif [ "${YES:-0}" = 0 ] && [ -d "$(dirname "$(daily_backup_file)")" ] &&
    ui_yesno "Tägliche Sicherung" "Die Datenbank jede Nacht um 03:15 sichern? Sie braucht dafür Administratorrechte (root)." --defaultyes; then
    local run=("$BASH" "$root/scripts/daily-backup.sh" "${args[@]}")
    [ -w "$(dirname "$(daily_backup_file)")" ] || run=(sudo "${run[@]}")
    "${run[@]}" || warn "tägliche Sicherung nicht eingerichtet; später: sudo $command"
  else
    echo "    Tägliche Sicherung einrichten: sudo $command"
  fi
}

abbruch() { printf '%s\n' "Abgebrochen, nichts angelegt." >&2; exit 1; } # gewollt, also kein „Fehler“
# Trockenlauf wie im Menü des Formular-Backends: dasselbe Skript mit --dry-run und den Angaben aus der Übersicht.
einr_trockenlauf() { # setup.sh füllt TL (trockenlauf_optionen): Skript und Optionen
  local aus; aus="$(mktemp)"
  trockenlauf_optionen
  ui_size
  { # nur das, was angelegt wird: ohne update.sh (dessen Trockenlauf meint ein vorhandenes System) und ohne Prüfschritt
    printf '%s\n\n' '(Pfeiltasten blättern, Tab wechselt zu „Zurück“)'
    NO_COLOR=1 "$BASH" "${TL[@]}" --dry-run --yes --no-color --no-deploy </dev/null 2>&1 |
      grep -vE '^==> (Verbindungsprüfung|fertig)|übersprungen \(Trockenlauf\)' || true
    printf '\n%s\n' 'Nach „Weiter“: Rückfrage, dann anlegen und starten.'
  } | fold -s -w $((UI_W - 6)) >"$aus"
  wt --title "Trockenlauf (nichts wird angelegt)" --ok-button Zurück --scrolltext --textbox "$aus" "$UI_H" "$UI_W" || true
  rm -f "$aus"
}
einr_uebersicht() { # FELD...
  ui_mode
  [ "$UI_MODE" = tui ] || return 0
  local f hoehe liste
  while :; do
    local -a punkte=()
    for f in "$@"; do punkte+=("$f" "$(einr_anzeige "$f")"); done
    punkte+=(Trockenlauf "Zeigen, was angelegt wird" Weiter "Angaben stimmen")
    ui_size
    liste=$((${#punkte[@]} / 2)); hoehe=$((liste + 9))
    if [ "$hoehe" -gt "$UI_H" ]; then hoehe=$UI_H; liste=$((hoehe - 9)); fi
    wt --title "Übersicht" --ok-button Wählen --cancel-button Abbrechen --default-item Weiter \
      --menu "Noch ist nichts angelegt. Zum Ändern einen Eintrag wählen." "$hoehe" "$UI_W" "$liste" "${punkte[@]}" ||
      abbruch
    case "$UI_OUT" in
      Weiter) return 0 ;;
      Trockenlauf) einr_trockenlauf ;;
      *) einr_aendern "$UI_OUT" ;;
    esac
  done
}

# Entfallene Optionen (nur noch Verwaltung): alte Aufrufe laufen weiter, der Wert landet nicht in der .env.
option_entfallen() { # OPTION
  local wo
  case "$1" in
    --report-to) wo='„Einstellungen“ bei „Bericht nach dem Versand an“' ;;
    --test-addresses) wo='„Einstellungen“ bei „Test-Mails des Assistenten an“' ;;
    *) wo='„Server“ bei „Zusätzliche Proxys“ (private Netze gelten ohnehin)' ;;
  esac
  warn "$1 entfällt, der Wert wird ignoriert: nach der Anmeldung in der Verwaltung unter $wo eintragen."
}
einr_flags_pruefen() { # Werte aus Optionen prüfen; Meldung nennt die Option
  local p k opt
  for p in NEWSLETTER_SWARM_PORT:--port NEWSLETTER_PORT:--port NEWSLETTER_BACKUP_COMMAND:--backup-command \
           NEWSLETTER_BEVORZUGTER_NODE:--preferred-node NEWSLETTER_REPLICAS:--replicas \
           NEWSLETTER_BEVORZUGT_REPLICAS:--preferred-replicas NEWSLETTER_BEVORZUGT_PORT:--preferred-port; do
    k="${p%%:*}" opt="${p#*:}"
    [ -n "${WERT[$k]+x}" ] || continue
    validate "$k" "${WERT[$k]}" || fail "$opt ${WERT[$k]}: $V_ERR"
  done
}

# ---------------------------------------------------------------- Änderungsliste und Geheimnisse (eigene Dateien, wie Todolino)
# Einmal-Dienst auf diesem Manager: nur dort sind Secret-Inhalt und eigene Ordner erreichbar (update.sh, backup-db.sh,
# restore-db.sh). Danach DIENST_STAND (letzter Zustand) und DIENST_LOG; das Skript im Dienst meldet FERTIG oder FEHLER.
# Rückgabe 1 = nicht gestartet. EINMAL_VERSUCHE: höchstens so viele Abfragen im Abstand von 2 Sekunden.
dienst_aktiv() { # NAME: gibt es den Einmal-Dienst und ist sein Auftrag noch nicht beendet?
  docker service inspect "$1" >/dev/null 2>&1 || return 1
  case "$(docker service ps --format '{{.CurrentState}}' "$1" 2>/dev/null | sed -n 1p)" in Complete*|Failed*|Rejected*|Shutdown*) return 1 ;; esac
}
einmal_dienst() { # NAME Argumente für „docker service create“ samt Abbild und Befehl
  local name="$1" knoten; shift
  DIENST_STAND="" DIENST_LOG=""
  knoten="$(docker info --format '{{.Swarm.NodeID}}')"
  if dienst_aktiv "$name"; then # ein laufender Auftrag wird nie abgebrochen, sein Protokoll nie für den neuen gehalten
    printf '%s läuft noch (docker service ps %s). Hängt er: docker service rm %s\n' "$name" "$name" "$name" >&2
    return 1
  fi
  docker service rm "$name" >/dev/null 2>&1 || true
  docker service create --detach --quiet --name "$name" --restart-condition none --constraint "node.id==$knoten" "$@" >/dev/null ||
    return 1
  for _ in $(seq 1 "${EINMAL_VERSUCHE:-90}"); do
    DIENST_STAND="$(docker service ps --format '{{.CurrentState}}' "$name" 2>/dev/null | sed -n 1p)"
    case "$DIENST_STAND" in Complete*|Failed*|Rejected*) break ;; esac
    sleep 2
  done
  case "$DIENST_STAND" in # ohne Protokoll ist das der einzige Hinweis (z. B. Ordner auf dem Node nicht da)
    Failed*|Rejected*) DIENST_STAND+=": $(docker service ps --no-trunc --format '{{.Error}}' "$name" 2>/dev/null | sed -n 1p)" ;;
  esac
  for _ in $(seq 1 15); do # das Protokoll kommt mit etwas Verzug an
    DIENST_LOG="$(docker service logs --raw "$name" 2>&1 || true)"
    grep -Eq "${EINMAL_LOG_PATTERN:-^(FERTIG|FEHLER)}" <<<"$DIENST_LOG" && break
    sleep 1
  done
  docker service rm "$name" >/dev/null 2>&1 || true
}

# shellcheck source=deploy/swarm/changes.sh
source "$(dirname "${BASH_SOURCE[0]}")/changes.sh"

public_url_authority() {
  local authority="${1#*://}"
  printf '%s' "${authority%%/*}"
}

# Render the shared nginx template with the instance hostname and ports.
write_nginx_config() { # DESTINATION PUBLIC_URL PORT [PREFERRED_PORT]
  local template server authority tls_port=443 redirect_port=""
  template="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)/proxy/nginx.conf.example"
  [ -r "$template" ] || return 1
  authority="$(public_url_authority "$2")"
  if [[ $2 == https://* && $authority == *:* ]]; then
    tls_port="${authority##*:}"
    [ "$tls_port" = 443 ] || redirect_port=":$tls_port"
  fi
  if [ -n "${4:-}" ]; then server="    server 127.0.0.1:$4 max_fails=1 fail_timeout=10s;\n    server 127.0.0.1:$3 backup;"
  else server="    server 127.0.0.1:$3;"; fi
  awk -v host="${authority%%:*}" -v server="$server" -v tls_port="$tls_port" -v redirect_port="$redirect_port" '
    /^upstream newsletter \{/ { print; print server; in_upstream=1; next }
    in_upstream { if (/^\}/) { in_upstream=0; print }; next }
    /^# Swarm ohne bevorzugten Node|^# Dazu im upstream/ { next }
    /^server \{/ && tls_port == 80 && !redirect_removed { skip_redirect=1; redirect_removed=1; next }
    skip_redirect { if (/^\}/) skip_redirect=0; next }
    { sub(/listen 443 ssl;/, "listen " tls_port " ssl;"); sub(/https:\/\/\$host\$request_uri/, "https://$host" redirect_port "$request_uri"); gsub(/newsletter\.example\.test/, host); print }' "$template" > "$1"
}
print_zoraxy_settings() { # PUBLIC_URL PORT
  local authority hostname
  authority="$(public_url_authority "$1")"; hostname="${authority%%:*}"
  echo "    Zoraxy (statt nginx): HTTP Proxy → neue Regel; Matching Keyword / Domain: $hostname; Target: 127.0.0.1:$2;"
  echo "    Proxy Target require TLS Connection: aus; unter TLS/SSL: Zertifikat per ACME für $hostname, HTTP nach HTTPS umleiten."
  if [[ $1 == https://* && $authority == *:* && ${authority##*:} != 443 ]]; then
    echo "    Zoraxy muss HTTPS für diese Adresse an Port ${authority##*:} annehmen."
  fi
  echo "    Für große Importe: beim Ziel unter Advanced Options → Response Timeout 600 Sekunden eintragen."
}
