#!/usr/bin/env bash
# Compose path of settings.sh: same script as in the swarm, only in Compose mode (deploy/swarm/settings.sh --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export SETTINGS_UPDATE_SH="$BASE/update.sh"
exec "$BASE/../swarm/settings.sh" "$@"
