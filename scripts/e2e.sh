#!/usr/bin/env bash
# Real end-to-end tests: Rust tests (program as a process) and browser tests (Playwright) against
# MariaDB and Mailpit. Locally the script starts its own containers and afterwards removes only those.
# In CI (E2E_EXTERN=1) TEST_DATABASE_URL, E2E_SMTP_ADDR and E2E_MAILPIT_API come from outside.
set -euo pipefail
cd "$(dirname "$0")/.."
ROOT=$(pwd)
source scripts/dienste.sh
DB_NAME=${E2E_DB_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-e2e}-mariadb}
MP_NAME=${E2E_MP_NAME:-${CONTAINER_PRAEFIX:-newsletter-rs-e2e}-mailpit}
run_tmp
APP_PID=""
ABOS_PID=""

aufraeumen() {
  servers_stop
  if [[ -z "${E2E_EXTERN:-}" ]]; then container_weg "$DB_NAME" "$MP_NAME"; fi
  rm -rf "$TMP"
}
trap aufraeumen EXIT

if [[ -z "${E2E_EXTERN:-}" ]]; then
  echo "Container $DB_NAME und $MP_NAME …"
  mariadb_start "$DB_NAME"
  mailpit_start "$MP_NAME"
  DB_CONTAINER=$DB_NAME
  SQL_CONTAINER=$DB_NAME
else
  DB_CONTAINER=""
  # The MariaDB service of CI; the browser test ages a session in it.
  SQL_CONTAINER=$(docker ps -q --filter ancestor=mariadb:11 | head -1)
fi

# E2E_NUR_ENTWUERFE=1, E2E_NUR_TAGS=1 or E2E_NUR_ASSIGN=1: only the browser script for drafts and sendings,
# for tags or for assigning including the page per person. E2E_NUR_MAILSERVERS=1: only the mail servers.
# E2E_ONLY_LAYOUT=1: only the check that no page needs scrolling.
# E2E_NUR_MAILCHECK=1: only the connection and DNS check. E2E_NUR_IMPORT=1: only the Mailchimp import.
# E2E_NUR_EDIT=1: only "everything stays editable". E2E_NUR_AUDIT=1: only the audit log. E2E_ONLY_MEDIA=1: only the page
# „Medien“. E2E_ONLY_SELECTION=1: only ticking several drafts. E2E_ONLY_TEMPLATES=1: only templates.
# E2E_ONLY_SETTINGS=1: only settings and branding. E2E_NUR_EDITOR=1: only the draft view. E2E_ONLY_TEXT_EDIT=1: only
# "Text ändern". E2E_ONLY_MAIL_EDITOR=1: only the mail editor. E2E_ONLY_CONVERT=1: only converting a pasted mail.
# E2E_NUR_REMOVE=1: only deactivating and deleting a newsletter. E2E_ONLY_PROTECTION=1: only the signup protection.
# E2E_ONLY_GROUPS=1: only the newsletter groups. E2E_ONLY_ADDRESS=1: only the address of the signup page.
# E2E_ONLY_SIGNUP_MAILS=1: only the page "Mails an Leser".
# E2E_ONLY_GALLERY=1: only drafts as tiles or list (with GALLERY_IMAGES=<folder> it also writes the images).
# E2E_ONLY_FILTERS=1: only the recipient filter bar (with FILTER_IMAGES=<folder> it also writes the images).
# E2E_ONLY_FILTERS=1: only the recipient filter bar and its saved views (with FILTER_IMAGES=<folder> or
# VIEW_IMAGES=<folder> it also writes the images).
# E2E_ONLY_LIST_FILTERS=1: only the filter bar of sends, people, tags and forms (with LIST_FILTER_IMAGES=<folder> it
# also writes the images).
# E2E_ONLY_STATUS=1: only the status symbols of the recipients (with STATUS_IMAGES=<folder> it also writes images).
# E2E_ONLY_DOMAINS=1: only the domain cards (with DOMAIN_IMAGES=<folder> it also writes the images).
# E2E_ONLY_SYMBOL=1: only the symbol of the reader pages (with SYMBOL_IMAGES=<folder> it also writes the images).
# E2E_ONLY_FORMS=1: only the embed code of forms (with FORM_IMAGES=<folder> it also writes the images).
# E2E_ONLY_FORM_TEMPLATE=1: only editing the HTML of the forms (with FORM_TEMPLATE_IMAGES=<folder> also the images).
# E2E_ONLY_ACCESS=1: only access by role. E2E_ONLY_RESUBSCRIBE=1: only resubscribing unsubscribed addresses.
# E2E_ONLY_DOMAIN=1: only the domain check of new addresses (DOMAIN_IMAGES=<folder> also writes the images).
# E2E_ONLY_CONTACT_DELETE=1: only deleting recipients. E2E_ONLY_OVERVIEW=1: only the overview charts.
# E2E_ONLY_PHONE_MENU=1: only the phone without a bottom bar (with PHONE_MENU_IMAGES=<folder> it also writes the images).
# E2E_ONLY_WRITE_SEND=1: only the way from a new draft to sending.
# E2E_ONLY_STATISTICS=1: only the statistics levels.
# E2E_ONLY_RESEND=1: only sending again after an outage (RESEND_IMAGES=<folder> writes the images).
# E2E_ONLY_UNDELIVERABLE=1: only the address page after a returned confirmation mail.
# E2E_ONLY_CONFIRM=1: only the confirmation link that confirms by itself (CONFIRM_IMAGES=<folder> writes the images).
NUR="${E2E_ONLY_LIST_FILTERS:-}${E2E_ONLY_GALLERY:-}${E2E_ONLY_STATISTICS:-}${E2E_ONLY_UI_FIXES:-}${E2E_ONLY_PAGE_LOADING:-}${E2E_ONLY_ACCESS:-}${E2E_ONLY_RESUBSCRIBE:-}${E2E_ONLY_OVERVIEW:-}${E2E_ONLY_MAIL_EDITOR:-}${E2E_ONLY_GROUPS:-}${E2E_ONLY_ADDRESS:-}${E2E_ONLY_PROTECTION:-}${E2E_NUR_ENTWUERFE:-}${E2E_NUR_TAGS:-}${E2E_NUR_ASSIGN:-}${E2E_NUR_MAILSERVERS:-}${E2E_NUR_MAILCHECK:-}${E2E_NUR_IMPORT:-}${E2E_ONLY_LAYOUT:-}${E2E_NUR_EDIT:-}${E2E_NUR_EDITOR:-}${E2E_NUR_AUDIT:-}${E2E_ONLY_MEDIA:-}${E2E_ONLY_SELECTION:-}${E2E_ONLY_TEMPLATES:-}${E2E_NUR_REMOVE:-}${E2E_ONLY_SIGNUP_MAILS:-}${E2E_ONLY_CONTACT_DELETE:-}${E2E_ONLY_FILTERS:-}${E2E_ONLY_TEXT_EDIT:-}${E2E_ONLY_CONVERT:-}${E2E_ONLY_AI_ASSIST:-}${E2E_ONLY_FORMS:-}${E2E_ONLY_FORM_TEMPLATE:-}${E2E_ONLY_SCHEDULE:-}${E2E_ONLY_SETTINGS:-}${E2E_ONLY_SYMBOL:-}${E2E_ONLY_STATUS:-}${E2E_ONLY_PHONE_MENU:-}${E2E_ONLY_UNDELIVERABLE:-}${E2E_ONLY_DOMAIN:-}${E2E_ONLY_CONFIRM:-}${E2E_ONLY_WRITE_SEND:-}${E2E_ONLY_DOMAINS:-}${E2E_ONLY_RESEND:-}"
# E2E_PART runs one part of the full run, so the CI can run them side by side: rust, browser-core, browser-admin,
# browser-content or browser-write. Empty = everything (scripts/test-e2e-parts.sh: the parts together are exactly the full run).
PART=${E2E_PART:-}
case "$PART" in
  '' | rust | browser-core | browser-admin | browser-content | browser-write) ;;
  *) echo "unknown E2E_PART: $PART" >&2; exit 1 ;;
