#!/bin/sh
# Shared part of the update scripts of all deploy branches. Source: newsletter-rs, deploy/common/.
# Do not edit a copy: change the source, then copy the files and MANIFEST.sha256 (see README.md).
#
# POSIX sh, safe under `set -eu` and bash `set -euo pipefail`. Project specifics stay in the project's script:
#
#   parse() { while [ $# -gt 0 ]; do dc_option "$@"; <DC_SHIFT=0: own option or dc_fail>; shift; done; dc_check_options; }
#   main() { parse "$@"; dc_refresh "$ROOT"; dc_restart_if_changed "$0" "$@"; <project steps>; }
#   main "$@"          # one function, so the shell has read the whole script before the file on disk changes
#
# Options: --tag TAG --dry-run --rollback --redeploy --skip-backup --yes  ->  DC_TAG DC_DRY DC_ROLLBACK
# DC_REDEPLOY DC_SKIP_BACKUP DC_YES. .env, secrets, override files, backups/ and data are never touched.

# The option variables are read by the project's script.
# shellcheck disable=SC2034
DC_TAG='' DC_DRY=0 DC_ROLLBACK=0 DC_REDEPLOY=0 DC_SKIP_BACKUP=0 DC_YES=0 DC_SHIFT=0 DC_FILES_CHANGED=0
DC_INCOMING=refs/deploy-common/incoming

dc_step() { printf '==> %s\n' "$*"; }
dc_note() { printf '    %s\n' "$*"; }
dc_warn() { printf '!!  %s\n' "$*" >&2; }
dc_fail() {
    printf 'FEHLER: %s\n' "$*" >&2
    exit 1
}
dc_would() { printf '    [Probelauf] %s\n' "$*"; }
dc_confirm() { # QUESTION
    [ "$DC_YES" != 1 ] || return 0
    [ -t 0 ] || dc_fail "Ohne Terminal nur mit --yes"
    printf '%s [j/N] ' "$1"
    read -r dc_answer
    case "$dc_answer" in j | J | ja | Ja) ;; *) dc_fail "Abgebrochen, nichts geändert" ;; esac
}

# DC_SHIFT = number of arguments taken, 0 = not a shared option.
# shellcheck disable=SC2034
dc_option() {
    DC_SHIFT=1
    case "$1" in
        --tag)
            [ $# -ge 2 ] || dc_fail "Wert fehlt für --tag"
            DC_TAG=$2 DC_SHIFT=2
            case "$DC_TAG" in '' | -* | *[!A-Za-z0-9_.-]*) dc_fail "ungültiger Tag $DC_TAG" ;; esac
            ;;
        --dry-run) DC_DRY=1 ;;
        --rollback) DC_ROLLBACK=1 ;;
        --redeploy) DC_REDEPLOY=1 ;;
        --skip-backup) DC_SKIP_BACKUP=1 ;;
        --yes) DC_YES=1 ;;
        *) DC_SHIFT=0 ;;
    esac
}
dc_check_options() {
    [ $((DC_ROLLBACK + DC_REDEPLOY)) -lt 2 ] || dc_fail "--rollback und --redeploy schließen sich aus"
    [ -z "$DC_TAG" ] || [ $((DC_ROLLBACK + DC_REDEPLOY)) = 0 ] || dc_fail "--tag nicht zusammen mit --rollback oder --redeploy"
}

# --- operating files: branch deploy only, depth 1, without losing local work ---

dc_git() { git -C "$DC_ROOT" -c core.fileMode=true -c core.quotePath=false "$@"; }

dc_is_operating_checkout() {
    command -v git >/dev/null 2>&1 || return 1
    [ "$(dc_git rev-parse --show-toplevel 2>/dev/null)" = "$(cd "$DC_ROOT" && pwd -P)" ] || return 1
    [ "$(dc_git symbolic-ref -q --short HEAD)" = deploy ]
}

