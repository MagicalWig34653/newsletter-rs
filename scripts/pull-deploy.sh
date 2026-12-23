#!/usr/bin/env bash
# Holt die aktuellen Betriebsdateien (Branch deploy bzw. ein Release-Stand deploy-*), ohne Geschichte, gleicht lokale
# Änderungen ab und hält den Git-Ordner klein. update.sh ruft das selbst auf.
#
# Lokale Änderungen: wie im neuen Stand = übernommen; ohne Widerspruch = bleiben; Widerspruch = Abbruch vor jeder
# Änderung. .env, Override-Dateien, backups/ und Daten werden nie angefasst.
# Verkleinert wird nur ein Betriebs-Checkout ohne eigene Commits, Stashes, Worktrees oder weitere Remotes.
#
# Aufruf: scripts/pull-deploy.sh [Optionen]
#   --dry-run        nur zeigen, was sich ändern würde
#   --tag NAME       Release-Stand statt Branch deploy (z. B. deploy-1.2.3)
#   --shrink-only    nichts holen oder wechseln, nur den Git-Ordner verkleinern
#   --dir ORDNER     Projektordner (Standard: eine Ebene über diesem Skript)
#   --report-change  Exit 10, wenn sich Betriebsdateien geändert haben (für update.sh)
#
# Self-contained on purpose: this file is the shared template for the other server projects (no project names in it).
set -euo pipefail
BRANCH=deploy
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
TAG="" DRY=0 SHRINK_ONLY=0 REPORT=0
while [ $# -gt 0 ]; do
  case "$1" in
    --dry-run) DRY=1; shift ;;
    --tag) TAG="${2:?Wert fehlt für --tag}"; shift 2 ;;
    --shrink-only) SHRINK_ONLY=1; shift ;;
    --dir) ROOT="${2:?Wert fehlt für --dir}"; shift 2 ;;
    --report-change) REPORT=1; shift ;;
    -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "${BASH_SOURCE[0]}" | sed '/^# Self-contained/,$d; s/^# \{0,1\}//'; exit 0 ;;
    *) echo "Fehler: unbekannte Option $1 (--help)" >&2; exit 1 ;;
  esac
done

say() { printf '    %s\n' "$*"; }
die() { printf 'Fehler: %s\n' "$*" >&2; exit 1; }
export GIT_TERMINAL_PROMPT=0 GIT_OPTIONAL_LOCKS=0 # never ask, never rewrite the index just to look at it
repo() { git -C "$ROOT" -c core.quotePath=false -c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 "$@"; }
has_ref() { repo rev-parse -q --verify "$1" >/dev/null 2>&1; }

# Never end silently: update.sh would carry on with old files while looking as if it had fetched.
if [ ! -e "$ROOT/.git" ]; then
  say "Hinweis: $ROOT ist kein Git-Ordner: keine neuen Betriebsdateien geholt."
  exit 0
