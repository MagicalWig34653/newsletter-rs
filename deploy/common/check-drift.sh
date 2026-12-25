#!/bin/sh
# Fails if this copy of deploy/common differs from the source. Runs in the CI of every repository with a copy.
#   sh deploy/common/check-drift.sh
# DEPLOY_COMMON_SOURCE overrides the reference (URL of the source folder; file:// works).
set -eu
SOURCE=${DEPLOY_COMMON_SOURCE:-https://raw.githubusercontent.com/MagicalWig34653/newsletter-rs/main/deploy/common}
cd "$(dirname "$0")"

reference=$(mktemp)
trap 'rm -f "${reference:?}"' EXIT
curl -fsSL "$SOURCE/MANIFEST.sha256" -o "$reference" || {
    echo "FEHLER: Quelle nicht erreichbar: $SOURCE" >&2
    exit 1
}
[ -s "$reference" ] || {
    echo "FEHLER: Liste der Quelle ist leer: $SOURCE" >&2
    exit 1
}

sum_of() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d ' ' -f 1
}

differs=0
while read -r sum file; do
    if [ ! -f "$file" ] || [ "$(sum_of "$file")" != "$sum" ]; then
        echo "weicht ab: deploy/common/$file"
        differs=1
    fi
done <"$reference"
if ! cmp -s "$reference" MANIFEST.sha256; then
    echo "MANIFEST.sha256 ist veraltet oder wurde geändert."
    differs=1
fi
[ "$differs" = 0 ] || {
    echo "FEHLER: deploy/common ist nicht wie die Quelle: Dateien neu von dort kopieren, nie in der Kopie ändern." >&2
    exit 1
}
echo "deploy/common ist wie die Quelle."
