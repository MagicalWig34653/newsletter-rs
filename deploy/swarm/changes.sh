# shellcheck shell=bash
# shellcheck disable=SC2034  # the caller reads NEU_PLAIN and NEU_STUFE
# "What's new" for update.sh of both paths: the change list (CHANGELOG_PFAD) from the new and the running image.
# Sourced by lib.sh (needs its step, hinweis, ui_mode, colors).

# Change list: only entries the running image does not know yet. Levels follow the heading above them:
# "Breaking" red, "Handgriffe"/"Migration" yellow, everything else (Neu, Geändert, Behoben) green. An entry is a "- "
# line
# including its continuation lines; it counts as known if its first line is in the old CHANGELOG.
NEU_PLAIN="" NEU_STUFE=""
neu_filtern() { # OLDFILE NEWFILE WIDTH -> lines "LEVEL<TAB>TEXT" (K heading, B, H, N)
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

was_ist_neu() { # show the list (line mode) or keep it for the confirmation dialog (NEU_PLAIN)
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
