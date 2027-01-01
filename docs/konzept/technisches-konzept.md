# Newsletter system: technical concept

As of 3 December 2026, checked against `main` (commit `ad33f9f`), 2nd version. References such as `src/store.rs:150` point to
file and line in this state. What is not yet built is explicitly marked **planned** or **open**.
Supplemented on 4 December 2026 with stage 2, photos from the chat (section 1.5 and the table `fotos` in 2.1). These
parts are checked against commit `186266d`; their line references relate to that state.

**In short:** a single Rust program (axum, tokio, sqlx, lettre) with MariaDB. It serves the pages for
signup, confirmation and unsubscribe, sends confirmation, welcome and newsletter mails over SMTP and
brings two subcommands: `campaign` (create, test, approve, control newsletters) and
`import mailchimp`. Deployment-specific things (name, colour, texts, addresses, credentials) come only from
environment variables and live outside the repo.

## 1. Architecture

![Components](architektur.svg)

| Component | File | Task | State |
|---|---|---|---|
| Start and subcommands | `src/main.rs` | read configuration, connect store, start sending task (`src/main.rs:52`), HTTP server with clean shutdown (`src/main.rs:76`) | built |
| Web | `src/web.rs` | routes `src/web.rs:68-80`, security headers `src/web.rs:87-96`, JSON API | built |
| Reader IP | `src/proxy.rs` | `X-Forwarded-For` only from registered proxies (`src/proxy.rs:47`) | built |
| Store | `src/store.rs` | contacts, migrations at start under `GET_LOCK` (`src/store.rs:107-119`) | built |
| Sending | `src/versand.rs` | newsletters, sends, throttling, retries | built |
| Mailer | `src/mailer.rs` | build mails, SMTP via lettre | built |
| Import | `src/import.rs` | read Mailchimp CSV, merge, reconcile | built |
| Photos from the chat | `src/fotos.rs` | load a photo via the download link of a chat attachment, downscale, store in the database, serve under `/fotos/` (section 1.5) | built (stage 2) |
| UI | `frontend/` | Svelte 5 + Tailwind, embedded into the program at build time | built |
| MCP interface | `src/mcp.rs`, `src/oauth.rs` | operation by Claude (draft, test mail, approval, pause, report, list, import): public under `/mcp` with OAuth (`NEWSLETTER_MCP_HTTP=an`), `newsletter mcp` over stdio only for local tests | built |
| Staff UI | – | staff maintain recipient addresses; rights via user groups, sign-in with passkey | **planned** (section 2.3) |

### 1.1 Signup and double opt-in

| Step | What happens | Evidence |
|---|---|---|
| 1 | `POST /api/anmelden` (JSON: `email`, `einwilligung`, `quelle`, hidden field `website`). Throttle 5 per IP and minute in fixed minute windows, counter in process memory | `src/web.rs:264-276`, `src/main.rs:67` |
| 2 | Honeypot filled → answer “danke”, nothing else. Invalid address or missing checkbox → 422 | `src/web.rs:297-313` |
| 3 | In one transaction with `SELECT … FOR UPDATE`: new → `pending`; waiting/unsubscribed/cleaned → `pending` again with a new token; already subscribed → no change, no mail, same answer | `src/store.rs:137-187`, `src/store.rs:150` |
| 4 | Confirmation mail directly in the request (timeout 30 s). If SMTP fails, the contact stays `pending` and the reader gets an error | `src/web.rs:336-341` |
| 5 | `GET /bestaetigen?token=…` only shows the page; only `POST /api/bestaetigen` confirms (link scanners confirm nothing). Token 32 random bytes, valid 7 days | `src/links.rs:4-7`, `src/store.rs:23-24` |
| 6 | Confirmation: `subscribed`, `confirmed_at`, `confirm_ip`; token deleted; welcome mail with `List-Unsubscribe` | `src/store.rs:202-222` |

### 1.2 Sending

1. `newsletter campaign create` creates a draft (text, optionally HTML); `campaign test ID ADRESSE` sends
   exactly one test mail; at its top are the number of recipients and a random approval code for exactly this version.
2. `campaign approve ID CODE` (only with this code, not with an empty distribution list) creates in one transaction exactly one send per contact with status `subscribed`
   (`src/versand.rs:153-180`); the unique key `deliveries_once` prevents duplicates
   (`migrations/0003_campaigns.sql:26`). A second call changes nothing.
