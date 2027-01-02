#!/usr/bin/env bash
# Runs the parts of scripts/e2e.sh named in E2E_PART (separated by spaces) at the same time on one machine: a suite
# mostly waits for the browser and the server, so two parts take hardly longer than one. Every part is a process of its
# own with its own databases and ports, and each further part gets its own Mailpit, because some suites read the newest
# mail. Every line of the output starts with its part. Fails if any part fails; the other parts still finish.
# For CI (E2E_EXTERN=1); a single part runs like scripts/e2e.sh.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
read -ra parts <<<"${E2E_PART:?names the parts to run}"
if [[ ${#parts[@]} -eq 1 ]]; then exec scripts/e2e.sh; fi

# Once for all parts, so they do not build or install at the same moment.
cargo build --features e2e
playwright_bereit
export E2E_PLAYWRIGHT_READY=1

mailpits=() pids=()
trap 'container_weg ${mailpits[@]+"${mailpits[@]}"}' EXIT
for part in "${parts[@]}"; do
  if [[ ${#pids[@]} -gt 0 ]]; then
    mailpits+=("newsletter-rs-e2e-mailpit-$part")
    mailpit_start "newsletter-rs-e2e-mailpit-$part"
  fi
  E2E_PART=$part scripts/e2e.sh 2>&1 | sed -u "s/^/$part | /" &
  pids+=($!)
done

failed=()
for i in "${!parts[@]}"; do
  # pipefail holds in the background too, so this is the result of e2e.sh, not of sed.
  wait "${pids[i]}" || failed+=("${parts[i]}")
done
if [[ ${#failed[@]} -gt 0 ]]; then echo "FAIL ${failed[*]}" >&2; exit 1; fi
echo "E2E (${parts[*]}) green."