esac
part() { [[ -z "$PART" || "$PART" == "$1" ]]; }

cargo build --features e2e
if [[ -z "$NUR" ]] && part rust; then
echo "Rust-E2E-Tests …"
cargo test --features e2e --test e2e -- --test-threads=2
fi
if [[ "$PART" == rust ]]; then echo "E2E (rust) green."; exit 0; fi

echo "Browser-E2E-Tests …"
playwright_bereit
editability_browser() {
  echo "Browser E2E: everything stays editable later …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_EDIT:-browser_edit}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/edit.log"
  EDIT_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  EDIT_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$EDIT_ADMIN MEMBER_LINK=$EDIT_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_EDIT:-browser_edit} node "$ROOT/e2e/editability.mjs" ||
    { tail -40 "$TMP/edit.log"; exit 1; }
}
domains_browser() {
  echo "Browser E2E: domain cards …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_DOMAINS:-browser_domains}"
  # The script plays the name service.
  local dns_port
  dns_port=$(node -e 'const s=require("dgram").createSocket("udp4");s.bind(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/domains.log" \
    NEWSLETTER_DNS_SERVER="127.0.0.1:$dns_port" NEWSLETTER_LINK_CHECK_LOCAL=on
  DOMAINS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$DOMAINS_ADMIN DNS_PORT=$dns_port MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR node "$ROOT/e2e/domains.mjs" ||
    { tail -40 "$TMP/domains.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_DOMAINS:-}" ]]; then domains_browser; echo "E2E (domain cards only) green."; exit 0; fi
symbol_browser() {
  echo "Browser E2E: symbol of the reader pages …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SYMBOL:-browser_symbol}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/symbol.log"
  SYMBOL_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$SYMBOL_ADMIN node "$ROOT/e2e/reader-symbol.mjs" ||
    { tail -40 "$TMP/symbol.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_SYMBOL:-}" ]]; then symbol_browser; echo "E2E (reader symbol only) green."; exit 0; fi
groups_browser() {
  echo "Browser E2E: newsletter groups …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_GROUPS:-browser_groups}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/groups.log"
  GROUPS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster" >/dev/null
  BASE=$BASE ADMIN_LINK=$GROUPS_ADMIN node "$ROOT/e2e/newsletter-groups.mjs" ||
    { tail -40 "$TMP/groups.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_GROUPS:-}" ]]; then groups_browser; echo "E2E (newsletter groups only) green."; exit 0; fi
address_browser() {
  echo "Browser E2E: address of the signup page …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ADDRESS:-browser_address}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/address.log" NEWSLETTER_LINK_CHECK_LOCAL=on
  ADDRESS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$ADDRESS_ADMIN node "$ROOT/e2e/signup-address.mjs" ||
    { tail -40 "$TMP/address.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_ADDRESS:-}" ]]; then address_browser; echo "E2E (signup address only) green."; exit 0; fi
if [[ -n "${E2E_NUR_EDIT:-}" ]]; then editability_browser; echo "E2E (editability only) green."; exit 0; fi
protection_browser() {
  echo "Browser E2E: signup protection …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_PROTECTION:-browser_protection}"
  # Switched-on lists must not be loaded from the internet by a test.
  app_start "$ROOT/target/debug/newsletter" "$TMP/protection.log" NEWSLETTER_IP_LIST_TOR=http://127.0.0.1:9/
  PROTECTION_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$PROTECTION_ADMIN NEWSLETTER_BIN="$ROOT/target/debug/newsletter" \
    MCP_DATABASE_URL="$APP_DB_URL" MCP_KEY="$TEST_SCHLUESSEL" node "$ROOT/e2e/signup-protection.mjs" ||
    { tail -40 "$TMP/protection.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_PROTECTION:-}" ]]; then protection_browser; echo "E2E (signup protection only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then protection_browser; fi
form_snippet_browser() {
  echo "Browser E2E: embed code of forms …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_FORMS:-browser_forms}"
  local key=website-schluessel-nur-fuer-tests-0123456789 port
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  app_start "$ROOT/target/debug/newsletter" "$TMP/forms.log" NEWSLETTER_TURNSTILE_VERIFY_URL="http://127.0.0.1:$port/" -- \
    --website-key "$key"
  FORMS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$FORMS_ADMIN NEWSLETTER_BIN="$ROOT/target/debug/newsletter" WEBSITE_KEY=$key TURNSTILE_PORT=$port \
    MCP_DATABASE_URL="$APP_DB_URL" MCP_KEY="$TEST_SCHLUESSEL" node "$ROOT/e2e/form-snippet.mjs" ||
    { tail -40 "$TMP/forms.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_FORMS:-}" ]]; then form_snippet_browser; echo "E2E (embed code of forms only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then form_snippet_browser; fi
form_template_browser() {
  echo "Browser E2E: HTML of the forms …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_FORM_TEMPLATE:-browser_form_template}"
  # The look of a website is read from a stand-in on localhost.
  app_start "$ROOT/target/debug/newsletter" "$TMP/form-template.log" NEWSLETTER_LINK_CHECK_LOCAL=on
  TEMPLATE_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  TEMPLATE_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email noah.neu@example.test --name "Noah Neu")
  BASE=$BASE ADMIN_LINK=$TEMPLATE_ADMIN MEMBER_LINK=$TEMPLATE_MEMBER NEWSLETTER_BIN="$ROOT/target/debug/newsletter" \
    MCP_DATABASE_URL="$APP_DB_URL" MCP_KEY="$TEST_SCHLUESSEL" node "$ROOT/e2e/form-template.mjs" ||
    { tail -40 "$TMP/form-template.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_FORM_TEMPLATE:-}" ]]; then form_template_browser; echo "E2E (HTML of the forms only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then form_template_browser; fi
