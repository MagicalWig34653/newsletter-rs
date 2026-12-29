#!/usr/bin/env bash
# Concept (Markdown) as A4 PDF with embedded images: scripts/konzept-pdf.sh [INPUT.md] [OUTPUT.pdf]
# Without arguments: docs/konzept/verwaltung.md → docs/konzept/verwaltung.pdf. Needs only Node (no Docker).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
EIN=${1:-docs/konzept/verwaltung.md}
AUS=${2:-${EIN%.md}.pdf}
# Both in one call: a second `npm install --no-save` removes the package installed without saving before.
PLAYWRIGHT_SKIP_BROWSER_DOWNLOAD=1 npm install --silent --no-save --no-package-lock --no-audit --no-fund --prefix "$ROOT/scripts" \
  "playwright@${PLAYWRIGHT_VERSION:-1.65.1}" "marked@${MARKED_VERSION:-15.0.12}" >/dev/null
node "$ROOT/scripts/konzept-pdf.mjs" "$EIN" "$AUS"
