#!/usr/bin/env bash
# Compose path of healthcheck.sh: same script as in the swarm, only in Compose mode (deploy/swarm/healthcheck.sh
# --help).
set -euo pipefail
export NEWSLETTER_MODE=compose SETTINGS_MODE=compose
exec "$(cd "$(dirname "${BASH_SOURCE[0]}")" && pwd)/../swarm/healthcheck.sh" "$@"