# What of the operator's own lives in this git folder. Prints nothing if it holds published states only.
dc_own_work() {
    if dc_git rev-parse -q --verify refs/stash >/dev/null; then
        printf 'Stash: %s\n' "$(dc_git stash list -n 3 | tr '\n' ' ')"
    fi
    if [ "$(dc_git worktree list | wc -l)" -gt 1 ]; then
        printf 'Worktree: %s\n' "$(dc_git worktree list | sed 1d | tr '\n' ' ')"
    fi
    if [ "$(dc_git remote | tr '\n' ' ')" != "origin " ]; then
        printf 'weitere Remotes: %s\n' "$(dc_git remote | tr '\n' ' ')"
    fi
    if ! dc_git rev-parse -q --verify refs/stash >/dev/null; then
        dc_git log --max-count=5 --format='eigener Commit: %h %s' --all --reflog --not --remotes \
            --glob='refs/deploy-common/*' 2>/dev/null || true
    fi
}

# Commits on the checked-out branch that the remote does not have.
dc_branch_commits() {
    if dc_git merge-base --is-ancestor HEAD refs/remotes/origin/deploy 2>/dev/null ||
        dc_git merge-base --is-ancestor HEAD "$DC_INCOMING" 2>/dev/null; then
        return 0
    fi
    # a shallow fetch cuts the connection between states: load the history of deploy alone and look again
    dc_git fetch -q --depth 2147483647 --no-tags origin "+refs/heads/deploy:$DC_INCOMING" || return 1
    dc_git merge-base --is-ancestor HEAD "$DC_INCOMING" 2>/dev/null ||
        dc_git log --max-count=5 --format='%h %s' HEAD --not "$DC_INCOMING" refs/remotes/origin/deploy
}

dc_refresh() { # ROOT
    DC_ROOT=$1 DC_FILES_CHANGED=0
    # going back or restarting the same state must work without the remote
    [ $((DC_ROLLBACK + DC_REDEPLOY)) = 0 ] || return 0
    [ -z "${DEPLOY_COMMON_RESTARTED:-}" ] || return 0
    if ! dc_is_operating_checkout; then
        dc_note "Kein Betriebs-Checkout (Branch deploy): Betriebsdateien bleiben, wie sie sind."
        return 0
    fi
    dc_step "Betriebsdateien holen (Branch deploy)"
    dc_url=$(dc_git remote get-url origin) || dc_fail "Kein Remote origin"
    DC_OWN=$(dc_own_work)
    dc_depth=--depth=1
    [ -z "$DC_OWN" ] || dc_depth=--no-tags # never cut history that holds something of the operator
    dc_git fetch -q "$dc_depth" --no-tags origin "+refs/heads/deploy:$DC_INCOMING" ||
        dc_fail "GitHub nicht erreichbar ($dc_url). Nichts geändert. Netz prüfen und erneut ausführen; --redeploy und --rollback gehen ohne GitHub."

    dc_mine=$(dc_branch_commits) || dc_fail "GitHub nicht erreichbar. Nichts geändert."
    if [ -n "$dc_mine" ]; then
        printf '%s\n' "$dc_mine" | sed 's/^/    /'
        dc_fail "Im Branch deploy liegen eigene Commits (oben). Nichts geändert: erst anderswo sichern, dann git reset --keep origin/deploy."
    fi
    if [ "$(dc_git rev-parse HEAD)" = "$(dc_git rev-parse "$DC_INCOMING")" ]; then
        dc_note "Betriebsdateien sind aktuell."
    else
        dc_apply_files
    fi
    dc_shrink_checkout
}

# Runs the freshly fetched script once, with the original arguments.
dc_restart_if_changed() { # SCRIPT ARGS...
    [ "$DC_FILES_CHANGED" = 1 ] && [ -z "${DEPLOY_COMMON_RESTARTED:-}" ] || return 0
    dc_step "Neue Betriebsdateien: Skript startet neu"
    DEPLOY_COMMON_RESTARTED=1
    export DEPLOY_COMMON_RESTARTED
    exec "$@"
}

