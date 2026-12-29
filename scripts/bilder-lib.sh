# shellcheck shell=bash
# Shared helpers of the recording scripts (bilder-setup.sh, bilder-swarm.sh): a tmux window like the operator's
# terminal, read every screen as colored text and render it as PNG (light and dark).
# Expects: ROOT, TMP, P (project folder), SESSION, OUT; loaded with `source`.

abbilder_bauen() { # IMAGE NAME: two states from one image, sha-aaaaaaa (old) and sha-bbbbbbb (new, with a Breaking entry)
  local d="$TMP/build"
  mkdir -p "$d/a" "$d/b"
  cp "$ROOT/scripts/fixtures/changelog-alt.md" "$d/a/CHANGELOG.md"
  cp "$ROOT/scripts/fixtures/changelog-neu.md" "$d/b/CHANGELOG.md"
  printf 'FROM %s\nCOPY CHANGELOG.md /usr/share/newsletter/CHANGELOG.md\n' "$1" | docker build -q -t "$2:sha-aaaaaaa" -f - "$d/a" >/dev/null
  printf 'FROM %s\nCOPY CHANGELOG.md /usr/share/newsletter/CHANGELOG.md\n' "$1" | docker build -q -t "$2:sha-bbbbbbb" -f - "$d/b" >/dev/null
}

fenster() { # LINES [ENVIRONMENT]: new tmux window in the project folder
  tmux kill-session -t "$SESSION" 2>/dev/null || true
  tmux new-session -d -s "$SESSION" -x 100 -y "${1:-24}" -c "$P" "bash --norc"
  sleep 0.5
  # shellcheck disable=SC2016
  tmux send-keys -t "$SESSION" 'PS1="$ "; export NEWSLETTER_NO_PULL=1 TERM=xterm-256color PATH=/opt/homebrew/bin:$PATH' Enter
  [ -z "${2:-}" ] || tmux send-keys -t "$SESSION" "$2" Enter
  tmux send-keys -t "$SESSION" 'clear' Enter
  sleep 0.3
  tmux clear-history -t "$SESSION" # the preparation lines do not belong in the picture
}
tippe() { tmux send-keys -t "$SESSION" -l "$1"; }
taste() { tmux send-keys -t "$SESSION" "$@"; }
warte() { # TEXT [SECONDS]: waits until the text is in the window
  local i
  for ((i = 0; i < ${2:-60} * 4; i++)); do
    tmux capture-pane -p -t "$SESSION" | grep -qF -- "$1" && { sleep 0.4; return 0; }
    sleep 0.25
  done
  echo "Fenster zeigt '$1' nicht:" >&2; tmux capture-pane -p -t "$SESSION" >&2; return 1
}
schuss() { # NAME TITLE [HISTORY_LINES]: window content (with HISTORY_LINES also the last lines before) light/dark
  local verlauf=()
  [ -z "${3:-}" ] || verlauf=(-S "-$3")
  tmux capture-pane -e -N -p "${verlauf[@]}" -t "$SESSION" | sed -e :a -e '/^\n*$/{$d;N;ba' -e '}' > "$TMP/ans/$1.ans"
  for m in hell dunkel; do
    python3 "$ROOT/scripts/ansi-zu-html.py" "$TMP/ans/$1.ans" "$TMP/ans/$1-$m.html" "$m" "${2:-Terminal}"
  done
  echo "$1"
}
rendern() { # all recordings from $TMP/ans to $OUT
  local args=() f n m b
  for f in "$TMP"/ans/*-hell.html "$TMP"/ans/*-dunkel.html; do
    n=$(basename "$f" .html); m=${n##*-}; b=${n%-*}
    args+=("$f" "$OUT/$b-$m.png")
  done
  node "$ROOT/scripts/html-zu-png.mjs" "${args[@]}"
}
mailpit_bild() { # API NAME RECIPIENT SUBJECT-PART: the mail in the Mailpit UI as PNG, light and dark, to $OUT
  node "$ROOT/scripts/mailpit-bild.mjs" "$1" "$OUT/$2" "$3" "$4"
}