3. The sending task runs every `NEWSLETTER_SEND_POLL_MS` (`src/versand.rs:454-468`). Per database only one
   run at a time (`GET_LOCK`, `src/versand.rs:326`).
4. Per send: check limits per minute/hour/day from the send times in the database (holds across restarts),
   fetch a row with `FOR UPDATE SKIP LOCKED` (`src/versand.rs:368`), unsubscribed contacts → `skipped`, otherwise commit as `sending`
   before the SMTP call.
5. Result: `sent`; temporary error → new attempt after 1, 5, then every 30 minutes
   (`src/versand.rs:45-51`); permanent error → `failed`. If a send hangs longer than 10 minutes in
   `sending` (crash), it becomes `failed` and is **not** sent again (`src/versand.rs:347-355`).
6. No open sends left → newsletter `done`. `campaign report ID` delivers JSON.

Every mail has a footer with a personal unsubscribe link as well as `List-Unsubscribe` and
`List-Unsubscribe-Post` (`src/links.rs`, `src/mailer.rs:115`).

### 1.3 Unsubscribe

- `GET /abmelden?token=…` shows the page, `POST /api/abmelden` unsubscribes. Calling it several times does not change the
  time (`src/store.rs:238-264`).
- One-click per RFC 8058: `POST /abmelden?token=…` directly from the mail program, without JavaScript
  (`src/web.rs:73`, `src/web.rs:465`).
- Invalid link: request a new link by mail (`POST /api/abmeldelink`); mail only to subscribed addresses,
  answer always the same, likewise throttled (`src/web.rs:355-366`).
- Skipped after unsubscribing: sends that were already created become `skipped`.

### 1.4 Import from Mailchimp

`newsletter import mailchimp --angemeldet … --abgemeldet … --bereinigt … [--ausfuehren]` only needs
`DATABASE_URL` and never sends mails (`src/main.rs:40-43`).

- Without `--ausfuehren` a dry run with the same report; with `--ausfuehren` everything in one transaction
  (`src/import.rs:389`, commit `src/import.rs:493`).
- The file determines the status (`subscribed`, `unsubscribed`, `cleaned`). Duplicates are merged,
  inactive wins.
- Reconciliation: inactive ones never become active. Active ones become inactive through an unsubscribed/cleaned row, unless they
  have confirmed again here after that unsubscribe (`confirmed_at` > `UNSUB_TIME`, `src/import.rs:439-444`).
  Waiting ones have no `confirmed_at` and therefore become inactive (see open question 6).
- New contacts get an unsubscribe token; a second run changes nothing.

### 1.5 Photos from the chat (stage 2)

For the first send, photos as `https://` links in the HTML are enough. Stage 2 takes over photos that the person
sends to the assistant in the chat (decisions of 4.12. in `docs/entscheidungen.md`). For this the assistant does
not pass on the image data but the download link of the chat attachment: a phone photo as a tool argument would be
millions of characters of Base64, whereas chat platforms do provide a link for attachments.

| Step | What happens | Evidence |
|---|---|---|
| 1 | Tool `foto_uebernehmen` with `link` (download link of the attachment) and `beschreibung` (alternative text, mandatory, 1 to 300 characters). Right `assistent.versenden` as for the draft. If no source is configured, the tool refuses with a note | `src/mcp.rs:69`, `src/mcp.rs:349-364`, `src/fotos.rs:20` |
| 2 | **Sources:** the link must belong to an origin from `NEWSLETTER_FOTO_QUELLEN` (scheme, name and port, comma-separated; empty = takeover off). Links with a user name are rejected | `src/fotos.rs:28-43`, `src/fotos.rs:62` |
| 3 | **Loading:** without redirects (a forward counts as an error), 20 s time limit, at most **15 MB** (15 × 1024 × 1024 bytes): abort already on a too large `Content-Length`, otherwise while counting the data. 403, 404 and 410 report “Link abgelaufen” | `src/fotos.rs:13`, `:19`, `:66-67`, `:81-87`, `:100-112` |
| 4 | **Processing:** only JPEG, PNG and WebP (recognised by content, not by extension); HEIC is rejected with a note. Edges over 12,000 pixels are not unpacked. Exif rotation applied, wider images downscaled to 1200 pixels (never enlarged), saved again as JPEG with quality 82. Saving again removes Exif data such as location and device | `src/fotos.rs:118-158` |
| 5 | **Storing:** in the table `fotos` (section 2.1) with a random token of 32 bytes (43 characters), so that photos cannot be enumerated | `src/fotos.rs:187-191`, `src/links.rs:3-8` |
| 6 | **Answer:** public link `<NEWSLETTER_PUBLIC_URL>/fotos/<token>.jpg` and a ready `<img>` (at most 600 pixels wide, height to match, alternative text escaped), which the assistant puts into the HTML part with `entwurf_speichern` | `src/fotos.rs:161-174`, `src/mcp.rs:366-379` |
| 7 | **Check on the draft:** `<img src>` only with `https://` or to the own address `/fotos/`; `entwurf_speichern` rejects embedded (`data:`), local and `http://` images with an explanation | `src/mcp.rs:171`, `src/mcp.rs:505-529` |

