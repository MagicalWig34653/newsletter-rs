#!/usr/bin/env bash
# Picture proof of operation by the assistant: plays the flow through `newsletter mcp` and writes pictures of the
# real mails (from Mailpit) to docs/bilder/assistent/ and the wording of all tool answers to
# docs/abnahme/assistent-ablauf.md. Own containers, test addresses only.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=newsletter-rs-assistent-mariadb
MP_NAME=newsletter-rs-assistent-mailpit
aufraeumen() { container_weg "$DB_NAME" "$MP_NAME"; }
trap aufraeumen EXIT

playwright_bereit
mariadb_start "$DB_NAME"
# Like a real mail server: addresses under alt.example.test do not exist (rejected at the recipient),
# so the feedback also shows unreachable addresses.
mailpit_start "$MP_NAME" --smtp-allowed-recipients '^[^@]+@example\.test$'
cargo build --features e2e  # with the test hook for Mailpit in the own network
neue_db "$DB_NAME" assistent
BIN=$ROOT/target/debug/newsletter DB_URL=$APP_DB_URL SMTP_ADDR=$E2E_SMTP_ADDR MAILPIT_API=$E2E_MAILPIT_API \
  ROOT=$ROOT node "$ROOT/scripts/bilder-assistent.mjs"
