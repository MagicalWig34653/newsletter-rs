#!/usr/bin/env bash
# End-to-end test of deploy/common: real git repositories in a throwaway folder, no network, no Docker.
#   scripts/test-deploy-common.sh            (SH=bash runs the library under bash instead of sh)
# Helpers and variables are used inside eval strings.
# shellcheck disable=SC2015,SC2016,SC2034,SC2317,SC2329
set -u
REPO="$(cd "$(dirname "$0")/.." && pwd)"
COMMON="$REPO/deploy/common"
SH="${SH:-sh}"
T="$(mktemp -d)"
trap 'rm -rf "${T:?}"' EXIT
export GIT_AUTHOR_NAME=test GIT_AUTHOR_EMAIL=test@example.test GIT_COMMITTER_NAME=test GIT_COMMITTER_EMAIL=test@example.test
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_SYSTEM=/dev/null
failed=0
ok() { printf 'ok   %s\n' "$1"; }
bad() { printf 'FAIL %s\n' "$1"; failed=1; [ ! -f "$T/out" ] || sed 's/^/     | /' "$T/out"; }
check() { local name="$1"; shift; if "$@"; then ok "$name"; else bad "$name"; fi; }
says() { grep -qF -- "$1" "$T/out"; }
is() { [ "$(cat "$1")" = "$2" ]; }
commits() { git -C "$1" rev-list --count HEAD; }