**Route `GET /fotos/<token>.jpg`** (`src/web.rs:190`, `src/web.rs:361-383`): public and without sign-in, because
mail programs load the images when opening. Only names of 43 characters with `.jpg` are looked up, everything
else and deleted photos give 404, a database error 503. Answer `image/jpeg` with
`Cache-Control: public, max-age=31536000, immutable`, since a photo never changes under its name.

**Deletion after 7 days** (`src/fotos.rs:23-25`, `src/fotos.rs:229-238`): the program deletes photos that are older than 7 days and
occur in no newsletter (the token is in no `campaigns.body_html`, whatever the status).
It cleans up after every new photo (`src/fotos.rs:192`) and hourly in the sending task, the first
time directly after the start (`src/versand.rs:852-864`). Photos in newsletters stay as long as the newsletter
exists; deleting newsletters does not exist today. Reason: mail programs load images even weeks after
sending. Consequence: if the assistant takes a photo out of the draft again, it disappears 7 days after
the takeover; a photo that would only get into a draft more than 7 days after the takeover would already be gone.

**Limits:** the source is tied to the chat platform running in the deployment; its origin is entered in
`NEWSLETTER_FOTO_QUELLEN`. The download links of attachments are often only valid for a short time; the
tool reports expired links understandably. Transparency (PNG, WebP) is lost in the conversion to JPEG.

**Evidence:** E2E test `y_assistent_foto_aus_dem_chat_in_der_test_mail` (`tests/e2e.rs:2800`) with a
recreated chat storage: off without a source, rejection of a foreign source, redirect, non-image, expired link and
missing description; portrait photo rotated and downscaled to 1200 pixels, without Exif; photo in draft and
test mail; after 8 days the photo stays in the newsletter, the unused one is gone (404). For checking the
`<img>` sources: `r_assistent_leerer_verteiler_und_fotos` (`tests/e2e.rs:1503`).

## 2. Data model

### 2.1 Existing

**`contacts`** (`migrations/0001_contacts.sql`, extended by `0002`, `0004`)

| Column | Meaning |
|---|---|
| `email`, `email_norm` | address; `email_norm = LOWER(email)`, unique (`migrations/0001_contacts.sql:6`, `:18`) |
| `status` | `pending`, `subscribed`, `unsubscribed`, `cleaned` (`migrations/0004_cleaned.sql`) |
| `source`, `consent_text_version` | origin (`?quelle=`, otherwise `website`; import: `mailchimp-import`) and version of the consent text |
| `signup_at`, `signup_ip`, `confirmed_at`, `confirm_ip` | proof of consent (UTC, IPv6 up to 45 characters) |
| `unsubscribed_at` | unsubscribe or cleaning |
| `confirm_token`, `confirm_expires_at`, `unsubscribe_token` | 43 characters each, unique |

**`fotos`** (`migrations/0012_fotos.sql`, stage 2, section 1.5)

| Column | Meaning |
|---|---|
| `id` | sequential, internal only |
| `token` | 43 characters, random, unique (`fotos_token`); name in `/fotos/<token>.jpg` |
| `breite`, `hoehe` | pixels after downscaling (width at most 1200) |
| `daten` | JPEG without Exif data (`MEDIUMBLOB`, up to 16 MB; after downscaling mostly 100 to 300 KB) |
| `created_at` | time of the takeover (UTC), index `fotos_created` for deletion after 7 days |

