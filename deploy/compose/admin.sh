#!/usr/bin/env bash
# Compose-Weg von admin.sh: dasselbe Skript wie im Swarm, nur im Modus Compose (Optionen: deploy/swarm/admin.sh --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../swarm/admin.sh" "$@"