domain_check_browser() {
  echo "Browser E2E: domain check of new addresses …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_DOMAIN:-browser_domain}"
  local port
  port=$(node -e 'const s=require("dgram").createSocket("udp4");s.bind(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  local key=website-key-for-the-domain-check-tests-only-0123
  app_start "$ROOT/target/debug/newsletter" "$TMP/domain.log" NEWSLETTER_DNS_SERVER="127.0.0.1:$port" -- \
    --website-key "$key"
  DOMAIN_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$DOMAIN_ADMIN DNS_PORT=$port WEBSITE_KEY=$key node "$ROOT/e2e/domain-check.mjs" ||
    { tail -40 "$TMP/domain.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_DOMAIN:-}" ]]; then domain_check_browser; echo "E2E (domain check only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then domain_check_browser; fi
confirm_link_browser() {
  echo "Browser E2E: confirmation link …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_CONFIRM:-browser_confirm}"
  # The page on the customer's own website (PHP example of the SDK), on the same host name as the program.
  local key=website-key-for-the-confirmation-tests-only-0123 port site="$TMP/website" host
  port=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
  mkdir -p "$site/public"
  cp "$ROOT/sdk/php/examples/newsletter.php" "$site/public/"
  ln -sfn "$ROOT/sdk/php" "$site/public/newsletter-sdk"
  (umask 077 && printf %s "$key" >"$site/newsletter-key.txt")
  app_start "$ROOT/target/debug/newsletter" "$TMP/confirm.log" -- --proxies 127.0.0.1 --website-key "$key"
  CONFIRM_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  host=${BASE#http://}
  host=${host%%:*}
  NEWSLETTER_SYSTEM_URL=$BASE NEWSLETTER_KEY_FILE="$site/newsletter-key.txt" \
    php -S "$host:$port" -t "$site/public" >"$TMP/website.log" 2>&1 &
  local php_pid=$! status=0
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$CONFIRM_ADMIN PHP_PAGE="http://$host:$port/newsletter.php" \
    node "$ROOT/e2e/confirm-link.mjs" || status=$?
  kill "$php_pid" 2>/dev/null || true
  [[ $status -eq 0 ]] || { tail -40 "$TMP/confirm.log" "$TMP/website.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_CONFIRM:-}" ]]; then confirm_link_browser; echo "E2E (confirmation link only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then confirm_link_browser; fi
draft_editor_browser() {
  echo "Browser E2E: draft view …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_DRAFT_EDITOR:-browser_draft_editor}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/draft-editor.log"
  EDITOR_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$EDITOR_LINK \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_DRAFT_EDITOR:-browser_draft_editor} node "$ROOT/e2e/draft-editor.mjs" ||
    { tail -40 "$TMP/draft-editor.log"; exit 1; }
}
if [[ -n "${E2E_NUR_EDITOR:-}" ]]; then draft_editor_browser; echo "E2E (draft view only) green."; exit 0; fi
text_edit_browser() {
  echo "Browser E2E: Text ändern …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_TEXT_EDIT:-browser_text_edit}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/text-edit.log"
  TEXT_EDIT_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$TEXT_EDIT_LINK \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_TEXT_EDIT:-browser_text_edit} node "$ROOT/e2e/text-edit.mjs" ||
    { tail -40 "$TMP/text-edit.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_TEXT_EDIT:-}" ]]; then text_edit_browser; echo "E2E (Text ändern only) green."; exit 0; fi
schedule_browser() {
  echo "Browser E2E: scheduled send …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SCHEDULE:-browser_schedule}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/schedule.log"
  SCHEDULE_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$SCHEDULE_LINK DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_SCHEDULE:-browser_schedule} node "$ROOT/e2e/scheduled-send.mjs" ||
    { tail -40 "$TMP/schedule.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_SCHEDULE:-}" ]]; then schedule_browser; echo "E2E (scheduled send only) green."; exit 0; fi
write_send_browser() {
  echo "Browser E2E: write, check, send …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_WRITE_SEND:-browser_write_send}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/write-send.log"
  WRITE_SEND_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$WRITE_SEND_LINK DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_WRITE_SEND:-browser_write_send} node "$ROOT/e2e/write-send.mjs" ||
    { tail -40 "$TMP/write-send.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_WRITE_SEND:-}" ]]; then write_send_browser; echo "E2E (write and send only) green."; exit 0; fi
audit_browser() {
  echo "Browser E2E: audit log …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_AUDIT:-browser_audit}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/audit.log"
  AUDIT_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  AUDIT_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE ADMIN_LINK=$AUDIT_ADMIN MEMBER_LINK=$AUDIT_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_AUDIT:-browser_audit} node "$ROOT/e2e/audit-log.mjs" ||
    { tail -40 "$TMP/audit.log"; exit 1; }
}
if [[ -n "${E2E_NUR_AUDIT:-}" ]]; then audit_browser; echo "E2E (audit log only) green."; exit 0; fi
settings_browser() {
  echo "Browser E2E: settings and branding …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SETTINGS:-browser_settings}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/settings.log"
  SETTINGS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$SETTINGS_ADMIN \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_SETTINGS:-browser_settings} node "$ROOT/e2e/settings.mjs" ||
    { tail -40 "$TMP/settings.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_SETTINGS:-}" ]]; then settings_browser; echo "E2E (settings only) green."; exit 0; fi
media_browser() {
  echo "Browser E2E: media …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_MEDIA:-browser_media}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/media.log"
  MEDIA_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$MEDIA_ADMIN \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_MEDIA:-browser_media} node "$ROOT/e2e/media.mjs" ||
    { tail -40 "$TMP/media.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_MEDIA:-}" ]]; then media_browser; echo "E2E (media only) green."; exit 0; fi
