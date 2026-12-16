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

# ---------------------------------------------------------------- Tags, .env, Änderungsliste (update.sh beider Wege)
# Wandernde Tags taugen nicht als Ziel: latest, edge und Semver ohne Patch (1.2 folgt dem neuesten 1.2.x).
fest() { [[ -n "$1" && "$1" != latest && "$1" != edge && ! "$1" =~ ^v?[0-9]+(\.[0-9]+)?$ ]]; }

set_env() { # SCHLÜSSEL WERT: Zeile in ENV_FILE ersetzen oder anhängen (DRY=1: nur zeigen)
  if [ "${DRY:-0}" = 1 ]; then trocken "$ENV_FILE: $1=$2"; return; fi
  if grep -q "^$1=" "$ENV_FILE"; then sed -i.bak "s|^$1=.*|$1=$2|" "$ENV_FILE" && rm -f "$ENV_FILE.bak"
  else echo "$1=$2" >> "$ENV_FILE"; fi
}

neuer_schluessel() { head -c 32 /dev/urandom | base64 | tr -d '\n'; } # Schlüssel der Mailserver-Passwörter

secret_namen() { # Namen der Swarm-Secrets des Stacks (STACK): aus .env, sonst <STACK>_<Zweck>
  export DB_PASSWORD_SECRET="${DB_PASSWORD_SECRET:-${STACK}_db_password}"
  export ENCRYPTION_KEY_SECRET="${ENCRYPTION_KEY_SECRET:-${STACK}_encryption_key}"
  export WEBSITE_KEY_SECRET="${WEBSITE_KEY_SECRET:-${STACK}_website_key}"
  export TURNSTILE_SECRET_SECRET="${TURNSTILE_SECRET_SECRET:-${STACK}_turnstile_secret}"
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
# Rückweg-Sperre: Abbilder vor der Kundentrennung kennen die Tabelle mandant_mitglieder nicht (am Programm selbst
# geprüft, damit es auch für schon veröffentlichte Abbilder gilt) und schickten jeden Newsletter an alle Kunden.
trennt_kunden() { # ABBILD -> 0: trennt, 1: trennt nicht; nicht prüfbar: Abbruch
  local cid tmp rc=0
  cid="$(docker create "$1")" || cid=""
  [ -n "$cid" ] || fail "Rückweg abgebrochen: Abbild $1 nicht prüfbar (Meldung von Docker oben)"
  tmp="$(mktemp -d)"
  if docker cp "$cid:/usr/local/bin/newsletter" "$tmp/programm" >/dev/null; then grep -q mandant_mitglieder "$tmp/programm" || rc=1
  else rc=2; fi
  docker rm "$cid" >/dev/null 2>&1 || true
  rm -rf "$tmp"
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
