#!/usr/bin/env bash
# Compose-Weg von healthcheck.sh: dasselbe Skript wie im Swarm, nur im Modus Compose (Optionen: deploy/swarm/healthcheck.sh --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../swarm/healthcheck.sh" "$@"