No foreign keys: whether a photo is needed follows from whether its token is in the HTML of a newsletter.
The photos are therefore in the database backup (section 3.4); no separate volume is
needed.

**`campaigns`**: subject, `body_text`, `body_html`, status `draft → approved → sending ⇄ paused → done`.
**`deliveries`**: one row per newsletter and contact, status `pending/sending/sent/failed/skipped`,
`attempts`, `next_attempt_at`, `locked_at`, `last_error`, `sent_at`. Foreign key to `campaigns` with
`ON DELETE CASCADE`, to `contacts` **without** (`migrations/0003_campaigns.sql:29-30`) – a contact can
only be deleted once its sends are gone (important for retention periods, section 4.3).

### 2.2 Known gaps in today's model

- **No history of consent.** If a waiting, unsubscribed or cleaned address signs up again,
  `signup_*` are overwritten and `confirmed_at`, `confirm_ip`, `unsubscribed_at` emptied
  (`src/store.rs:171`). So the proof always shows only the last consent.
- **No event log** in the database (who approved, imported, unsubscribed when).
- **Attribution to people**: via `/mcp` every person signs in with their user (OAuth); tool calls are in the log with the user ID (`event=mcp.tool`).

### 2.3 Planned: staff users and user groups (concept only)

None of this is built and none of it is needed for the first send. **Purpose:** staff maintain the
**recipient addresses** (view, search, create, change, unsubscribe). Writing, testing and
approving newsletters is not part of it; that stays with the subcommand `campaign` or the later operation. What a
staff member may do is determined solely by their **user group**. Staff with the matching right create
further users themselves. Sign-in is only by passkey (WebAuthn); there is no password (as of
4.12.2026, see `docs/entscheidungen.md`).

| Table (planned) | Columns | Purpose |
|---|---|---|
| `users` | `id`, `email` (unique), `name`, `webauthn_handle` (16 random bytes, unique), `created_by` → `users.id`, `created_at`, `last_login_at`, `disabled_at` | staff access. No rights on the user itself. |
| `passkeys` | `id`, `user_id`, `credential_id` (unique), `public_key` (P-256, SEC1), `sign_count`, `name`, `created_at`, `last_used_at` | several passkeys per user; the last one cannot be removed |
| `passkey_challenges` | `challenge_hash`, `purpose` (`anmelden`/`registrieren`), `user_id`, `link_id`, `expires_at` | one-time challenge, 5 minutes |
| `user_groups` | `id`, `name` (unique), `description` | user group, e.g. “Adresspflege”, “Verwaltung” |
| `user_group_members` | `user_id`, `group_id`; PK of both | membership; a user can be in several groups |
| `user_group_rights` | `group_id`, `right`; PK of both | rights of the group, see list below |
| `setup_links` | `id`, `user_id`, `token_hash` (unique), `expires_at`, `used_at`, `requested_ip` | setup link for the first or a new passkey |
| `sessions` | `id`, `user_id`, `token_hash`, `created_at`, `expires_at`, `ip` | sign-in in the browser (cookie `HttpOnly`, `Secure`, `SameSite=Strict`) |
| `consent_events` | `id`, `contact_id`, `at`, `kind` (`signup`, `confirm`, `unsubscribe`, `import`, `clean`, `staff_add`, `staff_change`), `ip`, `source`, `consent_text_version`, `user_id` NULL, `note` | history of the proof instead of overwriting (gap 2.2) |
| `audit_log` | `id`, `at`, `user_id` NULL, `actor` (`web`, `cli`, `system`), `action`, `object_type`, `object_id`, `details` (JSON, without addresses) | log: who changed what when |

**Rights** (fixed list in the program, assignment to the group in the database): `kontakte.lesen`,
`kontakte.anlegen`, `kontakte.aendern`, `kontakte.abmelden`, `kontakte.export`, `benutzer.verwalten`
(create, lock users, assign groups), `gruppen.verwalten`. Every route checks exactly one right; without a
group a user may do nothing. The first user is created via a subcommand on the server which prints a
one-time setup link; there is no default access. The last user with `benutzer.verwalten` cannot be locked.

**Creating users:** whoever has `benutzer.verwalten` sets name, address and groups. The program
sends an invitation with a one-time link (48 hours); the new user sets up their passkey through it.

