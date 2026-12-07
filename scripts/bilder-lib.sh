# shellcheck shell=bash
# Gemeinsame Hilfen der Aufnahme-Skripte (bilder-setup.sh, bilder-swarm.sh): ein tmux-Fenster wie am Terminal des
# Betreibers, jede Maske als Text mit Farben lesen und als PNG rendern (hell und dunkel).
# Erwartet: ROOT, TMP, P (Projektordner), SESSION, OUT; wird mit `source` geladen.

abbilder_bauen() { # ABBILD NAME: aus einem Abbild zwei Stände sha-aaaaaaa (alt) und sha-bbbbbbb (neu, mit Breaking-Eintrag)
  local d="$TMP/build"
  mkdir -p "$d/a" "$d/b"
  cp "$ROOT/scripts/fixtures/changelog-alt.md" "$d/a/CHANGELOG.md"
  cp "$ROOT/scripts/fixtures/changelog-neu.md" "$d/b/CHANGELOG.md"
  printf 'FROM %s\nCOPY CHANGELOG.md /usr/share/newsletter/CHANGELOG.md\n' "$1" | docker build -q -t "$2:sha-aaaaaaa" -f - "$d/a" >/dev/null
  printf 'FROM %s\nCOPY CHANGELOG.md /usr/share/newsletter/CHANGELOG.md\n' "$1" | docker build -q -t "$2:sha-bbbbbbb" -f - "$d/b" >/dev/null
}

fenster() { # ZEILEN [UMGEBUNG]: neues tmux-Fenster im Projektordner
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  tmux new-session -d -s "$SESSION" -x 100 -y "${1:-24}" -c "$P" "bash --norc"
  sleep 0.5
  # shellcheck disable=SC2016
  tmux send-keys -t "$SESSION" 'PS1="$ "; export NEWSLETTER_NO_PULL=1 TERM=xterm-256color PATH=/opt/homebrew/bin:$PATH' Enter
  [ -z "${2:-}" ] || tmux send-keys -t "$SESSION" "$2" Enter
  tmux send-keys -t "$SESSION" 'clear' Enter
  sleep 0.5
  tmux clear-history -t "$SESSION"
}
runter() { # N: N Einträge tiefer und wählen (whiptail verschluckt Tasten, die zu dicht kommen)
  local i
  for ((i = 0; i < $1; i++)); do taste Down; sleep 0.15; done
  sleep 0.2; taste Enter
}
zurueck() { sleep 0.2; taste Tab; sleep 0.2; taste Tab; sleep 0.2; taste Enter; } # zweiter Knopf eines Menüs
tippe() { tmux send-keys -t "$SESSION" -l "$1"; }
taste() { tmux send-keys -t "$SESSION" "$@"; }
warte() { # TEXT [SEKUNDEN]: wartet, bis der Text im Fenster steht
  local i
  for ((i = 0; i < ${2:-60} * 4; i++)); do
    tmux capture-pane -p -t "$SESSION" | grep -qF -- "$1" && { sleep 0.4; return 0; }
    sleep 0.25
  done
  echo "Fenster zeigt '$1' nicht:" >&2; tmux capture-pane -p -t "$SESSION" >&2; return 1
}
schuss() { # NAME TITEL [ZEILEN_VERLAUF]: Fensterinhalt (bei ZEILEN_VERLAUF auch die letzten Zeilen davor) als hell/dunkel
  local verlauf=()
  [ -z "${3:-}" ] || verlauf=(-S "-$3")
  tmux capture-pane -e -N -p "${verlauf[@]}" -t "$SESSION" | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' > "$TMP/ans/$1.ans"
  for m in hell dunkel; do
    python3 "$ROOT/scripts/ansi-zu-html.py" "$TMP/ans/$1.ans" "$TMP/ans/$1-$m.html" "$m" "${2:-Terminal}"
  done
  echo "$1"
}
rendern() { # alle Aufnahmen aus $TMP/ans nach $OUT
  local args=() f n m b
  for f in "$TMP"/ans/*-hell.html "$TMP"/ans/*-dunkel.html; do
    n=$(basename "$f" .html); m=${n##*-}; b=${n%-*}
    args+=("$f" "$OUT/$b-$m.png")
  done
  node "$ROOT/scripts/html-zu-png.mjs" "${args[@]}"
}
mailpit_bild() { # API NAME EMPFAENGER BETREFF-TEIL: die Mail in der Mailpit-Oberfläche als PNG hell und dunkel nach $OUT
  node "$ROOT/scripts/mailpit-bild.mjs" "$1" "$OUT/$2" "$3" "$4"
}
