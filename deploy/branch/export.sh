#!/usr/bin/env bash
# Dateisatz des Branches `deploy`. Einzige Liste: .github/workflows/deploy-branch.yml überträgt damit,
# scripts/test-deploy-skripte.sh startet die Skripte aus genau diesen Dateien.
# Feste Liste: nie Quellcode, .env, Secrets oder Backups exportieren.
#   deploy/branch/export.sh ZIEL
set -euo pipefail
ziel="$(mkdir -p "${1:?Zielordner fehlt}" && cd "$1" && pwd)"
cd "$(dirname "$0")/../.."
mkdir -p "$ziel/deploy/swarm" "$ziel/deploy/compose" "$ziel/deploy/proxy" "$ziel/docs" "$ziel/scripts"
cp -p .env.example CHANGELOG.md "$ziel/"
cp -p deploy/swarm/stack.yaml deploy/swarm/stack.smtp-pass.yaml deploy/swarm/stack.database-url.yaml deploy/swarm/stack.schluessel-alt.yaml deploy/swarm/stack.node.yaml \
  deploy/swarm/lib.sh deploy/swarm/lock.sh deploy/swarm/changes.sh deploy/swarm/secrets.sh deploy/swarm/placement.sh deploy/swarm/update.sh \
  deploy/swarm/setup.sh deploy/swarm/settings.sh deploy/swarm/admin.sh deploy/swarm/healthcheck.sh deploy/swarm/firewall.sh \
  deploy/swarm/config-registry.tsv deploy/swarm/config-help.tsv deploy/swarm/config-extra.tsv "$ziel/deploy/swarm/"
cp -p scripts/db-common.sh scripts/backup-db.sh scripts/restore-db.sh scripts/swarm-deploy.sh scripts/daily-backup.sh scripts/pull-deploy.sh "$ziel/scripts/"
cp -p deploy/compose/compose.yaml deploy/compose/setup.sh deploy/compose/settings.sh deploy/compose/update.sh \
  deploy/compose/admin.sh deploy/compose/healthcheck.sh deploy/compose/backup.sh deploy/compose/restore.sh \
  "$ziel/deploy/compose/"
cp -p deploy/proxy/* "$ziel/deploy/proxy/"
cp -p docs/BETRIEB.md docs/deploy-anleitung.md "$ziel/docs/"
cp deploy/branch/README.md "$ziel/README.md"
cp deploy/branch/gitignore "$ziel/.gitignore"