selection_browser() {
  echo "Browser E2E: ticking several drafts …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SELECTION:-browser_selection}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/selection.log"
  SELECTION_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  # The browser test moves this person into a group that may only read, before they use the link.
  SELECTION_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$SELECTION_ADMIN MEMBER_LINK=$SELECTION_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_SELECTION:-browser_selection} node "$ROOT/e2e/draft-selection.mjs" ||
    { tail -40 "$TMP/selection.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_SELECTION:-}" ]]; then selection_browser; echo "E2E (draft selection only) green."; exit 0; fi
ui_fixes_browser() {
  echo "Browser E2E: defects found in 1.0.0 (Chromium, Firefox, WebKit) …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_UI_FIXES:-browser_ui_fixes}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/ui-fixes.log"
  UI_FIXES_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$UI_FIXES_ADMIN node "$ROOT/e2e/ui-fixes.mjs" ||
    { tail -40 "$TMP/ui-fixes.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_UI_FIXES:-}" ]]; then ui_fixes_browser; echo "E2E (UI fixes only) green."; exit 0; fi
gallery_browser() {
  echo "Browser E2E: drafts as tiles or list …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_GALLERY:-browser_gallery}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/gallery.log"
  GALLERY_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$GALLERY_ADMIN node "$ROOT/e2e/draft-gallery.mjs" ||
    { tail -40 "$TMP/gallery.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_GALLERY:-}" ]]; then gallery_browser; echo "E2E (draft gallery only) green."; exit 0; fi
phone_menu_browser() {
  echo "Browser E2E: phone without a bottom bar …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_PHONE_MENU:-browser_phone_menu}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/phone-menu.log"
  PHONE_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  # The browser test gives these two a role with few rights before they use the link.
  PHONE_CONTACTS=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  PHONE_READER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email noah.neu@example.test --name "Noah Neu")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$PHONE_ADMIN CONTACTS_LINK=$PHONE_CONTACTS READER_LINK=$PHONE_READER \
    node "$ROOT/e2e/phone-menu.mjs" ||
    { tail -40 "$TMP/phone-menu.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_PHONE_MENU:-}" ]]; then phone_menu_browser; echo "E2E (phone menu only) green."; exit 0; fi
convert_blocks_browser() {
  echo "Browser E2E: pasted mail into blocks …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  # The fake Claude API, as for the AI help: the program never talks to the real one here.
  node "$ROOT/e2e/claude-mock.mjs" "$TMP/convert-claude-port" &
  CLAUDE_PID=$!
  for _ in $(seq 1 100); do [[ -s "$TMP/convert-claude-port" ]] && break; sleep 0.1; done
  CLAUDE_MOCK=http://127.0.0.1:$(cat "$TMP/convert-claude-port")
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_CONVERT:-browser_convert}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/convert.log" NEWSLETTER_CLAUDE_API_URL="$CLAUDE_MOCK"
  CONVERT_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$CONVERT_LINK CLAUDE_MOCK=$CLAUDE_MOCK \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_CONVERT:-browser_convert} node "$ROOT/e2e/convert-blocks.mjs" ||
    { kill "$CLAUDE_PID" 2>/dev/null || true; tail -40 "$TMP/convert.log"; exit 1; }
  kill "$CLAUDE_PID" 2>/dev/null || true
}
if [[ -n "${E2E_ONLY_CONVERT:-}" ]]; then convert_blocks_browser; echo "E2E (convert blocks only) green."; exit 0; fi
contact_delete_browser() {
  echo "Browser E2E: deleting recipients …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_CONTACT_DELETE:-browser_contact_delete}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/contact-delete.log"
  DELETE_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  # The browser test puts this person into "Adresspflege" (may tag, may not delete) before they use the link.
  DELETE_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$DELETE_ADMIN MEMBER_LINK=$DELETE_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_CONTACT_DELETE:-browser_contact_delete} node "$ROOT/e2e/contact-delete.mjs" ||
    { tail -40 "$TMP/contact-delete.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_CONTACT_DELETE:-}" ]]; then contact_delete_browser; echo "E2E (deleting recipients only) green."; exit 0; fi
page_loading_browser() {
  echo "Browser E2E: no page stays in its loading state …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_PAGE_LOADING:-browser_page_loading}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/page-loading.log"
  PAGE_LOADING_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE ADMIN_LINK=$PAGE_LOADING_ADMIN node "$ROOT/e2e/page-loading.mjs" ||
    { tail -40 "$TMP/page-loading.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_PAGE_LOADING:-}" ]]; then page_loading_browser; echo "E2E (page loading only) green."; exit 0; fi
access_browser() {
  echo "Browser E2E: access by role …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ACCESS:-browser_access}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/access.log" -- --mcp-http
  ACCESS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  ACCESS_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email noah.neu@example.test --name "Noah Neu")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$ACCESS_ADMIN MEMBER_LINK=$ACCESS_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_ACCESS:-browser_access} node "$ROOT/e2e/access.mjs" ||
    { tail -40 "$TMP/access.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_ACCESS:-}" ]]; then access_browser; echo "E2E (access only) green."; exit 0; fi
resubscribe_browser() {
  echo "Browser E2E: resubscribe …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_RESUBSCRIBE:-browser_resubscribe}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/resubscribe.log"
  RESUBSCRIBE_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  # The browser test puts this person into "Adresspflege" (may change recipients, may not resubscribe without a mail).
  RESUBSCRIBE_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$RESUBSCRIBE_ADMIN MEMBER_LINK=$RESUBSCRIBE_MEMBER \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_RESUBSCRIBE:-browser_resubscribe} node "$ROOT/e2e/resubscribe.mjs" ||
    { tail -40 "$TMP/resubscribe.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_RESUBSCRIBE:-}" ]]; then resubscribe_browser; echo "E2E (resubscribe only) green."; exit 0; fi
mail_editor_browser() {
  echo "Browser E2E: mail editor …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_MAIL_EDITOR:-browser_mail_editor}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/mail-editor.log"
  MAIL_EDITOR_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$MAIL_EDITOR_LINK \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_MAIL_EDITOR:-browser_mail_editor} node "$ROOT/e2e/mail-editor.mjs" ||
    { tail -40 "$TMP/mail-editor.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_MAIL_EDITOR:-}" ]]; then mail_editor_browser; echo "E2E (mail editor only) green."; exit 0; fi