# publisher: branch deploy with an operating script, plus a main branch and a tag that servers must not keep
publish() { # FILE CONTENT MESSAGE
  mkdir -p "$(dirname "$T/pub/$1")"
  printf '%s\n' "$2" >"$T/pub/$1"
  git -C "$T/pub" add -A && git -C "$T/pub" commit -qm "$3" && git -C "$T/pub" push -q origin deploy
}
new_origin() {
  rm -rf "${T:?}/origin.git" "${T:?}/pub"
  git init -q --bare "$T/origin.git"
  git clone -q "$T/origin.git" "$T/pub" 2>/dev/null
  git -C "$T/pub" checkout -qb main
  echo source >"$T/pub/source.txt"
  git -C "$T/pub" add -A && git -C "$T/pub" commit -qm "main source" && git -C "$T/pub" tag v1 && git -C "$T/pub" push -q origin main v1
  git -C "$T/pub" checkout -q --orphan deploy && git -C "$T/pub" rm -rqf .
  cat >"$T/pub/update.sh" <<'S'
#!/bin/sh
set -eu
ROOT=$(cd "$(dirname "$0")" && pwd)
. "$ROOT/deploy/common/deploy-common.sh"
parse() {
    while [ $# -gt 0 ]; do
        dc_option "$@"
        [ "$DC_SHIFT" -gt 0 ] || dc_fail "unbekannte Option $1"
        shift "$DC_SHIFT"
    done
    dc_check_options
}
main() {
    parse "$@"
    dc_refresh "$ROOT"
    dc_restart_if_changed "$0" "$@"
    echo "run tag=${DC_TAG:-latest} restarted=${DEPLOY_COMMON_RESTARTED:-0} version=1"
}
main "$@"
S
  chmod +x "$T/pub/update.sh"
  mkdir -p "$T/pub/deploy/common" && cp "$COMMON/deploy-common.sh" "$T/pub/deploy/common/"
  printf '.env\nbackups/\n' >"$T/pub/.gitignore"
  publish settings.conf "$(printf 'a=1\nb=2\nc=3\nd=4\ne=5\nf=6\ng=7')" "first state"
}
server() { # [full]  -> $T/srv
  rm -rf "${T:?}/srv"
  if [ "${1:-}" = full ]; then
    git clone -q "file://$T/origin.git" "$T/srv" && git -C "$T/srv" checkout -q deploy
  else
    git clone -q --depth 1 --branch deploy "file://$T/origin.git" "$T/srv"
  fi
  mkdir -p "$T/srv/backups" && echo secret >"$T/srv/.env" && echo dump >"$T/srv/backups/db.sql"
}
update() { $SH "$T/srv/update.sh" "$@" >"$T/out" 2>&1; }
data_intact() { is "$T/srv/.env" secret && is "$T/srv/backups/db.sql" dump; }
v2() { publish settings.conf "$(printf 'a=1\nb=2\nc=3\nd=4\ne=5\nf=6\ng=70')" "second state"; }
edit() { sed "$1" "$2" >"$T/x" && cat "$T/x" >"$2"; }

new_origin; server
check "fresh clone: nothing to fetch" eval 'update && says "Betriebsdateien sind aktuell" && says "version=1"'

v2
check "update from today's state" eval 'update --yes && is "$T/srv/settings.conf" "$(cat "$T/pub/settings.conf")" && says settings.conf && data_intact'
check "git folder holds one state" eval '[ "$(commits "$T/srv")" = 1 ]'
check "second run is quiet" eval 'update && says "Betriebsdateien sind aktuell" && ! says "nicht verkleinert"'

new_origin; server full; v2
check "full old clone is shrunk" eval 'update && says "Git-Ordner:" && says "->" && [ "$(commits "$T/srv")" = 1 ] && [ -z "$(git -C "$T/srv" tag)" ] && ! git -C "$T/srv" rev-parse -q --verify origin/main >/dev/null && data_intact'

new_origin; server; v2
cp "$T/pub/settings.conf" "$T/srv/settings.conf"
check "local change equal to remote is taken over" eval 'update && says "Schon wie im neuen Stand" && [ -z "$(git -C "$T/srv" status --porcelain --untracked-files=no)" ]'

new_origin; server; v2
edit 's/^a=1$/a=100/' "$T/srv/settings.conf"
check "local change without conflict is kept" eval 'update && grep -qx a=100 "$T/srv/settings.conf" && grep -qx g=70 "$T/srv/settings.conf"'
check "previous local file is saved" eval 'grep -qx a=100 "$T"/srv/backups/local-changes-*/settings.conf'

new_origin; server; v2
echo mine >>"$T/srv/.gitignore"
check "local change in an untouched file is kept" eval 'update && grep -qx mine "$T/srv/.gitignore"'

new_origin; server; v2
edit 's/^g=7$/g=999/' "$T/srv/settings.conf"
before="$(git -C "$T/srv" rev-parse HEAD)"
check "conflict stops and names the file" eval '! update && says settings.conf && says "Nichts geändert"'
check "conflict changes nothing" eval 'grep -qx g=999 "$T/srv/settings.conf" && [ "$(git -C "$T/srv" rev-parse HEAD)" = "$before" ] && ! says "version=1"'

new_origin; server
echo untracked >"$T/srv/new.txt"; publish new.txt upstream "adds a file"
check "untracked file in the way is a conflict" eval '! update && says new.txt && is "$T/srv/new.txt" untracked'

new_origin; publish old.txt old "adds a file"; server
rm "${T:?}/srv/old.txt"; git -C "$T/pub" rm -q old.txt; git -C "$T/pub" commit -qm "drops it"; git -C "$T/pub" push -q origin deploy
check "file deleted here and upstream" eval 'update && [ ! -e "$T/srv/old.txt" ]'

new_origin; server full; v2
echo local >"$T/srv/own.txt"; git -C "$T/srv" add own.txt; git -C "$T/srv" commit -qm "own work"
check "own commit stops the run" eval '! update && says "own work" && says "Nichts geändert" && is "$T/srv/own.txt" local && [ "$(commits "$T/srv")" -ge 2 ] && git -C "$T/srv" rev-parse -q --verify origin/main >/dev/null'

new_origin; server full; v2
echo stashed >>"$T/srv/.gitignore"; git -C "$T/srv" stash push -q
check "stash: updated but not shrunk" eval 'update && says "nicht verkleinert" && says Stash && [ -n "$(git -C "$T/srv" stash list)" ] && git -C "$T/srv" rev-parse -q --verify origin/main >/dev/null && grep -qx g=70 "$T/srv/settings.conf"'

new_origin; server full; v2
git -C "$T/srv" worktree add -q --detach "$T/wt" >/dev/null
check "extra worktree: not shrunk" eval 'update && says Worktree && git -C "$T/srv" rev-parse -q --verify origin/main >/dev/null'
rm -rf "${T:?}/wt"

new_origin; server full; v2
git -C "$T/srv" checkout -q main
git -C "$T/srv" checkout -q deploy -- update.sh deploy
check "development checkout stays as it is" eval 'update && says "Kein Betriebs-Checkout" && git -C "$T/srv" rev-parse -q --verify v1 >/dev/null'

new_origin; server
mv "$T/origin.git" "$T/gone.git"
check "remote unreachable: clear message" eval '! update && says "nicht erreichbar" && says "Nichts geändert" && data_intact'
check "--rollback needs no remote" eval 'update --rollback && says "version=1"'
check "--redeploy needs no remote" eval 'update --redeploy && says "version=1"'
mv "$T/gone.git" "$T/origin.git"

new_origin; server full; v2
before="$(git -C "$T/srv" rev-parse HEAD)"
check "--dry-run changes nothing" eval 'update --dry-run && says settings.conf && grep -qx g=7 "$T/srv/settings.conf" && [ "$(git -C "$T/srv" rev-parse HEAD)" = "$before" ] && [ -n "$(git -C "$T/srv" tag)" ]'

new_origin; server
edit 's/version=1/version=2/' "$T/pub/update.sh"; publish marker 1 "new script"
check "new script restarts once with the same options" eval 'update --tag abc123 --yes && says "run tag=abc123 restarted=1 version=2" && [ "$(grep -c "^run " "$T/out")" = 1 ]'

new_origin; server
check "unknown option is left to the caller" eval '! update --nope && says "unbekannte Option --nope"'
check "--tag needs a value" eval '! update --tag && says "Wert fehlt"'
check "--rollback and --redeploy exclude each other" eval '! update --rollback --redeploy && says "schließen sich aus"'
check "invalid tag" eval '! update --tag "a b" && says "ungültiger Tag"'

# drift check: a consumer copy against the reference folder
copy() { rm -rf "${T:?}/copy"; cp -R "$COMMON" "$T/copy"; }
drift() { DEPLOY_COMMON_SOURCE="${1:-file://$COMMON}" $SH "$T/copy/check-drift.sh" >"$T/out" 2>&1; }
copy
check "manifest of the source is current" eval 'drift && says "wie die Quelle"'
echo "# local edit" >>"$T/copy/deploy-common.sh"
check "edited copy is reported" eval '! drift && says deploy-common.sh'
copy; rm -rf "${T:?}/ref"; cp -R "$COMMON" "$T/ref"; edit 's/^[0-9a-f]\{4\}/0000/' "$T/ref/MANIFEST.sha256"
check "outdated copy is reported" eval '! drift "file://$T/ref" && says "veraltet"'
check "unreachable reference fails" eval '! drift "file://$T/nowhere" && says "nicht erreichbar"'

exit "$failed"
