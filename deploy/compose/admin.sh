#!/usr/bin/env bash
# Compose path of admin.sh: the same script as in the swarm, only in Compose mode (options: deploy/swarm/admin.sh
# --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../swarm/admin.sh" "$@"