ai_assist_browser() {
  echo "Browser E2E: AI help in the mail editor …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  # A fake of the Claude API on its own port; the program talks to it (E2E build only), never to the real one.
  node "$ROOT/e2e/claude-mock.mjs" "$TMP/claude-port" &
  CLAUDE_PID=$!
  for _ in $(seq 1 100); do [[ -s "$TMP/claude-port" ]] && break; sleep 0.1; done
  CLAUDE_MOCK=http://127.0.0.1:$(cat "$TMP/claude-port")
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_AI_ASSIST:-browser_ai_assist}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/ai-assist.log" NEWSLETTER_CLAUDE_API_URL="$CLAUDE_MOCK" NEWSLETTER_CLAUDE_TIMEOUT_MS=4000
  AI_ASSIST_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  BASE=$BASE VERWALTER_LINK=$AI_ASSIST_LINK CLAUDE_MOCK=$CLAUDE_MOCK \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_AI_ASSIST:-browser_ai_assist} node "$ROOT/e2e/ai-assist.mjs" ||
    { kill "$CLAUDE_PID" 2>/dev/null || true; tail -40 "$TMP/ai-assist.log"; exit 1; }
  kill "$CLAUDE_PID" 2>/dev/null || true
}
if [[ -n "${E2E_ONLY_AI_ASSIST:-}" ]]; then ai_assist_browser; echo "E2E (AI help only) green."; exit 0; fi
signup_mails_browser() {
  echo "Browser E2E: signup mails …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SIGNUP_MAILS:-browser_signup_mails}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/signup-mails.log"
  SIGNUP_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$SIGNUP_ADMIN \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_SIGNUP_MAILS:-browser_signup_mails} DB_ROOT_PW=$DB_ROOT_PW \
    node "$ROOT/e2e/signup-mails.mjs" ||
    { tail -40 "$TMP/signup-mails.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_SIGNUP_MAILS:-}" ]]; then signup_mails_browser; echo "E2E (signup mails only) green."; exit 0; fi
filters_browser() {
  neue_db "$DB_CONTAINER" browser_filters
  app_start "$ROOT/target/debug/newsletter" "$TMP/filters.log"
  docker exec "$SQL_CONTAINER" mariadb -uroot -p"$DB_ROOT_PW" browser_filters -e "
    INSERT INTO tags (mandant_id,kennung,name) VALUES (1,'info','Patienteninfo'),(1,'concert','Konzerte'),(1,'board','Vorstand'),(1,'alumni','Ehemalige');
    INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES
    ('anna@example.test','subscribed','website',NOW(),UUID()),('ben@example.test','subscribed','website',NOW(),UUID()),
    ('clara@example.test','subscribed','website',NOW(),UUID()),('dora@example.test','subscribed','website',NOW(),UUID()),
    ('emil@example.test','pending','website',NOW(),UUID());
    INSERT INTO contact_tags (contact_id,tag_id,seit,herkunft)
    SELECT c.id,t.id,NOW(),'verwaltung' FROM contacts c CROSS JOIN tags t WHERE
      (t.kennung='info' AND c.email NOT LIKE 'dora%') OR (t.kennung='concert' AND c.email NOT LIKE 'ben%' AND c.email NOT LIKE 'emil%')
      OR (t.kennung='board' AND c.email LIKE 'ben%') OR (t.kennung='alumni' AND c.email LIKE 'clara%');"
  VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email admin@example.test --name Anne)
  BASE=$BASE VERWALTER_LINK=$VERWALTER_LINK node "$ROOT/e2e/browser.mjs" --filters
  VIEWS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  VIEWS_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster" --gruppe Adresspflege)
  BASE=$BASE ADMIN_LINK=$VIEWS_ADMIN MEMBER_LINK=$VIEWS_MEMBER node "$ROOT/e2e/saved-views.mjs"
}
if [[ -n "${E2E_ONLY_FILTERS:-}" ]]; then filters_browser; echo "E2E (filters only) green."; exit 0; fi
list_filters_browser() {
  echo "Browser E2E: filter bar of sends, people, tags and forms …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" browser_list_filters
  app_start "$ROOT/target/debug/newsletter" "$TMP/list-filters.log"
  local admin subject
  admin=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster" --gruppe Adresspflege >/dev/null
  app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email tom.muster@example.test --name "Tom Muster" >/dev/null
  printf 'Guten Tag,\n\nhier sind unsere Neuigkeiten.\n' >"$TMP/list-filters.txt"
  for subject in Herbstbrief Chorprobe Winterbrief; do
    app_befehl "$ROOT/target/debug/newsletter" campaign create --subject "$subject" --text "$TMP/list-filters.txt" >/dev/null
  done
  # The paused send keeps one open delivery, otherwise the send worker finishes it.
  docker exec "$SQL_CONTAINER" mariadb -uroot -p"$DB_ROOT_PW" browser_list_filters -e "
    INSERT INTO tags (mandant_id,kennung,name) VALUES (1,'choir','Chor'),(1,'board','Vorstand');
    INSERT INTO contacts (email,status,source,unsubscribe_token) VALUES ('anna@example.test','subscribed','website',UUID());
    UPDATE campaigns SET status='done', approved_at='2026-10-05 10:00:00', finished_at='2026-10-05 11:00:00' WHERE subject='Herbstbrief';
    UPDATE campaigns SET status='done', approved_at='2026-11-20 10:00:00', finished_at='2026-11-20 11:00:00' WHERE subject='Chorprobe';
    INSERT INTO campaign_tags (campaign_id,tag_id,bucket) SELECT c.id,t.id,'any' FROM campaigns c JOIN tags t ON t.kennung='choir' WHERE c.subject='Chorprobe';
    UPDATE campaigns SET tag_id=(SELECT id FROM tags WHERE kennung='choir') WHERE subject='Chorprobe';
    UPDATE campaigns SET status='paused', approved_at='2026-11-25 10:00:00' WHERE subject='Winterbrief';
    INSERT INTO deliveries (campaign_id,contact_id,status,next_attempt_at)
      SELECT c.id,k.id,'pending',NOW() FROM campaigns c CROSS JOIN contacts k WHERE c.subject='Winterbrief';
    INSERT INTO deliveries (campaign_id,contact_id,status,next_attempt_at,sent_at)
      SELECT c.id,k.id,'sent',c.finished_at,c.finished_at FROM campaigns c CROSS JOIN contacts k WHERE c.status='done';"
  BASE=$BASE ADMIN_LINK=$admin DB_CONTAINER=$SQL_CONTAINER DB_ROOT_PW=$DB_ROOT_PW node "$ROOT/e2e/list-filters.mjs" || { tail -40 "$TMP/list-filters.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_LIST_FILTERS:-}" ]]; then list_filters_browser; echo "E2E (list filters only) green."; exit 0; fi