**Passkey:** ES256 with `residentKey` and `userVerification` “required”, without attestation. The challenge
is valid for 5 minutes, once and only for its purpose; origin, RP ID, user verification and signature are checked,
a counter going backwards is rejected. To the outside there is the same answer for every error.

**New passkey:** “Kein Passkey zur Hand?” takes the address and always answers the same (no hint whether
the user exists); alternatively an administrator sends the link. The link contains 32 random bytes, only the
hash is stored, usable once; self-requested it is valid for 60 minutes, sent by an administrator 48 hours. After redeeming it all sessions of the user end. Throttling per address and IP as for
reader signup.

**Addresses that staff create or change:**

- *Creating:* proposal as default: the contact is created as `pending` with `source = "mitarbeiter"` and
  gets the normal confirmation mail. It becomes active only through its own confirmation; the proof is
  then the same as for the form signup. Setting active directly without confirmation would only be justifiable with a mandatory field
  “Where does the consent come from” (`consent_events.note`), see decision 9.
- *Changing the address:* counts as a new address, so a new confirmation mail to the new address; until then
  the old one stays valid.
- *Unsubscribing:* immediately, without a confirmation prompt. Staff **cannot** set an unsubscribed or cleaned contact
  active again; that is only possible through a new signup by the reader.
- Each of these actions writes a row into `consent_events` (with `user_id`) and into `audit_log`.

Audiences for recipients (topics, distribution lists) are independent of this and not part of this section.

## 3. Operation

### 3.1 Deployment

| Building block | State |
|---|---|
| Image: three-stage Dockerfile, runtime `distroless/cc-debian12:nonroot`, port 8080, without root (`Dockerfile:23-28`) | built |
| CI builds the image for `linux/amd64` and `linux/arm64` on native runners, **without push** (`.github/workflows/ci.yml:95-113`) | built |
| Image push to GHCR (tags short SHA and `latest`) | **planned** |
| Deploy branch (push builds and publishes the image; rollout stays manual) | **planned** |
| Swarm stack: service + MariaDB with volume, healthcheck, behind the existing reverse proxy | **planned** |
| Healthcheck: `GET /healthz` pings the database (`src/web.rs:128-129`). The distroless image has neither shell nor curl; a Docker `HEALTHCHECK` needs its own subcommand (e.g. `newsletter healthz`) | endpoint built, subcommand **open** |

Important for the stack: **exactly one instance**. The throttling of signups counts in process memory
(`src/web.rs:56`); several instances would each have their own counters. Sending itself would be safe even with several instances thanks to `GET_LOCK` and
`SKIP LOCKED`. Migrations run at start, also under a lock.

### 3.2 Configuration

All values from environment variables (`src/config.rs:96`), complete list in the README. Only
`DATABASE_URL` and `SMTP_FROM` are mandatory. Invalid values, explicitly empty mandatory texts and the old variable
`NEWSLETTER_TRUST_PROXY` prevent the start (`src/config.rs:179-180`).

| Group | Variables |
|---|---|
| Database, mail | `DATABASE_URL`, `SMTP_HOST`, `SMTP_PORT`, `SMTP_USER`, `SMTP_PASS`, `SMTP_FROM` |
| Address | `NEWSLETTER_LISTEN`, `NEWSLETTER_PUBLIC_URL` (is in every link of every mail) |
| Appearance | `NEWSLETTER_SENDER_NAME`, `NEWSLETTER_ACCENT_COLOR`, `NEWSLETTER_SIGNUP_*`, `NEWSLETTER_TOPIC` |
| Proof, proxy | `NEWSLETTER_CONSENT_VERSION`, `NEWSLETTER_TRUSTED_PROXIES` |
| Sending | `NEWSLETTER_SEND_PER_MINUTE/_HOUR/_DAY` (default 10/60/500, `src/config.rs:173-175`), `NEWSLETTER_SEND_MAX_ATTEMPTS`, `NEWSLETTER_SEND_POLL_MS` |
| Photos from the chat | `NEWSLETTER_FOTO_QUELLEN`: allowed origins of chat attachments, comma-separated; empty = off. An invalid entry prevents the start as soon as `/mcp` is on (`src/main.rs:102`, `src/main.rs:279-281`) |

### 3.3 Secrets

