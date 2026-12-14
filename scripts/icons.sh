#!/usr/bin/env bash
# Erzeugt die Bilddateien des Newsletter-Icons (siehe icons.mjs). Nach jeder Änderung an frontend/icon/*.svg ausführen.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
playwright_bereit
node scripts/icons.mjs