status_icons_browser() {
  echo "Browser E2E: status symbols of the recipients …"
  app_stopp
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_STATUS:-browser_status}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/status.log"
  # One recipient per status; „unzustellbar“ is a subscriber whose last delivery failed.
  docker exec "$SQL_CONTAINER" mariadb -uroot -p"$DB_ROOT_PW" "${E2E_BROWSER_DB_STATUS:-browser_status}" -e "
    INSERT INTO contacts (email,status,source,signup_at,unsubscribe_token) VALUES
    ('frieda@example.test','ohne','website',NOW(),UUID()),('emil@example.test','cleaned','website',NOW(),UUID()),
    ('dora@example.test','unsubscribed','website',NOW(),UUID()),('clara@example.test','subscribed','website',NOW(),UUID()),
    ('ben@example.test','pending','website',NOW(),UUID()),('anna@example.test','subscribed','website',NOW(),UUID());
    INSERT INTO campaigns (subject, body_text) VALUES ('Beispiel', 'Beispieltext');
    INSERT INTO deliveries (campaign_id, contact_id, status, next_attempt_at)
      SELECT LAST_INSERT_ID(), id, 'failed', NOW() FROM contacts WHERE email = 'clara@example.test';
    INSERT INTO contacts (email,status,source,signup_at,unsubscribed_at,unsubscribe_token)
      VALUES ('gina@example.test','unsubscribed','website',NOW(),NOW(),UUID());
    INSERT INTO confirmation_mails (mark,contact_id,mail_server_id,email_norm,sent_at,failed_at,failure_detail)
      SELECT REPEAT('a',32), id, 1, email_norm, NOW(3), NOW(3), 'permanent error (550): 5.1.1 User unknown'
      FROM contacts WHERE email = 'gina@example.test'"
  STATUS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email admin@example.test --name Anne)
  BASE=$BASE VERWALTER_LINK=$STATUS_ADMIN node "$ROOT/e2e/status-icons.mjs" || { tail -40 "$TMP/status.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_STATUS:-}" ]]; then status_icons_browser; echo "E2E (status only) green."; exit 0; fi
templates_browser() {
  echo "Browser E2E: templates …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_TEMPLATES:-browser_templates}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/templates.log"
  TEMPLATES_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  # The browser test moves this person into a group that may only read, before they use the link.
  TEMPLATES_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$TEMPLATES_ADMIN MEMBER_LINK=$TEMPLATES_MEMBER \
    node "$ROOT/e2e/templates.mjs" ||
    { tail -40 "$TMP/templates.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_TEMPLATES:-}" ]]; then templates_browser; echo "E2E (templates only) green."; exit 0; fi
overview_browser() {
  echo "Browser E2E: overview with charts …"
  if [[ -n "${APP_PID:-}" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_OVERVIEW:-browser_overview}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/overview.log"
  OVERVIEW_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$OVERVIEW_ADMIN \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_OVERVIEW:-browser_overview} node "$ROOT/e2e/overview.mjs" ||
    { tail -40 "$TMP/overview.log"; exit 1; }
  # Arranging the overview runs on the data of the charts test, with two people of its own.
  LAYOUT_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email anna@example.test --name "Anna Beispiel" --gruppe Verwaltung)
  OTHER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email ben@example.test --name "Ben Beispiel" --gruppe Verwaltung)
  BASE=$BASE LAYOUT_LINK=$LAYOUT_LINK OTHER_LINK=$OTHER_LINK node "$ROOT/e2e/overview-layout.mjs" ||
    { tail -40 "$TMP/overview.log"; exit 1; }
}
undeliverable_browser() {
  echo "Browser E2E: a returned confirmation mail on the address page …"
  # The Rust tests send the mails, put the bounces into their own mailbox and start e2e/undeliverable.mjs.
  UNDELIVERABLE_BROWSER=1 cargo test --features e2e --test e2e -- --test-threads=1 \
    bn_returned_confirmation_mail bn_refused_confirmation_mail bn_general_refusal bn_resend_to_a_waiting_address
}
resend_browser() {
  echo "Browser E2E: send a newsletter again after an outage …"
  # The Rust test runs the send against its own failing mail server and starts e2e/resend.mjs.
  RESEND_BROWSER=1 cargo test --features e2e --test e2e -- --test-threads=1 ru_after_an_outage
}
if [[ -n "${E2E_ONLY_RESEND:-}" ]]; then resend_browser; echo "E2E (resend only) green."; exit 0; fi
if [[ -n "${E2E_ONLY_UNDELIVERABLE:-}" ]]; then undeliverable_browser; echo "E2E (undeliverable only) green."; exit 0; fi
if [[ -n "${E2E_ONLY_OVERVIEW:-}" ]]; then overview_browser; echo "E2E (overview only) green."; exit 0; fi
drafts_browser() {
  echo "Browser-E2E zu Entwürfen und Versänden …"
  # Own instance with an empty database: the lists start empty.
  if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ENTWUERFE:-browser_entwuerfe}"
  app_start "$ROOT/target/debug/newsletter" "$TMP/entwuerfe.log"
  ENTWUERFE_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email redaktion@example.test --name Redaktion)
  # A second person; the browser test gives them a role without the right to see recipients.
  MEMBER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
  BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$ENTWUERFE_LINK MEMBER_LINK=$MEMBER_LINK \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_ENTWUERFE:-browser_entwuerfe} node "$ROOT/e2e/entwuerfe.mjs" ||
    { cat "$TMP/entwuerfe.log"; exit 1; }
}
if [[ -n "${E2E_NUR_ENTWUERFE:-}" ]]; then drafts_browser; echo "E2E (drafts and sends only) green."; exit 0; fi
statistics_browser() {
  echo "Browser E2E: simple and detailed statistics …"
  servers_stop
  neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_STATISTICS:-browser_statistics}"
  APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/statistics.log"
  STATISTICS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
  STATISTICS_SECOND=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email paula@example.test --name "Paula Praxis")
  BASE=$BASE SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$STATISTICS_ADMIN SECOND_LINK=$STATISTICS_SECOND \
    DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_STATISTICS:-browser_statistics} node "$ROOT/e2e/statistics.mjs" ||
    { tail -40 "$TMP/statistics.log"; exit 1; }
}
if [[ -n "${E2E_ONLY_STATISTICS:-}" ]]; then statistics_browser; echo "E2E (statistics only) green."; exit 0; fi
if [[ -z "$NUR" ]] && part browser-core; then
filters_browser
list_filters_browser
status_icons_browser
app_stopp
echo "Browser-E2E: erste Einrichtung ohne Mailserver …"
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_SETUP:-browser_setup}"
APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/setup.log"
SETUP_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email einrichtung@example.test --name Einrichtung)
VERWALTER_LINK=$SETUP_LINK node "$ROOT/e2e/setup.mjs" || { cat "$TMP/setup.log"; exit 1; }
app_stopp
# Second instance with freely invented texts: the UI shows what is in the database. Own database, because
# `e2e-seed` fills it once at startup (afterwards the administration rules).
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_TEXTE:-browser_texte}"
app_start "$ROOT/target/debug/newsletter" "$TMP/texte.log" -- \
  --heading "Neues aus dem Verein" \
  --intro "Bleiben Sie auf dem Laufenden <b>jetzt</b>." \
  --button "Eintragen" \
  --topic "Neuigkeiten aus dem Verein"
