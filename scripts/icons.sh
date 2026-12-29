#!/usr/bin/env bash
# Creates the image files of the newsletter icon (see icons.mjs). Run after every change to frontend/icon/*.svg.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
playwright_bereit
node scripts/icons.mjs
