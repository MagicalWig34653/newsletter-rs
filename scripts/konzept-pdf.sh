#!/usr/bin/env bash
# Konzept (Markdown) als A4-PDF mit eingebetteten Bildern: scripts/konzept-pdf.sh [EINGABE.md] [AUSGABE.pdf]
# Ohne Angaben: docs/konzept/verwaltung.md → docs/konzept/verwaltung.pdf. Braucht nur Node (kein Docker).
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
EIN=${1:-docs/konzept/verwaltung.md}
AUS=${2:-${EIN%.md}.pdf}
playwright_bereit
npm install --silent --no-save --no-package-lock --no-audit --no-fund --prefix "$ROOT/scripts" "marked@${MARKED_VERSION:-15.0.12}" >/dev/null
node "$ROOT/scripts/konzept-pdf.mjs" "$EIN" "$AUS"
