# Variables of the .env: today, target, implementation, reason (card 6F928B30)

> Addendum (card 6126F783): the one-time takeover of old `.env` values (column „Implemented“: „takeover …“) has been removed. The program
> no longer reads these variables; update only from v0.12.0 on, older states first to v0.16.0. The table shows the state of card 6F928B30.

Source of the columns „Today“ and „Target“: concept §8.2 (accepted 10.12.). Column „Implemented“: state of this branch.

| Variable | Today | Target | Implemented | Reason |
|---|---|---|---|---|
| `NEWSLETTER_PUBLIC_URL` | mandatory | stays (B) | stays in .env | basis of all links and of the passkey domain |
| `DB_HOST` | mandatory (Swarm) | stays (B) | stays in .env | without a database no administration |
| `DB_PORT, DB_NAME, DB_USER` | 3306, newsletter, newsletter | stays (B), only if different | stays in .env | as DB_HOST |
| `DB_PASSWORD` | secret | stays (B) | Swarm secret | the password cannot be in the database |
| `NEWSLETTER_ENCRYPTION_KEY` | mandatory, secret | stays (B) | stays (Compose .env, Swarm secret) | must never be in the database |
| `STACK` | newsletter | stays (B) | stays in .env | scripts need the name before the start |
| `NEWSLETTER_SWARM_PORT, NEWSLETTER_PORT` | 38090, 8080 | special case (S) | stays, as „Nur Sonderfälle“ | only if the port is taken |
| `NEWSLETTER_BACKUP_COMMAND` | empty | special case (S) | stays, as „Nur Sonderfälle“ | operation of the server |
| `NEWSLETTER_PASSKEY_RP_ID, _ORIGIN` | empty = from PUBLIC_URL | special case (S) | stays, as „Nur Sonderfälle“ | normally derived |
| `NEWSLETTER_ACCENT_COLOR` | #0054a3 | administration (V) | removed from template and settings; takeover on first start | appearance belongs to the customer |
| `NEWSLETTER_SIGNUP_HEADING, _INTRO, _BUTTON, NEWSLETTER_TOPIC` | default texts | administration (V) | removed from template and settings; takeover on first start | reason for the card |
| `NEWSLETTER_CONSENT_VERSION` | 2026-12 | administration (V) | removed from template; state in the database, note in settings | the version belongs to the consent text |
| `NEWSLETTER_REPORT_TO, NEWSLETTER_MCP_TEST_ADDRESSES` | empty | administration (V) | removed from template; takeover, Einstellungen > Adressen | persons change |
| `NEWSLETTER_MCP_HTTP, NEWSLETTER_FOTO_QUELLEN` | off / empty | administration (V, superadmin) | removed from template; takeover, page Server | switches of the installation, without restart |
| `NEWSLETTER_TRUSTED_PROXIES` | empty | automatic (E) + administration | removed from template; private networks automatically, additions under Server | the proxy network is detected |
| `NEWSLETTER_MCP_IMPORT_DIR` | empty | administration per customer (V) | still environment (mount folder), not in the template | operation of the stack, assignment per customer follows |
| `NEWSLETTER_WEBSITE_KEY, NEWSLETTER_TURNSTILE_SECRET` | secret | administration (V) | removed from template; takeover only, settings | encrypted per customer in the database |
| `NEWSLETTER_IMAGE` | ghcr.io/… | fixed (F) | removed from template; fixed in stack/update.sh, cannot be overridden | the image is the product |
| `NEWSLETTER_IMAGE_TAG, _PREVIOUS, NEWSLETTER_MIGRATE_ON_START` | by update.sh | state (Z) | IMAGE_TAG stays as „set by update.sh“; PREVIOUS/MIGRATE no longer in the template | state, not a setting |
| `NEWSLETTER_REPLICAS, _CPU_LIMIT, _MEMORY_LIMIT` | 1, 1.0, 256M | fixed (F) | removed from template; fixed in the stack, cannot be overridden | never changed |
| `RUST_LOG, NEWSLETTER_SEND_MAX_ATTEMPTS, NEWSLETTER_SEND_POLL_MS, NEWSLETTER_TURNSTILE_VERIFY_URL` | info, 4, 5000, Cloudflare | fixed (F) | removed from template, stack and settings; fixed in the program | nobody sets this in operation |
| `NEWSLETTER_PLATFORM, MARIADB_DATABASE, MARIADB_USER, COMPOSE_PROJECT_NAME, MAILPIT_UI_PORT` | defaults | fixed (F) | removed from template; default applies | duplicate names / development only |
| `*_SECRET (DB_PASSWORD_SECRET, ENCRYPTION_KEY_SECRET, WEBSITE_KEY_SECRET, TURNSTILE_SECRET_SECRET, DATABASE_URL_SECRET)` | empty = <STACK>_<purpose> | fixed (F) | removed from template; rule <STACK>_<purpose> applies | renaming never happened |
| `MARIADB_PASSWORD, MARIADB_ROOT_PASSWORD` | by hand (Compose) | generated (E) | setup.sh generates; placeholders in the template | a person never has to know them |
| `NEWSLETTER_ENCRYPTION_KEY_OLD` | empty | only during a change | removed from template; deploy guide „change keys“ | temporary |
| `NEWSLETTER_SENDER_NAME, SMTP_HOST/PORT/TLS/USER/FROM/PASS, NEWSLETTER_SEND_PER_MINUTE/HOUR/DAY` | empty | legacy (A) | removed from template; takeover on update stays, removal in the cleanup version (step 7) | mail servers are in the administration |
| `NEWSLETTER_TRUST_PROXY, NEWSLETTER_LISTEN` | – | A / F | start aborts or fixed 0.0.0.0:8080 | unchanged |
| `DATABASE_URL, DATABASE_URL_FILE` | old way | legacy (A) | only way back | stays until the cleanup version |

Result: `.env.example` has 15 instead of 60 assignments (concept: 8 + 4 special cases, plus Compose placeholders and state of update.sh). The stacks still pass through takeover sources and fixed values (default values), so that an existing `.env` is read on update; there they apply only on the first start.