dc_blob_of() { dc_git rev-parse -q --verify "$1:$2" 2>/dev/null || true; }          # REV PATH
dc_blob_here() { if [ -f "$DC_ROOT/$1" ]; then dc_git hash-object "$DC_ROOT/$1"; fi; } # PATH

dc_apply_files() {
    dc_work=$(mktemp -d)
    : >"$dc_work/taken"
    : >"$dc_work/merged"
    : >"$dc_work/conflicts"
    dc_git diff --name-only --no-renames HEAD "$DC_INCOMING" >"$dc_work/changed"
    dc_note "Neu bei den Betriebsdateien:"
    dc_git diff --stat=70 HEAD "$DC_INCOMING" | sed 's/^/      /'
    while IFS= read -r dc_file; do
        dc_base=$(dc_blob_of HEAD "$dc_file")
        dc_new=$(dc_blob_of "$DC_INCOMING" "$dc_file")
        dc_here=$(dc_blob_here "$dc_file")
        dc_index=$(dc_git ls-files -s -- "$dc_file" | cut -d ' ' -f 2)
        if [ -n "$dc_index" ] && [ "$dc_index" != "$dc_base" ] && [ "$dc_index" != "$dc_here" ] && [ "$dc_index" != "$dc_new" ]; then
            echo "$dc_file (vorgemerkte Änderung)" >>"$dc_work/conflicts"
        elif [ "$dc_here" = "$dc_base" ]; then
            continue
        elif [ "$dc_here" = "$dc_new" ]; then
            echo "$dc_file" >>"$dc_work/taken"
        elif [ -z "$dc_base" ] || [ -z "$dc_here" ] || [ -z "$dc_new" ]; then
            echo "$dc_file" >>"$dc_work/conflicts"
        else
            mkdir -p "$dc_work/result/$(dirname "$dc_file")"
            dc_git cat-file blob "$dc_base" >"$dc_work/base"
            dc_git cat-file blob "$dc_new" >"$dc_work/new"
            if git merge-file -p "$DC_ROOT/$dc_file" "$dc_work/base" "$dc_work/new" >"$dc_work/result/$dc_file" 2>/dev/null; then
                echo "$dc_file" >>"$dc_work/merged"
            else
                echo "$dc_file" >>"$dc_work/conflicts"
            fi
        fi
    done <"$dc_work/changed"

    if [ -s "$dc_work/conflicts" ]; then
        printf '%s\n' "Hier und im neuen Stand geändert, das passt nicht zusammen:"
        sed 's/^/    /' "$dc_work/conflicts"
        rm -rf "${dc_work:?}"
        dc_fail "Nichts geändert. Eigene Änderung ansehen (git diff), anderswo sichern, Datei zurücksetzen (git checkout -- <Datei>), erneut ausführen."
    fi
    [ ! -s "$dc_work/taken" ] || dc_note "Schon wie im neuen Stand: $(tr '\n' ' ' <"$dc_work/taken")"
    [ ! -s "$dc_work/merged" ] || dc_note "Eigene Änderungen bleiben und werden mit dem neuen Stand verbunden: $(tr '\n' ' ' <"$dc_work/merged")"
    if [ "$DC_DRY" = 1 ]; then
        dc_would "diese Betriebsdateien übernehmen"
        rm -rf "${dc_work:?}"
        return 0
    fi

    # set the touched files aside, so that nothing of them can get lost
    cat "$dc_work/taken" "$dc_work/merged" >"$dc_work/touched"
    dc_keep="$DC_ROOT/backups/local-changes-$(date +%Y%m%d-%H%M%S)"
    while IFS= read -r dc_file; do
        if [ -f "$DC_ROOT/$dc_file" ]; then
            (umask 077 && mkdir -p "$dc_keep/$(dirname "$dc_file")")
            cp -p "$DC_ROOT/$dc_file" "$dc_keep/$dc_file"
        fi
        if [ -n "$(dc_blob_of HEAD "$dc_file")" ]; then
            dc_git checkout -q HEAD -- "$dc_file"
        else
            rm -f "${DC_ROOT:?}/${dc_file:?}"
        fi
    done <"$dc_work/touched"
    if ! dc_git reset -q --keep "$DC_INCOMING"; then
        while IFS= read -r dc_file; do
            [ ! -f "$dc_keep/$dc_file" ] || cp -p "$dc_keep/$dc_file" "$DC_ROOT/$dc_file"
        done <"$dc_work/touched"
        rm -rf "${dc_work:?}"
        dc_fail "Betriebsdateien nicht übernommen (git status in $DC_ROOT). Nichts verloren."
    fi
    while IFS= read -r dc_file; do
        cat "$dc_work/result/$dc_file" >"$DC_ROOT/$dc_file" # keeps the file mode
    done <"$dc_work/merged"
    dc_git update-ref refs/remotes/origin/deploy "$DC_INCOMING"
    rm -rf "${dc_work:?}"
    DC_FILES_CHANGED=1
    dc_note "Betriebsdateien übernommen."
}