fi
if ! why="$(repo rev-parse --git-dir 2>&1)"; then
  die "Git kann $ROOT nicht lesen, keine neuen Betriebsdateien geholt, nichts geändert.
      ${why//$'\n'/$'\n'      }
    Meist gehört der Ordner einem anderen Benutzer: als dieser Benutzer ausführen, oder freigeben mit
    git config --global --add safe.directory $ROOT
    Mit den vorhandenen Dateien weiter: update.sh --no-fetch"
fi

# ---------------------------------------------------------------- is this an operations checkout?
# Only the branch deploy or a release state deploy-*, and nothing that looks like source code.
operations_checkout() {
  local marker
  for marker in Cargo.toml package.json go.mod pyproject.toml Package.swift src target node_modules; do
    [ ! -e "$ROOT/$marker" ] || return 1
  done
  [ "$(repo symbolic-ref -q --short HEAD || true)" = "$BRANCH" ] ||
    [ -n "$(repo tag --points-at HEAD --list "$BRANCH-*")" ]
}
if ! operations_checkout; then
  say "Hinweis: $ROOT ist kein Betriebs-Checkout (Branch $BRANCH oder Release-Stand $BRANCH-*): nichts geholt, nichts verkleinert."
  exit 0
fi

GIT_DIR_PATH="$(cd "$ROOT" && cd "$(git rev-parse --git-dir)" && pwd)"
TMP="$(mktemp -d)"
SAVED="$GIT_DIR_PATH/deploy-sync-saved"
RESTORE=0
cleanup() {
  local rc=$? f
  if [ "$RESTORE" = 1 ]; then # aborted while switching: put the operator's files back
    for f in ${TOUCHED[@]+"${TOUCHED[@]}"}; do
      [ -e "$SAVED/$f" ] || [ -L "$SAVED/$f" ] || continue
      mkdir -p "$(dirname "$ROOT/$f")"; rm -f "${ROOT:?}/$f"; cp -pP "$SAVED/$f" "$ROOT/$f"
    done
    printf 'Abgebrochen. Die lokalen Dateien sind zurückgelegt (Kopie in %s).\n' "$SAVED" >&2
  fi
  rm -rf "$TMP"
  exit "$rc"
}
trap cleanup EXIT

URL="$(repo remote get-url origin 2>/dev/null)" || die "kein Remote origin in $ROOT"
unreachable() {
  die "GitHub ist nicht erreichbar ($URL). Nichts geändert. Später erneut versuchen; update.sh --no-fetch arbeitet mit den vorhandenen Dateien."
}
REMOTE_REFS="$(repo ls-remote origin 2>/dev/null)" || unreachable
on_remote() { grep -q "^$1[[:space:]]" <<<"$REMOTE_REFS"; }

# ---------------------------------------------------------------- what would keep the history (checked before fetching)
BLOCKERS=()
find_blockers() {
  local ref sha tag_sha known=()
  ! has_ref refs/stash || BLOCKERS+=("Stash (git stash list)")
  [ "$(repo worktree list --porcelain | grep -c '^worktree ')" -le 1 ] || BLOCKERS+=("weiterer Worktree (git worktree list)")
  [ -z "$(repo remote | grep -vx origin || true)" ] || BLOCKERS+=("weiteres Remote (git remote)")
  # Everything GitHub has: remote-tracking refs and the tags it still lists.
  while read -r ref; do known+=("$ref"); done < <(repo for-each-ref --format='%(refname)' refs/remotes)
  while read -r tag_sha ref; do
    ! on_remote "$tag_sha" || known+=("$ref")
  done < <(repo for-each-ref --format='%(objectname) %(refname)' refs/tags)
  while read -r sha ref; do
    [ "$ref" != "refs/heads/$BRANCH" ] || continue
    ! on_remote "$sha" || continue
    [ -z "$(repo rev-list -n 1 "$ref" --not ${known[@]+"${known[@]}"} -- 2>/dev/null || echo unknown)" ] ||
      case "$ref" in
        refs/heads/*) BLOCKERS+=("eigene Commits im Branch ${ref#refs/heads/}") ;;
        *) BLOCKERS+=("eigene Commits am Tag ${ref#refs/tags/}") ;;
      esac
  done < <(repo for-each-ref --format='%(objectname) %(refname)' refs/heads refs/tags)
}
find_blockers
CAN_SHRINK=0
[ ! -f "$ROOT/.env" ] || [ "${#BLOCKERS[@]}" != 0 ] || CAN_SHRINK=1
# A full clone that is kept stays full; everything else is fetched without history.
DEPTH=()
[ "$CAN_SHRINK" = 0 ] && [ "$(repo rev-parse --is-shallow-repository)" = false ] || DEPTH=(--depth 1)

git_size() { du -sk "$GIT_DIR_PATH" | cut -f1; }
human() { if [ "$1" -lt 1024 ]; then echo "$1 KB"; else echo "$(($1 / 1024)) MB"; fi; }

# ---------------------------------------------------------------- fetch and compare (nothing in the folder changes)
CHANGED=0 TOUCHED=() TAKE=() MERGED=() CONFLICTS=()
OLD="$(repo rev-parse HEAD)" NEW=""
NEW="$OLD"

entry() { repo ls-tree "$1" -- "$2" | awk '{print $1" "$3}'; } # "mode sha" of a path in a commit, empty if absent
local_entry() { # the same for the file in the folder
  local path="$ROOT/$1"
  if [ -L "$path" ]; then printf '120000 %s' "$(printf '%s' "$(readlink "$path")" | repo hash-object --stdin)"
  elif [ -f "$path" ]; then
    if [ -x "$path" ]; then printf '100755 '; else printf '100644 '; fi
    repo hash-object --path="$1" "$path"
  elif [ -e "$path" ]; then printf 'directory'
  fi
}
compare_file() { # PATH: sorts a locally touched file into TAKE, MERGED or CONFLICTS
  local f="$1" base theirs ours mode
  base="$(entry "$OLD" "$f")"; theirs="$(entry "$NEW" "$f")"
  # A staged version that differs from the file would silently be dropped from the index.
  if ! repo diff --cached --quiet -- "$f" 2>/dev/null && ! repo diff --quiet -- "$f" 2>/dev/null; then
    CONFLICTS+=("$f (vorgemerkt und danach noch einmal geändert)")
    return 0
  fi
  [ "$base" != "$theirs" ] || return 0 # upstream left it alone: the local change simply stays
  ours="$(local_entry "$f")"
  if [ "$ours" = "$theirs" ]; then TAKE+=("$f")
  elif [ -z "$base" ] || [ -z "$ours" ] || [ -z "$theirs" ] || [ "$ours" = directory ] ||
    [[ "$base $ours $theirs" == *120000* ]]; then CONFLICTS+=("$f")
  else
    if [ "${ours%% *}" = "${base%% *}" ]; then mode="${theirs%% *}"
    elif [ "${theirs%% *}" = "${base%% *}" ]; then mode="${ours%% *}"
    else mode="${ours%% *}"; fi
    mkdir -p "$TMP/merged/$(dirname "$f")"
    repo cat-file blob "${base#* }" >"$TMP/base"
    repo cat-file blob "${theirs#* }" >"$TMP/theirs"
    cp "$ROOT/$f" "$TMP/merged/$f"
    if [ "${ours#* }" = "${base#* }" ]; then cp "$TMP/theirs" "$TMP/merged/$f"
    elif [ "${ours#* }" != "${theirs#* }" ] && ! git merge-file -q "$TMP/merged/$f" "$TMP/base" "$TMP/theirs" 2>/dev/null; then
      CONFLICTS+=("$f"); return 0
    fi
    if [ "$mode" = 100755 ]; then chmod +x "$TMP/merged/$f"; else chmod -x "$TMP/merged/$f"; fi
    MERGED+=("$f")
  fi
}

[ "$SHRINK_ONLY" = 0 ] || say "Die Betriebsdateien bleiben, wie sie sind (kein neuer Release-Stand zu holen)."
if [ "$SHRINK_ONLY" = 0 ]; then
  WANT="refs/heads/$BRANCH"
  [ -z "$TAG" ] || WANT="refs/tags/$TAG"
  if ! grep -q "[[:space:]]$WANT\$" <<<"$REMOTE_REFS"; then
    [ -n "$TAG" ] || die "GitHub hat keinen Branch $BRANCH ($URL). Nichts geändert."
    say "Kein Skriptstand $TAG (Release von früher): die Betriebsdateien bleiben, wie sie sind."
    SHRINK_ONLY=1
  fi
fi

if [ "$SHRINK_ONLY" = 0 ]; then
  # Look at the new state in a throwaway repository first; the folder's own one stays as it is until all is clear.
  git init -q --bare "$TMP/look"
  look() { git -C "$TMP/look" -c http.lowSpeedLimit=1000 -c http.lowSpeedTime=30 "$@"; }
  LOOK_URL="$URL"
  [[ "$URL" == /* || "$URL" == *:* ]] || LOOK_URL="$ROOT/$URL"
  look fetch -q --depth 1 --no-tags "$LOOK_URL" "$WANT" 2>/dev/null || unreachable
  NEW="$(look rev-parse 'FETCH_HEAD^{commit}')"

  # Own commits on the local branch would be lost by moving it.
  if [ -z "$TAG" ] && has_ref "refs/heads/$BRANCH"; then
    mine="$(repo rev-parse "refs/heads/$BRANCH")"
    if [ "$mine" != "$NEW" ] &&
      ! { has_ref "refs/remotes/origin/$BRANCH" && repo merge-base --is-ancestor "$mine" "refs/remotes/origin/$BRANCH"; }; then
      # A shallow fetch cuts the connection: load the history of this branch alone (small) and look again.
      look fetch -q --depth 2147483647 --no-tags "$LOOK_URL" "$WANT" 2>/dev/null || unreachable
      look merge-base --is-ancestor "$mine" "$NEW" 2>/dev/null ||
        die "Der Branch $BRANCH hat eigene Commits auf diesem Server. Nichts geändert: erst als Pull Request zurückgeben (git log in $ROOT)."
    fi
  fi

  export GIT_ALTERNATE_OBJECT_DIRECTORIES="$TMP/look/objects"
  if [ "$NEW" != "$OLD" ] && ! repo diff --quiet "$OLD" "$NEW" --; then
    CHANGED=1
    say "Neu bei den Betriebsdateien${TAG:+ ($TAG)}:"
    repo diff --name-status --no-renames "$OLD" "$NEW" -- |
      awk -F'\t' '{ w = $1 == "A" ? "neu     " : $1 == "D" ? "entfällt" : "geändert"; print "      " w "  " $2 }'
    [ -z "$(repo ls-files -u)" ] || die "Im Ordner $ROOT läuft ein unfertiges Zusammenführen (git status). Nichts geändert."
    while IFS= read -r f; do compare_file "$f"; done < <(
      { repo diff --name-only --no-renames HEAD --; repo diff --cached --name-only --no-renames; } | sort -u)
    # Files the new state adds where an untracked one already sits (also ignored ones: git would overwrite those).
    while IFS= read -r f; do
      [ -e "$ROOT/$f" ] || [ -L "$ROOT/$f" ] || continue
      ! repo ls-files --error-unmatch -- "$f" >/dev/null 2>&1 || continue
      if [ "$(local_entry "$f")" = "$(entry "$NEW" "$f")" ]; then TAKE+=("$f"); else CONFLICTS+=("$f (eigene Datei)"); fi
    done < <(repo diff --name-only --no-renames --diff-filter=A "$OLD" "$NEW" --)
    if [ "${#CONFLICTS[@]}" != 0 ]; then
      printf 'Fehler: Lokale Änderungen widersprechen dem neuen Stand. Nichts geändert.\n' >&2
      printf '      %s\n' "${CONFLICTS[@]}" >&2
      printf '    Änderung wegsichern (oder als Pull Request zurückgeben), zurücknehmen mit git checkout -- DATEI, dann erneut.\n' >&2
      exit 1
    fi
  else
    say "Betriebsdateien sind aktuell."
  fi
  unset GIT_ALTERNATE_OBJECT_DIRECTORIES
fi

if [ "$DRY" = 1 ]; then
  [ "${#MERGED[@]}" = 0 ] || say "Würde mit dem neuen Stand zusammengeführt: ${MERGED[*]}"
  [ "$CAN_SHRINK" = 0 ] || [ "$(repo rev-list --count --all)" = 1 ] ||
    say "Git-Ordner würde verkleinert (jetzt $(human "$(git_size)"))."
  exit 0
fi

# ---------------------------------------------------------------- apply
fetch_into_folder() { repo fetch -q ${DEPTH[@]+"${DEPTH[@]}"} --no-tags origin "$1" || unreachable; }
if [ "$SHRINK_ONLY" = 0 ]; then
  repo config --replace-all remote.origin.fetch "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH" # plain git pull stays small
  if [ -z "$TAG" ]; then fetch_into_folder "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH"; TARGET="refs/remotes/origin/$BRANCH"
  else fetch_into_folder "+refs/tags/$TAG:refs/tags/$TAG"; TARGET="refs/tags/$TAG"; fi
  [ "$(repo rev-parse "$TARGET^{commit}")" = "$NEW" ] || die "Der Stand auf GitHub hat sich gerade geändert. Bitte erneut ausführen."

  if [ "$NEW" != "$OLD" ]; then
    [ ! -e "$SAVED" ] || die "In $SAVED liegen Kopien eines abgebrochenen Laufs: prüfen, dann den Ordner löschen."
    TOUCHED=(${TAKE[@]+"${TAKE[@]}"} ${MERGED[@]+"${MERGED[@]}"})
    for f in ${TOUCHED[@]+"${TOUCHED[@]}"}; do
      [ -e "$ROOT/$f" ] || [ -L "$ROOT/$f" ] || continue
      mkdir -p "$SAVED/$(dirname "$f")"; cp -pP "$ROOT/$f" "$SAVED/$f"
    done
    RESTORE=1
    for f in ${TOUCHED[@]+"${TOUCHED[@]}"}; do
      if [ -n "$(entry "$OLD" "$f")" ]; then repo checkout -q HEAD -- "$f"
      else repo rm -q --cached --ignore-unmatch -- "$f"; rm -f "${ROOT:?}/$f"; fi
    done
    if [ -n "$TAG" ]; then repo checkout -q --detach "$NEW" || die "Wechsel auf $TAG nicht möglich (git status in $ROOT)"
    elif has_ref "refs/heads/$BRANCH"; then
      { repo checkout -q "$BRANCH" && repo reset -q --keep "$NEW"; } || die "Branch $BRANCH nicht aktualisiert (git status in $ROOT)"
    else repo checkout -q -b "$BRANCH" "$NEW" || die "Branch $BRANCH nicht angelegt (git status in $ROOT)"; fi
    for f in ${MERGED[@]+"${MERGED[@]}"}; do
      mkdir -p "$(dirname "$ROOT/$f")"; rm -f "${ROOT:?}/$f"; cp -p "$TMP/merged/$f" "$ROOT/$f"
    done
    RESTORE=0
    rm -rf "$SAVED"
    say "Betriebsdateien aktualisiert."
  elif [ -z "$TAG" ] && [ "$(repo symbolic-ref -q --short HEAD || true)" != "$BRANCH" ]; then
    repo checkout -q -B "$BRANCH" "$NEW" # same content, back from a release state to the branch
  fi
fi

local_changes="$(repo diff --name-only HEAD -- | tr '\n' ' ')"
[ -z "$local_changes" ] || say "Lokale Änderungen bleiben: ${local_changes% }"

# ---------------------------------------------------------------- shrink the git folder
keep_tag() { repo tag --points-at HEAD --list "$BRANCH-*" | head -n 1; }
needs_shrink() {
  local tag; tag="$(keep_tag)"
  [ "$CHANGED" = 1 ] || [ "$(repo rev-list --count --all)" -gt 2 ] ||
    [ -n "$(repo for-each-ref --format='%(refname)' refs/heads refs/remotes refs/tags |
      grep -vxE "refs/heads/$BRANCH|refs/remotes/origin/$BRANCH|refs/tags/${tag:-none}" || true)" ]
}
shrink() {
  local before tag ref
  before="$(git_size)"; tag="$(keep_tag)"
  repo config --replace-all remote.origin.fetch "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH"
  # Local branches that GitHub has (checked above) and everything fetched along hold the whole history.
  repo for-each-ref --format='delete %(refname)' refs/heads refs/remotes refs/tags |
    grep -vxE "delete (refs/heads/$BRANCH|refs/tags/${tag:-none})" | repo update-ref --no-deref --stdin
  repo fetch -q --depth 1 --no-tags origin "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH" || unreachable
  ref="$(repo symbolic-ref -q HEAD || true)"
  [ -n "$ref" ] || repo update-ref "refs/heads/$BRANCH" "refs/remotes/origin/$BRANCH"
  rm -f "$GIT_DIR_PATH/ORIG_HEAD" "$GIT_DIR_PATH/FETCH_HEAD"
  repo reflog expire --expire=now --all
  repo gc -q --prune=now
  say "Git-Ordner verkleinert: vorher $(human "$before"), nachher $(human "$(git_size)")."
}
if [ -f "$ROOT/.env" ] && needs_shrink; then
  if [ "$CAN_SHRINK" = 1 ]; then shrink
  else
    say "Git-Ordner nicht verkleinert ($(human "$(git_size)")), gefunden:"
    printf '      %s\n' "${BLOCKERS[@]}"
  fi
fi

# A plain "git pull" (never needed) fetches what is checked out. On a release state that is its own tag: the release
# commit lies beside the branch, so pulling the branch there would report diverged branches.
release="$(keep_tag)"
if [ -n "$release" ] && [ -z "$(repo symbolic-ref -q HEAD || true)" ]; then
  repo config --replace-all remote.origin.fetch "+refs/tags/$release:refs/tags/$release"
else
  repo config --replace-all remote.origin.fetch "+refs/heads/$BRANCH:refs/remotes/origin/$BRANCH"
fi

[ "$REPORT" = 0 ] || [ "$(repo rev-parse HEAD)" = "$OLD" ] || exit 10