BASE_TEXTE=$BASE
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB:-browser}"
app_start "$ROOT/target/debug/newsletter" "$TMP/app.log" -- --mcp-http --proxies 127.0.0.1
APP_BROWSER_PID=$APP_PID APP_BROWSER_BASE=$BASE APP_BROWSER_DB_URL=$APP_DB_URL
# Third instance with two newsletters. The administration for that comes with stage D, until then directly in the
# database.
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ABOS:-browser_abos}"
app_start "$ROOT/target/debug/newsletter" "$TMP/abos.log"
ABOS_PID=$APP_PID BASE_ABOS=$BASE
docker exec "$SQL_CONTAINER" mariadb -uroot -p"$DB_ROOT_PW" "${E2E_BROWSER_DB_ABOS:-browser_abos}" -e \
  "UPDATE newsletters SET name = 'Praxis-Neuigkeiten', beschreibung = 'Neues aus der Praxis, etwa einmal im Monat';
   INSERT INTO newsletters (mandant_id, kennung, name, beschreibung) VALUES
     (1, 'rezepte', 'Rezepte & Tipps', 'Monatliche Ernährungstipps');
   INSERT INTO signup_mails (mandant_id, newsletter_id, kind, enabled, subject, body_text, blocks, published_at, published_by)
     SELECT 1, id, 'page_signup', 1, 'Rezepte aus der Küche', 'Jeden Monat ein Rezept.',
       JSON_ARRAY(JSON_OBJECT('type', 'form', 'email_label', 'Ihre E-Mail-Adresse', 'email_placeholder', '',
         'button_label', 'Anmelden', 'consent_text', 'Ich möchte die Rezepte per E-Mail erhalten.')), UTC_TIMESTAMP(), 'e2e'
     FROM newsletters WHERE kennung = 'rezepte'"
# From here the second instance and its database apply again (`app_befehl` for the first administrator).
APP_PID=$APP_BROWSER_PID BASE=$APP_BROWSER_BASE APP_DB_URL=$APP_BROWSER_DB_URL
BASE=$BASE BASE_TEXTE=$BASE_TEXTE BASE_ABOS=$BASE_ABOS MAILPIT_API=$E2E_MAILPIT_API node "$ROOT/e2e/browser.mjs" ||
  { cat "$TMP/app.log" "$TMP/texte.log" "$TMP/abos.log"; exit 1; }
kill "$ABOS_PID" 2>/dev/null || true
wait "$ABOS_PID" 2>/dev/null || true
ABOS_PID=""

echo "Browser-E2E der Verwalter-Oberfläche …"
# First administrator as on the server: one-time link from `newsletter benutzer anlegen`.
VERWALTER_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef)
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$VERWALTER_LINK \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB:-browser} node "$ROOT/e2e/verwaltung.mjs" ||
  { cat "$TMP/app.log"; exit 1; }
echo "Browser-E2E der Anmeldung mit Passwort …"
kill "$APP_PID" 2>/dev/null || true
wait "$APP_PID" 2>/dev/null || true
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ANMELDUNG:-browser_anmeldung}"
app_start "$ROOT/target/debug/newsletter" "$TMP/anmeldung.log" -- --mcp-http
# The first person from the server has rights over all customers; the second is an ordinary staff member.
app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef >/dev/null
EINLADUNG=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
EINLADUNG3=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email ada.muster@example.test --name "Ada Muster")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API EINLADUNG=$EINLADUNG EINLADUNG3=$EINLADUNG3 \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_ANMELDUNG:-browser_anmeldung} node "$ROOT/e2e/anmeldung.mjs" ||
  { cat "$TMP/anmeldung.log"; exit 1; }
fi

if part browser-admin; then

if [[ -z "${E2E_NUR_REMOVE:-}${E2E_NUR_IMPORT:-}${E2E_NUR_TAGS:-}${E2E_NUR_ASSIGN:-}${E2E_NUR_MAILSERVERS:-}${E2E_ONLY_LAYOUT:-}" ]]; then
echo "Browser E2E: connection and DNS check of a mail server …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_MAIL_CHECK:-browser_mail_check}"
# The script plays the mail server and the DNS; the program trusts its certificate (E2E build only).
DNS_PORT=$(node -e 'const s=require("dgram").createSocket("udp4");s.bind(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
SMTP_PORT=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
SMTP_DIR=$(mktemp -d "$TMP/smtp.XXXXXX")
openssl req -x509 -newkey rsa:2048 -nodes -keyout "$SMTP_DIR/key.pem" -out "$SMTP_DIR/cert.pem" -days 1 -subj /CN=localhost \
  -addext "subjectAltName=DNS:localhost" -addext "basicConstraints=critical,CA:FALSE" 2>/dev/null
APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/mail-check.log" \
  NEWSLETTER_DNS_SERVER="127.0.0.1:$DNS_PORT" NEWSLETTER_SMTP_TEST_ROOT="$SMTP_DIR/cert.pem"
CHECK_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
BASE=$BASE ADMIN_LINK=$CHECK_LINK DNS_PORT=$DNS_PORT SMTP_PORT=$SMTP_PORT SMTP_KEY=$SMTP_DIR/key.pem \
  SMTP_CERT=$SMTP_DIR/cert.pem node "$ROOT/e2e/mail-check.mjs" || { cat "$TMP/mail-check.log"; rm -rf "$SMTP_DIR"; exit 1; }
rm -rf "$SMTP_DIR"
fi
if [[ -n "${E2E_NUR_MAILCHECK:-}" ]]; then echo "E2E (mail check only) green."; exit 0; fi

if [[ -z "${E2E_NUR_REMOVE:-}${E2E_NUR_IMPORT:-}${E2E_NUR_TAGS:-}${E2E_NUR_ASSIGN:-}${E2E_NUR_MAILSERVERS:-}" ]]; then
echo "Browser E2E: every page fits the screen …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_LAYOUT:-browser_layout}"
# The release pictures also show "Assistent verbinden".
APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/layout.log" ${RELEASE_IMAGES:+-- --mcp-http}
LAYOUT_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$LAYOUT_LINK DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_LAYOUT:-browser_layout} \
  node "$ROOT/e2e/layout.mjs" ||
  { tail -40 "$TMP/layout.log"; exit 1; }