- Secret are `DATABASE_URL` (contains the DB password) and `SMTP_PASS`. Both belong in Swarm secrets or
  an environment file with permissions `600` on the server, never in the repo. **Open:** today the program only reads
  environment variables, no `*_FILE` variants; Swarm secrets need either these variants or a
  wrapper (difficult in the distroless image without a shell). Proposal: add `SMTP_PASS_FILE` and `DATABASE_URL_FILE`.
- The SMTP password never appears in logs (`src/config.rs:15-24`).
- In CI the repo is checked with gitleaks over the whole history (`.github/workflows/ci.yml:118-127`).

### 3.4 Backups (planned)

Not built. The database is at the same time the proof of consent, hence the proposal: daily
`mariadb-dump --single-transaction` as a service of its own in the stack, encrypted to a second system,
14 daily states and 6 monthly states; restore once as a trial into an empty database (the program
creates missing tables itself at start). Deleted contacts remain in old backups until these
expire; this belongs in the privacy information.

### 3.5 Proxy and reader IP

`NEWSLETTER_TRUSTED_PROXIES` names the own proxies as addresses or CIDR networks (`src/proxy.rs:20`).
`X-Forwarded-For` is only evaluated when the connection comes from one of these proxies, and then read from the
right; the first entry that is not a registered proxy counts (`src/proxy.rs:47-65`). Empty = trust no
header. Evidence: E2E test `n_leser_ip_hinter_vertrauenswuerdigem_proxy` (`tests/e2e.rs:1085`).

**Set before the first deploy**: without an entry, throttling and proof only see the address of the proxy – all
readers then share the limit of 5 signups per minute, and `signup_ip` is worthless. In a Swarm overlay
this is typically the overlay network of the proxy (e.g. `10.0.0.0/8`), but only if nobody other than the proxy
gets into this network.

**Open: integration into an existing website.** Today the API only accepts JSON and sets no CORS headers.
A form on a foreign domain therefore cannot post directly. Ways: (a) link or iframe to the own
page `/anmelden` (simple, IP is correct), (b) integrate the API on the same domain via the proxy, (c) the website
passes it on server-side – then it has to set `X-Forwarded-For` and be registered as a proxy.
Way (c) is covered without own technology and tested: direct, forwarded and forged specification by a
non-registered server (E2E test `n2_weitergereichte_anmeldung_ueber_den_website_server`, README
“Anmeldung über den Server der Website weiterreichen”, `docs/entscheidungen.md`).

## 4. Security and data protection

### 4.1 Security (built)

- Strict CSP without third-party sources (`src/web.rs:41`), `nosniff`, `Referrer-Policy: no-referrer`,
  `Cache-Control: no-store` on API answers (tokens are in URLs).
- Tokens of 32 random bytes (`src/links.rs:4-7`); confirmation and unsubscribe only via POST.
- No information whether an address is known (same answers for signup and unsubscribe link).
- Honeypot and throttling per IP. No captcha, no third-party scripts.
- Container without root. SQL only with bound parameters (sqlx).
- **Open:** SMTP with `Tls::Opportunistic` (`src/mailer.rs:224-226`): if the server offers no STARTTLS,
  the mail goes unencrypted including the credentials. For an external outgoing server, proposal: enforce TLS
  (own variable, e.g. `SMTP_TLS=required|implicit`, so that port 465 works too); Mailpit in tests stays without.

### 4.2 Proof of consent and log

Stored per contact: time and IP of signup and confirmation, source, version of the
consent text (section 2.1). The repo does not keep the wording per version; it has to be archived at deployment for every
version of `NEWSLETTER_CONSENT_VERSION`.

Log today: only the program log on stderr (`src/main.rs:11-16`). It names contacts only by ID, never by
address (e.g. `src/versand.rs:422`, `:431`); the sends in `deliveries` with `sent_at` and `last_error`
prove who got which newsletter when. A permanent log of operation is missing (planned:
`audit_log`, section 2.3).

### 4.3 Retention periods (open, not built)

Today nothing is deleted except unused photos from the chat (7 days, section 1.5). Proposal as a
daily run in the sending task:

| Data | Proposal | Reason |
|---|---|---|
| `pending`, never confirmed | delete 30 days after `signup_at` | no consent came about |
| `unsubscribed` | address stays as a block entry; empty `signup_ip`, `confirm_ip` after a period | prevents writing again, e.g. through a later import |
| `cleaned` | as `unsubscribed` | |
| `deliveries` | delete after 12 months or condense to numbers per newsletter | delivery proof only needed for a limited time |
| Deletion on request | delete contact including sends (mind the FK without cascade) | right to erasure |

