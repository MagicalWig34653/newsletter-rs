#!/usr/bin/env bash
# Compose-Weg von settings.sh: dasselbe Skript wie im Swarm, nur im Modus Compose (Optionen: deploy/swarm/settings.sh --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
BASE="$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)"
export SETTINGS_UPDATE_SH="$BASE/update.sh"
exec "$BASE/../swarm/settings.sh" "$@"