dc_git_kib() { du -sk "$(dc_git rev-parse --absolute-git-dir)" | cut -f 1; }
dc_readable_kib() {
    if [ "$1" -ge 1024 ]; then echo "$(($1 / 1024)) MB"; else echo "$1 KB"; fi
}

# The server keeps the current operating files only: no other branches, tags or history.
dc_shrink_checkout() {
    if [ -n "$DC_OWN" ]; then
        dc_note "Git-Ordner nicht verkleinert, weil er Eigenes enthält:"
        printf '%s\n' "$DC_OWN" | sed 's/^/      /'
        return 0
    fi
    dc_others=$(dc_git for-each-ref --format='%(refname)' |
        grep -v -x -e refs/heads/deploy -e refs/remotes/origin/deploy -e "$DC_INCOMING" -e refs/remotes/origin/HEAD || true)
    if [ -z "$dc_others" ] && [ "$(dc_git rev-list --count HEAD)" = 1 ]; then
        # already small; forget the previous state, or the next run would take it for the operator's own
        [ "$DC_DRY" = 1 ] || { dc_git update-ref -d "$DC_INCOMING" && dc_git reflog expire --expire=now --all; } 2>/dev/null || true
        return 0
    fi
    if [ "$DC_DRY" = 1 ]; then
        dc_would "Git-Ordner verkleinern ($(dc_readable_kib "$(dc_git_kib)"))"
        return 0
    fi
    dc_before=$(dc_git_kib)
    dc_git config --replace-all remote.origin.fetch +refs/heads/deploy:refs/remotes/origin/deploy
    dc_git config remote.origin.tagOpt --no-tags
    dc_git update-ref refs/remotes/origin/deploy HEAD
    dc_git symbolic-ref -d refs/remotes/origin/HEAD 2>/dev/null || true
    dc_git for-each-ref --format='%(refname)' | while IFS= read -r dc_ref; do
        case "$dc_ref" in
            refs/heads/deploy | refs/remotes/origin/deploy) ;;
            *) dc_git update-ref -d "$dc_ref" ;;
        esac
    done
    dc_gitdir=$(dc_git rev-parse --absolute-git-dir)
    rm -f "${dc_gitdir:?}/FETCH_HEAD" "${dc_gitdir:?}/ORIG_HEAD"
    dc_git rev-parse HEAD >"$dc_gitdir/shallow"
    dc_git reflog expire --expire=now --all
    dc_git gc -q --prune=now
    dc_note "Git-Ordner: $(dc_readable_kib "$dc_before") -> $(dc_readable_kib "$(dc_git_kib)") (nur noch der aktuelle Stand von deploy)"
}