The period for the IP after unsubscribing is a decision (question 8).

## 5. Tests and E2E

| Level | What | Where |
|---|---|---|
| Unit tests | configuration, proxy list, CSV reading, mails | `src/*.rs` (`#[cfg(test)]`) |
| Integration against MariaDB | store, API, sending, import; every test database fresh | `tests/api.rs`, `tests/versand.rs`, `tests/import.rs` |
| E2E (feature `e2e`) | program as a process, real MariaDB, mails via Mailpit | `tests/e2e.rs` (tests `a_` to `o_`) |
| Browser E2E | Playwright against two running instances | `e2e/browser.mjs` |

Examples: a restart in the middle of sending does not send twice (`tests/e2e.rs:636`), import with dry run,
repetition and subsequent send (`tests/e2e.rs:830`), old proxy variable prevents the start
(`tests/e2e.rs:1113`).

- **Local:** `make test` (fmt, clippy, all tests against its own container `newsletter-rs-test-mariadb`),
  `make e2e` (own containers `newsletter-rs-e2e-mariadb` and `newsletter-rs-e2e-mailpit`, removed afterwards,
  `scripts/e2e.sh`).
- **CI** (`.github/workflows/ci.yml`): jobs `test`, `e2e` (MariaDB 11 and Mailpit as service containers),
  `image` (amd64 and arm64) and `gitleaks`.
- Test addresses only under `example.test`; Mailchimp test files invented under `tests/fixtures/mailchimp/`;
  real export names are in `.gitignore`.

## 6. Open decisions for Lino

The deadlines apply to the plan “setup Mon 7.12., first send Tue 8.12. or Wed 9.12.”. If by
Mon 7.12. 12:00 nothing is accepted and set up, the question arises whether this one send still goes through
the previous service.

| # | By when | Question | Background and proposal |
|---|---|---|---|
| 1 | **Sat 5.12.** | SMTP outgoing server and its limits | Mailbox at the hoster or a sending service? `NEWSLETTER_SEND_PER_*`, sending duration, TLS mode and SPF/DKIM depend on it. Without numbers it stays at 10/60/500. Without an answer no test send on Monday. |
| 2 | **Sun 6.12.** | Public address of the system | `NEWSLETTER_PUBLIC_URL` is in every confirmation and unsubscribe link; do not change it after the first send. Needed for proxy, certificate and the setup on Monday. |
| 3 | **Sun 6.12.** | Integration into the website | Link/iframe to `/anmelden`, API via the same proxy or pass on server-side (section 3.5)? Proposal for the start: link to `/anmelden`, that needs no rebuild. |
| 4 | **Sun 6.12.** | Secrets in the Swarm | Add `*_FILE` variants to the program (proposal, about an hour of work) or environment file on the server. Must be settled before the package for the server. |
| 5 | **Mon 7.12., before setup** | Trusted proxies | Set `NEWSLETTER_TRUSTED_PROXIES` to the network of the own proxy. A still set `NEWSLETTER_TRUST_PROXY` aborts the start. |
| 6 | **Mon 7.12., before the real import** | Import: exception “signed up again after unsubscribing” | Today only `confirmed_at` counts. For waiting contacts, should `signup_at` younger than the unsubscribe also suffice? Before the first send there are hardly any own signups; the dry run shows whether the case occurs at all. |
| 7 | **Mon 7.12., before the real import** | Subscribed ones without a confirmation time | Take over (default) or leave out with `--ohne-bestaetigung ueberspringen`? The dry run names the number. |
| 8 | by the end of December | Retention of the IP after unsubscribing, retention periods, backups | Proposal: empty the IP 3 years after unsubscribing (proof period), keep the address as a block entry; confirm the periods from section 4.3 and the retention of the backups. A daily backup should run from the real import on. |
| 9 | before building address maintenance (not before 7.12.) | May staff set addresses active without a confirmation mail? | Proposal: no, always a confirmation mail (section 2.3). Also: which user groups exist at the start (proposal “Adresspflege” and “Verwaltung”) and whether the reset link should be valid for 60 minutes. |
| 10 | no deadline | Old deployment-related sentence in early public commits | Does it stay in the history (only text, no secret) or is the history cleaned up? Cleaning would mean a force push. |