fi
if [[ -n "${E2E_ONLY_LAYOUT:-}" ]]; then echo "E2E (layout only) green."; exit 0; fi

if [[ -z "${E2E_NUR_REMOVE:-}${E2E_NUR_IMPORT:-}${E2E_NUR_TAGS:-}${E2E_NUR_ASSIGN:-}" ]]; then
echo "Browser E2E: mail servers …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_MAILSERVERS:-browser_mailservers}"
MS_DNS_PORT=$(node -e 'const s=require("dgram").createSocket("udp4");s.bind(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
APP_SMTP_FROM='' app_start "$ROOT/target/debug/newsletter" "$TMP/mailservers.log" NEWSLETTER_DNS_SERVER="127.0.0.1:$MS_DNS_PORT"
MS_ADMIN=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
MS_MEMBER=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster")
BASE=$BASE DNS_PORT=$MS_DNS_PORT MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$MS_ADMIN MEMBER_LINK=$MS_MEMBER \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_MAILSERVERS:-browser_mailservers} node "$ROOT/e2e/mailservers.mjs" || { cat "$TMP/mailservers.log"; exit 1; }
fi
if [[ -n "${E2E_NUR_MAILSERVERS:-}" ]]; then echo "E2E (mail servers only) green."; exit 0; fi

if [[ -z "${E2E_NUR_REMOVE:-}${E2E_NUR_IMPORT:-}${E2E_NUR_ASSIGN:-}" ]]; then
echo "Browser-E2E zu Tags und Vormerkung …"
# Own instance with website key and Turnstile fake (the browser script starts it itself).
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_TAGS:-browser_tags}"
TURNSTILE_PORT=$(node -e 'const s=require("net").createServer().listen(0,"127.0.0.1",()=>{console.log(s.address().port);s.close()})')
WEBSITE_KEY=website-schluessel-nur-fuer-tests-0123456789
app_start "$ROOT/target/debug/newsletter" "$TMP/tags.log" NEWSLETTER_TURNSTILE_VERIFY_URL="http://127.0.0.1:$TURNSTILE_PORT/" -- \
  --website-key "$WEBSITE_KEY" --turnstile-secret turnstile-geheim
TAGS_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef)
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API VERWALTER_LINK=$TAGS_LINK WEBSITE_KEY=$WEBSITE_KEY \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_TAGS:-browser_tags} \
  TURNSTILE_PORT=$TURNSTILE_PORT node "$ROOT/e2e/tags.mjs" ||
  { cat "$TMP/tags.log"; exit 1; }
fi
if [[ -n "${E2E_NUR_TAGS:-}" ]]; then echo "E2E (nur Tags) grün."; exit 0; fi

if [[ -z "${E2E_NUR_REMOVE:-}${E2E_NUR_IMPORT:-}" ]]; then
echo "Browser E2E: assign to another customer and page per person …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_ASSIGN:-browser_assign}"
app_start "$ROOT/target/debug/newsletter" "$TMP/assign.log"
ASSIGN_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email mia.muster@example.test --name "Mia Muster" >/dev/null
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$ASSIGN_LINK \
  DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_ASSIGN:-browser_assign} node "$ROOT/e2e/assign.mjs" ||
  { cat "$TMP/assign.log"; exit 1; }
fi
if [[ -n "${E2E_NUR_ASSIGN:-}" ]]; then echo "E2E (assign only) grün."; exit 0; fi

if [[ -z "${E2E_NUR_IMPORT:-}" ]]; then
echo "Browser E2E: deactivate and delete a newsletter …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_REMOVE:-browser_remove}"
app_start "$ROOT/target/debug/newsletter" "$TMP/remove.log"
REMOVE_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API SMTP_ADDR=$E2E_SMTP_ADDR ADMIN_LINK=$REMOVE_LINK DB_CONTAINER=$SQL_CONTAINER DB_NAME=${E2E_BROWSER_DB_REMOVE:-browser_remove} \
  node "$ROOT/e2e/newsletter-remove.mjs" ||
  { cat "$TMP/remove.log"; exit 1; }
fi
if [[ -n "${E2E_NUR_REMOVE:-}" ]]; then echo "E2E (deactivate and delete only) grün."; exit 0; fi

if [[ -z "${E2E_NUR_IMPORT:-}" ]]; then
echo "Browser E2E: limits of granting and removing rights …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_RIGHTS:-browser_rights}"
app_start "$ROOT/target/debug/newsletter" "$TMP/rights.log"
RIGHTS_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name Chef)
mkdir -p "$TMP/rights-images"
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API OUT=$TMP/rights-images CHEF_LINK=$RIGHTS_LINK node "$ROOT/scripts/rights-images.mjs" ||
  { tail -40 "$TMP/rights.log"; exit 1; }
fi

echo "Browser E2E: Mailchimp import with tags …"
if [[ -n "$APP_PID" ]]; then kill "$APP_PID" 2>/dev/null || true; wait "$APP_PID" 2>/dev/null || true; APP_PID=""; fi
neue_db "$DB_CONTAINER" "${E2E_BROWSER_DB_IMPORT:-browser_import}"
app_start "$ROOT/target/debug/newsletter" "$TMP/import.log"
IMPORT_LINK=$(app_befehl "$ROOT/target/debug/newsletter" benutzer anlegen --email chef@example.test --name "Clara Chef")
BASE=$BASE MAILPIT_API=$E2E_MAILPIT_API ADMIN_LINK=$IMPORT_LINK node "$ROOT/e2e/import.mjs" ||
  { cat "$TMP/import.log"; exit 1; }
if [[ -n "${E2E_NUR_IMPORT:-}" ]]; then echo "E2E (import only) green."; exit 0; fi
page_loading_browser
ui_fixes_browser
fi

if part browser-write; then
write_send_browser
draft_editor_browser
text_edit_browser
schedule_browser
drafts_browser
signup_mails_browser
editability_browser
audit_browser
media_browser
fi

if part browser-content; then
settings_browser
selection_browser
gallery_browser
phone_menu_browser
groups_browser
symbol_browser
domains_browser
address_browser
templates_browser
overview_browser
statistics_browser
contact_delete_browser
resubscribe_browser
access_browser
mail_editor_browser
ai_assist_browser
convert_blocks_browser
undeliverable_browser
resend_browser
fi
echo "E2E grün."
