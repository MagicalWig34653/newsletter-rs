#!/usr/bin/env bash
# Holt die aktuellen Betriebsdateien: nur den Branch deploy, ohne Geschichte, damit der Ordner klein bleibt.
# .env und backups/ bleiben. Eigene Commits oder widersprechende Änderungen auf dem Server brechen ab.
#
# Aufruf: scripts/pull-deploy.sh   (danach deploy/swarm/update.sh bzw. deploy/compose/update.sh)
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
# shellcheck source=deploy/swarm/lib.sh
source "$ROOT/deploy/swarm/lib.sh"
case "${1:-}" in
  "") ;;
  -h|--help) sed -n '2,/^set -euo/{/^#/p;}' "${BASH_SOURCE[0]}" | sed 's/^# \{0,1\}//'; exit 0 ;;
  *) fail "unbekannte Option $1 (--help)" ;;
esac
pull_deploy_branch || fail "Betriebsdateien nicht aktualisiert (git status in $ROOT)"
ok "Betriebsdateien auf dem Stand des Branches deploy"
